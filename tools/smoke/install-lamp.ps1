# lamp puts itself on a PC, runs from there, and leaves nothing behind when it's taken off again.
param([string]$Exe, [string]$Out)
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$env:LAMP_QUIET = "1"; $env:RUST_LOG = "warn,lamp=info"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
function Shot($name) {
  $s = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $b = New-Object System.Drawing.Bitmap $s.Width, $s.Height
  $g = [System.Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save((Join-Path $Out "$name.png")); $g.Dispose(); $b.Dispose()
}
$script:bad = $false
function Is($what, $ok) { Write-Host ("{0} {1}" -f $(if ($ok) { "ok  " } else { "BAD " }), $what); if (-not $ok) { $script:bad = $true } }
$setup = Join-Path $Out "midnite-lamp-setup.exe"; Copy-Item $Exe $setup
$v = (Get-Item $setup).VersionInfo
Is "it has a name ($($v.FileDescription), $($v.FileVersion))" ($v.FileDescription -eq "midnite lamp")
[System.Drawing.Icon]::ExtractAssociatedIcon($setup).ToBitmap().Save((Join-Path $Out "icon.png"))
# the window people see
$p = Start-Process $setup -PassThru; Start-Sleep 9; Shot "setup"
Is "the setup window stays open" (-not $p.HasExited)
if (-not $p.HasExited) { $p.Kill(); Start-Sleep 1 }
$p = Start-Process $setup "--install", "--quiet", "--with-windows" -PassThru -Wait
Is "installs (exit code $($p.ExitCode))" ($p.ExitCode -eq 0)
$dir = Join-Path $env:LOCALAPPDATA "Programs\midnite lamp"; $lamp = Join-Path $dir "lamp.exe"
$start = Join-Path ([Environment]::GetFolderPath("Programs")) "midnite lamp.lnk"; $desk = Join-Path ([Environment]::GetFolderPath("Desktop")) "midnite lamp.lnk"
$un = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\midnite lamp"; $run = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"
Is "lamp.exe is there" (Test-Path $lamp)
Is "in the start menu" (Test-Path $start); Is "on the desktop" (Test-Path $desk)
Is "the shortcut opens it" ((New-Object -ComObject WScript.Shell).CreateShortcut($start).TargetPath -eq $lamp)
Is "in the list of apps" ((Get-ItemProperty $un -ErrorAction SilentlyContinue).DisplayName -eq "midnite lamp")
Is "starts with Windows" ((Get-ItemProperty $run -ErrorAction SilentlyContinue)."midnite lamp" -like "*lamp.exe*--hidden")
Is "offered for mp3" ((Get-Item "HKCU:\Software\Classes\.mp3\OpenWithProgids" -ErrorAction SilentlyContinue).Property -contains "midnite.lamp.song")
$p = Start-Process $lamp -PassThru; Start-Sleep 14; Shot "installed"
Is "runs from there" (-not $p.HasExited)
$w = Get-CimInstance Win32_Process -Filter "Name='lamp.exe'" | Select-Object -First 1
Is "it's the one that was installed" ($w.ExecutablePath -eq $lamp)
# asked from the taskbar: it must neither open a second one nor fall over
Start-Process $lamp "--do=toggle" -Wait; Start-Sleep 1
Is "one lamp" (@(Get-Process lamp -ErrorAction SilentlyContinue).Count -eq 1)
Start-Process $lamp "--uninstall", "--quiet" -Wait; Start-Sleep 7
Is "closed first" (@(Get-Process lamp -ErrorAction SilentlyContinue).Count -eq 0)
Is "nothing left on disk" (-not (Test-Path $dir)); Is "no shortcuts left" (-not (Test-Path $start) -and -not (Test-Path $desk))
Is "nothing left in the list of apps" (-not (Test-Path $un)); Is "doesn't start with Windows" (-not (Get-ItemProperty $run -ErrorAction SilentlyContinue)."midnite lamp")
Is "not offered any more" (-not ((Get-Item "HKCU:\Software\Classes\.mp3\OpenWithProgids" -ErrorAction SilentlyContinue).Property -contains "midnite.lamp.song"))
Get-ChildItem (Join-Path $env:APPDATA "midnite lamp") -Include crash.txt, lamp.log, lamp-before.log -Recurse -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "---- $($_.Name)"; Get-Content $_.FullName -TotalCount 40 | Out-Host }
Remove-Item $setup -Force -ErrorAction SilentlyContinue
if ($script:bad) { exit 1 }
