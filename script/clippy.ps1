$ErrorActionPreference = "Stop"

Write-Host "Your PATH entries:"
$env:Path -split ";" | ForEach-Object { Write-Host "  $_" }

$Arguments = @($args)
$Workspaces = @(".")
if ($args -notcontains "-p" -and $args -notcontains "--package")
{
    $Arguments += "--workspace"
    # GPUI is a workspace of its own, which `--workspace` doesn't include.
    $Workspaces += "vendor/gpui"
}

# https://stackoverflow.com/questions/41324882/how-to-run-a-powershell-script-with-verbose-output/70020655#70020655
# Set-PSDebug -Trace 2

if ($env:CARGO)
{
    $Cargo = $env:CARGO
} elseif (Get-Command "cargo" -ErrorAction SilentlyContinue)
{
    $Cargo = "cargo"
} else
{
    Write-Error "Could not find cargo in path." -ErrorAction Stop
}

foreach ($Workspace in $Workspaces)
{
    Push-Location $Workspace
    & $Cargo clippy @Arguments --release --all-targets --all-features -- --deny warnings
    Pop-Location
    if ($LASTEXITCODE -ne 0)
    {
        exit $LASTEXITCODE
    }
}
