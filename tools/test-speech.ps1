# Short existing public speech examples. Files are local test inputs only.
param([switch]$Extended)
$ErrorActionPreference = 'Stop'
$root = (Get-Item (Join-Path $PSScriptRoot '..')).FullName
$dir = Join-Path $root 'target\checks'
New-Item -ItemType Directory -Force -Path $dir | Out-Null
$base = 'https://raw.githubusercontent.com/rhasspy/piper-samples/6138836197062b09f64997d5d06f30211cad0def/samples'
$languages = @('uk/uk_UA/lada/medium','ru/ru_RU/denis/medium','en/en_US/amy/medium')
if ($Extended) { $languages += 'pl/pl_PL/darkman/medium' }
foreach ($lang in $languages) {
    $id = $lang.Substring(0,2)
    Invoke-WebRequest "$base/$lang/speaker_0.mp3" -OutFile "$dir\$id.mp3"
    ffmpeg -y -v error -i "$dir\$id.mp3" -ac 1 -ar 16000 -c:a pcm_s16le "$dir\$id.wav"
    if ($LASTEXITCODE) {throw "Could not decode $id"}
    Get-Item -LiteralPath "$dir\$id.wav" | Select-Object Name,Length
}
