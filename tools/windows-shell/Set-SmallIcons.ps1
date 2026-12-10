param([ValidateSet('Always','When taskbar is full','Never')][string]$Choice)
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$A=[System.Windows.Automation.AutomationElement]
Start-Process 'ms-settings:taskbar'; Start-Sleep 3
$win=$A::RootElement.FindFirst('Children', (New-Object System.Windows.Automation.PropertyCondition($A::NameProperty,'Settings')))
$combo=$win.FindFirst('Descendants', (New-Object System.Windows.Automation.PropertyCondition($A::AutomationIdProperty,'SystemSettings_DesktopTaskbar_IconSizePreference_ComboBox')))
if (-not $combo) {
  # The control sits in the collapsed "Taskbar behaviours" expander.
  $grp=$win.FindFirst('Descendants', (New-Object System.Windows.Automation.PropertyCondition($A::NameProperty,'Taskbar behaviours')))
  $grp.GetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern).Expand(); Start-Sleep 1
  $combo=$win.FindFirst('Descendants', (New-Object System.Windows.Automation.PropertyCondition($A::AutomationIdProperty,'SystemSettings_DesktopTaskbar_IconSizePreference_ComboBox')))
}
$combo.GetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern).Expand(); Start-Sleep 1
$item=$combo.FindFirst('Descendants', (New-Object System.Windows.Automation.PropertyCondition($A::NameProperty,$Choice)))
$item.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Select(); Start-Sleep 1
try { $combo.GetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern).Collapse() } catch {}
Start-Sleep 2
"IconSizePreference now: " + (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced').IconSizePreference