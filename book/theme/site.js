// What the pages do on top of mdBook's own scripts. This runs after all of them.
(function () {
  "use strict";

  // Opening and closing the table of contents. mdBook does it with a checkbox, which a keyboard
  // can't reach.
  var toggle = document.getElementById("mdbook-sidebar-toggle");
  var checkbox = document.getElementById("mdbook-sidebar-toggle-anchor");
  var narrow = window.matchMedia("(max-width: 760px)");
  toggle.addEventListener("click", function () {
    checkbox.click();
  });
  document.addEventListener("keydown", function (event) {
    if (event.key === "Escape" && narrow.matches && checkbox.checked) {
      toggle.click();
      toggle.focus();
    }
  });
  document.getElementById("mdbook-page-wrapper").addEventListener("click", function (event) {
    if (narrow.matches && checkbox.checked && !toggle.contains(event.target)) {
      event.preventDefault();
      toggle.click();
    }
  });

  // What is too wide for the page scrolls, so it has to take the focus of the keyboard.
  function markScrollable() {
    document.querySelectorAll(".table-wrapper, .content pre > code").forEach(function (element) {
      if (element.scrollWidth > element.clientWidth) {
        element.tabIndex = 0;
        element.setAttribute("role", "group");
        element.setAttribute("aria-label", element.tagName === "CODE" ? "Code" : "Table");
      } else {
        element.removeAttribute("tabindex");
        element.removeAttribute("role");
        element.removeAttribute("aria-label");
      }
    });
  }
  markScrollable();
  document.fonts.ready.then(markScrollable);
  window.addEventListener("resize", markScrollable);

  // Which version of Nelix the page is about. The site has the docs of the latest release at its
  // root and those of the master branch in `master/`. The deploy workflow writes the number of the
  // release to `release.json`, or null if there is none yet. Elsewhere, such as in `mdbook serve`,
  // that file is missing and nothing is shown.
  var root = new URL(path_to_root || "./", window.location.href);
  var isDevelopment = /\/master\/$/.test(root.pathname);
  var site = isDevelopment ? new URL("../", root) : root;
  var page = window.location.pathname.slice(root.pathname.length);
  var link = document.getElementById("docs-version");

  function showVersion(release) {
    if (!release) {
      notice("Nelix has no release yet. These pages describe the development version.");
      return;
    }
    var other = isDevelopment ? site : new URL("master/", site);
    link.textContent = isDevelopment ? "Development version" : "Version " + release;
    link.title = isDevelopment
      ? "Go to the documentation of version " + release
      : "Go to the documentation of the development version";
    link.href = other.href;
    link.hidden = false;
    // Go to the same page if the other version has it.
    fetch(new URL(page, other), { method: "HEAD" }).then(function (response) {
      if (response.ok) link.href = new URL(page, other).href;
    });
    if (isDevelopment) {
      notice("These pages describe the development version, which may differ from the one you have. ", {
        text: "Go to version " + release,
        href: other.href,
      });
    }
  }

  function notice(text, target) {
    var main = document.querySelector("#mdbook-content main");
    var element = document.createElement("p");
    element.id = "docs-notice";
    element.textContent = text;
    if (target) {
      var anchor = document.createElement("a");
      anchor.textContent = target.text;
      anchor.href = target.href;
      element.append(anchor);
    }
    main.prepend(element);
  }

  fetch(new URL("release.json", site))
    .then(function (response) {
      return response.ok ? response.json().then(showVersion) : undefined;
    })
    .catch(function () {});
})();
