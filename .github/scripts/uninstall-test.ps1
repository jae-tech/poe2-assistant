# Runs after update-test.ps1, which leaves the app installed, set to start with
# Windows, notified and updated: all that an uninstaller has to clean up.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$id = 'dev.jaetech.poe2companion'
$new = "$env:RUNNER_TEMP\site\new.exe"
$folder = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\POE2 Companion').UninstallString.Trim('"') | Split-Path
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$approved = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
$notices = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\$id"
$data = "$env:APPDATA\$id", "$env:LOCALAPPDATA\$id"
$traces = $data + $folder + $notices + "HKCU:\Software\Classes\AppUserModelId\$id" + 'HKCU:\Software\jaetech\POE2 Companion' +
  'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\POE2 Companion' +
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
Start-Process "$folder\uninstall.exe"
function Control([string]$type, [string]$name) {
  $root = [Windows.Automation.AutomationElement]::RootElement
  $all = [Windows.Automation.Condition]::TrueCondition
  $window = $root.FindAll('Children', $all) | Where-Object { $_.Current.Name -like '*POE2 Companion*' -and $_.Current.ClassName -eq '#32770' } | Select-Object -First 1
  if ($window) {
    $window.FindAll('Descendants', $all) | Where-Object { $_.Current.ControlType.ProgrammaticName -eq "ControlType.$type" -and $_.Current.Name -match $name -and $_.Current.IsEnabled } | Select-Object -First 1
  }
}
Wait-Until 'the uninstaller asks' 60 { Control 'CheckBox' '.' }
$box = (Control 'CheckBox' '.').GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern)
if ($box.Current.ToggleState -ne 'On') { throw 'deleting the data is not ticked' }
Write-Host 'ok: deleting the data is ticked'
(Control 'Button' '^(Uninstall|제거|&)').GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
Wait-Until 'it leaves nothing' 60 { -not (Left) }

Write-Host 'What Windows itself still notes about the app:'
reg query HKCU /s /f 'poe2companion' | Out-Host
reg query HKCU /s /f 'poe2-companion' | Out-Host
reg query HKCU /s /f 'POE2 Companion' | Out-Host
Get-ChildItem $env:LOCALAPPDATA, $env:APPDATA, $env:TEMP -Recurse -Force -ErrorAction SilentlyContinue | Where-Object Name -match 'poe2.?companion' | ForEach-Object FullName | Out-Host
exit 0
