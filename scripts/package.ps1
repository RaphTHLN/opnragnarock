# Construit l'archive de distribution Windows dans dist/.
# Utilisé par la CI ; fonctionne aussi en local : pwsh scripts/package.ps1
#
# Prérequis : `cargo build -p openragnarock-app --release`
#             et `cargo xtask bundle openragnarock --release` déjà exécutés.
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $root

$meta = cargo metadata --no-deps --format-version 1 | ConvertFrom-Json
$version = ($meta.packages | Where-Object name -eq "openragnarock-app").version
$name = "OpenRagnarock-$version-windows-x64"
$stage = Join-Path "dist" $name

if (Test-Path dist) { Remove-Item dist -Recurse -Force }
New-Item -ItemType Directory -Force "$stage\Plugins" | Out-Null

Copy-Item target\release\openragnarock.exe "$stage\OpenRagnarock.exe"
Copy-Item target\bundled\OpenRagnarock.vst3 "$stage\Plugins\OpenRagnarock.vst3" -Recurse
Copy-Item target\bundled\OpenRagnarock.clap "$stage\Plugins\OpenRagnarock.clap"
Copy-Item LICENSE "$stage\LICENSE.txt"

@"
OpenRagnarock $version - simulateur d'ampli basse open source (GPL-3.0)
https://github.com/natachaaaaa/opnragnarock

APPLICATION
  Lancer OpenRagnarock.exe (aucune installation necessaire).
  Necessite le runtime Microsoft WebView2, deja present sur Windows 10/11 a jour.
  Les reglages sont enregistres dans %APPDATA%\OpenRagnarock.

PLUGINS (DAW)
  VST3 : copier Plugins\OpenRagnarock.vst3 dans  C:\Program Files\Common Files\VST3\
  CLAP : copier Plugins\OpenRagnarock.clap dans  C:\Program Files\Common Files\CLAP\
  puis relancer le scan des plugins dans votre DAW.
"@ | Set-Content "$stage\LISEZMOI.txt" -Encoding utf8

Compress-Archive -Path "$stage\*" -DestinationPath "dist\$name.zip" -CompressionLevel Optimal
Copy-Item "$stage\OpenRagnarock.exe" "dist\OpenRagnarock-$version.exe"

# Sommes de contrôle pour vérifier les téléchargements.
Get-ChildItem dist -File | ForEach-Object {
  "{0}  {1}" -f (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower(), $_.Name
} | Set-Content dist\SHA256SUMS.txt -Encoding ascii

# Expose la version à la CI (compatible Windows PowerShell 5 et PowerShell 7).
if ($env:GITHUB_OUTPUT) { "version=$version" | Out-File -FilePath $env:GITHUB_OUTPUT -Append -Encoding utf8 }
Get-ChildItem dist -File | Select-Object Name, Length
