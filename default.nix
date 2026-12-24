# Nelix flake package
#
# `grammarOverlays` can be used to override the normal nelix `languages.toml`
# grammars with those from nixpkgs if that behavior is desired using the
# following snippet as an argument to the `.override` of this package. There is
# one extra setting, and that is the `passthru.SHARED_LIB` for the tree-sitter
# grammar. If the tree-sitter parser is built and is not in the file `parser`,
# then this can be set to the required path in the root of the package. Being
# that it is a `passthru` variable, it will not require a rebuild of the
# overridden package should that path change.
#
# Note: This may cause incompatibility overriding all of the grammars like this.
#       Be sure that the nixpkgs grammar works with the version of nelix being
#       built here!
#
# ```nix
# grammarOverlays = [
#   (final: prev:
#   builtins.mapAttrs (k: v:
#       pkgs.tree-sitter-grammars."tree-sitter-${k}" or v
#   ) prev)
# ];
# ```
{
  lib,
  rustPlatform,
  callPackage,
  runCommand,
  installShellFiles,
  git,
  formats,
  gitRev ? null,
  grammarOverlays ? [ ],
  includeGrammarIf ? _: true,
}:
let
  fs = lib.fileset;
  readTOML = f: with builtins; fromTOML (readFile f);
  cargoTOML = readTOML ./nelix-term/Cargo.toml;
  wsTOML = readTOML ./Cargo.toml;

  src = fs.difference (fs.gitTracked ./.) (
    fs.unions [
      ./.envrc
      ./rustfmt.toml
      ./screenshot.png
      ./book
      ./docs
      ./runtime
      ./flake.lock
      ./languages.toml
      (fs.fileFilter (file: lib.strings.hasInfix ".git" file.name) ./.)
      (fs.fileFilter (file: file.hasExt "svg") ./.)
      (fs.fileFilter (file: file.hasExt "md") ./.)
      (fs.fileFilter (file: file.hasExt "nix") ./.)
    ]
  );

  # Remove the grammars built in `grammars.nix` from the languages.toml during
  # the build. Anything else is kept in for the user to build with `nlx -g`
  languages_all = readTOML ./languages.toml;
  languages_min = (formats.toml { }).generate "nelix-languages.toml" (
    (builtins.removeAttrs languages_all [ "grammar" ])
    // {
      grammar = builtins.filter (g: !builtins.elem g.name grammars.names) languages_all.grammar;
    }
  );

  # Next we actually need to build the grammars and the runtime directory
  # that they reside in. It is built by calling the derivation in the
  # grammars.nix file, then taking the runtime directory in the git repo
  # and hooking symlinks up to it.
  grammars = callPackage ./grammars.nix { inherit grammarOverlays includeGrammarIf; };
  runtimeDir = runCommand "nelix-runtime" { } ''
    mkdir -vp $out
    ln -vs -t $out ${./runtime}/*
    rm -vf $out/grammars
    ln -vs ${grammars} $out/grammars
  '';

  # Creates an 'unwrapped' nelix without references to the grammars
  nelix-unwrapped = rustPlatform.buildRustPackage (self: {
    pname = "nelix-unwrapped";
    version = wsTOML.workspace.package.version;
    src = fs.toSource {
      root = ./.;
      fileset = src;
    };

    cargoLock = {
      lockFile = ./Cargo.lock;
      # This is not allowed in nixpkgs but is very convenient here: it allows us to
      # avoid specifying `outputHashes` here for any git dependencies we might take
      # on temporarily.
      allowBuiltinFetchGit = true;
    };

    postPatch = ''
      cp -v ${languages_min} languages.toml
    '';

    nativeBuildInputs = [
      installShellFiles
      git
    ];

    buildType = "release";

    # Nelix attempts to reach out to the network and get the grammars. Nix doesn't allow this.
    NELIX_DISABLE_AUTO_GRAMMAR_BUILD = "1";
    # So Nelix knows what rev it is.
    NELIX_NIX_BUILD_REV = gitRev;

    doCheck = false;
    strictDeps = true;

    # Get all the application stuff in the output directory.
    postInstall = ''
      mkdir -p $out/lib
      installShellCompletion ${./contrib/completion}/nlx.{bash,fish,zsh}
      mkdir -p $out/share/{applications,icons/hicolor/{256x256,scalable}/apps}
      cp ${./contrib/Nelix.desktop} $out/share/applications/Nelix.desktop
      cp ${./logo.svg} $out/share/icons/hicolor/scalable/apps/nelix.svg
      cp ${./contrib/nelix.png} $out/share/icons/hicolor/256x256/apps/nelix.png
    '';

    meta = {
      inherit (wsTOML.workspace.package) homepage;
      inherit (cargoTOML.package) description;
      mainProgram = cargoTOML.package.default-run;
      license = lib.licenses.mpl20;
    };
  });
in
# Nelix falls back to the `runtime` directory next to its executable, so put the
# runtime there instead of setting `NELIX_RUNTIME`, which would override the
# user's own and leak into child processes.
runCommand "nelix-${nelix-unwrapped.version}"
  {
    inherit (nelix-unwrapped) version meta;

    passthru = {
      unwrapped = nelix-unwrapped;
      inherit runtimeDir grammars;
    };
  }
  ''
    cp -r ${nelix-unwrapped} $out
    chmod -R u+w $out
    mkdir -p $out/libexec/nelix
    ln -s ${runtimeDir} $out/libexec/nelix/runtime
    for f in $out/bin/*; do
      mv "$f" $out/libexec/nelix/
      ln -s "../libexec/nelix/$(basename "$f")" "$f"
    done
  ''
