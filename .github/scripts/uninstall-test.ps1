# Runs after update-test.ps1, which leaves the app installed, set to start with
# Windows, notified and updated: all that an uninstaller has to clean up.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -TypeDefinition @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class Ui {
  delegate bool Each(IntPtr window, IntPtr extra);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr extra);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr parent, Each each, IntPtr extra);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr window, StringBuilder text, int size);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr window, StringBuilder text, int size);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
  [DllImport("user32.dll")] public static extern int GetWindowLongW(IntPtr window, int index);
  [DllImport("user32.dll")] public static extern IntPtr SendMessageW(IntPtr window, uint message, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr window, uint message, IntPtr w, IntPtr l);
  public static string Class(IntPtr window) { var b = new StringBuilder(256); GetClassNameW(window, b, 256); return b.ToString(); }
  public static string Text(IntPtr window) { var b = new StringBuilder(256); GetWindowTextW(window, b, 256); return b.ToString(); }
  // The visible windows, or those inside one.
  public static IntPtr[] Windows(IntPtr parent) {
    var found = new List<IntPtr>();
    Each each = (w, _) => { if (IsWindowVisible(w)) found.Add(w); return true; };
    if (parent == IntPtr.Zero) EnumWindows(each, parent); else EnumChildWindows(parent, each, IntPtr.Zero);
    return found.ToArray();
  }
}
'@
$id = 'dev.jaetech.poe2companion'
$new = "$env:RUNNER_TEMP\site\new.exe"
$folder = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\POE2 Companion').UninstallString.Trim('"') | Split-Path
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$approved = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
$notices = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\$id"
$data = "$env:APPDATA\$id", "$env:LOCALAPPDATA\$id"
$traces = $data + $folder + $notices + "HKCU:\Software\Classes\AppUserModelId\$id" + 'HKCU:\Software\jaetech\POE2 Companion' +
  'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\POE2 Companion' +
  "HKCU:\Software\Microsoft\Windows\CurrentVersion\PushNotifications\Backup\$id" +
  "$env:TEMP\POE2 Companion-*-updater-*" + "$([Environment]::GetFolderPath('Desktop'))\POE2 Companion.lnk" +
  "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\POE2 Companion.lnk"

function Wait-Until([string]$what, [int]$seconds, [scriptblock]$test) {
  $end = (Get-Date).AddSeconds($seconds)
  while ((Get-Date) -lt $end) {
    if (& $test) { Write-Host "ok: $what"; return }
    Start-Sleep 1
  }
  Left | Out-Host
  throw "not reached: $what"
}
function Left {
  $traces | Where-Object { Test-Path $_ }
  foreach ($key in $run, $approved) {
    if ((Get-Item $key -ErrorAction SilentlyContinue).Property -contains 'POE2 Companion') { "$key POE2 Companion" }
  }
  $icons = Get-ItemProperty 'HKCU:\Control Panel\NotifyIconSettings\*' -ErrorAction SilentlyContinue
  $icons | Where-Object ExecutablePath -like '*\poe2-companion.exe' | ForEach-Object PSPath
}
# The app with everything it can leave behind, running.
function Use-App {
  Start-Process $new -ArgumentList '/S' -Wait
  Start-Process "$folder\poe2-companion.exe"
  Wait-Until 'the app makes its data' 60 { (Test-Path "$env:APPDATA\$id\companion.db") -and (Test-Path "$env:LOCALAPPDATA\$id\EBWebView") }
  # Made only by a sign-in, a changed Windows setting, or another version.
  New-Item -ItemType Directory -Force "$env:LOCALAPPDATA\$id\portal", "$folder\engine\pob" | Out-Null
  New-Item -Force "$env:LOCALAPPDATA\$id\portal\login", "$folder\engine\pob\server.lua", "$folder\engine\pob\old.lua" | Out-Null
  New-Item -ItemType Directory -Force "$env:TEMP\POE2 Companion-0.1.0-updater-test" | Out-Null
  foreach ($key in $run, $approved) { if (-not (Test-Path $key)) { New-Item -Force $key | Out-Null } }
  Set-ItemProperty $run 'POE2 Companion' 'test'
  Set-ItemProperty $approved 'POE2 Companion' ([byte[]](2, 0, 0, 0))
  if (-not (Test-Path $notices)) { New-Item -Force $notices | Out-Null }
}

# Without these the test would pass although it cleans up nothing.
if (-not (Test-Path "$env:TEMP\POE2 Companion-99.0.0-updater-*")) { throw 'the updater keeps its downloads elsewhere now' }

# An installer may run the old uninstaller first, in place like this.
Use-App
Start-Process "$folder\uninstall.exe" -ArgumentList "/S _?=$folder" -Wait
if (Test-Path "$folder\poe2-companion.exe") { throw 'the program was not removed' }
foreach ($file in "$env:APPDATA\$id\companion.db", "$env:LOCALAPPDATA\$id\portal\login") {
  if (-not (Test-Path $file)) { throw "reinstalling lost $file" }
}
Write-Host 'ok: reinstalling keeps the data'

Use-App
Start-Process "$folder\uninstall.exe" -ArgumentList '/S' -Wait
Wait-Until 'a silent uninstaller leaves nothing, although the app was running' 60 { -not (Left) }

# As a player does it.
Use-App
Get-Process poe2-companion | Stop-Process
# After a silent installer it would first ask for the language.
Set-ItemProperty 'HKCU:\Software\jaetech\POE2 Companion' 'Installer Language' '1042'
Start-Process "$folder\uninstall.exe"
# Its window has the class of every dialog; the check box is the only one there.
function Buttons {
  [Ui]::Windows([IntPtr]::Zero) | Where-Object { [Ui]::Class($_) -eq '#32770' -and [Ui]::Text($_) -like '*POE2 Companion*' } |
    ForEach-Object { [Ui]::Windows($_) } | Where-Object { [Ui]::Class($_) -eq 'Button' }
}
function Check-Box { Buttons | Where-Object { ([Ui]::GetWindowLongW($_, -16) -band 0xF) -in 2, 3 } | Select-Object -First 1 }
try { Wait-Until 'the uninstaller asks' 30 { Check-Box } }
finally {
  [Ui]::Windows([IntPtr]::Zero) | ForEach-Object { "$([Ui]::Class($_)) | $([Ui]::Text($_))" } | Out-Host
  $size = [Windows.Forms.Screen]::PrimaryScreen.Bounds
  $picture = [Drawing.Bitmap]::new($size.Width, $size.Height)
  [Drawing.Graphics]::FromImage($picture).CopyFromScreen(0, 0, 0, 0, $picture.Size)
  $picture.Save("$env:RUNNER_TEMP\uninstaller.png")
}
$BM_GETCHECK = 0xF0; $BM_CLICK = 0xF5
if ([Ui]::SendMessageW((Check-Box), $BM_GETCHECK, [IntPtr]::Zero, [IntPtr]::Zero) -ne 1) { throw 'deleting the data is not ticked' }
$label = [Ui]::Text((Check-Box))
if ($label -ne '캐릭터, 설정, 로그인 정보도 모두 삭제') { throw "the check box says: $label" }
Write-Host 'ok: deleting the data is ticked'
$go = Buttons | Where-Object { [Ui]::Text($_).Replace('&', '') -match '^(Uninstall|제거)' } | Select-Object -First 1
if (-not $go) { throw 'no button to uninstall' }
[void][Ui]::PostMessageW($go, $BM_CLICK, [IntPtr]::Zero, [IntPtr]::Zero)
Wait-Until 'it leaves nothing' 60 { -not (Left) }

Write-Host 'What Windows itself still notes about the app:'
reg query HKCU /s /f 'poe2companion' | Out-Host
reg query HKCU /s /f 'poe2-companion' | Out-Host
reg query HKCU /s /f 'POE2 Companion' | Out-Host
Get-ChildItem $env:LOCALAPPDATA, $env:APPDATA, $env:TEMP -Recurse -Force -ErrorAction SilentlyContinue | Where-Object Name -match 'poe2.?companion' | ForEach-Object FullName | Out-Host
exit 0
