# The built app on a real Windows desktop, used like a person would: type a
# request, read the answer, open every window, pause, quit. Pictures of each
# step go to -Out. The model is the scripted Demo one: no key, no network.
param([Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
Add-Type -AssemblyName System.Drawing, System.Windows.Forms, UIAutomationClient, UIAutomationTypes
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Text;
public static class W {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string t);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern IntPtr SendMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e);
  public static void Click(int x, int y) { SetCursorPos(x, y); System.Threading.Thread.Sleep(60); mouse_event(2,0,0,0,UIntPtr.Zero); System.Threading.Thread.Sleep(40); mouse_event(4,0,0,0,UIntPtr.Zero); }
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte s, uint f, UIntPtr e);
  public static void Keys(params byte[] k) { foreach (var v in k) { keybd_event(v,0,0,UIntPtr.Zero); System.Threading.Thread.Sleep(30);} System.Threading.Thread.Sleep(60); Array.Reverse(k); foreach (var v in k) keybd_event(v,0,2,UIntPtr.Zero); }
}
"@
Add-Type -MemberDefinition '[DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow(); [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowExW(IntPtr p, IntPtr a, string c, string t); [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr SendMessageW(IntPtr h, uint m, IntPtr w, System.Text.StringBuilder l);' -Name F -Namespace U
[W]::SetProcessDPIAware() | Out-Null
$script:Bad = @()
function Check($ok, $what) { if ($ok) { Write-Host "ok    $what" } else { Write-Host "FAIL  $what"; $script:Bad += $what } }
function Shot($name) {
  $b = [System.Windows.Forms.SystemInformation]::VirtualScreen
  $p = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($p); $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $p.Save("$Out\$name.png"); $g.Dispose(); return $p
}
function Until($what, $seconds, $test) {
  $t = Get-Date
  while (((Get-Date) - $t).TotalSeconds -lt $seconds) { if (& $test) { Check $true "$what ($([int]((Get-Date) - $t).TotalMilliseconds) ms)"; return $true }; Start-Sleep -Milliseconds 50 }
  Check $false $what
  # What was on the screen instead, and whether the app still answers.
  $script:Miss = [int]$script:Miss + 1; (Shot "99-miss-$Miss").Dispose()
  if ($App) { $App.Refresh(); Write-Host "      the app answers: $($App.Responding); panel shown: $(Seen 'Airborne'), settings: $(Seen 'Airborne Settings')" }
  return $false
}
function Seen($title) { $h = [W]::FindWindowW("AirborneWindow", $title); return ($h -ne [IntPtr]::Zero) -and [W]::IsWindowVisible($h) }
# The panel, open and staying open: it closes when another app comes to the
# front, which an app that was just started does a moment later.
function Panel {
  for ($i = 1; $i -le 5; $i++) {
    if (-not (Seen "Airborne")) { [W]::Keys(0x11, 0x10, 0x20); Start-Sleep 1 }
    Start-Sleep -Milliseconds 300
    if (Seen "Airborne") { if ($i -gt 1) { Write-Host "      the panel stayed at try $i" }; return }
  }
  Check $false "the panel opens and stays"
}
function Button($title, $name) {
  $h = [W]::FindWindowW("AirborneWindow", $title)
  for ($i = 0; $i -lt 40; $i++) {
    $root = [System.Windows.Automation.AutomationElement]::FromHandle($h)
    $c = New-Object System.Windows.Automation.AndCondition (New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty), $name), (New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::ControlTypeProperty), ([System.Windows.Automation.ControlType]::Button))
    $e = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $c)
    if ($e) { $e.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); return $true }
    Start-Sleep -Milliseconds 100
  }
  Check $false "button '$name' in '$title'"; return $false
}
function Tasks { $f = "$Data\history.json"; if (Test-Path $f) { try { return @(Get-Content $f -Raw | ConvertFrom-Json) } catch { return @() } }; return @() }
function Start-App($settings) {
  $script:Data = Join-Path $env:TEMP ("airborne-smoke-" + [guid]::NewGuid().ToString("N").Substring(0, 6))
  New-Item -ItemType Directory $Data | Out-Null
  if ($settings) { $settings | ConvertTo-Json | Set-Content "$Data\settings.json" -Encoding ascii }
  $env:AIRBORNE_APP_DATA = $Data
  $script:App = Start-Process $Exe -PassThru
}
function Stop-App {
  $brains = @(Get-CimInstance Win32_Process -Filter "ParentProcessId=$($App.Id)" | Where-Object { $_.Name -like "python*" })
  [W]::PostMessageW([W]::FindWindowW("AirborneMain", "Airborne"), 0x10, 0, 0) | Out-Null
  Check $App.WaitForExit(15000) "the app quits"
  Start-Sleep -Milliseconds 500
  Check (-not ($brains | Where-Object { Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue })) "its brain is gone too ($($brains.Count) was running)"
}
# Something ordinary to look at and to work in.
Get-Process | Where-Object { $_.MainWindowTitle } | ForEach-Object { Write-Host "window: $($_.ProcessName) '$($_.MainWindowTitle)'" }
Start-Process notepad; Start-Sleep 3
[W]::SetCursorPos(300, 260) | Out-Null

Write-Host "`n== The panel and tasks"
$base = @{ onboarded = $true; accepted = @(); let_model_see = $true; mode = "dry-run" }
Start-App $base
$null = Until "the panel opens" 30 { Seen "Airborne" }
$null = Until "the brain answers" 60 { @(Get-NetTCPConnection -State Listen -ErrorAction SilentlyContinue | Where-Object { $_.LocalPort -ge 8765 -and $_.LocalPort -lt 8785 }).Count -gt 0 }
Start-Sleep 2; (Shot "01-panel").Dispose()
# Started by a program, not by a click, Windows may keep another window in front.
$front = [U.F]::GetForegroundWindow() -eq [W]::FindWindowW("AirborneWindow", "Airborne")
Write-Host "the panel is in front: $front"
if (-not $front) { [W]::Keys(0x11, 0x10, 0x20); Start-Sleep 1; Panel }
for ($n = 1; $n -le 3; $n++) {
  Panel
  [System.Windows.Forms.SendKeys]::SendWait("search for Jev{ENTER}")
  Start-Sleep -Milliseconds 700; (Shot "02-task-$n-a").Dispose()
  Start-Sleep -Milliseconds 900; (Shot "02-task-$n-b").Dispose()
  $null = Until "task $n ends as done" 60 { $t = Tasks; $t.Count -ge $n -and $t[0].state -eq "done" }
}
Start-Sleep 1; (Shot "03-after").Dispose()
$t = Tasks
Check ($t.Count -gt 0 -and $t[0].steps.Count -gt 0) "steps are recorded: $(@($t[0].steps | ForEach-Object text) -join ', ')"
if ($t.Count) { Write-Host ("notes: " + (@($t[0].notes) -join " | ")) }
if (Button "Airborne" "Settings") {
  $null = Until "Settings opens" 15 { Seen "Airborne Settings" }
  Start-Sleep 1; (Shot "04-settings").Dispose()
  foreach ($p in "Voice", "Models", "Shortcuts") { $null = Button "Airborne Settings" $p; Start-Sleep -Milliseconds 400; (Shot "04-settings-$p").Dispose() }
}
[W]::Keys(0x11, 0x10, 0x20)
$null = Until "Ctrl+Shift+Space opens the panel" 5 { Seen "Airborne" }
$null = Button "Airborne" "History"
$null = Until "History opens" 15 { Seen "Airborne History" }
Start-Sleep 1; (Shot "05-history").Dispose()
[W]::Keys(0x11, 0x12, 0x50); Start-Sleep -Milliseconds 600
(Shot "06-paused").Dispose()
$null = [W]::Keys(0x11, 0x12, 0x50)
# Idle cost: nothing runs, Keshav rests beside the pointer.
Start-Sleep 5
$App.Refresh(); $a = $App.TotalProcessorTime.TotalMilliseconds; Start-Sleep 10; $App.Refresh()
$cpu = ($App.TotalProcessorTime.TotalMilliseconds - $a) / 100
Write-Host ("idle: {0:n1} % of one core, {1:n0} MB (app)" -f $cpu, ($App.WorkingSet64 / 1MB))
Check ($cpu -lt 6) "idle use stays low"
Stop-App

function Ask($text) {
  if (-not (Seen "Airborne")) { [W]::Keys(0x11, 0x10, 0x20); $null = Until "the panel is back" 5 { Seen "Airborne" }; Start-Sleep -Milliseconds 600 }
  $f = [U.F]::GetForegroundWindow(); $a = [W]::FindWindowW("AirborneWindow", "Airborne")
  if ($f -ne $a) { Write-Host "note: the panel is not in front when '$text' is typed" }
  [System.Windows.Forms.SendKeys]::SendWait("$text{ENTER}")
}
function Note-Window { Get-Process notepad -ErrorAction SilentlyContinue | Where-Object MainWindowHandle -ne 0 | Select-Object -First 1 }
function First-Line {
  # The edit control's first visible line: did it really scroll?
  $root = [System.Windows.Automation.AutomationElement]::FromHandle((Note-Window).MainWindowHandle)
  $c = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::ClassNameProperty), "Edit"
  $e = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $c)
  if (-not $e) { return -1 }
  return [int][W]::SendMessageW([IntPtr]$e.Current.NativeWindowHandle, 0xCE, 0, 0)
}
Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
$long = Join-Path $env:TEMP "airborne-smoke.txt"
1..400 | ForEach-Object { "Line $_ of an ordinary text file" } | Set-Content $long
foreach ($m in "background", "drive") {
  Write-Host "`n== Acting for real: $m"
  Start-Process notepad $long; Start-Sleep 2
  $r = [System.Windows.Automation.AutomationElement]::FromHandle((Note-Window).MainWindowHandle).Current.BoundingRectangle
  [W]::SetCursorPos([int]($r.X + $r.Width / 3), [int]($r.Y + $r.Height / 2)) | Out-Null
  [W]::SetForegroundWindow((Note-Window).MainWindowHandle) | Out-Null; Start-Sleep 1
  Start-App (@{ onboarded = $true; accepted = @(); let_model_see = $true; mode = $m; drive_consent = $true })
  $null = Until "the panel opens" 30 { Seen "Airborne" }
  Start-Sleep 3
  $from = First-Line
  Ask "scroll down"
  Start-Sleep -Milliseconds 500; (Shot "09-$m").Dispose()
  $null = Until "the request ends" 30 { $t = Tasks; $t.Count -ge 1 -and $t[0].state -in "done", "stopped" }
  Start-Sleep 1
  $t = Tasks; if ($t.Count) { Write-Host ("$($t[0].state): " + (@($t[0].steps | ForEach-Object { "$($_.text) [$($_.status)]" }) -join ', ') + " / " + (@($t[0].notes) -join " | ")) }
  $to = First-Line
  Check ($to -gt $from) "Notepad really scrolled (first line $from -> $to)"
  (Shot "09-$m-after").Dispose()
  Stop-App
  Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
}

Write-Host "`n== Opening things: nothing open, two apps in one task, in the background"
function Steps { $t = Tasks; if ($t.Count) { Write-Host ("$($t[0].state): " + (@($t[0].steps | ForEach-Object { "$($_.text) [$($_.status)]" }) -join ', ') + " / " + (@($t[0].notes) -join " | ")) } }
function Note-Text {
  if (-not (Note-Window)) { return "" }
  $e = [U.F]::FindWindowExW((Note-Window).MainWindowHandle, 0, "Edit", $null)
  $b = New-Object System.Text.StringBuilder 512; [U.F]::SendMessageW($e, 0xD, 512, $b) | Out-Null; return "$b"
}
function Folders { @((New-Object -ComObject Shell.Application).Windows() | Where-Object { $_.LocationURL }) }
$script = Join-Path $env:TEMP "airborne-script.txt"
'open "Downloads"', '---', 'note "seen"', 'open "Notepad"', '---', 'wait 600', '---', 'type "hello from the second app"', '---', 'done "both apps used"' | Set-Content $script -Encoding ascii
$env:AIRBORNE_FAKE_SCRIPT_FILE = $script
Folders | ForEach-Object { $_.Quit() }
Start-App (@{ onboarded = $true; accepted = @(); let_model_see = $true; mode = "background" })
$null = Until "the panel opens" 30 { Seen "Airborne" }
Start-Sleep 3
Ask "note what is in my downloads"
$null = Until "the two-app task ends as done" 60 { $t = Tasks; $t.Count -ge 1 -and $t[0].state -eq "done" }
Steps; (Shot "13-two-apps").Dispose()
Check (@(Folders | Where-Object { $_.LocationURL -like "*Downloads*" }).Count -gt 0) "the Downloads folder really opened"
$text = Note-Text
Check ($text -eq "hello from the second app") "Notepad opened and got the text ('$text')"
Check ((Note-Window) -and [U.F]::GetForegroundWindow() -ne (Note-Window).MainWindowHandle) "Notepad stayed in the background"
Stop-App
Remove-Item Env:AIRBORNE_FAKE_SCRIPT_FILE
Folders | ForEach-Object { $_.Quit() }
Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force

Write-Host "`n== Opening things: Drive brings them forward"
Start-App (@{ onboarded = $true; accepted = @(); let_model_see = $true; mode = "drive"; drive_consent = $true })
$null = Until "the panel opens" 30 { Seen "Airborne" }
Start-Sleep 3
$n = 0
foreach ($what in "open notepad", "open my downloads folder", "open notepad", "open zzqqx") {
  $n++; Ask $what; Start-Sleep -Milliseconds 150; (Shot "14-ask-$n").Dispose()
  $null = Until "'$what' ends" 40 { $t = Tasks; $t.Count -ge $n -and $t[0].state -in "done", "stopped" }
  Steps; Start-Sleep -Milliseconds 700; (Shot "14-open-$n").Dispose()
  if ($what -eq "open notepad") { Check ((Note-Window) -and [U.F]::GetForegroundWindow() -eq (Note-Window).MainWindowHandle) "Notepad is in front" }
}
Check (@(Get-Process notepad -ErrorAction SilentlyContinue).Count -eq 1) "an open Notepad is used, not started twice"
Check (@(Folders | Where-Object { $_.LocationURL -like "*Downloads*" }).Count -gt 0) "the Downloads folder opened"
$t = Tasks
Check ($t[0].state -eq "stopped" -and $t[0].steps[0].status -eq "failed" -and "$($t[0].notes)" -match "no app or folder") "an app that is not there is said to be missing"
Stop-App
Folders | ForEach-Object { $_.Quit() }
Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force

Write-Host "`n== Another agent (MCP) and the new settings"
Start-App (@{ onboarded = $true; accepted = @(); let_model_see = $true; mode = "drive"; drive_consent = $true; agents = $true; live = $false })
$null = Until "the panel opens" 30 { Seen "Airborne" }
Start-Sleep 5
$py = @(Get-CimInstance Win32_Process -Filter "ParentProcessId=$($App.Id)" | Where-Object { $_.Name -like "python*" })[0].ExecutablePath
$entry = Join-Path $env:TEMP "airborne-mcp.json"
@{ mcpServers = @{ airborne = @{ command = $py; args = @("-I", "-B", "-m", "airborne.cli", "mcp"); env = @{ AIRBORNE_MCP_APP_ONLY = "1" } } } } | ConvertTo-Json -Depth 6 | Set-Content $entry -Encoding ascii
$said = & $py "$PSScriptRoot\mcp_client.py" $entry "open notepad" 2>&1; $code = $LASTEXITCODE
$said | ForEach-Object { Write-Host "  $_" }
Check ($code -eq 0) "another agent opened Notepad through Airborne and heard it was done"
Check ("$said" -match "does not hand out the screen") "it did not get the screen"
Check ([bool](Note-Window)) "Notepad is open"
# Notepad was just started for the other agent and comes to the front a
# moment later, which closes the panel: a click on Settings before that is
# lost with it. So open the panel and click again until Settings is there.
$clicked = $false
for ($i = 1; $i -le 5 -and -not (Seen "Airborne Settings"); $i++) {
  Panel
  $clicked = Button "Airborne" "Settings"
  for ($w = 0; $w -lt 30 -and -not (Seen "Airborne Settings"); $w++) { Start-Sleep -Milliseconds 100 }
  if ($i -gt 1) { Write-Host "      Settings was clicked $i times" }
}
if ($clicked) {
  $null = Until "Settings opens" 15 { Seen "Airborne Settings" }
  foreach ($p in "Agents", "Privacy", "Voice", "Safety", "About") { $null = Button "Airborne Settings" $p; Start-Sleep -Milliseconds 700; (Shot "15-settings-$p").Dispose() }
  $null = Button "Airborne Settings" "Copy"; Start-Sleep -Milliseconds 500
  $clip = [System.Windows.Forms.Clipboard]::GetText()
  Check ($clip -match "^Airborne report" -and $clip -match "Windows 1[01] .*\(\d+\)") "the report is on the clipboard: $($clip -replace "\s+", " ")"
}
Stop-App
$said = & $py "$PSScriptRoot\mcp_client.py" $entry "open notepad" 2>&1
Check ("$said" -match "Airborne is not open") "a closed Airborne says so"
Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
$n = & $py -I -B -m airborne.cli notes --json add -- notepad "Sign with Best, Sam" | Select-Object -Last 1
Check ($n -match '"ok": true' -and $n -match "Best, Sam") "the brain keeps a note for one app"
$null = & $py -I -B -m airborne.cli notes --json remove -- notepad

Write-Host "`n== Guide, a wrong key and a missing microphone"
Start-Process notepad; Start-Sleep 2
Start-App (@{ onboarded = $true; accepted = @(); let_model_see = $true; mode = "guide" })
$null = Until "the panel opens" 30 { Seen "Airborne" }
Start-Sleep 3; Ask "show me the search field"
Start-Sleep -Milliseconds 1200; (Shot "10-guide").Dispose()
$null = Until "Guide ends" 40 { $t = Tasks; $t.Count -ge 1 -and $t[0].state -in "done", "stopped" }
Panel
$null = Button "Airborne" "Settings"
$null = Until "Settings opens" 15 { Seen "Airborne Settings" }
$null = Button "Airborne Settings" "Voice"; Start-Sleep -Milliseconds 500
$null = Button "Airborne Settings" "Test"; Start-Sleep 5
Check (-not $App.HasExited) "a missing microphone does no harm"
(Shot "11-voice").Dispose()
Stop-App
Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force

Write-Host "`n== Hidden from pictures of the screen"
$before = Shot "07-before"
Start-App (@{ onboarded = $true; accepted = @(); let_model_see = $false; mode = "dry-run" })
$null = Until "the panel opens" 30 { Seen "Airborne" }
Start-Sleep 3
$p = Shot "07-hidden"
$a = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
$differs = 0; $points = 0
for ($x = $a.Right - 360; $x -lt $a.Right - 20; $x += 4) { for ($y = $a.Bottom - 380; $y -lt $a.Bottom - 20; $y += 4) {
  $points++; $c = $p.GetPixel($x, $y); $d = $before.GetPixel($x, $y)
  if ([Math]::Abs($c.R - $d.R) + [Math]::Abs($c.G - $d.G) + [Math]::Abs($c.B - $d.B) -gt 40) { $differs++ } } }
$p.Dispose(); $before.Dispose()
Check ($differs -lt $points / 100) "the panel is not in a picture of the screen ($differs of $points points differ)"
Stop-App

Write-Host "`n== Glass, light and dark"
$look = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"
Set-ItemProperty $look EnableTransparency 1 -Type DWord
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
foreach ($dark in 0, 1) {
  $n = if ($dark) { "dark" } else { "light" }
  Set-ItemProperty $look AppsUseLightTheme (1 - $dark) -Type DWord
  Start-App (@{ onboarded = $true; accepted = @(); let_model_see = $true; mode = "dry-run" })
  $null = Until "the panel opens ($n)" 30 { Seen "Airborne" }
  Start-Sleep 3
  Ask "search for Jev"; Start-Sleep -Milliseconds 1500
  (Shot "12-panel-$n").Dispose()
  $null = Button "Airborne" "Settings"
  $null = Until "Settings opens" 15 { Seen "Airborne Settings" }
  Start-Sleep 2; (Shot "12-settings-$n").Dispose()
  $c = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::ControlTypeProperty), ([System.Windows.Automation.ControlType]::Text)
  $text = @([System.Windows.Automation.AutomationElement]::FromHandle([W]::FindWindowW("AirborneWindow", "Airborne Settings")).FindAll([System.Windows.Automation.TreeScope]::Descendants, $c) | ForEach-Object { $_.Current.Name }) -join " "
  Check ($text -match "shows softly through") "Windows accepted the glass ($n)"
  Stop-App
}
Set-ItemProperty $look AppsUseLightTheme 1 -Type DWord

Write-Host "`n== First start"
Start-App (@{ let_model_see = $true })
$null = Until "setup opens" 30 { Seen "Welcome to Airborne" }
Start-Sleep 2; (Shot "08-setup").Dispose()
function Card($start) {
  $h = [W]::FindWindowW("AirborneWindow", "Welcome to Airborne")
  $c = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::ControlTypeProperty), ([System.Windows.Automation.ControlType]::Button)
  for ($i = 0; $i -lt 50; $i++) {
    $e = @([System.Windows.Automation.AutomationElement]::FromHandle($h).FindAll([System.Windows.Automation.TreeScope]::Descendants, $c)) | Where-Object { $_.Current.Name -like "$start*" } | Select-Object -First 1
    if ($e) { $r = $e.Current.BoundingRectangle; if ($r.Width -gt 50) { return $r } }
    Start-Sleep -Milliseconds 100
  }
  throw "no card $start"
}
function Provider { try { (Get-Content "$Data\settings.json" -Raw | ConvertFrom-Json).provider } catch { "" } }
$cards = @{ Gemini = Card "Gemini"; Demo = Card "Demo"; Local = Card "Local" }
$missed = 0
foreach ($n in 1..6) { foreach ($name in "Gemini", "Demo", "Local") {
  $r = $cards[$name]; [W]::Click([int]($r.X + $r.Width * 0.8), [int]($r.Y + $r.Height / 2))
  $t = Get-Date; while ((Provider) -ne $name -and ((Get-Date) - $t).TotalSeconds -lt 3) { Start-Sleep -Milliseconds 20 }
  if ((Provider) -ne $name) { $missed++; Write-Host "click $n on $name was missed" }
} }
Check ($missed -eq 0) "18 of 18 mouse clicks counted"
$r = $cards["Gemini"]; [W]::Click([int]($r.X + $r.Width * 0.8), [int]($r.Y + $r.Height / 2)); Start-Sleep 1
(Shot "08-setup-gemini").Dispose()
$h = [W]::FindWindowW("AirborneWindow", "Welcome to Airborne")
$e = $null
$c = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::ControlTypeProperty), ([System.Windows.Automation.ControlType]::Edit)
for ($i = 0; $i -lt 30 -and -not $e; $i++) {
  $all = @([System.Windows.Automation.AutomationElement]::FromHandle($h).FindAll([System.Windows.Automation.TreeScope]::Descendants, $c))
  $e = $all | Where-Object { $_.Current.Name -like "*Gemini key*" } | Select-Object -First 1
  Start-Sleep -Milliseconds 200
}
if (-not $e) { Write-Host "fields: $(@($all | ForEach-Object { $_.Current.Name }) -join ' | ')" }
if ($e) {
  $e.SetFocus(); Start-Sleep -Milliseconds 300
  [System.Windows.Forms.SendKeys]::SendWait("not-a-real-key-0000{ENTER}"); Start-Sleep 6
  (Shot "08-setup-key").Dispose()
  $c = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::ControlTypeProperty), ([System.Windows.Automation.ControlType]::Text)
  $text = @([System.Windows.Automation.AutomationElement]::FromHandle($h).FindAll([System.Windows.Automation.TreeScope]::Descendants, $c) | ForEach-Object { $_.Current.Name }) -join " "
  Check ($text -match "refused that key") "a wrong key is refused by Google and not saved"
  Check (-not (cmdkey /list | Select-String "Airborne/")) "nothing is in Credential Manager"
} else { Check $false "the key field" }
Check (-not (@(Get-CimInstance Win32_Process -Filter "ParentProcessId=$($App.Id)" | Where-Object { $_.Name -like "python*" }).Count)) "no brain runs before setup is done"
Stop-App
if ($Bad.Count) { throw "$($Bad.Count) checks failed: $($Bad -join '; ')" }
Write-Host "`nAll checks passed."
