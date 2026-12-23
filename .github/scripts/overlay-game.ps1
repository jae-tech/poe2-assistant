# Stands in for the game: counts the clicks and keys it gets in its title.
Add-Type -AssemblyName System.Windows.Forms
$form = [Windows.Forms.Form]@{
  Text = 'game 0 0'; FormBorderStyle = 'None'; WindowState = 'Maximized'; BackColor = 'LightGray'; KeyPreview = $true
}
$script:clicks = 0; $script:keys = 0
$form.Add_MouseDown({ $script:clicks++; $form.Text = "game $script:clicks $script:keys" })
$form.Add_KeyDown({ if ($_.KeyCode -eq 'W') { $script:keys++; $form.Text = "game $script:clicks $script:keys" } })
[Windows.Forms.Application]::Run($form)
