// Driver for a fresh test profile. Only fixed-format, host-generated diagnostic
// events leave this object. In particular, never save a public page's title.
using System;
using System.Collections.Concurrent;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text.RegularExpressions;

public sealed class TeaWindow : IDisposable {
    readonly ConcurrentQueue<string> events = new ConcurrentQueue<string>();
    public Process Browser { get; }
    public string Trace => string.Join("\n", events);

    public TeaWindow(string exe, string profile, string[] arguments) {
        var info = new ProcessStartInfo(exe) { UseShellExecute = false, RedirectStandardError = true };
        info.Environment["TEATAB_PROFILE_DIR"] = profile;
        info.Environment["TEATAB_DIAGNOSTICS"] = "1";
        foreach (var argument in arguments) info.ArgumentList.Add(argument);
        Browser = new Process { StartInfo = info };
        Browser.ErrorDataReceived += (_,e) => {
            if (e.Data != null && Regex.IsMatch(e.Data, @"^(Tab [0-9]+ [a-z ]+|Mode [A-Za-z ()0-9]+)$"))
                events.Enqueue(e.Data);
        };
        Browser.Start();
        Browser.BeginErrorReadLine();
    }

    [StructLayout(LayoutKind.Sequential)]
    struct Gui {
        public int size, flags;
        public IntPtr active, focus, capture, menu, move, caret;
        public int x, y, right, bottom;
    }
    [DllImport("user32.dll")] static extern bool GetGUIThreadInfo(uint thread, ref Gui gui);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr h, int msg, int w, int l);

    public bool InMenu {
        get {
            var h = Browser.MainWindowHandle;
            if (h == IntPtr.Zero) return false;
            var thread = GetWindowThreadProcessId(h, out uint pid);
            var gui = new Gui { size = Marshal.SizeOf<Gui>() };
            return pid == Browser.Id && GetGUIThreadInfo(thread, ref gui) &&
                (gui.flags & 4) != 0 && gui.menu == h;
        }
    }
    public void MenuKey(char key) {
        // Address only TeaTab's own menu loop. Never synthesize desktop-wide input.
        if (!InMenu || !PostMessageW(Browser.MainWindowHandle, 0x102, key, 1))
            throw new Exception("TeaTab menu is not active");
    }
    [DllImport("user32.dll")] static extern IntPtr GetLastActivePopup(IntPtr root);
    [DllImport("user32.dll")] static extern IntPtr GetDlgItem(IntPtr h, int id);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, System.Text.StringBuilder str, int len);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern IntPtr SendMessageW(IntPtr h, uint msg, int w, string text);

    // Drive only a known modal dialog owned by this exact test window.
    public bool Dialog(IntPtr root, string caption, int control, string text, int command) {
        var h = GetLastActivePopup(root);
        if (h == IntPtr.Zero || h == root || GetWindowThreadProcessId(h, out uint pid) == 0 || pid != Browser.Id) return false;
        var title = new System.Text.StringBuilder(160);
        GetWindowTextW(h, title, 160);
        if (title.ToString() != caption || GetDlgItem(h,command) == IntPtr.Zero) return false;
        if (control != 0) {
            var edit = GetDlgItem(h,control);
            if (edit == IntPtr.Zero || SendMessageW(edit, 0x000c, 0, text) == IntPtr.Zero) return false;
        }
        return PostMessageW(h,0x111,command,0);
    }

    public void Dispose() {
        if (!Browser.HasExited) {
            if (InMenu) PostMessageW(Browser.MainWindowHandle, 0x1f, 0, 0);
            Browser.CloseMainWindow();
            Browser.WaitForExit(10000);
        }
        Browser.Dispose();
    }
}
