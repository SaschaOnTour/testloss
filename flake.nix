{
  description = "testloss's toolchain, the one source of every build and gate tool, locally and in CI";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/c555305170f8bdcc9d420912c04cdf3d6d61d08c";
    rust-overlay = {
      url = "github:oxalica/rust-overlay/d4c16057e15ae2f8bb7111d065bdbb6cd50dfae3";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = { nixpkgs, rust-overlay, ... }:
    let
      system = "x86_64-linux";
      pkgs = import nixpkgs {
        inherit system;
        overlays = [ rust-overlay.overlays.default ];
      };
      rust = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
      rustlib = "${rust}/lib/rustlib/x86_64-unknown-linux-gnu";

      rustqual = pkgs.rustPlatform.buildRustPackage rec {
        pname = "rustqual";
        version = "1.14.0";
        src = pkgs.fetchCrate {
          inherit pname version;
          hash = "sha256-6c4feWn6XU6aPTqo+2rA5Z9GsRUYf1aKLEabu3Usy38=";
        };
        cargoHash = "sha256-mu9i3RMdnPgCpMnocS1zs9aF5q76ra0C6dFE9gB5FU4=";
        doCheck = false;
      };

      # Built from the author's repository, since the lock of the published crate lacks what its
      # tests need. The patch holds what release 0.5.3 lacks for a gate.
      turtles = pkgs.rustPlatform.buildRustPackage {
        pname = "turtles-cli";
        version = "0.5.3";
        src = pkgs.fetchFromGitHub {
          owner = "Turbolet85";
          repo = "turtles";
          rev = "46dc25ec84a37396987161a349774817ac5d6e7a";
          hash = "sha256-v7mtJ6dGu/NJIWplC8LMFGpVzfnf3C/PwTBemQYVCto=";
        };
        cargoHash = "sha256-Zjx8fGWy4Rp8PUnG/jgz9mXFYAsgYm9cGMSQqfdQnhQ=";
        patches = [ ./scripts/turtles.patch ];
        cargoBuildFlags = [ "-p" "turtles-cli" ];
        checkType = "debug";
        nativeCheckInputs = [ pkgs.python3 pkgs.util-linux ];
        dontUseCargoParallelTests = true;
        cargoTestFlags = [ "--lib" "-p" "turtles-model" "-p" "turtles-rewrite" "-p" "turtles-exec" "-p" "turtles-report" "-p" "turtles-cli" ];
      };

      # ridx-driver works only inside the compiler it was built against, so the two are raised
      # together. That compiler is reached through ridx's own RUSTUP_HOME alone; every build and
      # gate step keeps the project's.
      ridxVersion = "0.7.2";
      ridxRustVersion = "1.101.0";
      ridxRust = pkgs.rust-bin.stable.${ridxRustVersion}.minimal.override {
        extensions = [ "rustfmt" "clippy" "rust-src" "llvm-tools-preview" ];
      };
      ridxRustup = pkgs.linkFarm "ridx-rustup-home" [
        { name = "toolchains/${ridxRustVersion}-x86_64-unknown-linux-gnu"; path = ridxRust; }
      ];
      ridxProgram = pkgs.stdenv.mkDerivation {
        pname = "ridx-program";
        version = ridxVersion;
        src = pkgs.fetchurl {
          url = "https://github.com/alex09x/rust-intelligence/releases/download/v${ridxVersion}/ridx-x86_64-unknown-linux-gnu.tar.gz";
          sha256 = "aad0f49ec81251bb198757c78983734dc3f0b959fd8caaf2f85c9f0167371b40";
        };
        nativeBuildInputs = [ pkgs.autoPatchelfHook ];
        buildInputs = [ ridxRust pkgs.stdenv.cc.cc.lib ];
        installPhase = ''
          install -Dm755 ridx ridx-driver -t $out/bin
        '';
      };
      ridx = pkgs.runCommand "ridx-${ridxVersion}" { nativeBuildInputs = [ pkgs.makeWrapper ]; } ''
        makeWrapper ${ridxProgram}/bin/ridx $out/bin/ridx --set RUSTUP_HOME ${ridxRustup}
      '';
    in
    {
      packages.${system} = { inherit rustqual turtles ridx; };

      devShells.${system}.default = pkgs.mkShell {
        packages = [
          rust
          rustqual
          turtles
          ridx
          pkgs.cargo-nextest
          pkgs.cargo-llvm-cov
          pkgs.cargo-deny
          pkgs.cargo-audit
          pkgs.cargo-shear
          pkgs.cargo-fuzz
          pkgs.typos
          pkgs.shellcheck
          pkgs.actionlint
          pkgs.python3
          pkgs.jq
          pkgs.git
          pkgs.util-linux
        ];
        # The coverage profile format changes between LLVM versions, so the toolchain's own tools read it.
        LLVM_COV = "${rustlib}/bin/llvm-cov";
        LLVM_PROFDATA = "${rustlib}/bin/llvm-profdata";
        LIBEATMYDATA = "${pkgs.libeatmydata}/lib/libeatmydata.so";
        RUSTC_WRAPPER = "";
      };
    };
}
