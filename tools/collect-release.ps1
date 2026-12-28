# PowerShell 7. Check already downloaded CI artifacts and stage the release locally.
# Does not change the running copy, sign packages or publish anything.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Artifacts)
$ErrorActionPreference = 'Stop'
$root = (Get-Item (Join-Path $PSScriptRoot '..')).FullName
$source = (Resolve-Path -LiteralPath $Artifacts).Path
$version = [regex]::Match((Get-Content -Raw (Join-Path $root 'Cargo.toml')), '(?m)^version = "(\d+\.\d+\.\d+)"').Groups[1].Value
if (!$version) { throw 'Expected a semantic version in Cargo.toml' }
$dir = Join-Path $root "dist/v$version"
$exe = Get-Item -LiteralPath (Join-Path $dir 'EasySTT.exe')
if (!$exe.VersionInfo.ProductVersion.StartsWith($version)) { throw 'Wrong Windows version' }
$exeHash = (Get-FileHash -LiteralPath $exe.FullName).Hash.ToLowerInvariant()
if ((Get-Content -Raw -LiteralPath "$($exe.FullName).sha256").Trim() -cne "$exeHash  EasySTT.exe") {
    throw 'Windows digest mismatch'
}
$checks = [Collections.Generic.List[string]]::new()
$checks.Add("$exeHash  EasySTT.exe")
$packages = [ordered]@{
    'EasySTT-macOS-universal.dmg' = 'macOS-universal'
    'EasySTT-linux-amd64.deb' = 'Linux-x86_64'
    'EasySTT-linux-x86_64.tar.gz' = 'Linux-x86_64'
}
foreach ($name in $packages.Keys) {
    $from = Join-Path $source $packages[$name]
    $file = Get-Item -LiteralPath (Join-Path $from $name)
    $hash = (Get-FileHash -LiteralPath $file.FullName).Hash.ToLowerInvariant()
    $manifest = @(Get-Content -LiteralPath (Join-Path $from 'manifest.sha256'))
    if ($file.Length -lt 100000 -or "$hash  ./$name" -cnotin $manifest) { throw "Invalid package $name" }
    $dest = Join-Path $dir $name
    Copy-Item -LiteralPath $file.FullName -Destination $dest -Force
    if ((Get-FileHash -LiteralPath $dest).Hash -ne $hash) { throw "Copy failed for $name" }
    $checks.Add("$hash  $name")
}
foreach ($name in 'LICENSE','THIRD_PARTY.txt') {
    Copy-Item -LiteralPath (Join-Path $root $name) -Destination (Join-Path $dir $name) -Force
}
[IO.File]::WriteAllText((Join-Path $dir 'SHA256SUMS.txt'), [string]::Join([char]10,$checks)+[char]10, [Text.Encoding]::ASCII)
$checks
