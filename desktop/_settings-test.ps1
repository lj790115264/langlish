# Settings UI E2E v2 (ASCII-only, position/value-based, deterministic)
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type '
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public class EWS3 {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  public static List<IntPtr> Wins = new List<IntPtr>();
  public static bool Cb(IntPtr h, IntPtr l) {
    uint pid; GetWindowThreadProcessId(h, out pid);
    if (pid == (uint)l && IsWindowVisible(h)) Wins.Add(h);
    return true;
  }
}'

$p = Get-Process LanglishAnnotator
[EWS3]::EnumWindows([EWS3+EnumProc]{ param($h, $l) [EWS3]::Cb($h, $l) }, [IntPtr]$p.Id) | Out-Null
$main = [IntPtr]::Zero
$maxArea = 0
foreach ($h in [EWS3]::Wins) {
  try {
    $root = [System.Windows.Automation.AutomationElement]::FromHandle($h)
    $r = $root.Current.BoundingRectangle
    $area = [int]($r.Width * $r.Height)
    if ($area -gt $maxArea) { $maxArea = $area; $main = $h }
  } catch {}
}
if ($main -eq [IntPtr]::Zero) { Write-Output 'FAIL: main window not found'; exit 1 }
$root = [System.Windows.Automation.AutomationElement]::FromHandle($main)
$btnCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Button)
$editCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Edit)

# --- helper: collect buttons/edits with rects, after triggering a11y tree ---
function Get-Tree {
  $null = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
  Start-Sleep -Milliseconds 900
  return $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
}

# --- STEP 1: invoke Settings (rightmost header button: y < win.top+140, x largest among 2-char-name buttons is unreliable; use x-order: the 3rd header button) ---
$all1 = Get-Tree
$hdr = New-Object System.Collections.Generic.List[object]
$wr = $root.Current.BoundingRectangle
foreach ($e in $all1) {
  if ($e.Current.ControlType.ProgrammaticName -notmatch 'Button') { continue }
  $r = $e.Current.BoundingRectangle
  if ($r.Y -lt ($wr.Y + 140)) { $hdr.Add($e) }
}
# header buttons left-to-right: 选择词库文件 / 撤销 / 设置 -> pick the one with max X
$setBtn = $hdr[$hdr.Count - 1]
Write-Output ("step1 target Y=" + [int]$setBtn.Current.BoundingRectangle.Y + " X=" + [int]$setBtn.Current.BoundingRectangle.X)
($setBtn.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)).Invoke()
Start-Sleep -Milliseconds 900

# --- STEP 2: modal open -> hoverSec edit = the Edit whose value looks numeric ---
$all2 = Get-Tree
$hover = $null
foreach ($e in $all2) {
  if ($e.Current.ControlType.ProgrammaticName -notmatch 'Edit') { continue }
  try {
    $v = $e.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value
    if ($v -match '^\d+(\.\d+)?$') { $hover = $e; Write-Output ("step2 hover edit found value=" + $v) }
  } catch {}
}
if ($null -eq $hover) { Write-Output 'FAIL: hoverSec edit not found'; exit 1 }
($hover.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)).SetValue('1')
Write-Output 'step2 set value=1'

# --- STEP 3: Save = among buttons, the one whose Y > hover.Y and X < hover.X... simpler: the LAST button whose rect center is inside the modal band (Y between hover.Y-200 and hover.Y+250) ---
$all3 = Get-Tree
$save = $null
$hy = $hover.Current.BoundingRectangle.Y
foreach ($e in $all3) {
  if ($e.Current.ControlType.ProgrammaticName -notmatch 'Button') { continue }
  $r = $e.Current.BoundingRectangle
  if ($r.Y -gt ($hy - 100) -and $r.Y -lt ($hy + 260) -and $r.X -gt 500) {
    if ($e.Current.Name -ne '清空文本') { $save = $e }
  }
}
if ($null -eq $save) { Write-Output 'FAIL: save button not found'; exit 1 }
($save.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)).Invoke()
Write-Output 'step3 save invoked'
Start-Sleep -Milliseconds 600

# --- STEP 4: reopen settings -> verify persisted value = 1 ---
$all4 = Get-Tree
$setBtn2 = $null
foreach ($e in $all4) {
  if ($e.Current.ControlType.ProgrammaticName -notmatch 'Button') { continue }
  $r = $e.Current.BoundingRectangle
  if ($r.Y -lt ($wr.Y + 140)) { $setBtn2 = $e }
}
($setBtn2.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)).Invoke()
Start-Sleep -Milliseconds 900
$all5 = Get-Tree
$ver = ''
foreach ($e in $all5) {
  if ($e.Current.ControlType.ProgrammaticName -notmatch 'Edit') { continue }
  try {
    $v = $e.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value
    if ($v -match '^\d+(\.\d+)?$') { $ver = $v }
  } catch {}
}
Write-Output ("step4 reopened value=" + $ver)
if ($ver -eq '1') { Write-Output 'PASS: setting saved and persisted' } else { Write-Output 'FAIL: value mismatch' }
