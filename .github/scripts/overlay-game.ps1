# Stands in for the game: counts the clicks and keys it gets in its title.
Add-Type -AssemblyName System.Windows.Forms
$form = [Windows.Forms.Form]@{
  Text = 'game 0 0 0'; FormBorderStyle = 'None'; WindowState = 'Maximized'; BackColor = 'LightGray'; KeyPreview = $true
}
# The text of a choice in the Trial of Chaos, away from where the test clicks.
$form.Controls.Add([Windows.Forms.Label]@{
  Text = "혼돈의 몬스터 II`n몬스터가 피해의 11%를 추가 카오스 피해로 획득"; Left = 10; Top = 300; Width = 300; Height = 200
  BackColor = 'Black'; ForeColor = 'Wheat'; TextAlign = 'MiddleCenter'; Font = [Drawing.Font]::new('Malgun Gothic', 12)
})
# Its map, over the scene like the game's: walls all around and one way out. M
# opens and closes it. The places are shares of the height.
$script:map = $false
$form.Add_Paint({
  if (-not $script:map) { return }
  $tall = $form.ClientSize.Height; $paper = $_.Graphics
  $draw = {
    param($colour, $places)
    $pen = [Drawing.Pen]::new($colour, [math]::Max(2, $tall / 360))
    $points = [Drawing.PointF[]]($places | ForEach-Object { [Drawing.PointF]::new($_[0] * $tall, $_[1] * $tall) })
    $paper.DrawLines($pen, $points)
  }
  & $draw ([Drawing.Color]::FromArgb(118, 112, 158)) @(@(0.62, 0.58), @(0.60, 0.45), @(0.85, 0.28), @(0.95, 0.32), @(0.98, 0.45), @(0.75, 0.66))
  & $draw ([Drawing.Color]::FromArgb(50, 140, 180)) @(@(0.75, 0.66), @(0.62, 0.58))
})
$script:clicks = 0; $script:keys = 0; $script:copies = 0
function Tell { $form.Text = "game $script:clicks $script:keys $script:copies" }
$form.Add_MouseDown({ $script:clicks++; Tell })
# Like the game, it copies only the item under the mouse, which here lies in the
# lower left corner. W with a Ctrl that was never let go does not count.
$form.Add_KeyDown({
  if ($_.KeyCode -eq 'W' -and -not $_.Control) { $script:keys++; Tell }
  if ($_.KeyCode -eq 'M') { $script:map = -not $script:map; $form.Invalidate() }
  if ($_.KeyCode -eq 'C' -and $_.Control) {
    $script:copies++; Tell
    $mouse = [Windows.Forms.Cursor]::Position
    if ($mouse.X -lt 60 -and $mouse.Y -gt 650) {
      [Windows.Forms.Clipboard]::SetText("Item Class: Two Hand Maces`r`nRarity: Rare`r`nBone Crusher`r`nGiant Maul`r`n--------`r`nPhysical Damage: 100-150`r`nCritical Hit Chance: 5.00%`r`nAttacks per Second: 1.05`r`n--------`r`nItem Level: 60`r`n--------`r`n20% increased Physical Damage")
    }
  }
})
[Windows.Forms.Application]::Run($form)
