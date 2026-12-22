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
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, IntPtr e);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
}
"@
[void][U]::SetProcessDPIAware()
$p = Start-Process (Resolve-Path $Exe).Path -PassThru
$script:bad = $false
$script:last = ""
function Click($x, $y) {
  # from lamp's own top left corner
  $p.Refresh(); $r = New-Object U+R; [void][U]::GetWindowRect($p.MainWindowHandle, [ref]$r)
  [void][U]::SetCursorPos($r.l + $x - 3, $r.t + $y); Start-Sleep -Milliseconds 150
  [void][U]::SetCursorPos($r.l + $x, $r.t + $y); Start-Sleep -Milliseconds 150
  [U]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 80; [U]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero)
}
function SendText($keys) { Start-Sleep -Milliseconds 400; [System.Windows.Forms.SendKeys]::SendWait($keys) }
# do something, wait, take a picture; the picture must have changed unless told otherwise
function Step($name, $wait, $do, [switch]$same) {
  if ($p.HasExited) { return }
  if ($do) { & $do }
  for ($i = 0; $i -lt $wait * 2; $i++) { Start-Sleep -Milliseconds 500; if ($p.HasExited) { break } }
  if ($p.HasExited) { Write-Host "DIED during: $name (exit code $('0x{0:X8}' -f $p.ExitCode))"; $script:bad = $true; return }
  $r = New-Object U+R; [void][U]::GetWindowRect($p.MainWindowHandle, [ref]$r)
  $bmp = New-Object System.Drawing.Bitmap ($r.r - $r.l), ($r.b - $r.t)
  $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($r.l, $r.t, 0, 0, $bmp.Size)
  $f = Join-Path $Out "$name.png"; $bmp.Save($f); $g.Dispose(); $bmp.Dispose()
  $h = (Get-FileHash $f).Hash
  $p.Refresh()
  $cpu = [math]::Round($p.TotalProcessorTime.TotalSeconds, 1)
  Write-Host "$name | front: $([U]::GetForegroundWindow() -eq $p.MainWindowHandle) | cpu ${cpu}s | $([int]($p.WorkingSet64/1MB)) MB | window $($r.l),$($r.t) $($r.r - $r.l)x$($r.b - $r.t)"
  if ($h -eq $script:last -and -not $same) { Write-Host "FROZEN: nothing on screen changed during $name"; $script:bad = $true }
  $script:last = $h
}
Step "0-welcome" 12
Step "1-home" 3 { SendText "{ESC}" }
Step "2-search" 4 { Click 92 126 }
Step "3-typed" 8 { SendText "blinding lights" }
Step "4-found" 12 { SendText "{ENTER}" }
Step "5a-bar" 8 { SendText "^k"; SendText "blinding lights" }
Step "5b-playing" 30 { SendText "{ENTER}" }
Step "5b2-google" 6
Step "5b3-closed" 3 { Click 750 64 }
Step "5c-now" 12 { Click 111 168 }
Step "5d-page" 12 { Click 891 81 }
Step "6-records" 40 { Click 98 210 }
Step "7-home" 5 { Click 83 84 }
Step "8-later" 15 -same
if (-not $p.HasExited) { Stop-Process $p }
Start-Sleep 1
foreach ($f in Get-ChildItem $env:APPDATA -Recurse -Include crash.txt, lamp.log, lamp-before.log) { Write-Host "---- $($f.Name)"; Get-Content $f.FullName -TotalCount 150 | Out-Host; Copy-Item $f.FullName $Out }
Get-WinEvent -FilterHashtable @{LogName='Application'; ProviderName='Application Error','Windows Error Reporting'} -MaxEvents 4 -ErrorAction SilentlyContinue | Where-Object { $_.Message -match 'lamp' } | ForEach-Object { Write-Host $_.Message }
Remove-Item -Recurse -Force $env:APPDATA -ErrorAction SilentlyContinue
if ($script:bad) { exit 1 }
