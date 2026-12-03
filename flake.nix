{
  description = "rls flake";
  inputs.nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";

  outputs =
    inputs:
    let
      inherit (inputs.nixpkgs) lib;
      forEachPkgs =
        f:
        lib.genAttrs [ "x86_64-linux" "aarch64-linux" ] (system: f inputs.nixpkgs.legacyPackages.${system});
    in
    {
      packages = forEachPkgs (pkgs: {
        default = pkgs.rustPlatform.buildRustPackage (finalAttrs: {
          pname = "rls";
          version = "1.0";

          src = ./.;
          cargoLock.lockFile = finalAttrs.src + "/Cargo.lock";

          doInstallCheck = false;
          doCheck = false;
        });
      });
    };
}
