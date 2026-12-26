
function ParseCodecraftWorkspace {
    $metadata = cargo metadata --no-deps --offline | ConvertFrom-Json
    $env:CODECRAFT_WORKSPACE = $metadata.workspace_root
    $env:RELEASE_VERSION = $metadata.packages | Where-Object { $_.name -eq "codecraft" } | Select-Object -ExpandProperty version
}
