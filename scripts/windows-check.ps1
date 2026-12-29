# Drives the installed app on a real Windows desktop and records what happens.
# Exits with 1 when a check fails. -Released also runs an older setup file first, for comparison.
# usage: windows-check.ps1 -Setup new-setup.exe -Out folder [-Released old-setup.exe] [-Repeat 6]
param([string]$Setup, [string]$Released, [string]$Out, [int]$Repeat = 6)
$began = Get-Date
$ErrorActionPreference = 'Continue'
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Drawing @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public static class U {
  delegate bool EnumProc(IntPtr h, IntPtr l);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc p, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfo(uint a, uint b, string c, uint d);
  public class W { public IntPtr H; public uint Pid; public string Title, Class; public RECT R; }
  public static W Info(IntPtr h) {
    var t = new StringBuilder(300); var c = new StringBuilder(300); var w = new W { H = h };
    GetWindowText(h, t, 300); GetClassName(h, c, 300); GetWindowRect(h, out w.R); GetWindowThreadProcessId(h, out w.Pid);
    w.Title = t.ToString(); w.Class = c.ToString(); return w;
  }
  public static List<W> Windows() {
    var l = new List<W>(); EnumWindows((h, x) => { if (IsWindowVisible(h)) l.Add(Info(h)); return true; }, IntPtr.Zero); return l;
  }
  public static void Keys(params byte[] k) {
    foreach (var b in k) { keybd_event(b, 0, 0, UIntPtr.Zero); Thread.Sleep(30); }
    for (int i = k.Length - 1; i >= 0; i--) { keybd_event(k[i], 0, 2, UIntPtr.Zero); Thread.Sleep(20); }
  }
  public static void Drag(int a, int b, int c, int d) {
    SetCursorPos(a, b); Thread.Sleep(150); mouse_event(2, 0, 0, 0, UIntPtr.Zero); Thread.Sleep(80);
    for (int i = 1; i <= 12; i++) { SetCursorPos(a + (c - a) * i / 12, b + (d - b) * i / 12); Thread.Sleep(25); }
    Thread.Sleep(100); mouse_event(4, 0, 0, 0, UIntPtr.Zero);
  }
  // Consoles that open even for a moment.
  static bool on; static Thread th; static Dictionary<IntPtr, string> seen; static HashSet<IntPtr> old;
  static bool IsConsole(W w) { return w.Class == "ConsoleWindowClass" || w.Class == "CASCADIA_HOSTING_WINDOW_CLASS"; }
  public static void WatchConsoles() {
    seen = new Dictionary<IntPtr, string>(); old = new HashSet<IntPtr>(); foreach (var w in Windows()) if (IsConsole(w)) old.Add(w.H);
    on = true; th = new Thread(() => { while (on) { foreach (var w in Windows()) if (IsConsole(w) && !old.Contains(w.H) && !seen.ContainsKey(w.H)) seen[w.H] = w.Title; Thread.Sleep(5); } }); th.Start();
  }
  public static string[] StopWatching() { on = false; th.Join(); return new List<string>(seen.Values).ToArray(); }
}
'@
[U]::SetProcessDPIAware() | Out-Null
$CTRL = 0x11; $SHIFT = 0x10; $ESC = 0x1B; $ENTER = 0x0D; $keyC = 0x43; $keyS = 0x53; $keyR = 0x52; $TWO = 0x32
$log = Join-Path $Out 'results.txt'; '' | Set-Content $log -Encoding UTF8
$clock = [Diagnostics.Stopwatch]::StartNew()
function Say($t) { if ($t -match '^(PASS|FAIL)') { $t = '{0,6:n1}s {1}' -f $clock.Elapsed.TotalSeconds, $t }; Write-Host $t; Add-Content $log $t -Encoding UTF8 }
$script:failed = 0
function Ok($name, $cond, $more = '') { if (-not $cond) { $script:failed++; Write-Host "::error title=Windows check::$name $more" }; Say ("{0} {1} {2}" -f $(if ($cond) { 'PASS' } else { 'FAIL' }), $name, $more) }
$screen = [Windows.Forms.SystemInformation]::VirtualScreen
function Grab { $b = New-Object Drawing.Bitmap $screen.Width, $screen.Height; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($screen.X, $screen.Y, 0, 0, $b.Size); $g.Dispose(); $b }
function Snap($n) { try { $b = Grab; $b.Save((Join-Path $Out "$n.png")); $b.Dispose() } catch { Say "snap $n failed: $_" } }
function Await($f, $sec = 12) { $t = Get-Date; while (((Get-Date) - $t).TotalSeconds -lt $sec) { $v = & $f; if ($v) { return $v }; Start-Sleep -Milliseconds 100 } }
function Ours { [U]::Windows() | Where-Object { $_.Title -like 'Record Screen*' } }
function Launcher { [U]::Windows() | Where-Object { $_.Title -eq 'Record Screen' -and $_.Class -ne 'ConsoleWindowClass' } }
function Overlay { [U]::Windows() | Where-Object { $_.Title -eq 'Record Screen Screenshot' } }
function Titles { (([U]::Windows() | Where-Object Title | ForEach-Object { "$($_.Title)[$($_.Class)] $($_.R.L),$($_.R.T),$($_.R.R),$($_.R.B)" }) -join ' ; ') }
function StopApp { Get-Process record-screen-desktop -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2 }
# Other programs on the machine use WebView2 as well.
function WebProcs { Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object CommandLine -like '*recordscreen*' }
function AppLog { $p = "$env:APPDATA\record-screen\runtime.log"; if (Test-Path $p) { Get-Content $p -Encoding UTF8 } }
$cfg = "$env:APPDATA\record-screen\settings.json"
function SetCfg($h) { $j = Get-Content $cfg -Raw -Encoding UTF8 | ConvertFrom-Json; foreach ($k in $h.Keys) { $j.$k = $h[$k] }; [IO.File]::WriteAllText($cfg, ($j | ConvertTo-Json)) }
function Install($file) {
  Start-Process $file '/S' -Wait; Start-Sleep 1
  Get-ChildItem "$env:LOCALAPPDATA\Record Screen\record-screen-desktop.exe" -ErrorAction SilentlyContinue | Select-Object -First 1 -Expand FullName
}
# The length of a video in seconds, read from its header.
function Mp4Seconds($file) {
  $b = [IO.File]::ReadAllBytes($file); $i = [Text.Encoding]::GetEncoding(28591).GetString($b).LastIndexOf('mvhd', [StringComparison]::Ordinal); if ($i -lt 0) { return 0 }
  $num = { param($at) $v = [uint64]0; foreach ($k in 0..3) { $v = $v * 256 + $b[$at + $k] }; $v }
  (& $num ($i + 20)) / (& $num ($i + 16))
}
function Mp4Size($file) {
  $b = [IO.File]::ReadAllBytes($file); $i = [Text.Encoding]::GetEncoding(28591).GetString($b).IndexOf('tkhd', [StringComparison]::Ordinal); if ($i -lt 0) { return '' }
  "$($b[$i + 80] * 256 + $b[$i + 81])x$($b[$i + 84] * 256 + $b[$i + 85])"
}
function Section($t) { Say "`n== $t" }

# A detailed wallpaper makes wrong pixels visible.
$wall = New-Object Drawing.Bitmap $screen.Width, $screen.Height; $g = [Drawing.Graphics]::FromImage($wall); $rnd = New-Object Random 1
for ($x = 0; $x -lt $screen.Width; $x += 16) { for ($y = 0; $y -lt $screen.Height; $y += 16) { $br = New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb($rnd.Next(256), $rnd.Next(256), $rnd.Next(256))); $g.FillRectangle($br, $x, $y, 16, 16); $br.Dispose() } }
$g.Dispose(); $wall.Save("$env:TEMP\wall.bmp", [Drawing.Imaging.ImageFormat]::Bmp); [U]::SystemParametersInfo(20, 0, "$env:TEMP\wall.bmp", 3) | Out-Null
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 2
Say "Windows $([Environment]::OSVersion.Version), screen $($screen.Width)x$($screen.Height)"; Snap '00-desktop'; Say (Titles)

if ($Released) {
  Section 'Control: the released version'
  $exe = Install $Released
  [U]::WatchConsoles(); if ($exe) { Start-Process $exe }; Start-Sleep 9; $seen = [U]::StopWatching()
  Say "released version opened $(@($seen).Count) console window(s): $($seen -join ' | ')"; Snap '01-released'
  StopApp; Remove-Item -Recurse -Force "$env:APPDATA\record-screen" -ErrorAction SilentlyContinue
  Remove-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' RecordScreenDesktop -ErrorAction SilentlyContinue
}

Section 'First start'
$exe = Install $Setup; Ok 'installs' ([bool]$exe) $exe
[U]::WatchConsoles(); $p = Start-Process $exe -PassThru
Ok 'launcher opens' ([bool](Await { Launcher } 20)); Start-Sleep 7; $seen = [U]::StopWatching()
Ok 'no console window' (@($seen).Count -eq 0) ($seen -join ' | '); Snap '02-first-start'; Say (Titles); Say "web processes with the launcher open: $(@(WebProcs).Count)"
# A window started by a script does not get the focus, so press Save with the mouse.
[U]::Drag(725, 490, 725, 490); Start-Sleep 4; Snap '03-after-save'
$j = Get-Content $cfg -Raw -Encoding UTF8 | ConvertFrom-Json
Ok 'dialog saved' ($j.welcomeCompleted -and $j.launchOnLogin)
$run = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run').RecordScreenDesktop
Ok 'starts at login' ($run -like '*record-screen-desktop.exe" --background') $run

Section 'Background start, as at login'
StopApp
[U]::WatchConsoles(); $q = $run.LastIndexOf('"'); Start-Process $run.Substring(1, $q - 1) $run.Substring($q + 2); Start-Sleep 8; $seen = [U]::StopWatching()
Ok 'no console window' (@($seen).Count -eq 0) ($seen -join ' | ')
Ok 'no web processes in the background' (@(WebProcs).Count -eq 0) ("app uses {0:n0} MB" -f ((Get-Process record-screen-desktop -ErrorAction SilentlyContinue | Measure-Object WorkingSet64 -Sum).Sum / 1MB))
Ok 'no app window' (-not (Ours)); Ok 'running' ([bool](Get-Process record-screen-desktop -ErrorAction SilentlyContinue)); Snap '04-background'

Section 'Screenshot with Ctrl+Shift+2'
[U]::SetCursorPos(20, 20) | Out-Null; $before = Grab
$t = Get-Date; [U]::Keys($CTRL, $SHIFT, $TWO); $o = Await { Overlay } 15
Ok 'overlay opens' ([bool]$o) ("{0:n0} ms" -f ((Get-Date) - $t).TotalMilliseconds); Start-Sleep 1; Snap '05-overlay'
if ($o) { $r1 = @($o)[0].R; Ok 'overlay covers the screen' ($r1.L -le 0 -and $r1.T -le 0 -and $r1.R -ge $screen.Width -and $r1.B -ge $screen.Height) "$($r1.L),$($r1.T),$($r1.R),$($r1.B)" }
Ok 'overlay has the focus' ([U]::Info([U]::GetForegroundWindow()).Title -eq 'Record Screen Screenshot') ([U]::Info([U]::GetForegroundWindow()).Title)
[U]::Drag(200, 150, 600, 450); Start-Sleep -Milliseconds 700; Snap '06-region'
# Clearing it from here would make this script the owner of the clipboard, and the app would wait up to five seconds for its answer.
cmd /c 'echo before| clip'; [U]::Keys($CTRL, $keyC); Start-Sleep 2; Ok 'closes after copying' (-not (Overlay))
$img = [Windows.Forms.Clipboard]::GetImage(); Ok 'image on the clipboard' ([bool]$img) $(if ($img) { "$($img.Width)x$($img.Height)" })
if ($img) {
  $img.Save("$Out\07-clipboard.png"); $bad = 0; $n = 0
  for ($x = 8; $x -lt [Math]::Min($img.Width, 400); $x += 16) { for ($y = 8; $y -lt [Math]::Min($img.Height, 300); $y += 16) { $n++; $a = $img.GetPixel($x, $y); $b = $before.GetPixel(200 + $x, 150 + $y); if ([Math]::Abs($a.R - $b.R) + [Math]::Abs($a.G - $b.G) + [Math]::Abs($a.B - $b.B) -gt 6) { $bad++ } } }
  Ok 'pixels match the screen' ($bad -eq 0) "$bad of $n differ"
}
[U]::Keys($CTRL, $SHIFT, $TWO); $o = Await { Overlay } 10; Start-Sleep 1; [U]::Keys($ESC); Start-Sleep 1
Ok 'one Esc closes' ([bool]$o -and -not (Overlay))

Section 'Save, with a Vietnamese folder name'
StopApp
$dir = "$env:USERPROFILE\Pictures\$([char]0x1EA2)nh m$([char]0xE0)n h$([char]0xEC)nh"; New-Item -ItemType Directory -Force $dir | Out-Null
SetCfg @{ screenshotDirectory = $dir }; Start-Process $exe '--background'; Start-Sleep 6; [U]::WatchConsoles()
[U]::Keys($CTRL, $SHIFT, $TWO); Await { Overlay } 15 | Out-Null; Start-Sleep 1; [U]::Drag(200, 150, 600, 450); Start-Sleep -Milliseconds 500
[U]::Keys($CTRL, $keyS); Start-Sleep 2; $files = @(Get-ChildItem $dir -Filter *.png); Ok 'Ctrl+S saves' ($files.Count -eq 1) ($files.FullName -join ' | ')
[U]::Keys($CTRL, $SHIFT, $TWO); Await { Overlay } 15 | Out-Null; Start-Sleep 1; [U]::Drag(200, 150, 600, 450); Start-Sleep -Milliseconds 500
[U]::Keys($CTRL, $SHIFT, $keyS); $d = Await { [U]::Windows() | Where-Object { $_.Title -eq 'Save screenshot as' } } 20; Start-Sleep 2; Snap '08-save-as'
Ok 'save dialog opens' ([bool]$d); Ok 'save dialog has the focus' ([U]::Info([U]::GetForegroundWindow()).Title -eq 'Save screenshot as') ([U]::Info([U]::GetForegroundWindow()).Title)
[U]::Keys($ENTER); Start-Sleep 4; Snap '09-saved'; $files = @(Get-ChildItem $dir -Filter *.png); Ok 'Save as writes to that folder' ($files.Count -eq 2) ($files.Name -join ' | ')
Ok 'editor closes' (-not (Overlay)); $seen = [U]::StopWatching(); Ok 'no console window' (@($seen).Count -eq 0) ($seen -join ' | ')
if (Overlay) { [U]::Keys($ESC); Start-Sleep 1; [U]::Keys($ESC) }

foreach ($mic in $true, $false) {
  Section "Recording, microphone setting $mic (this machine has no sound devices)"
  StopApp; SetCfg @{ micEnabled = $mic; outputDirectory = "$env:USERPROFILE\Videos\rec-$mic" }; Start-Process $exe '--background'; Start-Sleep 7; [U]::WatchConsoles()
  $held = [Diagnostics.Stopwatch]::StartNew(); [U]::Keys($CTRL, $SHIFT, $keyR); $hud = Await { [U]::Windows() | Where-Object { $_.Title -eq 'Record Screen HUD' } } 8; Ok 'controls appear' ([bool]$hud); Start-Sleep 6; Snap "10-recording-$mic"
  # Windows only sends a picture when something changes, so keep the pointer moving until the end.
  foreach ($i in 1..15) { [U]::SetCursorPos(300 + 4 * $i, 300) | Out-Null; Start-Sleep -Milliseconds 40 }
  [U]::Keys($CTRL, $SHIFT, $keyR); $held.Stop(); Start-Sleep 7; Snap "11-recorded-$mic"
  $v = @(Get-ChildItem "$env:USERPROFILE\Videos\rec-$mic" -File -ErrorAction SilentlyContinue); Ok 'video written' ($v.Count -ge 1 -and $v[0].Length -gt 20000) (($v | ForEach-Object { "$($_.Name) $($_.Length)" }) -join ' | ')
  # The app logs how long the first picture took, and its controls say "Preparing" until then. A slow
  # computer may need a while for that, but from then on nothing may be missing.
  $length = if ($v.Count) { Mp4Seconds $v[0].FullName } else { 0 }; $ready = AppLog | Select-String 'controller_ready_ms=(\d+)' | Select-Object -Last 1
  $ready = if ($ready) { [int]$ready.Matches[0].Groups[1].Value / 1000 } else { 0 }; $due = $held.Elapsed.TotalSeconds - $ready
  Ok 'recording starts soon' ($ready -gt 0 -and $ready -lt 3) ("{0:n2} s" -f $ready)
  Ok 'nothing missing after the start' ($due - $length -lt 0.6) ("{0:n2} of {1:n2} s" -f $length, $due)
  if ($v.Count -and $v[0].Length -lt 8MB) { Copy-Item $v[0].FullName "$Out\recording-$mic$($v[0].Extension)" }
  $seen = [U]::StopWatching(); Ok 'no console window' (@($seen).Count -eq 0) ($seen -join ' | ')
}

Section 'Recording a region from the screenshot'
$dir = "$env:USERPROFILE\Videos\rec-region"; StopApp; SetCfg @{ outputDirectory = $dir }; Start-Process $exe '--background'; Start-Sleep 6
[U]::Keys($CTRL, $SHIFT, $TWO); Await { Overlay } 15 | Out-Null; Start-Sleep 1; [U]::Drag(200, 150, 600, 450); Start-Sleep 1; Snap '14-region-selected'
[U]::Keys($CTRL, $SHIFT, $keyR); Start-Sleep 5; Ok 'the frozen screen is gone' (-not (Overlay)); Snap '15-region-recording'; [U]::Keys($CTRL, $SHIFT, $keyR); Start-Sleep 5
$v = @(Get-ChildItem $dir -File -ErrorAction SilentlyContinue); $size = if ($v.Count) { Mp4Size $v[0].FullName }; Ok 'the video has the size of the region' ($size -eq '400x300') $size
if ($v.Count -and $v[0].Length -lt 8MB) { Copy-Item $v[0].FullName "$Out\region$($v[0].Extension)" }
Ok 'the launcher still records the desktop' ((Get-Content $cfg -Raw -Encoding UTF8 | ConvertFrom-Json).captureTargetId -eq 'full-desktop')

Section 'Opening it again'
Start-Process $exe; Ok 'launcher opens, one instance' ([bool](Await { Launcher } 10) -and @(Get-Process record-screen-desktop).Count -eq 1); Start-Sleep 2; Snap '12-again'
[U]::Keys(0x12, 0x73); Start-Sleep 2; Ok 'Alt+F4 hides the launcher, the app stays' (-not (Launcher) -and [bool](Get-Process record-screen-desktop -ErrorAction SilentlyContinue))
Ok 'web processes end after a while' ([bool](Await { -not (WebProcs) } 100)); Ok 'the app still runs' ([bool](Get-Process record-screen-desktop -ErrorAction SilentlyContinue))
Start-Process $exe; Ok 'launcher opens again' ([bool](Await { Launcher } 15)); Start-Sleep 3; Snap '13-reopened'
Section "Starting it $Repeat times each way"
$times = @(foreach ($i in 1..$Repeat) { StopApp; $t = Get-Date; Start-Process $exe; if (Await { Launcher } 20) { [int]((Get-Date) - $t).TotalMilliseconds } else { 'none' }; Start-Sleep 1 })
Ok 'launcher opens every time' ($times -notcontains 'none') "ms: $($times -join ' ')"
$times = @(foreach ($i in 1..$Repeat) { StopApp; Start-Process $exe '--background'; Start-Sleep 4; $t = Get-Date; [U]::Keys($CTRL, $SHIFT, $TWO); if (Await { Overlay } 12) { [int]((Get-Date) - $t).TotalMilliseconds } else { 'none' }; [U]::Keys($ESC); Start-Sleep 1 })
Ok 'overlay opens every time' ($times -notcontains 'none') "ms: $($times -join ' ')"
$crashes = @(Get-WinEvent -FilterHashtable @{ LogName = 'Application'; ProviderName = 'Application Error'; StartTime = $began } -ErrorAction SilentlyContinue | Where-Object { $_.Message -like '*record-screen-desktop*' })
Ok 'the app never crashed' ($crashes.Count -eq 0) (($crashes | ForEach-Object { if ($_.Message -match 'Faulting module name: ([^,]+)') { $Matches[1] } }) -join ' | ')

Section 'Uninstall'
StopApp; $un = Get-ChildItem (Split-Path $exe) -Filter uninstall.exe; Start-Process $un.FullName '/S' -Wait; Start-Sleep 6
Ok 'app removed' (-not (Test-Path $exe)); $left = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run').RecordScreenDesktop; Ok 'login entry removed' (-not $left) $left
Section 'App log'; AppLog | ForEach-Object { Say $_.Substring(0, [Math]::Min(400, $_.Length)) }
Say "`n$script:failed check(s) failed"; if ($script:failed) { exit 1 }
