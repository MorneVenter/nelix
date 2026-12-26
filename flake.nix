{
  description = "A post-post-modern text editor.";

  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      rust-overlay,
      ...
    }:
    let
      inherit (nixpkgs) lib;
      eachSystem = lib.genAttrs lib.systems.flakeExposed;
      pkgsFor = eachSystem (
        system:
        import nixpkgs {
          localSystem.system = system;
          overlays = [
            (import rust-overlay)
            self.overlays.nelix
          ];
        }
      );
      gitRev = self.rev or self.dirtyRev or null;
    in
    {
      packages = lib.mapAttrs (system: pkgs: {
        # The compiler in nixpkgs can be older than the one Nelix needs.
        nelix =
          let
            toolchain = pkgs.pkgsBuildHost.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
          in
          pkgs.nelix.override {
            rustPlatform = pkgs.makeRustPlatform {
              cargo = toolchain;
              rustc = toolchain;
            };
          };
        /*
          The default Nelix build. Uses the Rust toolchain in `rust-toolchain.toml`, and
          unstable nixpkgs.

          The build inputs can be overridden with the following:

          packages.${system}.default.override { rustPlatform = newPlatform; };

          Overriding a derivation attribute can be done as well:

          packages.${system}.default.overrideAttrs { buildType = "debug"; };
        */
        default = self.packages.${system}.nelix;
      }) pkgsFor;
      checks = eachSystem (system: {
        inherit (self.packages.${system}) nelix;
      });

      # Devshell behavior is preserved.
      devShells = lib.mapAttrs (system: pkgs: {
        default =
          let
            commonRustFlagsEnv = "-C link-arg=-fuse-ld=lld -C target-cpu=native --cfg tokio_unstable";
            platformRustFlagsEnv = lib.optionalString pkgs.stdenv.hostPlatform.isLinux "-Clink-arg=-Wl,--no-rosegment";
          in
          pkgs.mkShell {
            inputsFrom = [
              (self.checks.${system}.nelix.override {
                includeGrammarIf = _: false;
              }).unwrapped
            ];
            nativeBuildInputs =
              with pkgs;
              [
                lld
                cargo-flamegraph
                rust-bin.nightly.latest.rust-analyzer
                mdbook
              ]
              ++ (lib.optional (stdenv.isx86_64 && stdenv.hostPlatform.isLinux) cargo-tarpaulin)
              ++ (lib.optional stdenv.hostPlatform.isLinux lldb);
            shellHook = ''
              export RUST_BACKTRACE="1"
              export RUSTFLAGS="''${RUSTFLAGS:-""} ${commonRustFlagsEnv} ${platformRustFlagsEnv}"
            '';
          };
      }) pkgsFor;

      overlays = {
        nelix = final: prev: {
          nelix = final.callPackage ./default.nix { inherit gitRev; };
        };

        default = self.overlays.nelix;
      };
    };
}
