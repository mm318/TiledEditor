[CmdletBinding()]
Param(
    [Parameter()][Alias('i')][switch]$Install,
    [Parameter()][Alias('h')][switch]$Help,
    [Parameter()][Alias('a')][string]$Architecture,
    [Parameter()][string]$Name
)

. "$PSScriptRoot/lib/workspace.ps1"

# https://stackoverflow.com/questions/57949031/powershell-script-stops-if-program-fails-like-bash-set-o-errexit
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

$buildSuccess = $false
$canCodeSign = $false

$OSArchitecture = switch ([System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture) {
    "X64" { "x86_64" }
    "Arm64" { "aarch64" }
    default { throw "Unsupported architecture" }
}

$Architecture = if ($Architecture) {
    $Architecture
} else {
    $OSArchitecture
}

$CargoOutDir = "./target/$Architecture-pc-windows-msvc/release"

function Get-VSArch {
    param(
        [string]$Arch
    )

    switch ($Arch) {
        "x86_64" { "amd64" }
        "aarch64" { "arm64" }
    }
}

Push-Location
# The path depends on the edition, and GitHub's runners don't have the Community edition.
$visualStudio = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -property installationPath
& "$visualStudio\Common7\Tools\Launch-VsDevShell.ps1" -Arch (Get-VSArch -Arch $Architecture) -HostArch (Get-VSArch -Arch $OSArchitecture)
Pop-Location

$target = "$Architecture-pc-windows-msvc"

if ($Help) {
    Write-Output "Usage: test.ps1 [-Install] [-Help]"
    Write-Output "Build the installer for Windows.\n"
    Write-Output "Options:"
    Write-Output "  -Architecture, -a Which architecture to build (x86_64 or aarch64)"
    Write-Output "  -Install, -i      Run the installer after building."
    Write-Output "  -Help, -h         Show this help message."
    exit 0
}

Push-Location -Path crates/codecraft
$channel = Get-Content "RELEASE_CHANNEL"
$env:CODECRAFT_RELEASE_CHANNEL = $channel
$env:RELEASE_CHANNEL = $channel
Pop-Location

$appExeName = "CodeCraft"
$appSetupName = "CodeCraft-$Architecture"
switch ($channel) {
    "stable" {
        $appId = "{{2DB0DA96-CA55-49BB-AF4F-64AF36A86712}"
        $appIconName = "app-icon"
        $appName = "CodeCraft"
        $appMutex = "CodeCraft-Stable-Instance-Mutex"
        $regValueName = "CodeCraft"
        $appUserId = "CodeCraft.CodeCraft"
        $appShellNameShort = "&CodeCraft"
        $explorerCommandClsid = "6a1f6b13-3b82-48a1-9e06-7bb0a6d0bffd"
    }
    "preview" {
        $appId = "{{F70E4811-D0E2-4D88-AC99-D63752799F95}"
        $appIconName = "app-icon-preview"
        $appName = "CodeCraft Preview"
        $appMutex = "CodeCraft-Preview-Instance-Mutex"
        $regValueName = "CodecraftPreview"
        $appUserId = "CodeCraft.CodeCraft.Preview"
        $appShellNameShort = "&CodeCraft Preview"
        $explorerCommandClsid = "af8e85ea-fb20-4db2-93cf-56513c1ec697"
    }
    "nightly" {
        $appId = "{{1BDB21D3-14E7-433C-843C-9C97382B2FE0}"
        $appIconName = "app-icon-nightly"
        $appName = "CodeCraft Nightly"
        $appMutex = "CodeCraft-Nightly-Instance-Mutex"
        $regValueName = "CodecraftNightly"
        $appUserId = "CodeCraft.CodeCraft.Nightly"
        $appShellNameShort = "&CodeCraft Nightly"
        $explorerCommandClsid = "266f2cfe-1653-42af-b55c-fe3590c83871"
    }
    "dev" {
        $appId = "{{8357632E-24A4-4F32-BA97-E575B4D1FE5D}"
        $appIconName = "app-icon-dev"
        $appName = "CodeCraft Dev"
        $appMutex = "CodeCraft-Dev-Instance-Mutex"
        $regValueName = "CodecraftDev"
        $appUserId = "CodeCraft.CodeCraft.Dev"
        $appShellNameShort = "&CodeCraft Dev"
        $explorerCommandClsid = $null
    }
    default { throw "Can't bundle installer for $channel." }
}

function CheckEnvironmentVariables {
    if(-not $env:CI) {
        return
    }

    $requiredVars = @('CODECRAFT_WORKSPACE', 'RELEASE_VERSION', 'CODECRAFT_RELEASE_CHANNEL')

    foreach ($var in $requiredVars) {
        if ([string]::IsNullOrWhiteSpace([Environment]::GetEnvironmentVariable($var))) {
            Write-Error "$var is not set"
            exit 1
        }
    }

    # On PRs from forks the signing secrets are not populated,
    # so skip code signing instead of failing, like bundle-mac does.
    $signingVars = @(
        'AZURE_TENANT_ID', 'AZURE_CLIENT_ID', 'AZURE_CLIENT_SECRET',
        'ACCOUNT_NAME', 'CERT_PROFILE_NAME', 'ENDPOINT',
        'FILE_DIGEST', 'TIMESTAMP_DIGEST', 'TIMESTAMP_SERVER'
    )

    $missingVars = @($signingVars | Where-Object { [string]::IsNullOrWhiteSpace([Environment]::GetEnvironmentVariable($_)) })
    if ($missingVars.Count -eq 0) {
        $script:canCodeSign = $true
    } else {
        Write-Host "====== WARNING ======"
        Write-Host "One or more of the following variables are missing: $($missingVars -join ', ')"
        Write-Host "This bundle will not be code signed"
        Write-Host "====== WARNING ======"
    }
}

function PrepareForBundle {
    if (Test-Path "$innoDir") {
        Remove-Item -Path "$innoDir" -Recurse -Force
    }
    New-Item -Path "$innoDir" -ItemType Directory -Force
    Copy-Item -Path "$env:CODECRAFT_WORKSPACE\crates\codecraft\resources\windows\*" -Destination "$innoDir" -Recurse -Force
    New-Item -Path "$innoDir\bin" -ItemType Directory -Force
    New-Item -Path "$innoDir\tools" -ItemType Directory -Force

    rustup target add $target
}

function GenerateLicenses {
    . $PSScriptRoot/generate-licenses.ps1
}

function BuildCodecraftAndItsFriends {
    Write-Output "Building CodeCraft and its friends, for channel: $channel"
    # Build codecraft.exe, cli.exe and explorer-extension-helper.exe
    cargo --config .cargo/bundle-config.toml build --release --package codecraft --package cli --package explorer_extension_helper --target $target
    Copy-Item -Path ".\$CargoOutDir\codecraft.exe" -Destination "$innoDir\CodeCraft.exe" -Force
    Copy-Item -Path ".\$CargoOutDir\cli.exe" -Destination "$innoDir\cli.exe" -Force
    Copy-Item -Path ".\$CargoOutDir\explorer-extension-helper.exe" -Destination "$innoDir\explorer_extension_helper.exe" -Force
}

function BuildRemoteServer {
    Write-Output "Building remote_server for $target"
    cargo --config .cargo/bundle-config.toml build --release --package remote_server --target $target

    # SSH clients expect remote_server.exe inside the archive.
    Copy-Item -Path ".\$CargoOutDir\remote-server.exe" -Destination "$innoDir\remote_server.exe" -Force
    $remoteServerSrc = (Resolve-Path "$innoDir\remote_server.exe").Path

    if ($canCodeSign) {
        Write-Output "Code signing remote_server.exe"
        & "$innoDir\sign.ps1" $remoteServerSrc
    }

    $remoteServerDst = "$env:CODECRAFT_WORKSPACE\target\codecraft-remote-server-windows-$Architecture.zip"
    Write-Output "Compressing remote_server to $remoteServerDst"
    Compress-Archive -Path $remoteServerSrc -DestinationPath $remoteServerDst -Force
    Remove-Item -Path $remoteServerSrc -Force

    Write-Output "Remote server compressed successfully"
}

function ZipCodecraftAndItsFriendsDebug {
    $items = @(
        ".\$CargoOutDir\codecraft.pdb",
        ".\$CargoOutDir\cli.pdb",
        ".\$CargoOutDir\explorer_extension_helper.pdb",
        ".\$CargoOutDir\remote_server.pdb"
    )
    if ($explorerCommandClsid) {
        $items += ".\$CargoOutDir\explorer_command.pdb"
    }

    Compress-Archive -Path $items -DestinationPath ".\$CargoOutDir\codecraft-$env:RELEASE_VERSION-$env:CODECRAFT_RELEASE_CHANNEL.dbg.zip" -Force
}


function MakeAppx {
    New-Item -Path "$innoDir\make_appx" -ItemType Directory -Force
    New-Item -Path "$innoDir\appx" -ItemType Directory -Force
    Copy-Item -Path "$env:CODECRAFT_WORKSPACE\crates\codecraft\resources\$appIconName.png" -Destination "$innoDir\appx\Logo.png"

    $values = @{
        PackageName = $appUserId
        ApplicationId = $regValueName
        DisplayName = $appName
        ExplorerCommandClsid = $explorerCommandClsid
    }
    $manifest = Get-Content -Raw -LiteralPath "$innoDir\AppxManifest.xml.in"
    foreach ($key in $values.Keys) {
        $manifest = $manifest.Replace("@$key@", $values[$key])
    }
    Set-Content -LiteralPath "$innoDir\make_appx\AppxManifest.xml" -Value $manifest -Encoding utf8

    # Sparse package files resolve against the external install directory, not the archive.
    $sdk = "C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64"
    & "$sdk\makeappx.exe" pack /d "$innoDir\make_appx" /p "$innoDir\appx\CodeCraft.appx" /nv
}

function SignCodecraftAndItsFriends {
    if (-not $canCodeSign) {
        return
    }

    $files = "$innoDir\CodeCraft.exe,$innoDir\cli.exe,$innoDir\explorer_extension_helper.exe"
    if ($explorerCommandClsid) {
        $files += ",$innoDir\appx\explorer_command.dll,$innoDir\appx\CodeCraft.appx"
    }
    & "$innoDir\sign.ps1" $files
}

function DownloadConpty {
    $url = "https://github.com/microsoft/terminal/releases/download/v1.25.3131.0/Microsoft.Windows.Console.ConPTY.1.25.261109001.nupkg"
    $zipPath = ".\Microsoft.Windows.Console.ConPTY.1.25.261109001.nupkg"
    Invoke-WebRequest -Uri $url -OutFile $zipPath
    if ((Get-FileHash $zipPath).Hash -ne '2d4f846e9b59ab85977d4d15022c696b36e5400f6320608be1c75d3d0195fee7') {
        throw 'ConPTY package checksum mismatch'
    }
    Expand-Archive -Path $zipPath -DestinationPath ".\conpty" -Force
}

function CollectFiles {
    Move-Item -Path "$innoDir\cli.exe" -Destination "$innoDir\bin\codecraft.exe" -Force
    Move-Item -Path "$innoDir\codecraft.sh" -Destination "$innoDir\bin\codecraft" -Force
    Move-Item -Path "$innoDir\explorer_extension_helper.exe" -Destination "$innoDir\tools\explorer_extension_helper.exe" -Force
    if($Architecture -eq "aarch64") {
        New-Item -Type Directory -Path "$innoDir\arm64" -Force
        Move-Item -Path ".\conpty\build\native\runtimes\arm64\OpenConsole.exe" -Destination "$innoDir\arm64\OpenConsole.exe" -Force
        Move-Item -Path ".\conpty\runtimes\win-arm64\native\conpty.dll" -Destination "$innoDir\conpty.dll" -Force
    }
    else {
        New-Item -Type Directory -Path "$innoDir\x64" -Force
        New-Item -Type Directory -Path "$innoDir\arm64" -Force
        Move-Item -Path ".\conpty\build\native\runtimes\x64\OpenConsole.exe" -Destination "$innoDir\x64\OpenConsole.exe" -Force
        Move-Item -Path ".\conpty\build\native\runtimes\arm64\OpenConsole.exe" -Destination "$innoDir\arm64\OpenConsole.exe" -Force
        Move-Item -Path ".\conpty\runtimes\win-x64\native\conpty.dll" -Destination "$innoDir\conpty.dll" -Force
    }
}

function BuildInstaller {
    $issFilePath = "$innoDir\codecraft.iss"

    # Windows runner 2022 default has iscc in PATH, https://github.com/actions/runner-images/blob/main/images/windows/Windows2022-Readme.md
    # Currently, we are using Windows 2022 runner.
    # Windows runner 2025 doesn't have iscc in PATH for now, https://github.com/actions/runner-images/issues/11228
    $innoSetupPath = "C:\Program Files (x86)\Inno Setup 6\ISCC.exe"

    $definitions = @{
        "AppId"          = $appId
        "AppIconName"    = $appIconName
        "OutputDir"      = "$env:CODECRAFT_WORKSPACE\target"
        "AppSetupName"   = $appSetupName
        "AppName"        = $appName
        "AppDisplayName" = $appName
        "RegValueName"   = $regValueName
        "AppMutex"       = $appMutex
        "AppExeName"     = $appExeName
        "ResourcesDir"   = "$innoDir"
        "ShellNameShort" = $appShellNameShort
        "AppUserId"      = $appUserId
        "Version"        = "$env:RELEASE_VERSION"
        "SourceDir"      = "$env:CODECRAFT_WORKSPACE"
    }

    $defs = @()
    if ($explorerCommandClsid) {
        $defs += "/dWithExplorerExtension"
    }
    foreach ($key in $definitions.Keys) {
        $defs += "/d$key=`"$($definitions[$key])`""
    }

    $innoArgs = @($issFilePath) + $defs
    if($canCodeSign) {
        # Checked by codecraft.iss to decide whether to sign the installer.
        $env:CODECRAFT_SIGN_BUNDLE = "1"
        $signTool = "powershell.exe -ExecutionPolicy Bypass -File $innoDir\sign.ps1 `$f"
        $innoArgs += "/sDefaultsign=`"$signTool`""
    }

    # Execute Inno Setup
    Write-Host "🚀 Running Inno Setup: $innoSetupPath $innoArgs"
    $process = Start-Process -FilePath $innoSetupPath -ArgumentList $innoArgs -NoNewWindow -Wait -PassThru

    if ($process.ExitCode -eq 0) {
        Write-Host "✅ Inno Setup successfully compiled the installer"
        Write-Output "SETUP_PATH=target/$appSetupName.exe" >> $env:GITHUB_ENV
        $script:buildSuccess = $true
    }
    else {
        Write-Host "❌ Inno Setup failed: $($process.ExitCode)"
        $script:buildSuccess = $false
    }
}

ParseCodecraftWorkspace
$innoDir = "$env:CODECRAFT_WORKSPACE\inno\$Architecture"

CheckEnvironmentVariables
PrepareForBundle
GenerateLicenses
BuildCodecraftAndItsFriends
BuildRemoteServer
if ($explorerCommandClsid) {
    cargo --config .cargo/bundle-config.toml build --release --features $channel --no-default-features --package explorer_command --target $target
    MakeAppx
    Copy-Item -Path ".\$CargoOutDir\explorer_command.dll" -Destination "$innoDir\appx\explorer_command.dll" -Force
}
SignCodecraftAndItsFriends
ZipCodecraftAndItsFriendsDebug
DownloadConpty
CollectFiles
BuildInstaller

if ($buildSuccess) {
    Write-Output "Build successful"
    if ($Install) {
        Write-Output "Installing CodeCraft..."
        Start-Process -FilePath "$env:CODECRAFT_WORKSPACE/target/CodecraftEditorUserSetup-x64-$env:RELEASE_VERSION.exe"
    }
    exit 0
}
else {
    Write-Output "Build failed"
    exit 1
}
