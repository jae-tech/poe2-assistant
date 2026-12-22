$ErrorActionPreference = 'Stop'
$name = 'poe2-companion'
$server = Start-Process python -ArgumentList '-m', 'http.server', '8123', '--bind', '127.0.0.1', '--directory', "$env:RUNNER_TEMP\site" -PassThru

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

Start-Process "$env:RUNNER_TEMP\old.exe" -ArgumentList '/S' -Wait
$exe = (Get-ChildItem "$env:LOCALAPPDATA" -Recurse -Depth 2 -Filter "$name.exe" -ErrorAction SilentlyContinue)[0].FullName
$before = (Get-Item $exe).VersionInfo.ProductVersion
Write-Host "installed $before at $exe"

$old = Start-Process $exe -PassThru
Wait-Until 'the window opens' 60 { Window-Open }
$WM_CLOSE = 0x10
[void][Win.Api]::PostMessageW((Main-Window), $WM_CLOSE, [IntPtr]::Zero, [IntPtr]::Zero)
Wait-Until 'the window closes' 30 { -not (Window-Open) }
Start-Sleep 5
if ($old.HasExited) { throw 'closing the window ended the app' }
Write-Host 'ok: the app stays in the tray'

# The app waits until nobody has used it for ten minutes.
Wait-Until 'the new version is installed' 900 { (Test-Path $exe) -and (Get-Item $exe).VersionInfo.ProductVersion -eq '99.0.0' }
if (((Get-Date) - $old.StartTime).TotalMinutes -lt 10) { throw 'it did not wait until the app was idle' }
Wait-Until 'the new version runs' 60 { $a = App; $a -and $a.Id -ne $old.Id }
Start-Sleep 10
$new = App
if (-not $new) { throw 'the new version did not keep running' }
if ((Main-Window) -eq [IntPtr]::Zero) { throw 'the new version has no window to open' }
if (Window-Open) { throw 'the new version opened its window' }
Write-Host 'ok: the new version runs in the tray without a window'
Stop-Process $new
Stop-Process $server
