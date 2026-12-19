
# Settings UI E2E v3 (UTF-8 BOM safe, name-based matching)
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$p = Get-Process LanglishAnnotator
$root = [System.Windows.Automation.AutomationElement]::FromHandle($p.MainWindowHandle)
$null = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
Start-Sleep -Seconds 2
$all = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)

$btnCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Button)

# STEP 1: invoke the settings button (Name == 设置, length 2, first non-x 2-char button after 撤销)
$setBtn = $null
foreach ($e in $all) {
  if ($e.Current.ControlType.ProgrammaticName -notmatch "Button") { continue }
  $n = $e.Current.Name
  if ($n -eq "设置") { $setBtn = $e; break }
}
if ($null -eq $setBtn) { Write-Output "FAIL: no settings button"; exit 1 }
($setBtn.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)).Invoke()
Start-Sleep -Milliseconds 900
Write-Output "step1: settings invoked"

# STEP 2: modal edit (name == 悬停释义延迟)
$all2 = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
$secEdit = $null
foreach ($e in $all2) {
  if ($e.Current.ControlType.ProgrammaticName -notmatch "Edit") { continue }
  if ($e.Current.Name -eq "悬停释义延迟") { $secEdit = $e; break }
}
if ($null -eq $secEdit) { Write-Output "FAIL: no hover edit"; exit 1 }
($secEdit.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)).SetValue("1")
Write-Output "step2: set 1"

# STEP 3: save (Name == 保存)
$saveBtn = $null
foreach ($e in $all2) {
  if ($e.Current.ControlType.ProgrammaticName -notmatch "Button") { continue }
  if ($e.Current.Name -eq "保存") { $saveBtn = $e; break }
}
if ($null -eq $saveBtn) { Write-Output "FAIL: no save button"; exit 1 }
($saveBtn.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)).Invoke()
Start-Sleep -Milliseconds 700
Write-Output "step3: saved"

# STEP 4: reopen settings, verify persisted value == 1
$all3 = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
$setBtn2 = $null
foreach ($e in $all3) {
  if ($e.Current.ControlType.ProgrammaticName -notmatch "Button") { continue }
  if ($e.Current.Name -eq "设置") { $setBtn2 = $e; break }
}
($setBtn2.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)).Invoke()
Start-Sleep -Milliseconds 900
$all4 = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
$val = ""
foreach ($e in $all4) {
  if ($e.Current.ControlType.ProgrammaticName -notmatch "Edit") { continue }
  if ($e.Current.Name -eq "悬停释义延迟") {
    $val = $e.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value
    break
  }
}
Write-Output "step4: reopened value=$val"
if ($val -eq "1") { Write-Output "PASS: setting persisted" } else { Write-Output "FAIL: value mismatch" }
