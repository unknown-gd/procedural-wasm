{
  description = "Dreamwork procedural noise Wasm module";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = { nixpkgs, rust-overlay, ... }:
    let
      eachSystem = nixpkgs.lib.genAttrs [
        "x86_64-linux" "aarch64-linux" "aarch64-darwin"
      ];
      project = system:
        let
          pkgs = import nixpkgs { inherit system; overlays = [ rust-overlay.overlays.default ]; };
          rust = pkgs.rust-bin.stable."1.88.0".minimal.override {
            targets = [ "wasm32v1-none" ];
            extensions = [ "rustfmt" ];
          };
          platform = pkgs.makeRustPlatform { cargo = rust; rustc = rust; };
        in {
          package = platform.buildRustPackage {
            pname = "procedural";
            version = "0.1.0";
            src = pkgs.lib.fileset.toSource {
              root = ./.;
              fileset = pkgs.lib.fileset.unions [ ./Cargo.toml ./Cargo.lock ./src ./test ./scripts ];
            };
            cargoLock.lockFile = ./Cargo.lock;
            auditable = false; # Keep the Wasm identical to the standalone Cargo build.
            nativeCheckInputs = [ pkgs.nodejs_22 ];
            buildPhase = "sh scripts/build.sh";
            checkPhase = "node test/smoke.mjs";
            installPhase = "install -Dm644 dist/procedural.wasm $out/procedural.wasm";
          };
          shell = pkgs.mkShellNoCC { packages = [ rust pkgs.nodejs_22 ]; };
        };
    in {
      packages = eachSystem (system: { default = (project system).package; });
      devShells = eachSystem (system: { default = (project system).shell; });
    };
}
