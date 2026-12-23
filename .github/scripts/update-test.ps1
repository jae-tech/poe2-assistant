$ErrorActionPreference = 'Stop'
$name = 'poe2-companion'
$log = "$env:RUNNER_TEMP\requests.txt"
$server = Start-Process python -ArgumentList '-u', '-m', 'http.server', '8123', '--bind', '127.0.0.1', '--directory', "$env:RUNNER_TEMP\site" -RedirectStandardError $log -PassThru

function Wait-Until([string]$what, [int]$seconds, [scriptblock]$test) {
  $end = (Get-Date).AddSeconds($seconds)
  while ((Get-Date) -lt $end) {
    if (& $test) { Write-Host "ok: $what"; return }
    Start-Sleep 2
  }
  Get-Process $name -ErrorAction SilentlyContinue | Format-List Id, StartTime, FileVersion | Out-Host
  throw "not reached: $what"
}
# By its title: Tauri also has invisible helper windows that Windows calls visible.
Add-Type -Namespace Win -Name Api -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(IntPtr cls, string title);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
[DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr window, uint message, IntPtr w, IntPtr l);
'@
function Main-Window { [Win.Api]::FindWindowW([IntPtr]::Zero, 'POE2 Companion') }
function Window-Open { $w = Main-Window; $w -ne [IntPtr]::Zero -and [Win.Api]::IsWindowVisible($w) }
function App { Get-Process $name -ErrorAction SilentlyContinue | Select-Object -First 1 }

function Version { if (Test-Path $exe) { (Get-Item $exe).VersionInfo.ProductVersion } }
function Checks { @(Select-String -Path $log -Pattern 'latest.json').Count }
# Presses things on the update page, over the web view's debugging port.
function Page([string]$do) {
  node .github/scripts/update-page.mjs $do
  if ($LASTEXITCODE) { throw "the update page could not: $do" }
}

Start-Process "$env:RUNNER_TEMP\old.exe" -ArgumentList '/S' -Wait
$exe = (Get-ChildItem "$env:LOCALAPPDATA" -Recurse -Depth 2 -Filter "$name.exe" -ErrorAction SilentlyContinue)[0].FullName
$before = (Get-Item $exe).VersionInfo.ProductVersion
Write-Host "installed $before at $exe"

# By hand, with automatic updates turned off.
$old = Start-Process $exe -PassThru
Wait-Until 'the window opens' 60 { Window-Open }
Page 'turn-off'
Page 'start-with-windows'
Stop-Process $old
$old.WaitForExit()
$checks = Checks
# What Windows does after a login.
function Startup { (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run').'POE2 Companion' }
$startup = Startup
if ($startup -ne "`"$exe`" --in-tray") { throw "Windows would start: $startup" }
$old = Start-Process $exe -ArgumentList '--in-tray' -PassThru
Start-Sleep 45
if ($old.HasExited) { throw 'the app Windows started did not keep running' }
if (Window-Open) { throw 'the app Windows started opened its window' }
Write-Host 'ok: Windows starts the app in the tray'
Start-Process $exe
Wait-Until 'starting it again opens the window' 60 { Window-Open }
if ((Checks) -ne $checks) { throw 'it looked for a new version although that is off' }
Write-Host 'ok: nothing is looked for while automatic updates are off'
Page 'check'
Start-Sleep 5
if ($old.HasExited) { throw 'checking alone installed the new version' }
Page 'install'
Wait-Until 'the button installs the new version' 120 { (Version) -eq '99.0.0' }
Wait-Until 'the new version opens its window' 60 { $a = App; $a -and $a.Id -ne $old.Id -and (Window-Open) }
if ((Startup) -ne $startup) { throw 'the update changed how Windows starts the app' }
Write-Host 'ok: Windows still starts the app after an update'

# By itself, from the tray, as on a first start.
Stop-Process (App)
Start-Sleep 5
Remove-Item "$env:APPDATA\dev.jaetech.poe2companion" -Recurse -Force
$latest = "$env:RUNNER_TEMP\site\latest.json"
Move-Item $latest "$latest.later"
Start-Process "$env:RUNNER_TEMP\old.exe" -ArgumentList '/S' -Wait
if ((Version) -ne $before) { throw 'the old version was not installed again' }
$old = Start-Process $exe -PassThru
Wait-Until 'the window opens' 60 { Window-Open }
$WM_CLOSE = 0x10
[void][Win.Api]::PostMessageW((Main-Window), $WM_CLOSE, [IntPtr]::Zero, [IntPtr]::Zero)
Wait-Until 'the window closes' 30 { -not (Window-Open) }
Start-Sleep 5
if ($old.HasExited) { throw 'closing the window ended the app' }
Write-Host 'ok: the app stays in the tray'

# Released only now, after the check the app does when it starts.
Start-Sleep 20
$checks = Checks
Move-Item "$latest.later" $latest
Wait-Until 'the running app notices the release' 360 { (Checks) -gt $checks }

# Windows PowerShell, because the newer one cannot call this Windows API.
function Notices {
  powershell -NoProfile -Command {
    [void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
    [Windows.UI.Notifications.ToastNotificationManager]::History.GetHistory('dev.jaetech.poe2companion') | ForEach-Object { $_.Content.GetXml() }
  }
}
Wait-Until 'a notification names the new version' 120 { "$(Notices)" -match '99\.0\.0' }

# The app waits until nobody has used it for ten minutes, which the feature
# short-waits in update.rs makes two.
Wait-Until 'the new version is installed' 300 { (Version) -eq '99.0.0' }
if (((Get-Date) - $old.StartTime).TotalMinutes -lt 2) { throw 'it did not wait until the app was idle' }
Wait-Until 'the new version runs' 60 { $a = App; $a -and $a.Id -ne $old.Id }
Start-Sleep 10
$new = App
if (-not $new) { throw 'the new version did not keep running' }
if ((Main-Window) -eq [IntPtr]::Zero) { throw 'the new version has no window to open' }
if (Window-Open) { throw 'the new version opened its window' }
Write-Host 'ok: the new version runs in the tray without a window'
Stop-Process $new
Stop-Process $server
