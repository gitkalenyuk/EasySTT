# Local integration tests only. Releases never bundle the weights.
param([string[]]$Names = @('en-ru-uk.tzf.gz','silero_vad.onnx.gz','tinylid.bin.gz','tinypar.tpar.gz'))
$ErrorActionPreference = 'Stop'
$root = (Get-Item (Join-Path $PSScriptRoot '..')).FullName
$dir = Join-Path $root 'target\checks\models'
New-Item -ItemType Directory -Path $dir -Force | Out-Null
$catalog = Get-Content -LiteralPath (Join-Path $root 'assets\models.json') -Raw | ConvertFrom-Json
foreach ($name in $Names) {
    $file = $catalog.files | Where-Object name -eq $name
    if (!$file -or $name -notmatch '^[a-z0-9._-]+\.gz$') { throw 'Unknown model' }
    $path = Join-Path $dir $name
    if (!(Test-Path -LiteralPath $path) -or (Get-FileHash -LiteralPath $path).Hash -ne $file.sha256) {
        Invoke-WebRequest "https://huggingface.co/TelegramMessenger/TinyASR/resolve/$($catalog.revision)/models/$name" -OutFile "$path.part" -MaximumRetryCount 2
        if ((Get-FileHash -LiteralPath "$path.part").Hash -ne $file.sha256) { throw "Checksum mismatch: $name" }
        Move-Item -LiteralPath "$path.part" -Destination $path -Force
    }
    Write-Output "Verified $name"
}
