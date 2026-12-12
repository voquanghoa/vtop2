{
  description = "Graphical activity monitor for the terminal, inspired by vtop";

  # nixpkgs ships a rustc newer than the rust-version in Cargo.toml, so the
  # build needs no Rust overlay. If rust-version passes nixpkgs' rustc, the
  # Nix workflow fails: run `nix flake update`.
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      # Linux and macOS (docs/adr/0003). nixos-unstable has dropped
      # x86_64-darwin (Intel Macs): evaluating it is an error, so it is not
      # listed. Those Macs install with Homebrew or cargo.
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
      ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f system nixpkgs.legacyPackages.${system});
    in
    {
      packages = forAllSystems (
        _system: pkgs:
        let
          vtop2 = pkgs.rustPlatform.buildRustPackage {
            pname = "vtop2";
            # The version and the dependencies come from Cargo.toml and
            # Cargo.lock, so a release needs no change here.
            version = (pkgs.lib.importTOML ./Cargo.toml).package.version;
            src = pkgs.lib.fileset.toSource {
              root = ./.;
              fileset = pkgs.lib.fileset.unions [
                ./Cargo.toml
                ./Cargo.lock
                ./src
                ./tests
                ./themes
              ];
            };
            cargoLock.lockFile = ./Cargo.lock;
            # The 116 tests run in the build sandbox. They passed on Linux
            # (aarch64 and x86_64); the Nix workflow checks macOS.
            doCheck = true;
            meta = {
              description = "Graphical activity monitor for the terminal, inspired by vtop";
              homepage = "https://vtop2.teknova.com.vn/";
              license = pkgs.lib.licenses.mit;
              mainProgram = "vtop2";
              platforms = pkgs.lib.platforms.linux ++ pkgs.lib.platforms.darwin;
            };
          };
        in
        {
          inherit vtop2;
          default = vtop2;
        }
      );

      apps = forAllSystems (
        system: pkgs: {
          default = {
            type = "app";
            meta.description = "Run vtop2, a graphical activity monitor for the terminal";
            program = pkgs.lib.getExe self.packages.${system}.default;
          };
        }
      );
    };
}
