# Přenosná verze pro Windows: zabalí už sestavený program (týž, který je v instalátoru)
# se souborem portable.txt do ZIPu. Nic se nesestavuje znovu.
# Použití: pwsh portable.ps1 -Exe <atavia.exe> -Zip <výsledný soubor.zip>
param([Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Zip)
$ErrorActionPreference = "Stop"

$work = Join-Path ([IO.Path]::GetTempPath()) "atavia-portable-$PID"
# Stálý název složky v ZIPu: nová verze se rozbalí přes starou a složky Data a Rodokmeny zůstanou.
$folder = Join-Path $work "Atavia 2"
New-Item -ItemType Directory -Force $folder | Out-Null
try {
  Copy-Item $Exe (Join-Path $folder "Atavia 2.exe")
  Copy-Item (Join-Path $PSScriptRoot "../../app/src-tauri/portable/portable.txt") $folder
  Compress-Archive -Path $folder -DestinationPath $Zip -Force
} finally {
  Remove-Item -Recurse -Force $work
}
Get-Item $Zip | Select-Object Name, Length
