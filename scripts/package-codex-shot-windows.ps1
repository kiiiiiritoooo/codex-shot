# SPDX-License-Identifier: GPL-3.0-or-later
# Only stage a portable zip. No signing identities, deployment or uploads.
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$Destination,
    [ValidateSet("x86_64-pc-windows-msvc", "x86_64-pc-windows-gnu")]
    [string]$CargoTarget = "x86_64-pc-windows-msvc",
    [switch]$CheckStartup
)
$ErrorActionPreference = "Stop"
$Root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot ".."))
$Manifest = Join-Path $Root "windows/Cargo.toml"
$Out = [IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $Out) { throw "Choose a new output directory: $Out" }
$EnvTarget = $env:CARGO_TARGET_DIR
$PreviousFlags = $env:RUSTFLAGS
$targetDir = if ($EnvTarget) { [IO.Path]::GetFullPath($EnvTarget) } else { Join-Path $Root "build/windows" }
Push-Location -LiteralPath $Root
try {
    $env:CARGO_TARGET_DIR = $targetDir
    if ($env:GITHUB_ACTIONS -eq "true" -and $env:GITHUB_REF_NAME -eq "codex/windows-cli-check") {
        $testDir = New-Item -Type Directory -Path (Join-Path $env:RUNNER_TEMP "cli-fixture")
        $download = Join-Path $testDir "cli.tgz"
        $ProgressPreference = "SilentlyContinue"
        Invoke-WebRequest -Uri "https://registry.npmjs.org/@openai/codex/-/codex-0.180.0-win32-x64.tgz" -OutFile $download
        if ((Get-FileHash $download -Algorithm SHA256).Hash -ne "a268036769577a16341c3adfa83671ad659d18e955f8293ef803ef8ada7774ed") {
            throw "Unexpected npm package."
        }
        tar -xzf $download -C $testDir
        if ($LASTEXITCODE -ne 0) { throw "Extraction failed" }
        $env:SHOT_FIXTURE_CLI = Join-Path $testDir "package/vendor/x86_64-pc-windows-msvc/bin/codex.exe"
        & $env:SHOT_FIXTURE_CLI --version
        if ($LASTEXITCODE -ne 0) { throw "Version check failed" }
        $env:HTTP_PROXY = "http://127.0.0.1:1"
        $env:HTTPS_PROXY = $env:HTTP_PROXY
        $env:ALL_PROXY = $env:HTTP_PROXY
        cargo test --offline --locked --manifest-path $Manifest --lib official_client_queue_offline -- --ignored --test-threads=1 --nocapture
        if ($LASTEXITCODE -ne 0) { throw "Offline transport test failed." }
        Write-Output "Only the QA branch, skip packaging."
        return
    }
    if ($CargoTarget -eq "x86_64-pc-windows-msvc") {
        $env:RUSTFLAGS = ("$PreviousFlags -Dwarnings -C target-feature=+crt-static").Trim()
    }
    & cargo build --manifest-path $Manifest --locked --target $CargoTarget --release
    if ($LASTEXITCODE -ne 0) { throw "Windows build failed." }
    $exe = Join-Path $targetDir "$CargoTarget/release/codex-shot-windows.exe"
    $metadata = (& cargo metadata --no-deps --manifest-path $Manifest --locked --format-version 1) | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw "Cannot resolve Windows package version." }
    $Version = ($metadata.packages | Where-Object name -eq "codex-shot-windows").version
    if ($Version -notmatch '^\d+\.\d+\.\d+(-[a-z0-9.]+)?$') { throw "Invalid version" }
    $name = "Codex-Shot-$Version-windows-x64"
    $stage = Join-Path $Out $name
    New-Item -ItemType Directory -Path $stage -Force | Out-Null
    Copy-Item -LiteralPath $exe -Destination (Join-Path $stage "Codex Shot.exe")
    if ($CheckStartup -or ($env:GITHUB_ACTIONS -eq "true" -and $env:RUNNER_OS -eq "Windows")) {
        if (-not $IsWindows) { throw "Checking the native app requires Windows." }
        $binary = Join-Path $stage "Codex Shot.exe"
        $process = Start-Process -FilePath $binary -WorkingDirectory $stage -PassThru
        try {
            $limit = [DateTime]::UtcNow.AddSeconds(15)
            do {
                Start-Sleep -Milliseconds 150
                $process.Refresh()
                if ($process.HasExited) { throw "The test instance stopped. Close any other copy and retry." }
                if ($process.MainWindowTitle -eq "Codex Shot" -and $process.MainWindowHandle -ne 0) { break }
            } while ([DateTime]::UtcNow -lt $limit)
            if ($process.MainWindowTitle -ne "Codex Shot" -or !$process.Responding) {
                throw "The release window did not start or respond."
            }
            $baseline = $process.TotalProcessorTime
            Start-Sleep -Seconds 2
            $process.Refresh()
            if ($process.HasExited -or !$process.Responding) { throw "Unresponsive release window." }
            $elapsed = ($process.TotalProcessorTime - $baseline).TotalMilliseconds
            Write-Output ("Release startup OK. Settings window working set {0:N1} MiB, CPU time {1:N1} ms over 2 s." -f ($process.WorkingSet64 / 1MB), $elapsed)
        } finally {
            if (!$process.HasExited) {
                $process.Kill()
                $process.WaitForExit()
            }
            $process.Dispose()
        }
    }
    foreach ($doc in @("LICENSE", "NOTICE.md", "windows/README.md", "windows/THIRD_PARTY_NOTICES.md")) {
        Copy-Item -LiteralPath (Join-Path $Root $doc) -Destination $stage
    }
    & (Join-Path $PSScriptRoot "collect-third-party-licenses.ps1") -RustOnly -AllowedRoot $stage `
        -Destination (Join-Path $stage "third-party") -CargoManifest $Manifest `
        -CargoTarget $CargoTarget -FallbackLicenseDirectory (Join-Path $Root "licenses")
    $archive = Join-Path $Out ($name + ".zip")
    [IO.Compression.ZipFile]::CreateFromDirectory($stage, $archive, [IO.Compression.CompressionLevel]::Optimal, $true)
    $file = [IO.Compression.ZipFile]::OpenRead($archive)
    try {
        $entry = $file.GetEntry("$name/Codex Shot.exe")
        if (!$entry -or !$file.GetEntry("$name/third-party/INDEX.md")) { throw "Missing executable or license index." }
        $reader = $entry.Open()
        try {
            $digest = (Get-FileHash -InputStream $reader -Algorithm SHA256).Hash
            if ($digest -ne (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash) { throw "Packaged exe changed." }
        } finally { $reader.Dispose() }
    } finally { $file.Dispose() }
    $hash = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
    [IO.File]::WriteAllText((Join-Path $Out "SHA256SUMS"), "$hash  $name.zip`n", [Text.UTF8Encoding]::new($false))
    Write-Output $archive
} finally {
    Pop-Location
    $env:CARGO_TARGET_DIR = $EnvTarget
    $env:RUSTFLAGS = $PreviousFlags
}
