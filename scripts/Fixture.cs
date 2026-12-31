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
    public int Port => ((IPEndPoint)listener.LocalEndpoint).Port;
    public int Visits(string path) => seen.TryGetValue(path, out var n) ? n : 0;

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
                string path = line.Split(' ')[1];
                while (!string.IsNullOrEmpty(reader.ReadLine())) { }
                string html = "";
                if (path.StartsWith("/done/")) {
                    seen.AddOrUpdate(path, 1, (_,n) => n+1);
                } else if (path.StartsWith("/page/") && int.TryParse(path.Substring(6), out int id)) {
                    html = "<!doctype html><meta charset=utf-8><title>Fixture " + id +
                        "</title><style>body{font:16px Segoe UI;margin:8% auto;max-width:42em;color:#402117}" +
                        "a{color:#9d3512}</style><h1>Page " + id +
                        "</h1><p>TeaTab local navigation test</p><a href=/page/11>Continue</a>" +
                        "<script>window.addEventListener('load',()=>fetch('/done/" + id + "'))</script>";
                }
                var bytes = Encoding.UTF8.GetBytes(html);
                var headers = Encoding.ASCII.GetBytes("HTTP/1.1 200 OK\r\nCache-Control: no-store\r\nConnection: close\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: " + bytes.Length + "\r\n\r\n");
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

    public static void Tab(IntPtr h, int slot, int count, bool close) {
        var old = SetThreadDpiAwarenessContext(new IntPtr(-4));
        try {
            if (!GetClientRect(h, out Rect r)) throw new Exception("No client area");
            double avail = r.right * 96.0 / GetDpiForWindow(h) - 64;
            int visible = Math.Min(count, Math.Max(1, (int)(avail / 80)));
            if (slot >= visible - 1 && slot + 1 < count) slot = visible - 2;
            double step = Math.Min(220,avail / visible);
            Click(h,10 + step * slot + (close ? step - 19.5 : 20), 22);
        } finally { SetThreadDpiAwarenessContext(old); }
    }
}
