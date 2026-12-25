#!/usr/bin/env python3
"""Finds links that lead nowhere, on the built documentation site and in the Markdown files.

    mdbook build book
    python3 .github/scripts/check-site.py [--external]

Checks links to pages, headings, pictures and other files. `--external` also tries every link to
another site, which can fail for reasons that have nothing to do with Nelix.
"""

import concurrent.futures
import html.parser
import pathlib
import re
import subprocess
import sys
import time
import tomllib
import urllib.error
import urllib.parse
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[2]
SITE = ROOT / "book/book"
REPOSITORY = "https://github.com/MorneVenter/nelix/"
PUBLISHED = "https://morneventer.github.io/nelix/"
# Pages that only exist after the first release or for someone who is signed in.
NOT_CHECKED = (REPOSITORY + "releases", "http://localhost", "https://github.com/settings/")


class Page(html.parser.HTMLParser):
    """The ids of a page and the links on it."""

    def __init__(self, path):
        super().__init__()
        self.ids = set()
        self.links = []
        self.feed(path.read_text(encoding="utf-8"))

    def handle_starttag(self, tag, attributes):
        attributes = dict(attributes)
        self.ids.update(filter(None, (attributes.get("id"), attributes.get("name"))))
        for name in ("href", "src"):
            if attributes.get(name) and not (tag == "link" and attributes.get("rel") == "canonical"):
                self.links.append(attributes[name])


def heading_ids(text):
    """The ids that GitHub gives to the headings of a Markdown file."""
    ids = set()
    for heading in re.findall(r"^#+ +(.+)$", without_code(text), re.M):
        heading = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", heading)
        slug = re.sub(r"[^\w\- ]", "", heading.strip().lower()).replace(" ", "-")
        number = 0
        while (unique := f"{slug}-{number}" if number else slug) in ids:
            number += 1
        ids.add(unique)
    return ids


def without_code(text):
    text = re.sub(r"^( *)(```+).*?^\1\2 *$", "", text, flags=re.M | re.S)
    return re.sub(r"`[^`\n]*`", "`code`", text)


def markdown_links(text):
    text = without_code(text)
    return (
        re.findall(r"\]\(\s*<?([^)\s>]+)", text)
        + re.findall(r"^\[[^\]]+\]:\s*(\S+)", text, re.M)
        + re.findall(r"<(https?://[^>\s]+)>", text)
        + re.findall(r'\b(?:src|href)="([^"]+)"', text)
    )


class Checker:
    def __init__(self):
        self.pages = {}
        self.external = {}
        self.mistakes = []

    def mistake(self, source, link, reason):
        self.mistakes.append(f"{source}: {link} {reason}")

    def page(self, path):
        if path not in self.pages:
            self.pages[path] = Page(path)
        return self.pages[path]

    def site(self):
        if not SITE.is_dir():
            sys.exit("Build the site first, with: mdbook build book")
        config = tomllib.loads((ROOT / "book/book.toml").read_text(encoding="utf-8"))
        base = config["output"]["html"]["site-url"]
        for path in sorted(SITE.rglob("*.html")):
            name = path.relative_to(SITE)
            for link in self.page(path).links:
                self.site_link(name, path, link, base)
        for old, new in config["output"]["html"].get("redirect", {}).items():
            if not (SITE / old.lstrip("/")).is_file():
                self.mistake("book.toml", old, "isn't redirected")
            self.site_link("book.toml", SITE / old.lstrip("/"), new, base)

    def site_link(self, name, path, link, base):
        url = urllib.parse.urlsplit(link)
        if url.scheme in ("http", "https"):
            return self.external_link(name, link)
        if url.scheme or url.netloc:
            return None
        target = path
        if url.path:
            local = urllib.parse.unquote(url.path)
            if local.startswith("/"):
                if not local.startswith(base):
                    return self.mistake(name, link, "leaves the site")
                target = SITE / local.removeprefix(base)
            elif name == pathlib.Path("404.html"):
                # This page is shown at any address, so its links start from the root.
                target = SITE / local
            else:
                target = path.parent / local
        target = target.resolve()
        if target.is_dir():
            target /= "index.html"
        if not target.is_file():
            return self.mistake(name, link, "doesn't exist")
        fragment = urllib.parse.unquote(url.fragment)
        if fragment and target.suffix == ".html" and fragment not in self.page(target).ids:
            return self.mistake(name, link, "has no such heading")
        return None

    def markdown(self):
        files = subprocess.run(
            ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard", "*.md"],
            cwd=ROOT, check=True, capture_output=True, text=True,
        ).stdout.split("\0")
        for name in filter(None, files):
            path = ROOT / name
            # mdBook turns the pages of the book into the site, which is checked above.
            # Files in tests/ are examples of Markdown.
            if name.startswith(("book/", "tests/")) or not path.is_file():
                continue
            for link in markdown_links(path.read_text(encoding="utf-8")):
                url = urllib.parse.urlsplit(link)
                if url.scheme in ("http", "https"):
                    self.external_link(name, link)
                elif not url.scheme:
                    target = path.parent / urllib.parse.unquote(url.path) if url.path else path
                    self.markdown_target(name, link, target, url.fragment)

    def markdown_target(self, name, link, target, fragment):
        if not target.exists():
            self.mistake(name, link, "doesn't exist")
        elif fragment and target.suffix == ".md":
            if fragment not in heading_ids(target.read_text(encoding="utf-8")):
                self.mistake(name, link, "has no such heading")

    def external_link(self, name, link):
        """Links to our own site and repository are checked against the files here."""
        address, _, fragment = link.partition("#")
        if address.startswith(PUBLISHED):
            page = address.removeprefix(PUBLISHED).removeprefix("master/")
            target = SITE / (page or "index.html")
            if not target.is_file():
                self.mistake(name, link, "doesn't exist")
            elif fragment and fragment not in self.page(target).ids:
                self.mistake(name, link, "has no such heading")
            return
        file = re.match(re.escape(REPOSITORY) + r"(?:blob|tree|edit)/master/(.+)", address)
        if file:
            self.markdown_target(name, link, ROOT / urllib.parse.unquote(file[1]), fragment)
        elif not link.startswith(NOT_CHECKED):
            self.external.setdefault(address, name)

    def try_external(self):
        with concurrent.futures.ThreadPoolExecutor(16) as pool:
            for (link, name), error in zip(
                self.external.items(), pool.map(request, self.external), strict=True
            ):
                if error:
                    self.mistake(name, link, error)


def request(link):
    """Returns what is wrong with a link to another site, if it is certain."""
    error = None
    for attempt in range(3):
        time.sleep(attempt * 5)
        try:
            agent = {"User-Agent": "Mozilla/5.0 (link check)", "Accept": "text/html,*/*"}
            with urllib.request.urlopen(urllib.request.Request(link, headers=agent), timeout=20):
                return None
        except urllib.error.HTTPError as response:
            # Some sites refuse programs, which doesn't mean that the page is gone.
            if response.code not in (404, 410):
                return None
            return f"answers {response.code}"
        except (OSError, ValueError) as reason:
            error = f"can't be opened: {reason}"
    return error


def main():
    checker = Checker()
    checker.site()
    checker.markdown()
    if "--external" in sys.argv[1:]:
        checker.try_external()
    for mistake in sorted(set(checker.mistakes)):
        print(mistake)
    if checker.mistakes:
        sys.exit(1)
    print(f"All links work on {len(checker.pages)} pages.")


if __name__ == "__main__":
    main()
