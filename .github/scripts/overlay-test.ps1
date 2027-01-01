$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -Namespace Win -Name Api -MemberDefinition @'
[StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(IntPtr cls, string title);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Rect rect);
[StructLayout(LayoutKind.Sequential)] public struct Point { public int X, Y; }
[DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr window, out Rect rect);
[DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr window, ref Point point);
[DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern void mouse_event(uint flags, int x, int y, uint data, IntPtr extra);
[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, IntPtr extra);
[DllImport("user32.dll")] public static extern IntPtr GetDC(IntPtr window);
[DllImport("user32.dll")] public static extern int ReleaseDC(IntPtr window, IntPtr dc);
[DllImport("gdi32.dll")] public static extern bool GetDeviceGammaRamp(IntPtr dc, [Out] ushort[] ramp);
'@
[void][Win.Api]::SetProcessDPIAware()
$screens = "$env:RUNNER_TEMP\screens"
New-Item -ItemType Directory -Force $screens | Out-Null

function Shot([string]$name) {
  $b = [Windows.Forms.Screen]::PrimaryScreen.Bounds
  $image = [Drawing.Bitmap]::new($b.Width, $b.Height)
  [Drawing.Graphics]::FromImage($image).CopyFromScreen(0, 0, 0, 0, $image.Size)
  $image.Save("$screens\$name.png")
}
function Check([string]$what, [scriptblock]$test, [int]$seconds = 10) {
  $end = (Get-Date).AddSeconds($seconds)
  do { if (& $test) { Write-Host "ok: $what"; return }; Start-Sleep -Milliseconds 300 } while ((Get-Date) -lt $end)
  Shot 'failed'
  Write-Host "game: $(Title); overlay: $(Box | Out-String); front is game: $(Game-In-Front)"
  throw "not so: $what"
}
function Overlay { [Win.Api]::FindWindowW([IntPtr]::Zero, 'POE2 Companion 오버레이') }
function Hint { [Win.Api]::FindWindowW([IntPtr]::Zero, 'POE2 Companion 아이템 판단') }
function Hinted { [Win.Api]::IsWindowVisible((Hint)) }
function Shown { [Win.Api]::IsWindowVisible((Overlay)) }
function Box { $r = [Win.Api+Rect]::new(); [void][Win.Api]::GetWindowRect((Overlay), [ref]$r); $r }
function Width { $r = Box; $r.Right - $r.Left }
function Title { $game.Refresh(); $game.MainWindowTitle }
function Clicks { [int](Title).Split(' ')[1] }
function Keys { [int](Title).Split(' ')[2] }
function Copies { [int](Title).Split(' ')[3] }
function Game-In-Front { [Win.Api]::GetForegroundWindow() -eq $game.MainWindowHandle }
function Press([byte]$key) {
  [Win.Api]::keybd_event($key, 0, 0, 0); Start-Sleep -Milliseconds 60; [Win.Api]::keybd_event($key, 0, 2, 0)
  Start-Sleep -Milliseconds 700
}
function Page([string]$expression) {
  $value = node .github/scripts/overlay-page.mjs $expression
  if ($LASTEXITCODE) { throw "the overlay's page could not: $expression" }
  $value
}
function Place([string]$expression) {
  $x, $y = (Page $expression).Split(' '); $r = Box
  @(($r.Left + [int]$x), ($r.Top + [int]$y))
}
function Drag($from, [int]$dx, [int]$dy) {
  [void][Win.Api]::SetCursorPos($from[0], $from[1]); Start-Sleep -Milliseconds 200
  [Win.Api]::mouse_event(2, 0, 0, 0, 0); Start-Sleep -Milliseconds 200
  if ($dx -or $dy) {
    1..10 | ForEach-Object { [void][Win.Api]::SetCursorPos($from[0] + $dx * $_ / 10, $from[1] + $dy * $_ / 10); Start-Sleep -Milliseconds 40 }
  }
  [Win.Api]::mouse_event(4, 0, 0, 0, 0); Start-Sleep -Milliseconds 700
}
function Click($at) { Drag $at 0 0 }
function Game-Keeps-Keys([string]$when) {
  Check "the game has the keyboard $when" { Game-In-Front }
  $before = Keys; Press 0x57
  Check "the game gets a key $when" { (Keys) -gt $before }
}
# The report button copies the part of the window that is on the screen, with
# text below it. The test's screen can be smaller than the app's window.
function Report([string]$name, $window) {
  Check "the $name's report is on the clipboard" { [Windows.Forms.Clipboard]::ContainsImage() } 20
  $image = [Drawing.Bitmap][Windows.Forms.Clipboard]::GetImage()
  $image.Save("$screens\report-$name.png")
  $r = [Win.Api+Rect]::new(); [void][Win.Api]::GetClientRect($window, [ref]$r)
  $at = [Win.Api+Point]::new(); [void][Win.Api]::ClientToScreen($window, [ref]$at)
  $client = [Drawing.Rectangle]::new($at.X, $at.Y, $r.Right, $r.Bottom)
  $seen = [Drawing.Rectangle]::Intersect($client, [Windows.Forms.Screen]::PrimaryScreen.Bounds)
  Write-Host "the $name is at $client, its report $($image.Width) x $($image.Height)"
  if ($image.Width -ne $seen.Width) { throw "the report is not as wide as the $name on the screen: $seen" }
  if ($image.Height -lt $seen.Height + 20) { throw "the report of the $name has no text below the picture" }
  $screen = [Drawing.Bitmap]::new($seen.Width, $seen.Height)
  [Drawing.Graphics]::FromImage($screen).CopyFromScreen($seen.Location, [Drawing.Point]::Empty, $seen.Size)
  $same = 0; $all = 0; $colours = @{}; $below = @{}
  for ($x = 2; $x -lt $seen.Width; $x += 5) {
    for ($y = 2; $y -lt $seen.Height; $y += 11) {
      $colour = $image.GetPixel($x, $y).ToArgb(); $colours[$colour] = 1
      $all++; if ($colour -eq $screen.GetPixel($x, $y).ToArgb()) { $same++ }
    }
    for ($y = $seen.Height; $y -lt $image.Height; $y += 2) { $below[$image.GetPixel($x, $y).ToArgb()] = 1 }
  }
  Write-Host "$same of $all points are as on the screen, $($colours.Count) colours, $($below.Count) below"
  if ($same -lt $all * 0.9 -or $colours.Count -lt 5) { throw "the picture is not the $name" }
  if ($below.Count -lt 5) { throw "nothing is written below the $name" }
}
$Analyze, $Close, $Trial, $Through = 0x71, 0x73, 0x76, 0x78

$app = Start-Process target\debug\poe2-companion.exe -PassThru
Check 'the app opens' { [Win.Api]::IsWindowVisible([Win.Api]::FindWindowW([IntPtr]::Zero, 'POE2 Companion')) } 60
Start-Sleep 5
Set-Clipboard 'nothing yet'
[void](node .github/scripts/overlay-page.mjs "[...document.querySelectorAll('button')].find((b) => b.textContent.includes('문제 알리기')).click(); 1" main)
Report 'app' ([Win.Api]::FindWindowW([IntPtr]::Zero, 'POE2 Companion'))
Set-Clipboard @'
Item Class: Two Hand Maces
Rarity: Rare
Doom Roar
Giant Maul
--------
Physical Damage: 100-150
Critical Hit Chance: 5.00%
Attacks per Second: 1.05
--------
Item Level: 60
--------
20% increased Physical Damage
+30 to Strength
'@

# Without the game, function keys belong to other programs.
Press $Analyze
Start-Sleep 3
if (Shown) { throw 'the hotkey worked without the game' }
Write-Host 'ok: the hotkey waits for the game'

# The app knows the game by its program's name.
$program = "$env:RUNNER_TEMP\PathOfExile_x64_KG.exe"
Copy-Item "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe" $program
$game = Start-Process $program -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', '.github\scripts\overlay-game.ps1' -PassThru
Check 'the game opens' { (Title) -like 'game*' } 30
Click @(100, 600)
Check 'the game is in front' { Game-In-Front }
Start-Sleep 1

Press $Analyze
Check 'the overlay appears' { Shown } 20
Start-Sleep 2
Shot 'shown'
Game-Keeps-Keys 'after the overlay appears'

# Resizing by the corner.
$width = Width
$corner = "middle(document.querySelector('[data-side=right]'))"
$other = "middle(document.querySelector('[data-side=left]'))"
Drag (Place $corner) -30 0
$narrow = Width
if ($narrow -ge $width) { throw "the corner did not make it narrower: $width to $narrow" }
$right = (Box).Right
Drag (Place $other) -120 0
if ([math]::Abs((Box).Right - $right) -gt 2) { throw "the right edge moved: $right to $((Box).Right)" }
if ((Width) -lt $narrow + 100) { throw "the corner did not make it wider: $narrow to $(Width)" }
Write-Host "ok: the corners change the width: $width, $narrow, $(Width)"
$wide = Width
Shot 'wide'

# Moving, and not moving once pinned.
$bar = "middle(document.querySelector('[data-tauri-drag-region] span'))"
$left = (Box).Left
Drag (Place $bar) -200 100
if ([math]::Abs((Box).Left - $left + 200) -gt 5) { throw "the bar did not move it: $left to $((Box).Left)" }
Write-Host 'ok: the bar moves it'
Click (Place "at('고정')")
$left = (Box).Left
$span = "middle(document.querySelector('span'))"
Drag (Place $span) -100 50
if ((Box).Left -ne $left) { throw 'a pinned overlay moved' }
if ((Page "document.querySelectorAll('[data-side]').length") -ne '0') { throw 'a pinned overlay can be resized' }
Write-Host 'ok: a pinned overlay stays'
Shot 'pinned'
$copied = Get-Clipboard -Raw
Click (Place "at('문제 알리기')")
Report 'overlay' (Overlay)
Set-Clipboard $copied
Start-Sleep 1

# Without click-through the overlay keeps the clicks.
$r = Box
$inside = @([int](($r.Left + $r.Right) / 2), ($r.Top + 12))
$before = Clicks
Click $inside
if ((Clicks) -ne $before) { throw 'a click went through although that is off' }

# Its own button takes the keyboard when clicked and must give it back.
Click (Place "at('클릭 통과')")
Game-Keeps-Keys 'after the button turns click-through on'
Check 'the overlay is still there' { Shown }
Shot 'click-through'
$before = Clicks
Click $inside
Check 'a click goes through to the game' { (Clicks) -eq $before + 1 }
Game-Keeps-Keys 'after a click through the overlay'

# Closing keeps it on, and the hotkey turns it off without taking the keyboard.
Press $Close
Check 'the overlay closes' { -not (Shown) }
Press $Analyze
Check 'the overlay appears again' { Shown } 20
if ((Width) -ne $wide) { throw "it forgot its width: $wide, now $(Width)" }
if ((Box).Left -ne $left) { throw 'it forgot its place' }
$before = Clicks
Click $inside
Check 'clicks still go through' { (Clicks) -eq $before + 1 }
Press $Through
Game-Keeps-Keys 'after the hotkey turns click-through off'
$before = Clicks
Click $inside
if ((Clicks) -ne $before) { throw 'the hotkey did not turn click-through off' }
Write-Host 'ok: the hotkey gives the overlay its clicks back'

# The click put the overlay itself in front, where the hotkeys work as well.
Check 'the overlay is in front' { [Win.Api]::GetForegroundWindow() -eq (Overlay) }
Press $Close
Check 'the hotkey closes the overlay that is in front' { -not (Shown) }
Click @(100, 600)
Press $Analyze
Check 'the overlay appears once more' { Shown } 20
Click @(100, 600)
Press $Through
Game-Keeps-Keys 'after the hotkey turns click-through on'
$before = Clicks
Click $inside
Check 'the hotkey lets clicks through' { (Clicks) -eq $before + 1 }
Press $Close

# One press reads the screen, where the stand-in game shows a trial's choice.
[void][Win.Api]::SetCursorPos(100, 600)
if ($env:READING -eq 'true') {
  Press $Trial
  Check 'the overlay names the choice on the screen' { (Shown) -and (Page "document.body.innerText.includes('혼돈의 몬스터 II')") -eq 'true' } 20
  Game-Keeps-Keys 'after the screen was read'
  Shot 'trial'
  # The overlay's own words are not read as further choices.
  Press $Trial
  Start-Sleep 3
  if ((Page "document.querySelectorAll('section').length") -ne '1') { throw 'the overlay read itself' }
  Write-Host 'ok: a second press finds the same single choice'
} else {
  Write-Host 'skipped: reading the screen, which this change does not touch'
  Press $Analyze
  Check 'the overlay opens for the copies' { Shown } 20
}

# The open overlay follows what is copied, without a hotkey.
function Says([string]$text) { (Page "document.body.innerText.includes('$text')") -eq 'true' }
$item = Get-Clipboard -Raw
Set-Clipboard $item.Replace('Doom Roar', 'Gloom Bite')
Check 'copying shows the new item' { Says 'Gloom Bite' }
Game-Keeps-Keys 'after a copy'
Shot 'copied'
Set-Clipboard 'not an item'
Start-Sleep 2
if (-not (Says 'Gloom Bite')) { throw 'a text that is no item changed the overlay' }
Write-Host 'ok: other text leaves the overlay as it is'
Press $Close
Check 'the overlay closes again' { -not (Shown) }

# Without the overlay, a copy in the game shows the verdict at the mouse.
Click @(700, 300)
Set-Clipboard $item
Check 'a copy in the game shows the hint' { Hinted }
if (Shown) { throw 'copying opened a closed overlay' }
Shot 'hint'
$r = [Win.Api+Rect]::new(); [void][Win.Api]::GetWindowRect((Hint), [ref]$r)
Write-Host "the hint is at $($r.Left) $($r.Top) $($r.Right) $($r.Bottom)"
if ($r.Left -gt 700 -or $r.Right -lt 700 -or $r.Top -le 300 -or $r.Top -gt 420) { throw 'the hint is not below the mouse' }
$tall = [int](node .github/scripts/overlay-page.mjs 'document.body.firstElementChild.querySelector(".border").offsetHeight * devicePixelRatio' hint)
if ([math]::Abs($r.Bottom - $r.Top - $tall) -gt 3) { throw "the hint is not as tall as its text: $tall" }
Game-Keeps-Keys 'while the hint is open'
[void][Win.Api]::SetCursorPos(710, 305)
Start-Sleep 1
if (-not (Hinted)) { throw 'the hint went while the mouse was on the item' }

# Prices and damage that arrive later draw it again, without moving it.
[void](node .github/scripts/overlay-page.mjs '(async () => { const height = document.body.firstElementChild.querySelector(".border").offsetHeight; for (let i = 0; i < 300; i++) await window.__TAURI_INTERNALS__.invoke("show_hint", { height }); })(); 1' hint)
$end = (Get-Date).AddSeconds(2)
while ((Get-Date) -lt $end) {
  $now = [Win.Api+Rect]::new(); [void][Win.Api]::GetWindowRect((Hint), [ref]$now)
  if ($now.Left -ne $r.Left -or $now.Top -ne $r.Top) { throw "the hint jumped to $($now.Left) $($now.Top)" }
}
Write-Host 'ok: the hint stays in place when it is drawn again'
[void][Win.Api]::SetCursorPos(($r.Left + $r.Right) / 2, ($r.Top + $r.Bottom) / 2)
Check 'the hint goes when the mouse leaves the item' { -not (Hinted) } 3
Set-Clipboard 'not an item'
Start-Sleep 2
if (Hinted) { throw 'a text that is no item opened the hint' }

# The hotkey right after a copy opens the overlay alone.
Click @(700, 300)
Set-Clipboard $item
[Win.Api]::keybd_event($Analyze, 0, 0, 0)
$end = (Get-Date).AddSeconds(4)
while ((Get-Date) -lt $end) {
  if ((Shown) -and (Hinted)) { throw 'the hint and the overlay were open together' }
}
[Win.Api]::keybd_event($Analyze, 0, 2, 0)
if (-not (Shown)) { throw 'the overlay did not open after the copy' }
Write-Host 'ok: the overlay takes the place of the hint'
Press $Close
Check 'the overlay closes after the copy' { -not (Shown) }

# The hotkey alone copies the item under the mouse, with one Ctrl+C.
Set-Clipboard 'not an item'
[void][Win.Api]::SetCursorPos(20, 700)
$before = Copies
[Win.Api]::keybd_event($Analyze, 0, 0, 0)
$end = (Get-Date).AddSeconds(4)
while ((Get-Date) -lt $end) { if (Hinted) { throw 'the copy made by the hotkey opened the hint' } }
[Win.Api]::keybd_event($Analyze, 0, 2, 0)
if (-not ((Shown) -and (Says 'Bone Crusher'))) { throw 'the hotkey did not show the item under the mouse' }
if ((Copies) -ne $before + 1) { throw "one press copied $((Copies) - $before) times" }
Write-Host 'ok: the hotkey copies the item under the mouse once'
Game-Keeps-Keys 'after the hotkey copied'
Shot 'copied-by-hotkey'
Press $Close
Check 'the overlay closes after the hotkey copied' { -not (Shown) }

# A copy in another program is not even read.
$other = Start-Process notepad -PassThru
Check 'another program is in front' { -not (Game-In-Front) }
Start-Sleep 1
Set-Clipboard $item.Replace('Doom Roar', 'Grim Maw')
Start-Sleep 3
if (Hinted) { throw 'a copy in another program opened the hint' }
if (Says 'Grim Maw') { throw 'a copy in another program was read' }
Write-Host 'ok: copies in other programs are left alone'

# Function keys belong to the other program while it is in front.
Press $Analyze
Start-Sleep 3
if (Shown) { throw 'the hotkey worked in another program' }
Write-Host 'ok: the hotkey leaves other programs alone'
Stop-Process -Name notepad
Click @(100, 600)
Check 'the game is in front again' { Game-In-Front }
Start-Sleep 1
Press $Analyze
Check 'the hotkey works again in the game' { Shown } 20
Press $Close
Check 'the overlay closes at last' { -not (Shown) }

# The screen's brightness follows the game, and goes back outside it.
function Ramp {
  $dc = [Win.Api]::GetDC([IntPtr]::Zero); $ramp = [uint16[]]::new(768)
  if (-not [Win.Api]::GetDeviceGammaRamp($dc, $ramp)) { $ramp = @() }
  [void][Win.Api]::ReleaseDC([IntPtr]::Zero, $dc)
  $ramp -join ' '
}
function Main([string]$expression) {
  $value = node .github/scripts/overlay-page.mjs $expression main
  if ($LASTEXITCODE) { throw "the app's page could not: $expression" }
  $value
}
function Light { Main "window.__TAURI_INTERNALS__.invoke('settings_view').then((v) => String(v.light))" }
$plain = Ramp
if ((Light) -ne 'null') { throw 'the brightness was changed without being asked to' }
[void](Main "(async () => { const { invoke } = window.__TAURI_INTERNALS__; const { settings } = await invoke('settings_view'); await invoke('save_settings', { settings: { ...settings, autoLight: true, lightStrength: 100 } }); return 1 })()")
Click @(100, 600)
Check 'the game is in front for the brightness' { Game-In-Front }
# The stand-in game is light grey, which is 211 of 255.
$env:BRIGHTNESS = '0.827'
cargo test -p screen-light --locked -- --ignored --nocapture
if ($LASTEXITCODE) { throw 'the brightness of the screen is read wrong' }
Check 'the app has tried to change the brightness' { (Light) -ne 'null' } 20
$light = Light
Write-Host "changing the brightness: $light"
if ($light -eq 'working') {
  Check 'the screen is changed' { (Ramp) -ne $plain }
  $other = Start-Process notepad -PassThru
  Check 'another program is in front of the changed game' { -not (Game-In-Front) }
  Check 'the screen is as before outside the game' { (Ramp) -eq $plain } 5
  Stop-Process -Name notepad
  Click @(100, 600)
  Check 'the screen is changed again' { (Ramp) -ne $plain }
} elseif ($light -ne 'refused') { throw "unexpected: $light" }

# The ways that are open on the game's map are marked while it is open.
function Guide { [Win.Api]::IsWindowVisible([Win.Api]::FindWindowW([IntPtr]::Zero, 'POE2 Companion 길 안내')) }
function Marks([string]$expression) {
  $value = node .github/scripts/overlay-page.mjs $expression map
  if ($LASTEXITCODE) { throw "the map guide's page could not: $expression" }
  $value
}
$M = 0x4D
Click @(100, 600)
Press $M
Start-Sleep 3
if (Guide) { throw 'the map was read without being asked to' }
Press $M
[void](Main "(async () => { const { invoke } = window.__TAURI_INTERNALS__; const { settings } = await invoke('settings_view'); await invoke('save_settings', { settings: { ...settings, mapGuide: true } }); return 1 })()")
Start-Sleep 3
if (Guide) { throw 'the map guide opened without a map' }
Press $M
Shot 'map'
Check 'the map guide opens with the map' { Guide } 10
Check 'it marks the one way out' { (Marks "document.querySelectorAll('g').length") -eq '1' }
# The marks themselves must not be taken for a part of the map.
Start-Sleep 2
if ((Marks "document.querySelectorAll('g').length") -ne '1') { throw 'the map guide read itself' }
$x, $y = (Marks "middle(document.querySelector('g'))").Split(' ')
$tall = [Windows.Forms.Screen]::PrimaryScreen.Bounds.Height
Write-Host "the mark is at $x $y on a screen $tall tall"
if ([math]::Abs([int]$x / $tall - 0.685) -gt 0.03 -or [math]::Abs([int]$y / $tall - 0.62) -gt 0.03) { throw 'the mark is not on the way out' }
Game-Keeps-Keys 'while the map guide is open'
$before = Clicks
Click @([int]$x, [int]$y)
Check 'a click goes through a mark to the game' { (Clicks) -eq $before + 1 }
Press $M
Check 'the map guide closes with the map' { -not (Guide) }
Press $M
Check 'the map guide opens again' { Guide }
$other = Start-Process notepad -PassThru
Check 'another program is in front of the map' { -not (Game-In-Front) }
Check 'the map guide closes outside the game' { -not (Guide) } 5
Stop-Process -Name notepad

# What an app that is ended by force leaves behind is undone at the next start.
# The app is ended first, so that it cannot put the screen back itself.
Stop-Process $app -Force
Stop-Process $game
Start-Sleep 2
$app = Start-Process target\debug\poe2-companion.exe -PassThru
Check 'the screen is as before after the app was ended by force' { (Ramp) -eq $plain } 30
Stop-Process $app
