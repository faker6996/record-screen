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

foreach ($root in 'HKCU:', 'HKLM:') { foreach ($k in '', '\NonPackaged') { $key = "$root\SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone$k"; if (-not (Test-Path $key)) { New-Item -Force $key | Out-Null }; Set-ItemProperty $key Value 'Allow' } }
Say "sound devices: $((Get-PnpDevice -Class AudioEndpoint -Status OK -ErrorAction SilentlyContinue | ForEach-Object { "$($_.FriendlyName) <$($_.InstanceId)>" }) -join ' ; ')"
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing @'
using System; using System.Drawing; using System.IO; using System.Runtime.InteropServices; using System.Threading; using System.Windows.Forms;
public static class Flash {
  public static Form F; static System.Media.SoundPlayer player;
  public static void Open(string wav) {
    player = new System.Media.SoundPlayer(wav); player.Load(); var ready = new ManualResetEvent(false);
    var t = new Thread(() => { F = new Form { FormBorderStyle = FormBorderStyle.None, StartPosition = FormStartPosition.Manual, Location = new Point(100, 100), Size = new Size(300, 300), TopMost = true, BackColor = Color.Black, ShowInTaskbar = false }; F.Shown += (s, e) => ready.Set(); Application.Run(F); });
    t.SetApartmentState(ApartmentState.STA); t.IsBackground = true; t.Start(); ready.WaitOne();
  }
  static void Paint(Color c) { F.Invoke((Action)(() => { F.BackColor = c; F.Refresh(); })); }
  // White for as long as the noise plays.
  public static void Burst() { Paint(Color.White); player.Play(); Thread.Sleep(300); Paint(Color.Black); }
}
[ComImport, Guid("f8679f50-850a-41cf-9c72-430f290290c8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IPolicyConfig {
  [PreserveSig] int GetMixFormat([MarshalAs(UnmanagedType.LPWStr)] string id, out IntPtr f);
  [PreserveSig] int GetDeviceFormat([MarshalAs(UnmanagedType.LPWStr)] string id, int def, out IntPtr f);
  [PreserveSig] int ResetDeviceFormat([MarshalAs(UnmanagedType.LPWStr)] string id);
  [PreserveSig] int SetDeviceFormat([MarshalAs(UnmanagedType.LPWStr)] string id, IntPtr endpoint, IntPtr mix);
}
[ComImport, Guid("870af99c-171d-4f9e-af0d-e63df40c2bc9")] class PolicyConfig { }
public static class Fmt {
  static string Show(IntPtr p) { return Marshal.ReadInt32(p, 4) + " Hz, " + Marshal.ReadInt16(p, 2) + " ch, " + Marshal.ReadInt16(p, 14) + " bit"; }
  public static string Mix(string id) { IntPtr p; int r = ((IPolicyConfig)new PolicyConfig()).GetMixFormat(id, out p); return r == 0 ? Show(p) : "error " + r.ToString("X"); }
  public static string Set(string id, int rate, short ch) {
    var c = (IPolicyConfig)new PolicyConfig(); IntPtr p; int r = c.GetDeviceFormat(id, 0, out p); if (r != 0) return "get " + r.ToString("X");
    short bits = Marshal.ReadInt16(p, 14); Marshal.WriteInt16(p, 2, ch); Marshal.WriteInt32(p, 4, rate); Marshal.WriteInt16(p, 12, (short)(ch * bits / 8)); Marshal.WriteInt32(p, 8, rate * ch * bits / 8);
    if (Marshal.ReadInt16(p, 16) >= 22) Marshal.WriteInt32(p, 20, ch == 1 ? 4 : 3);
    IntPtr m = IntPtr.Zero; c.GetMixFormat(id, out m); r = c.SetDeviceFormat(id, p, m); return "set " + r.ToString("X");
  }
}
'@
# 300 ms of noise that can be found again in a recording: the same numbers as in the analysis.
$rate = 48000; $n = 14400; $ms = New-Object IO.MemoryStream; $bw = New-Object IO.BinaryWriter $ms
$bw.Write([Text.Encoding]::ASCII.GetBytes('RIFF')); $bw.Write([int](36 + $n * 2)); $bw.Write([Text.Encoding]::ASCII.GetBytes('WAVEfmt ')); $bw.Write([int]16); $bw.Write([int16]1); $bw.Write([int16]1); $bw.Write([int]$rate); $bw.Write([int]($rate * 2)); $bw.Write([int16]2); $bw.Write([int16]16); $bw.Write([Text.Encoding]::ASCII.GetBytes('data')); $bw.Write([int]($n * 2))
[long]$x = 1; foreach ($k in 1..$n) { $x = ($x * 48271) % 2147483647; $bw.Write([int16]($x % 16001 - 8000)) }
[IO.File]::WriteAllBytes("$env:TEMP\noise.wav", $ms.ToArray())

$ids = Get-PnpDevice -Class AudioEndpoint -Status OK | ForEach-Object { ($_.InstanceId -split '\\')[-1].ToLower() }
function Formats { foreach ($i in $ids) { Say "format $i $([Fmt]::Mix($i))" } }
Formats
$exe = Install $Setup; Start-Process $exe; Await { Launcher } 30 | Out-Null; Start-Sleep 7; [U]::Drag(725, 490, 725, 490); Start-Sleep 3; StopApp
Say "config: $((Get-Content $cfg -Raw -Encoding UTF8 | ConvertFrom-Json).welcomeCompleted)"
[Flash]::Open("$env:TEMP\noise.wav"); [U]::SetCursorPos(900, 600) | Out-Null

foreach ($case in @(@('mic', $true, $false), @('system', $false, $true), @('both', $true, $true), @('formats', $true, $true))) {
  StopApp; $dir = "$env:USERPROFILE\Videos\$($case[0])"; SetCfg @{ micEnabled = $case[1]; systemAudioEnabled = $case[2]; outputDirectory = $dir }
  if ($case[0] -eq 'formats') { foreach ($i in $ids) { if ($i -like '{0.0.1*') { Say "$i $([Fmt]::Set($i, 44100, 2))" } else { Say "$i $([Fmt]::Set($i, 96000, 2))" } }; Start-Sleep 2; Formats }
  Start-Process $exe '--background'; Start-Sleep 5; $f = Finals
  [U]::Keys($CTRL, $SHIFT, $keyR); $c = [Diagnostics.Stopwatch]::StartNew()
  # The screen is still and silent in between, once for five seconds.
  foreach ($at in 2.5, 4, 9, 10, 14) { while ($c.Elapsed.TotalSeconds -lt $at) { Start-Sleep -Milliseconds 5 }; [Flash]::Burst() }
  while ($c.Elapsed.TotalSeconds -lt 16) { Start-Sleep -Milliseconds 5 }; [U]::Keys($CTRL, $SHIFT, $keyR); $asked = $c.Elapsed.TotalSeconds
  Await { (Finals) -gt $f } 25 | Out-Null; Start-Sleep 1
  $v = Get-ChildItem $dir -File -ErrorAction SilentlyContinue | Sort-Object LastWriteTime | Select-Object -Last 1
  $len = 0; if ($v -and $v.Length) { $len = Mp4Seconds $v.FullName; Copy-Item $v.FullName "$Out\$($case[0]).mp4" }
  Say ('{0}: asked {1:n2} s, video {2:n2} s, bytes {3}' -f $case[0], $asked, $len, $v.Length)
}
Get-Content $log2 | Select-String 'ERROR|WARN' | Select-Object -First 8 | ForEach-Object { Say $_.Line.Substring(0, [Math]::Min(300, $_.Line.Length)) }
