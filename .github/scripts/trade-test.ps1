$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -Namespace Win -Name Api -MemberDefinition @'
[StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
[StructLayout(LayoutKind.Sequential)] public struct Point { public int X, Y; }
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(IntPtr cls, string title);
[DllImport("user32.dll")] public static extern IntPtr FindWindowExW(IntPtr parent, IntPtr after, IntPtr cls, IntPtr title);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr window, System.Text.StringBuilder text, int size);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
[DllImport("user32.dll")] public static extern bool IsChild(IntPtr parent, IntPtr window);
[DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(Point at);
[DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr window, ref Point at);
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Rect rect);
[DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr window, int x, int y, int width, int height, bool draw);
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern void mouse_event(uint flags, int x, int y, uint data, IntPtr extra);
'@
[void][Win.Api]::SetProcessDPIAware()
$screens = "$env:RUNNER_TEMP\screens"
New-Item -ItemType Directory -Force $screens | Out-Null

function Shot([string]$name) {
  $b = [Windows.Forms.Screen]::PrimaryScreen.Bounds
  $image = [Drawing.Bitmap]::new($b.Width, $b.Height)
  [Drawing.Graphics]::FromImage($image).CopyFromScreen(0, 0, 0, 0, $image.Size)
  $image.Save("$screens\$name.png")
  # Also in the log, for a reader who cannot download the artifact.
  $small = [IO.MemoryStream]::new()
  $image.Save($small, [Drawing.Imaging.ImageFormat]::Jpeg)
  Write-Host "::group::picture $name"
  [Convert]::ToBase64String($small.ToArray()) -split '(.{4000})' | Where-Object { $_ } | ForEach-Object { Write-Host "jpeg:$_" }
  Write-Host '::endgroup::'
}
function Title($window) { $t = [Text.StringBuilder]::new(200); [void][Win.Api]::GetWindowTextW($window, $t, 200); "$t" }
# The windows directly inside another one, or on the desktop.
function Inside($parent) {
  $w = [IntPtr]::Zero
  while (($w = [Win.Api]::FindWindowExW($parent, $w, [IntPtr]::Zero, [IntPtr]::Zero)) -ne [IntPtr]::Zero) { $w }
}
function Check([string]$what, [scriptblock]$test, [int]$seconds = 15) {
  $end = (Get-Date).AddSeconds($seconds)
  do { if (& $test) { Write-Host "ok: $what"; return }; Start-Sleep -Milliseconds 300 } while ((Get-Date) -lt $end)
  Shot 'failed'
  Inside $main | ForEach-Object { Write-Host "in the app: '$(Title $_)' $([Win.Api]::IsWindowVisible($_)) $(Box $_ | Out-String)" }
  throw "not so: $what"
}
function Main-Window { [Win.Api]::FindWindowW([IntPtr]::Zero, 'POE2 Companion') }
function Trade { Inside $main | Where-Object { (Title $_).StartsWith('거래소') } | Select-Object -First 1 }
function Box($window) { $r = [Win.Api+Rect]::new(); [void][Win.Api]::GetWindowRect($window, [ref]$r); $r }
function Seen { $t = Trade; $t -and [Win.Api]::IsWindowVisible($t) }
function Page([string]$on, [string]$expression) {
  $value = node .github/scripts/overlay-page.mjs $expression $on
  if ($LASTEXITCODE) { throw "the page $on could not: $expression" }
  $value
}
function Go([string]$from, [string]$to) { [void](Page $from "document.querySelector('nav a[href=\'$to\']').click()"); Start-Sleep 1 }
# Where the page leaves room, in screen pixels.
function Room {
  $o = [Win.Api+Point]::new(); [void][Win.Api]::ClientToScreen($main, [ref]$o)
  $n = (Page 'trade' "{ const r = document.querySelector('main [role=status]').parentElement.getBoundingClientRect(), d = devicePixelRatio; [r.left, r.top, r.right, r.bottom].map((v) => Math.round(v * d)).join(' ') }").Split(' ')
  @(($o.X + [int]$n[0]), ($o.Y + [int]$n[1]), ($o.X + [int]$n[2]), ($o.Y + [int]$n[3]))
}
function Fits {
  $r = Room; $b = Box (Trade)
  $off = @(($b.Left - $r[0]), ($b.Top - $r[1]), ($b.Right - $r[2]), ($b.Bottom - $r[3])) | ForEach-Object { [math]::Abs($_) }
  ($off | Measure-Object -Maximum).Maximum -le 2
}
function On-Top([int]$x, [int]$y) {
  $p = [Win.Api+Point]::new(); $p.X = $x; $p.Y = $y
  $w = [Win.Api]::WindowFromPoint($p); $t = Trade
  $w -eq $t -or [Win.Api]::IsChild($t, $w)
}
function Middle-On-Top { $b = Box (Trade); On-Top (($b.Left + $b.Right) / 2) (($b.Top + $b.Bottom) / 2) }

$app = Start-Process target\debug\poe2-companion.exe -PassThru
$main = [IntPtr]::Zero
$end = (Get-Date).AddSeconds(60)
while (-not [Win.Api]::IsWindowVisible(($main = Main-Window))) { if ((Get-Date) -gt $end) { Shot 'failed'; throw 'the app did not open' }; Start-Sleep 1 }
[void][Win.Api]::MoveWindow($main, 10, 10, 960, 700, $true)
Start-Sleep 6

# The page's address says nothing about the first screen, so the mouse opens this one.
[void][Win.Api]::SetCursorPos(42, 280); Start-Sleep -Milliseconds 300
[Win.Api]::mouse_event(2, 0, 0, 0, 0); [Win.Api]::mouse_event(4, 0, 0, 0, 0)
Start-Sleep 2
Shot 'clicked'

Check 'the trade site is inside the app' { Seen } 40
Check 'it fills the room it has' { Fits }
Check 'it is in front of the screen behind it' { Middle-On-Top }
if (Inside ([IntPtr]::Zero) | Where-Object { [Win.Api]::IsWindowVisible($_) -and (Title $_).StartsWith('거래소') }) { throw 'it opened a window of its own' }
Start-Sleep 10
Write-Host "the page: $(Title (Trade))"
Shot 'trade'

[void][Win.Api]::MoveWindow($main, 30, 20, 900, 640, $true)
Check 'it follows a move and a new size' { Fits }
$b = Box $main
if (On-Top ($b.Right - 3) (($b.Top + $b.Bottom) / 2)) { throw 'it covers the edge that resizes the window' }
Write-Host 'ok: the edge of the window stays free'
Shot 'resized'

Go 'trade' '/items'
Check 'it is away on another screen' { -not (Seen) }
Shot 'away'
Go 'items' '/trade'
Check 'it comes back' { (Seen) -and (Fits) -and (Middle-On-Top) }

# An item's search opens here too.
Go 'trade' '/items'
$item = @('Item Class: Two Hand Maces', 'Rarity: Rare', 'Doom Roar', 'Giant Maul', '--------', 'Physical Damage: 100-150', 'Critical Hit Chance: 5.00%', 'Attacks per Second: 1.05', '--------', 'Item Level: 60', '--------', '20% increased Physical Damage', '+30 to Strength') -join '\n'
[void](Page 'items' "{ const t = document.querySelector('textarea'); t.value = '$item'; t.dispatchEvent(new Event('input', { bubbles: true })); }")
Start-Sleep 1
[void](Page 'items' "document.querySelector('form').requestSubmit()")
Check 'the item is read' { (Page 'items' "document.body.innerText.includes('비슷한 매물 보기')") -eq 'true' } 20
[void](Page 'items' "[...document.querySelectorAll('button')].find((b) => b.textContent.trim() === '비슷한 매물 보기').click()")
Check "an item's search opens in the same place" { (Seen) -and (Fits) -and (Middle-On-Top) } 30
Start-Sleep 10
Write-Host "the page: $(Title (Trade))"
Shot 'search'

# Without the main window there is no trade site either.
[void](Page 'trade' "document.querySelector('header [aria-label=닫기]').click()")
Check 'it hides with the app' { -not [Win.Api]::IsWindowVisible((Trade)) }
Stop-Process $app
