{ inputs, ... }:
{
  perSystem =
    {
      pkgs,
      lib,
      system,
      ...
    }:
    let
      mkCodecraft = import ../toolchain.nix { inherit inputs; };
      codecraft-editor = mkCodecraft pkgs;
    in
    {
      packages = {
        default = codecraft-editor;
        debug = codecraft-editor.override { profile = "dev"; };
      };
    }
    // lib.optionalAttrs (lib.hasSuffix "linux" system) {
      checks = {
        a11y-test = import ../tests/a11y.nix {
          inherit pkgs inputs;
        };
      } // import ../tests/sandboxing { inherit pkgs inputs; };
    };
}
