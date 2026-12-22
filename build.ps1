# Builds BZCC_Font_Tool.exe and puts it beside this script.
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    Copy-Item target\release\BZCC_Font_Tool.exe . -Force
    Write-Output "Built $(Join-Path $PSScriptRoot 'BZCC_Font_Tool.exe')"
} finally {
    Pop-Location
}
