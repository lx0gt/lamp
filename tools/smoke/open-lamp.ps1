# Opens the real lamp.exe on Windows, plays a song, visits the pages, and fails if it dies.
# Run by CI; also works on a PC: powershell -File tools/smoke/open-lamp.ps1 target\release\lamp.exe out
param([string]$Exe, [string]$Out)
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
# its own empty profile, so nobody's settings are touched
$env:APPDATA = Join-Path $Out "profile"
New-Item -ItemType Directory -Force $env:APPDATA | Out-Null
$env:LAMP_QUIET = "1"; $env:RUST_BACKTRACE = "1"; $env:RUST_LOG = "warn,lamp=info,lamp_webplay=debug"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class U {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
}
"@
[void][U]::SetProcessDPIAware()
$p = Start-Process (Resolve-Path $Exe).Path -PassThru
$script:bad = $false
function Step($name, $keys, $wait) {
  if ($p.HasExited) { return }
  if ($keys) {
    $p.Refresh(); [void][U]::SetForegroundWindow($p.MainWindowHandle); Start-Sleep -Milliseconds 300
    [System.Windows.Forms.SendKeys]::SendWait($keys)
  }
  for ($i = 0; $i -lt $wait * 2; $i++) { Start-Sleep -Milliseconds 500; if ($p.HasExited) { break } }
  if ($p.HasExited) { Write-Host "DIED during: $name (exit code $('0x{0:X8}' -f $p.ExitCode))"; $script:bad = $true; return }
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $bmp.Save((Join-Path $Out "$name.png")); $g.Dispose(); $bmp.Dispose()
  Write-Host "ok: $name (responding: $($p.Responding), $([int]($p.WorkingSet64/1MB)) MB)"
}
Step "1-open" $null 20
Step "2-bar" "^k" 2
Step "3-typed" "blinding lights" 8
Step "4-playing" "{ENTER}" 25
Step "5-now" "l" 10
Step "6-records" "r" 40
Step "7-home" "h" 5
Step "8-later" $null 20
if (-not $p.HasExited) { Stop-Process $p }
Start-Sleep 1
foreach ($f in Get-ChildItem $env:APPDATA -Recurse -Include crash.txt, lamp.log, lamp-before.log) { Write-Host "---- $($f.Name)"; Get-Content $f.FullName -TotalCount 150; Copy-Item $f.FullName $Out }
Get-WinEvent -FilterHashtable @{LogName='Application'; ProviderName='Application Error','Windows Error Reporting'} -MaxEvents 4 -ErrorAction SilentlyContinue | Where-Object { $_.Message -match 'lamp' } | ForEach-Object { Write-Host $_.Message }
Remove-Item -Recurse -Force $env:APPDATA -ErrorAction SilentlyContinue
if ($script:bad) { exit 1 }
