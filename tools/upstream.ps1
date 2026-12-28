# Reproduce the pinned source-only copy of TinyASR and runtime model catalog.
[CmdletBinding()]
param([switch]$CatalogOnly)
$ErrorActionPreference = 'Stop'
$root = (Get-Item (Join-Path $PSScriptRoot '..')).FullName
$rev = '39021c5372df3d311c9968583c60331e03ab097b'
$modelRev = '7a22af6ecb5b28aab96afb92be6b528b079a4d7d'
$dir = Join-Path $root 'vendor\tinyasr'
if (!$CatalogOnly) {
    $tree = Invoke-RestMethod "https://api.github.com/repos/dkaraush/tinyasr/git/trees/$($rev)?recursive=1"
    if ($tree.truncated -or !$tree.tree) { throw "Incomplete tree" }
    $files = $tree.tree | Where-Object { $_.type -eq 'blob' -and $_.path -match '^(src/[\w./-]+\.rs|Cargo.toml|LICENSE|README.md)$' -and !$_.path.Contains('..') }
    foreach ($entry in $files) {
        $path = Join-Path $dir $entry.path
        New-Item -ItemType Directory -Force -Path (Split-Path -Parent $path) | Out-Null
        $data = (Invoke-WebRequest -Uri "https://raw.githubusercontent.com/dkaraush/tinyasr/$rev/$($entry.path)" -MaximumRetryCount 3).RawContentStream.ToArray()
        $prefix = [Text.Encoding]::ASCII.GetBytes("blob $($data.Length)" + [char]0)
        $sha = [Convert]::ToHexString([Security.Cryptography.SHA1]::HashData([byte[]]($prefix + $data)))
        if ($sha -ne $entry.sha) { throw "Wrong blob: $($entry.path)" }
        [IO.File]::WriteAllBytes($path, $data)
    }
    Write-Output "Checked $($files.Count) TinyASR source files at $rev"
}
$hf = Invoke-RestMethod -Uri "https://huggingface.co/api/models/TelegramMessenger/TinyASR/revision/$($modelRev)?blobs=true"
if ($hf.sha -ne $modelRev) { throw 'Unexpected revision' }
$packs = foreach ($blob in $hf.siblings) {
    if ($blob.rfilename -match '^models/([a-z0-9._-]+\.gz)$') {
        $name = $Matches[1]
        if ($blob.lfs.sha256 -notmatch '^[0-9a-f]{64}$' -or $blob.size -le 0) { throw "No digest for $name" }
        [ordered]@{ name = $name; bytes = $blob.size; sha256 = $blob.lfs.sha256 }
    }
}
$catalog = [ordered]@{ revision = $hf.sha; files = $packs }
$json = ($catalog | ConvertTo-Json -Depth 5).Replace([string][char]13, '')
($json + [char]10) | Set-Content -LiteralPath (Join-Path $root 'assets\models.json') -Encoding utf8NoBOM -NoNewline
Write-Output "Pinned $($packs.Count) runtime files at $modelRev"
$languages = [ordered]@{}
foreach ($p in $packs | Where-Object name -Match '\.tzf\.gz$') {
    $stem = $p.name.Split('.')[0]
    $uri = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/$modelRev/checkpoints/float32/$stem/config.json"
    $config = Invoke-RestMethod $uri -MaximumRetryCount 2
    $languages[$p.name] = @(($config.text_config.psobject.Properties | Where-Object Name -Match '^lang\.\d+$' | ForEach-Object Value))
    if ($languages[$p.name].Count -ne $config.runtime_config.n_langs) { throw "Language count: $stem" }
}
(($languages | ConvertTo-Json -Compress) + [char]10) | Set-Content -LiteralPath (Join-Path $root 'assets\languages.json') -Encoding utf8NoBOM -NoNewline
