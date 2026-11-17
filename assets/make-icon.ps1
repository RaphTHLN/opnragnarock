# Régénère assets/icon.ico (et assets/icon-256.png) à partir de assets/icon.svg.
# Nécessite Microsoft Edge (présent sur Windows 10/11). Usage : pwsh assets/make-icon.ps1
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
$svg = (Resolve-Path "$here\icon.svg").Path
$tmp = Join-Path ([IO.Path]::GetTempPath()) "openragnarock-icon"
New-Item -ItemType Directory -Force $tmp | Out-Null

# 1. Rendu PNG transparent en 256 px via Edge headless.
$big = Join-Path $here "icon-256.png"
$html = Join-Path $tmp "icon.html"
@"
<!doctype html><html><body style="margin:0;background:transparent">
<img src="file:///$($svg -replace '\\','/')" width="256" height="256" style="display:block">
</body></html>
"@ | Set-Content $html -Encoding utf8
if (Test-Path $big) { Remove-Item $big }
$edgeArgs = @("--headless=new", "--disable-gpu", "--hide-scrollbars", "--default-background-color=00000000",
  "--window-size=256,256", "--screenshot=`"$big`"", "`"file:///$($html -replace '\\','/')`"")
Start-Process -FilePath $edge -ArgumentList $edgeArgs -Wait -WindowStyle Hidden `
  -RedirectStandardError (Join-Path $tmp "edge.log") -RedirectStandardOutput (Join-Path $tmp "edge.out")
if (-not (Test-Path $big)) { throw "Edge n'a pas produit $big" }

# 2. Déclinaisons plus petites (lissage haute qualité).
Add-Type -AssemblyName System.Drawing
$src = [System.Drawing.Image]::FromFile($big)
$sizes = 256, 64, 48, 32, 24, 16
$pngs = foreach ($s in $sizes) {
  $bmp = New-Object System.Drawing.Bitmap $s, $s
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
  $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
  $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
  $g.DrawImage($src, 0, 0, $s, $s)
  $ms = New-Object IO.MemoryStream
  $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
  $g.Dispose(); $bmp.Dispose()
  , $ms.ToArray()
}
$src.Dispose()

# 3. Assemblage du .ico (entrées PNG, format accepté depuis Windows Vista).
$out = New-Object IO.MemoryStream
$w = New-Object IO.BinaryWriter $out
$w.Write([UInt16]0); $w.Write([UInt16]1); $w.Write([UInt16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
  $s = $sizes[$i]; $len = $pngs[$i].Length
  $w.Write([byte]($(if ($s -ge 256) { 0 } else { $s })))
  $w.Write([byte]($(if ($s -ge 256) { 0 } else { $s })))
  $w.Write([byte]0); $w.Write([byte]0)
  $w.Write([UInt16]1); $w.Write([UInt16]32)
  $w.Write([UInt32]$len); $w.Write([UInt32]$offset)
  $offset += $len
}
foreach ($p in $pngs) { $w.Write($p) }
[IO.File]::WriteAllBytes((Join-Path $here "icon.ico"), $out.ToArray())
"icon.ico : $($sizes -join ', ') px"
