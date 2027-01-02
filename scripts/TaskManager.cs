// Exercise only a modeless task manager owned by the launched test browser.
using System;
using System.Runtime.InteropServices;
using System.Text;

public static class TaskManagerTest {
    delegate bool Visit(IntPtr window, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumThreadWindows(uint thread, Visit visit, IntPtr data);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr window, int cmd);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] static extern IntPtr GetDlgItem(IntPtr window, int id);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder title, int size);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)]
    static extern IntPtr SendMessageTimeoutW(IntPtr h,int msg,int w,[Out] StringBuilder buffer,int flags,int timeout,out IntPtr value);
    [DllImport("user32.dll")] static extern IntPtr SendMessageTimeoutW(IntPtr h,int msg,int w,IntPtr data,int flags,int timeout,out IntPtr value);
    [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr h,int msg,int w,int l);

    public static IntPtr Find(IntPtr owner) {
        IntPtr found = IntPtr.Zero;
        uint thread = GetWindowThreadProcessId(owner, out uint pid);
        if (thread == 0) return found;
        EnumThreadWindows(thread,(window,_)=>{
            if (GetWindow(window,4)!=owner || !IsWindowVisible(window)) return true;
            var title = new StringBuilder(80);
            GetWindowTextW(window,title,title.Capacity);
            if (title.ToString() == "TeaTab task manager") {
                if (found!=IntPtr.Zero) { found=IntPtr.Zero; return false; }
                found=window;
            }
            return true;
        },IntPtr.Zero);
        return found;
    }

    public static string Read(IntPtr owner, int id, int row=-1) {
        var window=Find(owner);
        if (window==IntPtr.Zero) return "";
        var control=GetDlgItem(window,id);
        var buffer=new StringBuilder(512);
        // The display bounds titles to 96 Unicode scalars. System listbox
        // messages below WM_USER support cross-process text retrieval.
        int message=row<0 ? 0x000D : 0x0189; // WM_GETTEXT or LB_GETTEXT
        if (SendMessageTimeoutW(control,message,row<0 ? buffer.Capacity : row,buffer,2,1000,out var result)==IntPtr.Zero ||
            result.ToInt64()<0) return "";
        return buffer.ToString();
    }

    [DllImport("user32.dll")] static extern bool IsWindowEnabled(IntPtr control);

    public static bool Enabled(IntPtr owner, int id) {
        var window=Find(owner);
        return window!=IntPtr.Zero && IsWindowEnabled(GetDlgItem(window,id));
    }

    public static bool Select(IntPtr owner, int row) {
        var window=Find(owner);
        return window!=IntPtr.Zero &&
            SendMessageTimeoutW(GetDlgItem(window,207),0x0186,row,IntPtr.Zero,2,1000,out var result)!=IntPtr.Zero &&
            result.ToInt64()==row && PostMessageW(window,0x0111,(1<<16)|207,0); // LBN_SELCHANGE
    }

    public static bool Click(IntPtr owner, int id) {
        var window=Find(owner);
        if(window==IntPtr.Zero || id<210 || id>215) return false;
        var button=GetDlgItem(window,id);
        return IsWindowEnabled(button) && PostMessageW(button,0x00F5,0,0); // BM_CLICK
    }

    public static bool StartAndStop(IntPtr owner) {
        var window=Find(owner);
        if(window==IntPtr.Zero) return false;
        var start=GetDlgItem(window,214);
        var stop=GetDlgItem(window,215);
        // Queue both clicks before waiting. The owner enables Stop when
        // handling the first button and revokes the pending suspension.
        return IsWindowEnabled(start) && !IsWindowEnabled(stop) &&
            PostMessageW(start,0x00F5,0,0) && PostMessageW(stop,0x00F5,0,0);
    }

    public static bool Finish(IntPtr owner, int row) {
        var window=Find(owner);
        if (window==IntPtr.Zero) return false;
        if (row >= 0 && (SendMessageTimeoutW(GetDlgItem(window,207),0x0186,row,IntPtr.Zero,2,1000,out var result)==IntPtr.Zero ||
            result.ToInt64()!=row)) return false; // LB_SETCURSEL
        return PostMessageW(window,0x0111,row<0 ? 2 : 1,0);
    }
}
