# Windows x64 only. Build and verify the portable executable without running it.
[CmdletBinding()]
param([switch]$WithSpeech, [switch]$Offline, [switch]$Versioned)
$ErrorActionPreference = 'Stop'
$root = (Get-Item (Join-Path $PSScriptRoot '..')).FullName
Push-Location -LiteralPath $root
$oldOffline = $env:CARGO_NET_OFFLINE
$oldFlags = $env:CARGO_ENCODED_RUSTFLAGS
try {
    if ($Offline) { $env:CARGO_NET_OFFLINE = 'true' }
    # Rust embeds the paths of panic sites even when debug symbols are stripped.
    # Encoded rustflags override .cargo/config.toml, so repeat its static CRT flag.
    $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
    $env:CARGO_ENCODED_RUSTFLAGS = @(
        '-Ctarget-feature=+crt-static'
        "--remap-path-prefix=$HOME=/home/builder"
        "--remap-path-prefix=$cargoHome=/cargo"
        "--remap-path-prefix=$root=/easystt"
    ) -join [char]31
    $hostLine = rustc -vV | Select-String -Pattern '^host: x86_64-pc-windows-msvc$'
    if ($LASTEXITCODE -ne 0 -or !$hostLine) { throw 'Use the x86_64-pc-windows-msvc toolchain' }
    $version = ((Get-Content -LiteralPath 'Cargo.toml' | Select-String '^version = "' | Select-Object -First 1).Line -split '"')[1]
    if (!(Select-String -LiteralPath assets/windows.manifest -SimpleMatch ('version="' + $version + '.0"'))) {
        throw 'Synchronize Cargo.toml and the application manifest'
    }
    cargo fmt --package easystt -- --check
    if ($LASTEXITCODE -ne 0) { throw 'Formatting check failed' }
    cargo clippy --locked --release --all-targets -- -D warnings
    if ($LASTEXITCODE -ne 0) { throw 'Clippy failed' }
    $testArgs = @('test','--locked','--all-targets','--release')
    if ($WithSpeech) { $testArgs += @('--','--include-ignored') }
    cargo @testArgs
    if ($LASTEXITCODE -ne 0) { throw 'Tests failed' }
    cargo build --locked --release --bin EasySTT
    if ($LASTEXITCODE -ne 0) { throw 'Compilation failed' }

    $metadata = cargo metadata --format-version 1 --no-deps --locked | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Cargo metadata failed' }
    $exe = Get-Item -LiteralPath (Join-Path $metadata.target_directory 'release\EasySTT.exe')
    $pe = [IO.File]::ReadAllBytes($exe.FullName)
    $plain = [Text.Encoding]::ASCII.GetString($pe)
    $wide = [Text.Encoding]::Unicode.GetString($pe)
    foreach ($privatePath in ($HOME, $cargoHome, $root)) {
        if ($plain.Contains($privatePath,[StringComparison]::OrdinalIgnoreCase) -or
            $wide.Contains($privatePath,[StringComparison]::OrdinalIgnoreCase)) {
            throw 'The executable still contains an absolute path from the build machine'
        }
    }
    $nt = [BitConverter]::ToInt32($pe,0x3c)
    if ([BitConverter]::ToUInt32($pe,$nt) -ne 0x4550 -or
        [BitConverter]::ToUInt16($pe,$nt+4) -ne 0x8664 -or
        [BitConverter]::ToUInt16($pe,$nt+24) -ne 0x20b -or
        [BitConverter]::ToUInt16($pe,$nt+24+68) -ne 2) { throw 'Expected an x64 Windows GUI executable' }
    if ($exe.VersionInfo.ProductName -ne 'EasySTT' -or
        !$exe.VersionInfo.ProductVersion.StartsWith($version)) { throw 'Unexpected version information' }
    $dist = Join-Path $root 'dist'
    if ($Versioned) { $dist = Join-Path $dist "v$version" }
    New-Item -ItemType Directory -Force -Path $dist | Out-Null
    $dest = Join-Path $dist 'EasySTT.exe'
    Copy-Item -LiteralPath $exe.FullName -Destination $dest -Force
    $sha = (Get-FileHash -LiteralPath $dest -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($sha -ne (Get-FileHash -LiteralPath $exe.FullName -Algorithm SHA256).Hash) { throw 'Release copy failed verification' }
    [IO.File]::WriteAllText("$dest.sha256", "$sha  EasySTT.exe" + [char]10, [Text.Encoding]::ASCII)
    Write-Output "EasySTT $version, $($exe.Length) bytes, SHA-256 $sha"
} finally {
    $env:CARGO_NET_OFFLINE = $oldOffline
    $env:CARGO_ENCODED_RUSTFLAGS = $oldFlags
    Pop-Location
}
