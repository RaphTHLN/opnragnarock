# Régénère les visuels du README dans docs/images/.
#   - une capture de l'interface par skin (mode maquette, état neuf, rien n'est lu
#     dans vos propres réglages) ;
#   - la bannière et la planche des skins (scripts/visuals/*.html).
# Prérequis : Microsoft Edge et `cargo build -p openragnarock-app --release`.
# Usage : powershell -File scripts/screenshots.ps1
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $root
$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
$out = Join-Path $root "docs\images"
New-Item -ItemType Directory -Force $out | Out-Null
$tmp = Join-Path ([IO.Path]::GetTempPath()) "openragnarock-shots"
New-Item -ItemType Directory -Force $tmp | Out-Null

function Shoot([string]$url, [string]$file, [int]$w, [int]$h) {
  $target = Join-Path $out $file
  if (Test-Path $target) { Remove-Item $target }
  $edgeArgs = @("--headless=new", "--disable-gpu", "--hide-scrollbars", "--allow-file-access-from-files",
    "--force-device-scale-factor=1", "--window-size=$w,$h", "--virtual-time-budget=6000",
    "--screenshot=`"$target`"", "`"$url`"")
  Start-Process -FilePath $edge -ArgumentList $edgeArgs -Wait -WindowStyle Hidden `
    -RedirectStandardError (Join-Path $tmp "edge.log") -RedirectStandardOutput (Join-Path $tmp "edge.out")
  if (-not (Test-Path $target)) { throw "capture manquante : $file" }
  "  $file"
}

# 1. État neuf pour la maquette (dossier de configuration temporaire et vide).
$cfg = Join-Path $tmp "config"
if (Test-Path $cfg) { Remove-Item $cfg -Recurse -Force }
New-Item -ItemType Directory -Force $cfg | Out-Null
$env:OPENRAGNAROCK_CONFIG_DIR = $cfg
& .\target\release\openragnarock.exe --dump-ui-mock app\ui\dev-mock.js
Remove-Item Env:OPENRAGNAROCK_CONFIG_DIR

# 2. Une capture par skin, chacune avec un style qui lui va bien.
$ui = "file:///" + ((Resolve-Path app\ui\index.html).Path -replace '\\', '/')
$shots = [ordered]@{ fenrir = "synth"; cyber = "g-shoegaze"; tweed = "motown"; inferno = "g-metal"; insanity = "thrash" }
"Captures :"
foreach ($skin in $shots.Keys) {
  Shoot "$ui`?skin=$skin&style=$($shots[$skin])&demo=1" "skin-$skin.png" 1360 880
}

Shoot "$ui`?skin=fenrir&style=synth&demo=1&viz=1" "visualizer.png" 1360 880

# 3. Bannière et planche des skins (elles réutilisent les captures ci-dessus).
$vis = "file:///" + ((Resolve-Path scripts\visuals).Path -replace '\\', '/')
Shoot "$vis/banner.html" "banner.png" 1280 440
Shoot "$vis/skins.html" "skins.png" 1280 650
