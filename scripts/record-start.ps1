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

Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing @'
using System; using System.Diagnostics; using System.Drawing; using System.Runtime.InteropServices; using System.Text; using System.Threading; using System.Windows.Forms;
// Shows the milliseconds since the start as 17 black or white squares, the lowest bit on the left. The last one is always white.
public class Clock : Form {
  public static Stopwatch W = Stopwatch.StartNew(); static Clock c;
  Clock() { FormBorderStyle = FormBorderStyle.None; StartPosition = FormStartPosition.Manual; Location = new Point(100, 300); Size = new Size(18 * 40, 40); TopMost = true; ShowInTaskbar = false; DoubleBuffered = true; BackColor = Color.Black;
    var t = new System.Windows.Forms.Timer { Interval = 10 }; t.Tick += (s, e) => Refresh(); t.Start(); }
  protected override void OnPaint(PaintEventArgs e) { long ms = W.ElapsedMilliseconds; for (int i = 0; i < 18; i++) e.Graphics.FillRectangle(i == 17 || (ms >> i & 1) == 1 ? Brushes.White : Brushes.Black, i * 40, 0, 40, 40); }
  public static void Open() { var ready = new ManualResetEvent(false); var t = new Thread(() => { c = new Clock(); c.Shown += (s, e) => ready.Set(); Application.Run(c); }); t.SetApartmentState(ApartmentState.STA); t.IsBackground = true; t.Start(); ready.WaitOne(); }
  [DllImport("user32.dll")] static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  // Returns the time at which the last key went down.
  public static long Press() { keybd_event(0x11, 0, 0, UIntPtr.Zero); Thread.Sleep(30); keybd_event(0x10, 0, 0, UIntPtr.Zero); Thread.Sleep(30); long t = W.ElapsedMilliseconds; keybd_event(0x52, 0, 0, UIntPtr.Zero); Thread.Sleep(30); keybd_event(0x52, 0, 2, UIntPtr.Zero); keybd_event(0x10, 0, 2, UIntPtr.Zero); keybd_event(0x11, 0, 2, UIntPtr.Zero); return t; }
  public static long Hud(long limit) { while (W.ElapsedMilliseconds < limit) { var h = FindWindow(null, "Record Screen HUD"); if (h != IntPtr.Zero && IsWindowVisible(h)) return W.ElapsedMilliseconds; Thread.Sleep(3); } return -1; }
}
'@
$exe = Install $Setup; Start-Process $exe; Await { Launcher } 30 | Out-Null; Start-Sleep 7; [U]::Drag(725, 490, 725, 490); Start-Sleep 3; StopApp
Say "config: $((Get-Content $cfg -Raw -Encoding UTF8 | ConvertFrom-Json).welcomeCompleted)"
[Clock]::Open(); [U]::SetCursorPos(900, 600) | Out-Null
foreach ($i in 1..6) {
  StopApp; $dir = "$env:USERPROFILE\Videos\start$i"; SetCfg @{ micEnabled = [bool]($i % 2); outputDirectory = $dir }; Start-Process $exe '--background'; Start-Sleep 7; $f = Finals
  $p = [Clock]::Press(); $h = [Clock]::Hud($p + 5000); while ([Clock]::W.ElapsedMilliseconds -lt $p + 4000) { Start-Sleep -Milliseconds 5 }; $s = [Clock]::Press()
  Await { (Finals) -gt $f } 20 | Out-Null; Start-Sleep -Milliseconds 500
  $v = Get-ChildItem $dir -File -ErrorAction SilentlyContinue | Select-Object -Last 1; if ($v) { Copy-Item $v.FullName "$Out\start-$i.mp4" }
  $r = (Get-Content $log2 -Encoding UTF8 | Select-String 'controller_ready_ms=(\d+)' | Select-Object -Last 1).Matches.Groups[1].Value
  Say "start $i press $p hud $h stop $s ready_ms $r"
}
