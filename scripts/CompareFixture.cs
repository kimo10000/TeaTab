// Loopback-only performance workload. No outside media, storage, sensors or accounts.
using System;
using System.Collections.Concurrent;
using System.Diagnostics;
using System.IO;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Threading.Tasks;

public sealed class CompareFixture : IDisposable {
    readonly TcpListener server = new TcpListener(IPAddress.Loopback, 0);
    readonly ConcurrentDictionary<string,int> visits = new ConcurrentDictionary<string,int>();
    readonly ConcurrentDictionary<int,double> times = new ConcurrentDictionary<int,double>();
    readonly Stopwatch timer = new Stopwatch();
    readonly string workload;
    public int Port => ((IPEndPoint)server.LocalEndpoint).Port;
    public int Count(string key) => visits.TryGetValue(key, out int n) ? n : 0;
    public double Loaded(int id) => times[id];
    public volatile string Viewport = "";

    public CompareFixture(string workload) {
        this.workload = workload;
        server.Start();
        _ = Listen();
    }
    public void Start() {
        visits.Clear();
        times.Clear();
        Viewport = "";
        timer.Restart();
    }
    async Task Listen() {
        try {
            while (true) {
                var client = await server.AcceptTcpClientAsync();
                _ = Task.Run(() => Serve(client));
            }
        } catch (ObjectDisposedException) { } catch (SocketException) when (!server.Server.IsBound) { }
    }
    void Serve(TcpClient client) {
        using (client) {
            client.ReceiveTimeout = client.SendTimeout = 8000;
            try {
                using var stream = client.GetStream();
                var header = new byte[16384];
                int length = 0;
                while (length < header.Length) {
                    int n = stream.Read(header, length, header.Length - length);
                    if (n == 0) return;
                    length += n;
                    if (Encoding.ASCII.GetString(header, 0, length).Contains("\r\n\r\n")) break;
                }
                string[] parts = Encoding.ASCII.GetString(header, 0, length).Split(' ', 3);
                if (parts.Length != 3 || parts[0] != "GET") return;
                string[] path = parts[1].Split('/');
                string content = "";
                if (path.Length == 3 && path[0] == "") {
                    if (int.TryParse(path[2], out int id) && id > 0 && id <= 100) {
                        if (path[1] == "page") content = Page(id);
                        if (path[1] == "done") times[id] = timer.Elapsed.TotalMilliseconds;
                        if (path[1] is "page" or "done" or "visible" or "progress" or "error")
                            visits.AddOrUpdate(path[1] + "/" + id, 1, (_,n) => n+1);
                    } else if (path[1] == "size") {
                        string[] dims = path[2].Split('x');
                        if (dims.Length == 2 && int.TryParse(dims[0],out int w) && w>0 &&
                            int.TryParse(dims[1],out int h) && h>0) Viewport = w+"x"+h;
                    }
                }
                byte[] body = Encoding.UTF8.GetBytes(content);
                byte[] prefix = Encoding.ASCII.GetBytes("HTTP/1.1 200 OK\r\nCache-Control: no-store\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\nContent-Length: "+body.Length+"\r\n\r\n");
                stream.Write(prefix);
                stream.Write(body);
            } catch (IOException) { }
        }
    }
    string Page(int id) {
        string extra = workload switch {
            "javascript" => @"
                const grid=new Uint32Array(1024*1024);
                let state=1729, loops=0;
                const output=document.createElement('p');document.body.append(output);
                setInterval(()=>{
                    for(let n=0;n<grid.length;n++) {
                        state=(Math.imul(1664525,state)+1013904223)>>>0;
                        grid[n]^=state;
                    }
                    output.textContent=grid[loops++ % grid.length];
                    if(loops%6===0)signal('progress');
                },50);",
            "video" => @"
                const src=document.createElement('canvas');
                src.width=640;src.height=360;
                const g=src.getContext('2d'), video=document.createElement('video');
                document.body.append(video);
                video.muted=true;
                video.srcObject=src.captureStream(20);
                let x=0, frames=0;
                setInterval(()=>{
                    g.fillStyle='#fff';g.fillRect(0,0,640,360);
                    g.fillStyle='#94330c';g.fillRect((x+=4)%600,160,40,40);
                },50);
                function frame(){
                    if(++frames%5===0)signal('progress');
                    video.requestVideoFrameCallback(frame);
                }
                video.requestVideoFrameCallback(frame);
                video.play().catch(()=>signal('error'));",
            _ => ""
        };
        return "<!doctype html><meta charset=utf-8><title>Bench " + id +
            "</title><body style='font:16px Segoe UI;margin:60px'><h1>Page " + id +
            "</h1><p>Local browser comparison</p><script>const id="+id+@";
            const signal=k=>{new Image().src='/'+k+'/'+id};
            const size=()=>{if(!document.hidden)new Image().src='/size/'+innerWidth+'x'+innerHeight};
            const visible=()=>{if(!document.hidden){size();signal('visible')}};
            addEventListener('error',()=>signal('error'));
            addEventListener('resize',size);
            document.addEventListener('visibilitychange',visible);
            addEventListener('load',()=>{visible();signal('done')});
            "+extra+"</script>";
    }
    public void Dispose() => server.Stop();
}
