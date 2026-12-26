{ inputs, ... }:
{
  flake.overlays.default =
    final: _:
    let
      mkCodecraft = import ../toolchain.nix { inherit inputs; };
    in
    {
      codecraft-editor = mkCodecraft final;
    };
}
