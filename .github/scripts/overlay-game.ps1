# Stands in for the game: counts the clicks and keys it gets in its title.
Add-Type -AssemblyName System.Windows.Forms
$form = [Windows.Forms.Form]@{
  Text = 'game 0 0'; FormBorderStyle = 'None'; WindowState = 'Maximized'; BackColor = 'LightGray'; KeyPreview = $true
}
# The text of a choice in the Trial of Chaos, away from where the test clicks.
$form.Controls.Add([Windows.Forms.Label]@{
  Text = "혼돈의 몬스터 II`n몬스터가 피해의 11%를 추가 카오스 피해로 획득"; Left = 10; Top = 300; Width = 300; Height = 200
  BackColor = 'Black'; ForeColor = 'Wheat'; TextAlign = 'MiddleCenter'; Font = [Drawing.Font]::new('Malgun Gothic', 12)
})
$script:clicks = 0; $script:keys = 0
$form.Add_MouseDown({ $script:clicks++; $form.Text = "game $script:clicks $script:keys" })
$form.Add_KeyDown({ if ($_.KeyCode -eq 'W') { $script:keys++; $form.Text = "game $script:clicks $script:keys" } })
[Windows.Forms.Application]::Run($form)
