{
  description = "rls: a fast, minimal ls replacement, in Blood";

  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";
    blood-nix = {
      url = "github:grisetio/blood-nix";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = {
    self,
    nixpkgs,
    blood-nix,
  }: let
    systems = ["x86_64-linux" "aarch64-linux"];
    forAllSystems = nixpkgs.lib.genAttrs systems;
  in {
    packages = forAllSystems (system: let
      pkgs = nixpkgs.legacyPackages.${system};
      target =
        if pkgs.stdenv.hostPlatform.isAarch64
        then "aarch64-unknown-linux-musl"
        else "x86_64-unknown-linux-musl";
      muslSysroot = pkgs.runCommand "rls-musl-sysroot" {} ''
        mkdir -p $out
        ln -s ${pkgs.musl.dev}/include $out/include
        ln -s ${pkgs.musl}/lib $out/lib
      '';
    in {
      default = blood-nix.lib.${system}.buildBloodPackage {
        pname = "rls";
        version = "0.1.0";
        src = ./.;
        target = target;
        env = {BLOOD_MUSL_SYSROOT = "${muslSysroot}";};
        extraBuildFlags = ["--lto" "full"];
        doLint = true;
      };
    });

    checks = forAllSystems (system: {
      default = self.packages.${system}.default;
    });

    devShells = forAllSystems (system: {
      default = blood-nix.lib.${system}.mkDevShell {src = ./.;};
    });
  };
}
