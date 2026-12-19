$ErrorActionPreference = 'Stop'

$projectRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$manifestPath = Join-Path $projectRoot 'Cargo.toml'

& cargo build --release --locked --manifest-path $manifestPath
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

$binaryPath = Join-Path $projectRoot 'target\release\docxers.exe'
if (-not (Test-Path -LiteralPath $binaryPath)) {
    throw "Build succeeded but the executable was not found at '$binaryPath'."
}

$installDirectory = Join-Path $env:LOCALAPPDATA 'Programs\docxers'
New-Item -ItemType Directory -Force -Path $installDirectory | Out-Null
Copy-Item -LiteralPath $binaryPath -Destination (Join-Path $installDirectory 'docxers.exe') -Force

$userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
$pathEntries = @()
if ($userPath) {
    $pathEntries = $userPath -split ';' | Where-Object { $_ }
}
$alreadyOnUserPath = $pathEntries | Where-Object {
    $_.TrimEnd('\') -ieq $installDirectory.TrimEnd('\')
}
if (-not $alreadyOnUserPath) {
    $pathEntries += $installDirectory
    [Environment]::SetEnvironmentVariable('Path', ($pathEntries -join ';'), 'User')
}

$alreadyOnCurrentPath = $env:Path -split ';' | Where-Object {
    $_.TrimEnd('\') -ieq $installDirectory.TrimEnd('\')
}
if (-not $alreadyOnCurrentPath) {
    $env:Path = "$installDirectory;$env:Path"
}

Write-Host "Built and installed docxers to '$installDirectory'."
Write-Host 'The current PowerShell session can use it now; new terminals will inherit the PATH update.'
