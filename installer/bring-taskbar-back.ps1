# Brings the normal Windows taskbar back. Needs nothing from the Smooth program, not even that it still exists.
# Changes: ends smooth.exe, shows the taskbar, and gives "hide automatically" back the way it was before Smooth. Nothing is
# deleted except the note in which Smooth writes down that it has hidden the taskbar, and how it was before. With -KeepOff it also stops Smooth from starting at sign-in.
param([switch]$KeepOff, [switch]$Load)
$ErrorActionPreference = 'SilentlyContinue'

Add-Type @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public static class Bar {
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int L, T, R, B; }
    [StructLayout(LayoutKind.Sequential)] public struct Data { public int Size; public IntPtr Wnd; public uint Msg; public uint Edge; public Rect Rc; public IntPtr Param; }
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string cls, string name);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr w, out uint pid);
    [DllImport("user32.dll")] static extern bool ShowWindowAsync(IntPtr w, int how);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr w);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageTimeout(IntPtr w, uint m, IntPtr a, IntPtr b, uint how, uint ms, out IntPtr r);
    [DllImport("shell32.dll")] static extern IntPtr SHAppBarMessage(uint msg, ref Data d);
    public static List<IntPtr> All() {
        var found = new List<IntPtr>();
        foreach (var cls in new[] { "Shell_TrayWnd", "Shell_SecondaryTrayWnd" }) {
            IntPtr w = IntPtr.Zero;
            while ((w = FindWindowEx(IntPtr.Zero, w, cls, null)) != IntPtr.Zero) {
                uint pid; GetWindowThreadProcessId(w, out pid);
                try { if (System.Diagnostics.Process.GetProcessById((int)pid).ProcessName.ToLower() == "explorer") found.Add(w); } catch { }
            }
        }
        return found;
    }
    // Explorer may hang. Asking it something then would hang this script too.
    public static bool Answers(IntPtr w) { IntPtr r; return SendMessageTimeout(w, 0, IntPtr.Zero, IntPtr.Zero, 2, 2000, out r) != IntPtr.Zero; }
    public static void Show(int state) {
        var all = All();
        foreach (var w in all) ShowWindowAsync(w, 8);
        if (state >= 0 && all.Count > 0 && Answers(all[0])) {
            var d = new Data(); d.Size = Marshal.SizeOf(typeof(Data)); d.Wnd = all[0]; d.Param = new IntPtr(state);
            SHAppBarMessage(10, ref d);
        }
        foreach (var w in all) ShowWindowAsync(w, 8);
    }
    public static bool Seen() { var all = All(); return all.Count > 0 && IsWindowVisible(all[0]) && Answers(all[0]); }
}
'@

$note = Join-Path $env:LOCALAPPDATA 'Smooth\taskbar.txt'
# 0 to 3: how it was before Smooth, where 1 is "hide automatically". Without the note and with the taskbar in sight, Smooth has
# not changed it: -1 leaves it alone. Else 2, always shown.
function Get-Before([string]$file, [bool]$seen) {
    if (Test-Path -LiteralPath $file) {
        $t = "$(Get-Content -LiteralPath $file -TotalCount 1)".Trim()
        if ($t -match '^[0-3]$') { return [int]$t }
        return 2
    }
    if ($seen) { -1 } else { 2 }
}
if ($Load) { return }
function Restart-Explorer {
    Get-Process -Name explorer | Stop-Process -Force
    Start-Sleep -Seconds 3
    if (-not (Get-Process -Name explorer)) { Start-Process explorer.exe; Start-Sleep -Seconds 4 }
}

# The guard starts the program again when it is ended, so both go, and once more in case one was just being started.
foreach ($n in 1..3) {
    $running = @(Get-Process -Name smooth)
    if (-not $running.Count) { break }
    $running | Stop-Process -Force
    Start-Sleep -Milliseconds 700
}
if ($KeepOff) {
    Remove-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name 'Smooth'
    'Smooth will not start by itself any more.'
}

if (-not ('Bar' -as [type])) {
    # Windows would not let this script look at the taskbar. A new Explorer shows it by itself.
    Restart-Explorer
    Remove-Item -LiteralPath $note
    'Explorer was started again. If the taskbar is still hidden, restart the laptop: Windows shows it again.'
    return
}

$before = Get-Before $note ([Bar]::Seen())
[Bar]::Show($before)
Start-Sleep -Seconds 1
if (-not [Bar]::Seen()) {
    'The taskbar did not answer. Starting Explorer again...'
    Restart-Explorer
    [Bar]::Show($before)
    Start-Sleep -Seconds 1
}
Remove-Item -LiteralPath $note
if ([Bar]::Seen()) { 'Your normal taskbar is back.' } else { 'It is still hidden. Restart the laptop: Windows shows it again.' }
