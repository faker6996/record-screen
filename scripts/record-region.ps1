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
function Section($t) { Say "`n== $t" }


# The length of a video in seconds, read from its header.
function Mp4Seconds($file) {
  $b = [IO.File]::ReadAllBytes($file); $i = [Text.Encoding]::GetEncoding(28591).GetString($b).LastIndexOf('mvhd', [StringComparison]::Ordinal); if ($i -lt 0) { return 0 }
  $num = { param($at, $n) $v = [uint64]0; foreach ($k in 0..($n - 1)) { $v = $v * 256 + $b[$at + $k] }; $v }
  if ($b[$i + 4] -eq 1) { (& $num ($i + 28) 8) / (& $num ($i + 24) 4) } else { (& $num ($i + 20) 4) / (& $num ($i + 16) 4) }
}
$log2 = "$env:APPDATA\record-screen\runtime.log"
function Finals { @(Select-String -Path $log2 -Pattern 'recording finalized|recording finalize failed|recording startup failed|before any media').Count }
# Records for a few seconds and says how much of that time the video lacks.
function Rec($name, $dir, $sec = 5) {
  $f = Finals; $old = @(Get-ChildItem $dir -File -ErrorAction SilentlyContinue).Count; $clock2 = [Diagnostics.Stopwatch]::StartNew()
  [U]::Keys($CTRL, $SHIFT, $keyR); $t0 = $clock2.ElapsedMilliseconds; Start-Sleep $sec; [U]::Keys($CTRL, $SHIFT, $keyR); $t1 = $clock2.ElapsedMilliseconds
  $ok = Await { (Finals) -gt $f } 25; Start-Sleep -Milliseconds 300
  $v = Get-ChildItem $dir -File -ErrorAction SilentlyContinue | Sort-Object LastWriteTime | Select-Object -Last 1
  $len = if ($v -and $v.Length) { Mp4Seconds $v.FullName } else { 0 }
  Say ("rec {0}: asked {1:n2}s video {2:n2}s missing {3:n2}s bytes {4} finalized {5}" -f $name, (($t1 - $t0) / 1000), $len, (($t1 - $t0) / 1000 - $len), $v.Length, [bool]$ok); $v
}


Add-Type -ReferencedAssemblies System.Drawing @"
using System; using System.Drawing; using System.Drawing.Imaging; using System.Runtime.InteropServices;
public static class D {
  [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
  [DllImport("user32.dll")] public static extern uint GetDpiForSystem();
  [DllImport("user32.dll")] static extern int GetDisplayConfigBufferSizes(uint f, out uint p, out uint m);
  [DllImport("user32.dll")] static extern int QueryDisplayConfig(uint f, ref uint p, byte[] ps, ref uint m, byte[] ms, IntPtr z);
  [DllImport("user32.dll")] static extern int DisplayConfigGetDeviceInfo(byte[] b);
  [DllImport("user32.dll")] static extern int DisplayConfigSetDeviceInfo(byte[] b);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool EnumDisplaySettingsW(string d, int n, byte[] m);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsW(byte[] m, uint f);
  static byte[] Request(int type, int size) {
    uint p, m; GetDisplayConfigBufferSizes(2, out p, out m); var ps = new byte[p * 72]; var ms = new byte[m * 64]; QueryDisplayConfig(2, ref p, ps, ref m, ms, IntPtr.Zero);
    var b = new byte[size]; BitConverter.GetBytes(type).CopyTo(b, 0); BitConverter.GetBytes(size).CopyTo(b, 4); Array.Copy(ps, 0, b, 8, 12); return b;
  }
  public static string Scale(int steps) {
    var g = Request(-3, 32); int r = DisplayConfigGetDeviceInfo(g); int max = BitConverter.ToInt32(g, 28); int min = BitConverter.ToInt32(g, 20);
    var s = Request(-4, 24); int want = Math.Min(min + steps, max); BitConverter.GetBytes(want).CopyTo(s, 20); int w = DisplayConfigSetDeviceInfo(s);
    return "get " + r + " min " + min + " max " + max + " set " + want + " result " + w;
  }
  public static string Mode(int width, int height) {
    var list = ""; for (int i = 0; ; i++) { var m = new byte[220]; m[68] = 220; if (!EnumDisplaySettingsW(null, i, m)) break;
      int w = BitConverter.ToInt32(m, 172), h = BitConverter.ToInt32(m, 176); if (!list.Contains(w + "x" + h)) list += w + "x" + h + " ";
      if (w == width && h == height) return "changed " + ChangeDisplaySettingsW(m, 0); }
    return "not available, only " + list;
  }
  public static int[] Find(Bitmap b, int rgb) {
    var d = b.LockBits(new Rectangle(0, 0, b.Width, b.Height), ImageLockMode.ReadOnly, PixelFormat.Format32bppRgb); var a = new int[b.Width * b.Height]; Marshal.Copy(d.Scan0, a, 0, a.Length); b.UnlockBits(d);
    int l = 99999, t = 99999, r = -1, m = -1, n = 0; for (int i = 0; i < a.Length; i++) if ((a[i] & 0xFFFFFF) == rgb) { int x = i % b.Width, y = i / b.Width; l = Math.Min(l, x); r = Math.Max(r, x); t = Math.Min(t, y); m = Math.Max(m, y); n++; }
    return new[] { (l + r) / 2, (t + m) / 2, n };
  }
}
"@
[D]::SetThreadDpiAwarenessContext([IntPtr](-4)) | Out-Null
$exe = Install $Setup; Start-Process $exe; Await { Launcher } 30 | Out-Null; Start-Sleep 7; [U]::Drag(725, 490, 725, 490); Start-Sleep 3; StopApp; Ok 'settings saved' (Test-Path $cfg)
Say "mode: $([D]::Mode(1920, 1080))"; Start-Sleep 3; Say "scale: $([D]::Scale($Repeat))"; Start-Sleep 3
$screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $probe = [U]::Windows() | Where-Object { $_.Class -eq 'Progman' } | Select-Object -First 1
$screen = New-Object Drawing.Rectangle 0, 0, $probe.R.R, $probe.R.B; Say "screen: $($screen.Width)x$($screen.Height)"
# The colour of every point tells where it is: red grows to the right, green downwards.
$paint = @"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type 'using System; using System.Runtime.InteropServices; public static class T { [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c); }'
[T]::SetThreadDpiAwarenessContext([IntPtr](-4)) | Out-Null
`$w = $($screen.Width); `$h = $($screen.Height); `$b = New-Object Drawing.Bitmap `$w, `$h; `$g = [Drawing.Graphics]::FromImage(`$b)
for (`$y = 0; `$y -lt `$h; `$y += 8) { for (`$x = 0; `$x -lt `$w; `$x += 8) { `$s = New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb([int](255 * `$x / `$w), [int](255 * `$y / `$h), 160)); `$g.FillRectangle(`$s, `$x, `$y, 8, 8); `$s.Dispose() } }
`$f = New-Object Windows.Forms.Form; `$f.FormBorderStyle = 'None'; `$f.StartPosition = 'Manual'; `$f.AutoScaleMode = 'None'; `$f.Text = 'map'; `$f.BackgroundImage = `$b; `$f.BackgroundImageLayout = 'None'; `$f.SetBounds(0, 0, `$w, `$h)
`$p = New-Object Windows.Forms.Panel; `$p.SetBounds(0, 0, 8, 8); `$f.Controls.Add(`$p); `$t = New-Object Windows.Forms.Timer; `$t.Interval = 60; `$t.add_Tick({ `$p.BackColor = if (`$p.BackColor -eq [Drawing.Color]::Black) { [Drawing.Color]::White } else { [Drawing.Color]::Black } }); `$t.Start()
[Windows.Forms.Application]::Run(`$f)
"@
[IO.File]::WriteAllText("$env:TEMP\map.ps1", $paint)
$dir = "$env:USERPROFILE\Videos\region"; SetCfg @{ welcomeCompleted = $true; micEnabled = $false; systemAudioEnabled = $false; outputDirectory = $dir }
Start-Process powershell "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File $env:TEMP\map.ps1"; Await { [U]::Windows() | Where-Object Title -eq 'map' } 40 | Out-Null; Start-Sleep 2; Snap 'map'
$scale = 1000 + 250 * $Repeat
function Keep($name, $v) { if ($v -and $v.Length) { Copy-Item $v.FullName "$Out\$name.mp4" } }
# 1. The region chosen in the launcher, which the app keeps in the settings.
SetCfg @{ captureTargetId = 'region:custom'; regionX = 300; regionY = 200; regionWidth = 400; regionHeight = 300; regionSourceCaptureTargetId = 'full-desktop'; regionSourceOriginX = 0; regionSourceOriginY = 0; regionSourceScaleFactorMilli = $scale }
Start-Process $exe '--background'; Start-Sleep 6; Keep 'launcher-region' (Rec 'launcher-region' $dir 4)
# 2. A region selected in the screenshot, with the button and with the shortcut.
StopApp; SetCfg @{ captureTargetId = 'full-desktop' }; Start-Process $exe '--background'; Start-Sleep 6
[U]::Keys($CTRL, $SHIFT, $TWO); Ok 'overlay opens' ([bool](Await { Overlay } 15)); Start-Sleep 1; [U]::Drag(300, 200, 700, 500); Start-Sleep 1; Snap 'selected'
$b = Grab; $at = [D]::Find($b, 0xD92D33); $b.Dispose(); Say "record button at $($at -join ' ')"
if ($at[2] -gt 200) {
  [U]::Drag($at[0], $at[1], $at[0], $at[1]); Start-Sleep 4; Snap 'recording'; $h = [U]::Windows() | Where-Object Title -eq 'Record Screen HUD' | Select-Object -First 1; Say "controls: $($h.R.R - $h.R.L)x$($h.R.B - $h.R.T) at $($h.R.L),$($h.R.T)"; $f = Finals; [U]::Keys($CTRL, $SHIFT, $keyR); Await { (Finals) -gt $f } 20 | Out-Null; Start-Sleep 1
  Keep 'button' (Get-ChildItem $dir -File | Sort-Object LastWriteTime | Select-Object -Last 1); Start-Sleep 1
  [U]::Keys($CTRL, $SHIFT, $TWO); Await { Overlay } 15 | Out-Null; Start-Sleep 1; [U]::Drag(300, 200, 700, 500); Start-Sleep 1; Keep 'shortcut' (Rec 'shortcut' $dir 4)
}
AppLog | Select-String 'ERROR|recording started' | ForEach-Object { Say $_.Line.Substring(0, [Math]::Min(160, $_.Line.Length)) }
