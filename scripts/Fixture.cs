// Loopback-only, ephemeral port. Each response has a distinct title and each
// completed load signals the server with a page-specific beacon.
using System;
using System.Collections.Concurrent;
using System.IO;
using System.Net;
using System.Net.Sockets;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading.Tasks;

public sealed class TeaFixture : IDisposable
{
    private readonly TcpListener listener = new TcpListener(IPAddress.Loopback, 0);
    private readonly ConcurrentDictionary<string, int> seen = new ConcurrentDictionary<string, int>();
    private volatile string viewport = "";
    public string Viewport => viewport;
    public int Port => ((IPEndPoint)listener.LocalEndpoint).Port;
    public int Visits(string path) => seen.TryGetValue(path, out var n) ? n : 0;
    public volatile int FilterLoadUs;
    public volatile bool Unavailable;
    public volatile bool SlowTransferDone;
    public readonly string DownloadName = "teatab-" + Guid.NewGuid().ToString("N") + ".txt";

    public TeaFixture() {
        listener.Start();
        _ = Accept();
    }

    private async Task Accept() {
        try {
            while (true) {
                var client = await listener.AcceptTcpClientAsync();
                _ = Task.Run(() => Serve(client));
            }
        } catch (ObjectDisposedException) { } catch (SocketException) when (!listener.Server.IsBound) { }
    }

    private void Serve(TcpClient client) {
        using (client) {
            client.ReceiveTimeout = 8000;
            client.SendTimeout = 8000;
            try {
                using var stream = client.GetStream();
                using var reader = new StreamReader(stream, Encoding.ASCII);
                string line = reader.ReadLine();
                if (line == null) return;
                string[] parts = line.Split(' ');
                if (parts.Length < 2) return;
                string path = parts[1];
                while (!string.IsNullOrEmpty(reader.ReadLine())) { }
                string html = "";
                string mime = "text/html";
                if (path.StartsWith("/case/") && int.TryParse(path.Substring(6), out int test)) {
                    int visit = seen.AddOrUpdate(path, 1, (_,n) => n+1);
                    if (Unavailable && test == 5) {
                        byte[] failure = Encoding.ASCII.GetBytes("HTTP/1.1 503 Service Unavailable\r\nCache-Control: no-store\r\nConnection: close\r\nContent-Type: text/html\r\nContent-Length: 5\r\n\r\nretry");
                        stream.Write(failure, 0, failure.Length);
                        return;
                    }
                    string extra = "";
                    if (test == 2) extra = "<textarea></textarea><script>document.querySelector('textarea').value='draft';document.addEventListener('visibilitychange',()=>{if(!document.hidden && document.querySelector('textarea').value==='draft')new Image().src='/check/draft'})</script>";
                    if (test == 3) extra = "<video muted></video>";
                    if (test == 4) extra = "<script>fetch('/check/upload',{method:'POST',body:'test'})</script>";
                    if (test == 6) extra = "<script>history.replaceState(null,'','/other-route')</script>";
                    if (test == 7) extra = "<div id=host></div><script>const field=document.createElement('input'); field.value='private';document.getElementById('host').attachShadow({mode:'closed'}).append(field)</script>";
                    if (test == 10) extra = "<script>fetch('/check/read')</script>";
                    if (test == 11) extra = "<script>sessionStorage.setItem('marker','kept');document.addEventListener('visibilitychange',()=>{if(!document.hidden && sessionStorage.getItem('marker')==='kept')new Image().src='/check/kept'})</script>";
                    if (test == 9) {
                        extra = "<script>const report=()=>{if(scrollY===735)new Image().src='/check/scroll-" + visit + "'};addEventListener('scroll',report);" +
                            (visit == 1 ? "addEventListener('load',()=>scrollTo(0,735));" : "") + "</script>";
                    }
                    html = "<!doctype html><meta charset=utf-8><title>Fixture " + test +
                        "</title><style>body{font:18px Segoe UI;margin:60px auto;max-width:34em;height:2800px;color:#402117}h1{color:#9d3512}</style>" +
                        "<h1>Page " + test + "</h1><p>TeaTab tab recovery test</p>" + extra +
                        "<h2 style='margin-top:685px'>Reading position</h2><script>addEventListener('load',()=>{new Image().src='/ready/" + test + "'})</script>";
                } else if (path.StartsWith("/ready/") || path.StartsWith("/check/")) {
                    seen.AddOrUpdate(path, 1, (_,n) => n+1);
                } else if (path == "/lists") {
                    seen.AddOrUpdate(path, 1, (_,n) => n+1);
                    html = "<!doctype html><title>Fixture 94</title>" +
                        "<style>body{font:18px Segoe UI;margin:8% auto;max-width:38em;color:#402117}</style>" +
                        "<h1>Filter lists</h1><p>Local control content</p><div class='teatab-promo'>Test banner</div>" +
                        "<script src='http://localhost:" + Port + "/teatab-sponsored.js' onerror=\"new Image().src='/check/custom-block'\"></script>" +
                        "<script>const watch=setInterval(()=>{if(getComputedStyle(document.querySelector('.teatab-promo')).display==='none')" +
                        "{clearInterval(watch);new Image().src='/check/hidden'}},100);" +
                        "window.onload=()=>setTimeout(()=>{const time=performance.getEntriesByType('navigation')[0].loadEventEnd;" +
                        "new Image().src='/load/'+Math.round(time*1000)},0)</script>";
                } else if (path == "/teatab-sponsored.js") {
                    seen.AddOrUpdate(path,1,(_,n)=>n+1);
                    mime = "application/javascript";
                    html = "new Image().src='/check/custom-loaded';";
                } else if (path == "/filter") {
                    seen.AddOrUpdate(path, 1, (_,n) => n+1);
                    string remote = "http://localhost:" + Port;
                    html = "<!doctype html><meta charset=utf-8><title>Fixture 93</title>" +
                        "<style>body{font:18px Segoe UI;margin:8% auto;max-width:38em;color:#402117}h1{color:#9d3512}</style>" +
                        "<h1>Network filtering</h1><p>Testing scripts from two local hosts.</p>" +
                        "<script src='/pagead/js/adsbygoogle.js?client=local'></script>" +
                        "<script src='" + remote + "/normal.js'></script>" +
                        "<script src='" + remote + "/pagead/js/adsbygoogle.js?client=one' " +
                        "onerror=\"new Image().src='/check/blocked'\"></script>" +
                        "<script>window.onload=()=>setTimeout(()=>{const time=performance.getEntriesByType('navigation')[0].loadEventEnd;" +
                        "new Image().src='/load/'+Math.round(time*1000)},0)</script>";
                } else if (path.StartsWith("/pagead/js/adsbygoogle.js?") || path == "/normal.js") {
                    seen.AddOrUpdate(path, 1, (_,n) => n+1);
                    mime = "application/javascript";
                    var key = path == "/normal.js" ? "normal" : path.EndsWith("=one") ? "ad" : "local";
                    html = "new Image().src='/check/" + key + "';";
                } else if (path.StartsWith("/load/") && int.TryParse(path.Substring(6), out int micros)) {
                    FilterLoadUs = micros;
                    seen.AddOrUpdate("/load", 1, (_,n) => n+1);
                } else if (path == "/seed") {
                    html = "<!doctype html><script>localStorage.setItem('tea','regular');document.title='Fixture 90'</script>";
                } else if (path == "/isolation") {
                    html = "<!doctype html><script>document.title=localStorage.getItem('tea')?'Fixture 90':'Fixture 91';localStorage.setItem('tea','isolated')</script>";
                } else if (path == "/permission") {
                    html = "<!doctype html><title>Fixture 92</title><script>navigator.geolocation.getCurrentPosition(()=>{},()=>{},{timeout:1500})</script>";
                } else if (path == "/slow-download") {
                    seen.AddOrUpdate(path,1,(_,n)=>n+1);
                    var header = Encoding.ASCII.GetBytes("HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nCache-Control: no-store\r\nContent-Disposition: attachment; filename=slow-" + DownloadName + "\r\nConnection: close\r\nContent-Length: 4194304\r\n\r\n");
                    var block = Encoding.ASCII.GetBytes(new string('t',8192));
                    stream.Write(header,0,header.Length);
                    try {
                        for(int n=0;n<512;n++){
                            stream.Write(block,0,block.Length);
                            System.Threading.Thread.Sleep(30);
                        }
                    } finally {SlowTransferDone=true;}
                    return;
                } else if (path == "/download") {
                    seen.AddOrUpdate(path,1,(_,n)=>n+1);
                    byte[] payload = Encoding.ASCII.GetBytes("HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nCache-Control: no-store\r\nContent-Disposition: attachment; filename=" + DownloadName + "\r\nConnection: close\r\nContent-Length: 6\r\n\r\nTeaTab");
                    stream.Write(payload,0,payload.Length);
                    return;
                } else if (path == "/drop") {
                    seen.AddOrUpdate(path, 1, (_,n) => n+1);
                    return; // close the socket without returning an HTTP response
                } else if (path == "/blank") {
                    seen.AddOrUpdate(path, 1, (_,n) => n+1);
                    html = "<!doctype html><script>location.replace('about:blank')</script>";
                } else if (path.StartsWith("/size/")) {
                    viewport = path.Substring(6);
                } else if (path.StartsWith("/done/") || path.StartsWith("/visible/")) {
                    seen.AddOrUpdate(path, 1, (_,n) => n+1);
                } else if (path.StartsWith("/page/") && int.TryParse(path.Substring(6), out int id)) {
                    seen.AddOrUpdate(path, 1, (_,n) => n+1);
                    html = "<!doctype html><meta charset=utf-8><title>Fixture " + id +
                        "</title><style>body{font:16px Segoe UI;margin:8% auto;max-width:42em;color:#402117}" +
                        "a{color:#9d3512}</style><h1>Page " + id +
                        "</h1><p>TeaTab local navigation test</p><a href=/page/11>Continue</a>" +
                        "<script>const size=()=>{if(!document.hidden)fetch('/size/'+innerWidth+'x'+innerHeight)};" +
                        "const visible=()=>{if(!document.hidden){size();fetch('/visible/" + id + "')}};" +
                        "document.addEventListener('visibilitychange',visible);window.onresize=size;" +
                        "window.onload=()=>{visible();fetch('/done/" + id + "')}</script>";
                }
                var bytes = Encoding.UTF8.GetBytes(html);
                var headers = Encoding.ASCII.GetBytes("HTTP/1.1 200 OK\r\nCache-Control: no-store\r\nConnection: close\r\nContent-Type: " + mime + "; charset=utf-8\r\nContent-Length: " + bytes.Length + "\r\n\r\n");
                stream.Write(headers, 0, headers.Length);
                stream.Write(bytes, 0, bytes.Length);
            } catch (IOException) { /* Chromium can drop speculative sockets. */ }
        }
    }

    public void Dispose() => listener.Stop();

    [StructLayout(LayoutKind.Sequential)]
    private struct Rect { public int x, y, right, bottom; }
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h, out Rect rect);
    [DllImport("user32.dll")] static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr dpi);
    [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr h, uint msg, int w, int l);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageW(IntPtr h, uint msg, int w, string text);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr h, IntPtr after, string name, string text);

    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int height, uint flags);
    [DllImport("user32.dll")] static extern bool SystemParametersInfoW(uint action, uint param, out Rect r, uint flags);
    [DllImport("user32.dll", CharSet = CharSet.Unicode, EntryPoint = "SendMessageW", ExactSpelling = true)]
    static extern IntPtr ReadEdit(IntPtr h, uint msg, int w, StringBuilder value);

    public static void DraftAddress(IntPtr h, string text) {
        var edit = FindWindowExW(h, IntPtr.Zero, "Edit", null);
        if (edit == IntPtr.Zero || SendMessageW(edit, 0x000c, 0, text)==IntPtr.Zero)
            throw new Exception("Could not enter an address draft");
    }

    public static string Address(IntPtr h) {
        var edit = FindWindowExW(h, IntPtr.Zero, "Edit", null);
        var buffer = new StringBuilder(4096);
        ReadEdit(edit, 0x000d, buffer.Capacity, buffer);
        return buffer.ToString();
    }

    public static void Place(IntPtr h) {
        var old = SetThreadDpiAwarenessContext(new IntPtr(-4));
        try {
            if (!SystemParametersInfoW(48, 0, out Rect work, 0)) throw new Exception("No desktop work area");
            double scale = GetDpiForWindow(h) / 96.0;
            int w = Math.Min((int)(1200 * scale), work.right - work.x - 24);
            int height = Math.Min((int)(800 * scale), work.bottom - work.y - 24);
            if (!SetWindowPos(h, IntPtr.Zero, work.x + (work.right-work.x-w)/2,
                work.y + (work.bottom-work.y-height)/2, w, height, 0))
                throw new Exception("Could not set benchmark window size");
        } finally { SetThreadDpiAwarenessContext(old); }
    }

    public static void CheckPageBounds(IntPtr h, string measured) {
        var old = SetThreadDpiAwarenessContext(new IntPtr(-4));
        try {
            if (!GetClientRect(h, out Rect r)) throw new Exception("No client area");
            double scale = GetDpiForWindow(h) / 96.0;
            string[] size = measured.Split('x');
            // The toolbar is 96 DIPs high. Allow for independent CSS and window rounding.
            if (Math.Abs(int.Parse(size[0]) - r.right / scale) > 2 ||
                Math.Abs(int.Parse(size[1]) - (r.bottom / scale - 96)) > 2)
                throw new Exception("Reported viewport differs from the visible TeaTab page: " + measured);
        } finally { SetThreadDpiAwarenessContext(old); }
    }

    public static int[] Bounds(IntPtr h) {
        GetClientRect(h, out Rect r);
        ClientToScreen(h, ref r);
        return new[] { r.x, r.y, r.right, r.bottom };
    }
    [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h, ref Rect r);

    public static void Navigate(IntPtr h, string address) {
        var edit = FindWindowExW(h, IntPtr.Zero, "Edit", null);
        if (edit == IntPtr.Zero || SendMessageW(edit, 0x000c, 0, address) == IntPtr.Zero ||
            !PostMessageW(edit, 0x0100, 13, 0)) throw new Exception("Native address field failed");
    }

    public static void Click(IntPtr h, double x, double y) {
        double scale = GetDpiForWindow(h) / 96.0;
        int pos = (int)Math.Round(x * scale) | ((int)Math.Round(y * scale)) << 16;
        if (!PostMessageW(h, 0x201, 1, pos) || !PostMessageW(h, 0x202, 0, pos))
            throw new Exception("Could not send native mouse events");
    }

    public static void OpenTools(IntPtr h) => ToolbarClick(h, 23);
    public static void OpenOptions(IntPtr h) => ToolbarClick(h, 60);
    public static void OpenBookmarks(IntPtr h) => ToolbarClick(h, 165);

    private static void ToolbarClick(IntPtr h, int inset) {
        var old = SetThreadDpiAwarenessContext(new IntPtr(-4));
        try {
            if (!GetClientRect(h, out Rect r)) throw new Exception("No client area");
            Click(h, r.right * 96.0 / GetDpiForWindow(h) - inset, 69);
        } finally { SetThreadDpiAwarenessContext(old); }
    }

    public static void Tab(IntPtr h, int index, int count, bool close, int active) {
        var old = SetThreadDpiAwarenessContext(new IntPtr(-4));
        try {
            if (!GetClientRect(h, out Rect r)) throw new Exception("No client area");
            double avail = r.right * 96.0 / GetDpiForWindow(h) - 64;
            int visible = Math.Min(count, Math.Max(1, (int)(avail / 80)));
            int first = Math.Min(Math.Max(0, active - visible/2), count - visible);
            int slot = index - first;
            if (slot < 0 || slot >= visible) throw new Exception("Requested tab is off screen");
            double step = Math.Min(220,avail / visible);
            Click(h,10 + step * slot + (close ? step - 19.5 : 20), 22);
        } finally { SetThreadDpiAwarenessContext(old); }
    }
}
