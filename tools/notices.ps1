# Rebuild the license inventory for the locked desktop builds, including build tools.
$ErrorActionPreference = 'Stop'
$root = (Get-Item (Join-Path $PSScriptRoot '..')).FullName
$packages = @{}
foreach ($platform in 'x86_64-pc-windows-msvc','x86_64-unknown-linux-gnu','aarch64-apple-darwin','x86_64-apple-darwin'){
    $target = cargo metadata --format-version 1 --locked --filter-platform $platform --manifest-path (Join-Path $root 'Cargo.toml') | ConvertFrom-Json
    if ($LASTEXITCODE) {throw "Could not read the lockfile for $platform"}
    foreach($package in $target.packages){$packages[$package.id]=$package}
}
$meta = @{packages=@($packages.Values)}
$body = [Text.StringBuilder]::new()
$licenses = [ordered]@{}
$apache = (Get-Content -Raw -LiteralPath (Join-Path (Split-Path ($meta.packages | Where-Object name -eq 'cpal').manifest_path) 'LICENSE')).Trim()
[void]$body.AppendLine(@'
EasySTT — third-party notices
=============================

The EasySTT application is licensed under GPL-3.0-or-later. See LICENSE.
The TinyASR library is included unchanged under its own GPL-3.0-or-later license.
Source revision 39021c5372df3d311c9968583c60331e03ab097b
https://github.com/dkaraush/tinyasr/tree/39021c5372df3d311c9968583c60331e03ab097b

The downloaded speech weights are separate from this program.
https://huggingface.co/TelegramMessenger/TinyASR/tree/7a22af6ecb5b28aab96afb92be6b528b079a4d7d
The model card credits YODAS v3 (ESPnet), Silero VAD (MIT) and kotib.ai for Uzbek.
The first-run wizard can download these files directly from Hugging Face.
See https://huggingface.co/TelegramMessenger/TinyASR#license for upstream terms.

Site fonts: Geist by The Geist Project Authors, SIL OFL 1.1.
https://github.com/vercel/geist-font
The font license accompanies the web fonts in docs/assets/Geist-OFL.txt.

Platform integration
--------------------
Linux dynamically links system libraries provided by the distribution,
including GTK 3, GLib, Ayatana AppIndicator, AT-SPI, GTK Layer Shell, X11,
libXtst, libcurl, ALSA and libsecret. macOS uses the system frameworks and
libcurl. No SDK, system font or binary copy of these libraries ships with
EasySTT. See the system package notices for the respective terms.
The objc2 project license notes (vendor/objc2-LICENSE.md) are common to
the four source revisions pinned by the locked macOS dependencies.
https://github.com/madsmtm/objc2/blob/d7d2fa23ceaa5e6096c923b081040e5d81b3b9df/LICENSE.md

Rust packages
-------------
The list includes the desktop targets' build and test dependencies. Brackets refer to
the verbatim license texts below. For dual-licensed crates we include the text
of the license used here. Upstream projects retain all rights in their work.

'@)
foreach ($p in ($meta.packages | Sort-Object name,version)) {
    if ($p.name -in 'easystt','tinyasr') {continue}
    $dir=Split-Path $p.manifest_path
    $chunks=@()
    if ($p.name -eq 'dasp_sample') { $chunks+=$apache }
    elseif ($p.repository -eq 'https://github.com/madsmtm/objc2') {
        $chunks+=(Get-Content -Raw -LiteralPath (Join-Path $root 'vendor/objc2-LICENSE.md')).Trim()
        $mit = (Get-Content -Raw -LiteralPath (Join-Path (Split-Path ($meta.packages | Where-Object name -eq 'serde').manifest_path) 'LICENSE-MIT'))
        $chunks+=("MIT License" + [char]10 + "Copyright (c) The objc2 contributors" + [char]10 + [char]10 + $mit.Substring($mit.IndexOf('Permission is hereby granted')).Trim())
    }
    else {
        $license = Get-ChildItem -LiteralPath $dir -File | Where-Object Name -Match '^LICENSE-MIT(\.md)?$' | Select-Object -First 1
        if (!$license) { $license=Get-ChildItem -LiteralPath $dir -File | Where-Object Name -Match '^LICENSE(\.md)?$' | Select-Object -First 1 }
        if (!$license) {throw "No license found for $($p.name)"}
        $chunks+=(Get-Content -Raw -LiteralPath $license.FullName).Trim()
    }
    foreach ($extra in @('LICENSE-UNICODE','NOTICE','NOTICE.md')) {
        $file = Join-Path $dir $extra
        if (Test-Path -LiteralPath $file) { $chunks+=(Get-Content -Raw -LiteralPath $file).Trim() }
    }
    $ids=foreach ($chunk in $chunks) {
        $s=$chunk.Replace([string][char]13,'')
        $hash=[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($s)))
        if (!$licenses.Contains($hash)) {
            $licenses[$hash]=[pscustomobject]@{No=$licenses.Count+1;Content=$s}
        }
        $licenses[$hash].No
    }
    [void]$body.AppendLine("$($p.name) $($p.version)  [$($ids -join ', ')]  $($p.license)")
    [void]$body.AppendLine("    https://crates.io/crates/$($p.name)/$($p.version)")
}
foreach ($li in $licenses.Values) {
    [void]$body.AppendLine()
    [void]$body.AppendLine("[$($li.No)] ------------------------------------------------------------------")
    [void]$body.AppendLine()
    [void]$body.AppendLine($li.Content)
}
$body.ToString().Replace([string][char]13,'') | Set-Content -LiteralPath (Join-Path $root 'THIRD_PARTY.txt') -Encoding utf8NoBOM -NoNewline
"Included $($licenses.Count) license texts for $($meta.packages.Count-2) locked packages."
