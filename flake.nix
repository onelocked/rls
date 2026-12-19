{
  description = "rls flake";
  inputs.nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";

  outputs =
    inputs:
    let
      inherit (inputs.nixpkgs) lib;
      forEachPkgs =
        f:
        lib.genAttrs [ "x86_64-linux" "aarch64-linux" ] (
          system: f inputs.nixpkgs.legacyPackages.${system} system
        );
    in
    {
      packages = forEachPkgs (
        pkgs: system: {
          rls = pkgs.pkgsStatic.rustPlatform.buildRustPackage (finalAttrs: {
            pname = "rls";
            version = "1.0";
            meta.mainProgram = finalAttrs.pname;

            src = ./.;
            cargoLock.lockFile = finalAttrs.src + "/Cargo.lock";
          });
          default = inputs.self.packages.${system}.rls.overrideAttrs {
            doCheck = false;
          };
        }
      );
    };
}
