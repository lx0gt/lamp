# An "old" lamp.exe must update itself without being touched: find the newest build, swap, restart, clean up.
param([string]$Exe, [string]$Out)
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$env:APPDATA = Join-Path $Out "profile"; New-Item -ItemType Directory -Force $env:APPDATA | Out-Null
$env:LAMP_QUIET = "1"; $env:LAMP_NO_SETUP = "1"; $env:RUST_LOG = "warn,lamp=info"
$env:LAMP_PRETEND_BUILD = "1"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$dir = Join-Path ([IO.Path]::GetTempPath()) "my lamp"; New-Item -ItemType Directory -Force $dir | Out-Null
$lamp = Join-Path $dir "lamp.exe"
Copy-Item $Exe $lamp
# one byte more, so it can't be mistaken for the published file
$f = [IO.File]::Open($lamp, "Append"); $f.WriteByte(0); $f.Close()
function News {
  $n = Invoke-RestMethod "https://github.com/lx0gt/lamp/releases/download/rust-latest/latest.json"
  if ($n -is [byte[]]) { $n = [Text.Encoding]::UTF8.GetString($n) | ConvertFrom-Json }
  if ($n -is [string]) { $n = $n | ConvertFrom-Json }
  $n
}
$news = News
Write-Host "newest: build $($news.build)"
function Shot($name) {
  $s = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $b = New-Object System.Drawing.Bitmap $s.Width, $s.Height
  $g = [System.Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save((Join-Path $Out "$name.png")); $g.Dispose(); $b.Dispose()
}
$p = Start-Process $lamp -PassThru
$ok = $false; $n = 0
for ($i = 0; $i -lt 240; $i++) {
  Start-Sleep -Milliseconds 500
  if ($i -lt 40 -and $i % 2 -eq 0) { Shot ("u{0:d2}" -f $n); $n++ }
  $now = Get-CimInstance Win32_Process -Filter "Name='lamp.exe'" | Where-Object { $_.CommandLine -match "--updated=\d+" }
  if ($now -and $p.HasExited) { $ok = $true; break }
}
Start-Sleep 8; Shot "updated"
$sum = (Get-FileHash $lamp -Algorithm SHA256).Hash
# another build may have come out while this one was looking
$same = $sum -eq $news.sha256 -or $sum -eq (News).sha256
$clean = -not (Test-Path (Join-Path $dir "lamp.old.exe")) -and -not (Test-Path (Join-Path $dir "lamp.new.exe"))
$one = @(Get-Process lamp -ErrorAction SilentlyContinue).Count
Write-Host "update: restarted by itself: $ok | the published file: $same | cleaned up: $clean | running: $one"
Get-ChildItem $env:APPDATA -Recurse -Include crash.txt, lamp.log, lamp-before.log | ForEach-Object { Write-Host "---- $($_.Name)"; Get-Content $_.FullName -TotalCount 40 | Out-Host }
Get-Process lamp -ErrorAction SilentlyContinue | Stop-Process -Force
if (-not ($ok -and $same -and $clean -and $one -eq 1)) { exit 1 }
