# Opens the real lamp.exe on Windows, plays a song, visits the pages, and fails if it dies.
# Run by CI; also works on a PC: powershell -File tools/smoke/open-lamp.ps1 target\release\lamp.exe out
param([string]$Exe, [string]$Out)
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
# its own empty profile, so nobody's settings are touched
$env:APPDATA = Join-Path $Out "profile"
New-Item -ItemType Directory -Force $env:APPDATA | Out-Null
$env:LAMP_QUIET = "1"; $env:LAMP_NO_SETUP = "1"; $env:LAMP_TRY_FILM = "1"; $env:LAMP_TRY_GO = "1"; $env:RUST_BACKTRACE = "1"; $env:RUST_LOG = "warn,lamp=info,lamp_webplay=debug"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class U {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, IntPtr e);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [StructLayout(LayoutKind.Sequential)] public struct P { public int x, y; }
  [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(P p);
  [DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr h, int i);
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
function RClick($x, $y) {
  $p.Refresh(); $r = New-Object U+R; [void][U]::GetWindowRect($p.MainWindowHandle, [ref]$r)
  [void][U]::SetCursorPos($r.l + $x, $r.t + $y); Start-Sleep -Milliseconds 150
  [U]::mouse_event(8, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 80; [U]::mouse_event(16, 0, 0, 0, [IntPtr]::Zero)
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
# Apple's own sign-in has to come up inside the sheet, with no key asked for
Step "0b-apple" 30 { Click 673 478 }
# Apple's page is sometimes slow to load on a build machine
for ($i = 0; $i -lt 60; $i++) {
  $said = Get-Content (Join-Path $env:APPDATA "midnite lamp\lamp.log") -ErrorAction SilentlyContinue | Select-String "Apple"
  if ($said -match "sign-in is up") { break }
  Start-Sleep 1
}
Write-Host "apple: $($said -join ' // ')"
if (-not ($said -match "sign-in is up")) { Write-Host "apple: the sign-in never came up"; $script:bad = $true }
Step "1-home" 3 { Click 750 72 }
Step "2-search" 2 { SendText "^k" }
Step "3-found" 12 { SendText "blinding lights" }
Step "4-picked" 2 { SendText "{DOWN}" }
Step "5b-playing" 30 { SendText "{ENTER}" }
Step "5b2-google" 6 -same
Step "5b3-closed" 3 { Click 750 72 }
Step "5c-now" 12 { Click 111 129 }
# the video on this page: behind everything with lamp drawn on top and getting the clicks, in its frame, and gone again
Step "5c2-film" 7 { Click 836 661 }
$p.Refresh(); $r = New-Object U+R; [void][U]::GetWindowRect($p.MainWindowHandle, [ref]$r)
$q = New-Object U+P; $q.x = [int](($r.l + $r.r) / 2); $q.y = [int](($r.t + $r.b) / 2)
$mine = [U]::WindowFromPoint($q) -eq $p.MainWindowHandle
Write-Host "film on the page: clicks reach lamp over it: $mine"
if (-not $mine) { $script:bad = $true }
Step "5c3-framed" 5 { SendText "b" }
$q.x = [int]($r.l + 663); $q.y = [int]($r.t + 280)
$top = [U]::WindowFromPoint($q) -ne $p.MainWindowHandle
Write-Host "film in its frame: in front of lamp there: $top"
if (-not $top) { $script:bad = $true }
Step "5c4-cover" 5 { SendText "b"; Start-Sleep 2; Click 836 661 }
# a song as a picture, on the clipboard
Step "5d-menu" 2 -same { RClick 160 640 }
Step "5e-card" 6 -same { Click 250 660 }
$png = Join-Path $Out "5f-clipboard.png"
$got = & powershell -STA -NoProfile -Command "Add-Type -AssemblyName System.Windows.Forms; `$d = [System.Windows.Forms.Clipboard]::GetDataObject(); `$s = `$d.GetData('PNG'); if (`$s) { [IO.File]::WriteAllBytes('$png', `$s.ToArray()) }; `$d.GetFormats() -join ','"
Write-Host "clipboard: $got | picture: $(Test-Path $png)"
# the sound panel: slowed + reverb, then back
Step "5g-sound" 2 -same { SendText "e" }
Step "5h-slowed" 2 -same { Click 787 216 }
Step "5i-normal" 2 -same { Click 744 174 }
Step "5j-closed" 2 -same { SendText "{ESC}" }
# another song in the same page: the log says how far that got
Step "5k-search" 2 -same { SendText "^k" }
Step "5l-found" 10 -same { SendText "espresso" }
Step "5m-next" 2 -same { SendText "{DOWN}" }
Step "5n-next" 14 -same { SendText "{ENTER}" }
$said = Get-Content (Join-Path $env:APPDATA "midnite lamp\lamp.log") -ErrorAction SilentlyContinue | Select-String "next song"
Write-Host "next song: $($said -join ' // ')"
Step "6-records" 40 { Click 98 173 }
Step "7-home" 5 { Click 83 84 }
Step "8-later" 15 -same
# full screen: the words, the visuals, and a page behind it all with lamp drawn on top and getting the clicks
Step "8a-words" 8 { SendText "f" }
Step "8b-visuals" 10 { SendText "3" }
Step "8c-film" 8 { SendText "2" }
Step "8d-behind" 6 { SendText "b" }
$scr = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
Step "8e-controls" 1 { [void][U]::SetCursorPos(300, 300); Start-Sleep -Milliseconds 200; [void][U]::SetCursorPos(320, 310) }
$q = New-Object U+P; $q.x = [int]($scr.Width / 2); $q.y = [int]($scr.Height / 2); $p.Refresh()
$mine = [U]::WindowFromPoint($q) -eq $p.MainWindowHandle
Write-Host "film: clicks reach lamp over the page: $mine"
if (-not $mine) { $script:bad = $true }
Step "8f-back" 5 { SendText "b"; SendText "2"; SendText "f" }
# the lyrics that float over the screen: nothing sings here, but its window comes and goes
Step "8g-float" 3 -same { SendText "w" }
Step "8h-gone" 2 -same { SendText "w" }
# the pocket player: a see-through layer over the right of the screen
$scr = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$mid = [int](246 + ($scr.Height - 492) * 0.42)
function Whole($name) {
  if ($p.HasExited) { Write-Host "DIED before: $name"; $script:bad = $true; return }
  $bmp = New-Object System.Drawing.Bitmap $scr.Width, $scr.Height
  $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen(0, 0, 0, 0, $bmp.Size); $bmp.Save((Join-Path $Out "$name.png")); $g.Dispose(); $bmp.Dispose()
}
function At($x, $y) { $q = New-Object U+P; $q.x = $x; $q.y = $y; [U]::WindowFromPoint($q) }
function Mouse($x, $y) { [void][U]::SetCursorPos($x, $y) }
Mouse 300 400; SendText "p"; Start-Sleep 2; Whole "9a-pocket"
# pushed into the edge by its case, between the screen and the wheel
Mouse ($scr.Width - 130) ($mid + 23); Start-Sleep -Milliseconds 500; [U]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero)
for ($i = 0; $i -le 12; $i++) { Mouse ($scr.Width - 130 + $i * 10) ($mid + 23); Start-Sleep -Milliseconds 30 }
[U]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Mouse 300 400
Start-Sleep 3; Whole "9b-tucked"
$main = $p.MainWindowHandle
$gap = (At ($scr.Width - 400) 300) -eq $main
Mouse ($scr.Width - 6) $mid; Start-Sleep 1; [U]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 80; [U]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero)
Start-Sleep 3; Mouse ($scr.Width - 130) ($mid - 60); Start-Sleep 1; Whole "9c-out"
$on = (At ($scr.Width - 130) ($mid - 60)) -ne $main
Mouse ($scr.Width - 300) 200; Start-Sleep 1
$gap2 = (At ($scr.Width - 300) 200) -eq $main
Write-Host "pocket: clicks reach what's behind it: $gap, $gap2 | clicks reach the player: $on"
if (-not ($gap -and $gap2 -and $on)) { $script:bad = $true }
if (-not $p.HasExited) { Stop-Process $p }
Start-Sleep 1
foreach ($f in Get-ChildItem $env:APPDATA -Recurse -Include crash.txt, lamp.log, lamp-before.log) { Write-Host "---- $($f.Name)"; Get-Content $f.FullName -TotalCount 150 | Out-Host; Copy-Item $f.FullName $Out }
Get-WinEvent -FilterHashtable @{LogName='Application'; ProviderName='Application Error','Windows Error Reporting'} -MaxEvents 4 -ErrorAction SilentlyContinue | Where-Object { $_.Message -match 'lamp' } | ForEach-Object { Write-Host $_.Message }
Remove-Item -Recurse -Force $env:APPDATA -ErrorAction SilentlyContinue
if ($script:bad) { exit 1 }
