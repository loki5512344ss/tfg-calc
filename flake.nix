{
  description = "Alloy and anvil calculator for TerraFirmaGreg Modern";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/478c8314389ef60a6286b825d8ab363ab62f73bd";
    rust-overlay = {
      url = "github:oxalica/rust-overlay/1928353e39033deab9c4e158c48ece41258878ce";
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
      inherit (pkgs) lib;
      rust = pkgs.rust-bin.stable."1.100.1".default;
      manifest = (lib.importTOML ./Cargo.toml).package;

      # Loaded at run time by winit and the OpenGL renderer.
      libraries = with pkgs; [
        fontconfig freetype libGL libxkbcommon wayland
        libx11 libxcb libxcursor libxi libxrandr
      ];

      common = {
        pname = manifest.name;
        inherit (manifest) version;
        src = lib.fileset.toSource {
          root = ./.;
          fileset = lib.fileset.unions [
            ./Cargo.toml ./Cargo.lock ./build.rs ./clippy.toml ./src ./ui ./data ./tests
          ];
        };
        cargoLock.lockFile = ./Cargo.lock;
        meta = {
          inherit (manifest) description;
          license = with lib.licenses; [ gpl3Only eupl12 ofl ];
          mainProgram = manifest.name;
        };
      };

      linux = (pkgs.makeRustPlatform { cargo = rust; rustc = rust; }).buildRustPackage (common // {
        nativeBuildInputs = with pkgs; [ copyDesktopItems makeWrapper pkg-config ];
        buildInputs = [ pkgs.fontconfig ];
        desktopItems = [
          (pkgs.makeDesktopItem {
            name = manifest.name;
            desktopName = "TFG Calc";
            comment = "Калькулятор сплавов и ковки для TerraFirmaGreg";
            exec = manifest.name;
            icon = "accessories-calculator";
            categories = [ "Game" "Utility" ];
          })
        ];
        postFixup = ''
          wrapProgram $out/bin/${manifest.name} \
            --prefix LD_LIBRARY_PATH : ${lib.makeLibraryPath libraries}
        '';
      });

      mingw = pkgs.pkgsCross.mingw-msvcrt-x86_64;
      rustWindows = rust.override { targets = [ "x86_64-pc-windows-gnu" ]; };
      windows = (mingw.makeRustPlatform { cargo = rustWindows; rustc = rustWindows; }).buildRustPackage (common // {
        buildInputs = [ mingw.windows.pthreads ];
        # The tests run in the Linux package.
        doCheck = false;
      });
    in
    {
      packages.${system} = {
        default = linux;
        inherit windows;
      };

      checks.${system}.default = linux;

      devShells.${system}.default = pkgs.mkShell {
        packages = [
          (rust.override { extensions = [ "rust-src" "rust-analyzer" ]; })
          pkgs.pkg-config
          pkgs.fontconfig
        ];
        LD_LIBRARY_PATH = lib.makeLibraryPath libraries + ":/run/opengl-driver/lib";
      };
    };
}
