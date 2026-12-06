using System.Diagnostics;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Threading;
using LibreHardwareMonitor.Hardware;

namespace PulseSpriteSensorHelper;

internal sealed class UpdateVisitor : IVisitor
{
    public void VisitComputer(IComputer computer) => computer.Traverse(this);

    public void VisitHardware(IHardware hardware)
    {
        hardware.Update();
        foreach (var sub in hardware.SubHardware)
        {
            sub.Accept(this);
        }
    }

    public void VisitSensor(ISensor sensor) { }
    public void VisitParameter(IParameter parameter) { }
}

internal static class Program
{
    private const ushort DefaultPort = 28985;

    private sealed record FanEntry(string parent, string label, int rpm);
    private sealed record TempEntry(string parent, string label, double value_c);

    private sealed record SensorPayload(
        int version,
        string backend,
        bool elevated,
        List<FanEntry> fans,
        List<TempEntry> temps
    );

    public static async Task<int> Main(string[] args)
    {
        ushort port = DefaultPort;
        int? parentPid = null;

        for (int i = 0; i < args.Length; i++)
        {
            if (args[i] == "--port" && i + 1 < args.Length && ushort.TryParse(args[i + 1], out var p) && p >= 1024)
            {
                port = p;
                i++;
            }
            else if (args[i] == "--parent-pid" && i + 1 < args.Length && int.TryParse(args[i + 1], out var pid) && pid > 0)
            {
                parentPid = pid;
                i++;
            }
        }

        // Bind the loopback port before touching hardware. Port ownership is the single-instance
        // lock: a stale helper that is stuck in hardware initialization does not hold the port,
        // so a fresh helper can still serve /health and /shutdown.
        var listener = new TcpListener(IPAddress.Loopback, port);
        try
        {
            listener.Start();
        }
        catch (SocketException)
        {
            // Another helper is already listening on this port.
            return 0;
        }

        var computer = new Computer
        {
            IsCpuEnabled = true,
            IsGpuEnabled = true,
            IsMotherboardEnabled = true,
            IsControllerEnabled = true,
            IsMemoryEnabled = false,
            IsStorageEnabled = false,
            IsNetworkEnabled = false,
            IsBatteryEnabled = false,
            IsPsuEnabled = false,
        };

        var visitor = new UpdateVisitor();
        byte[] initialBytes = Encoding.UTF8.GetBytes(
            JsonSerializer.Serialize(new SensorPayload(1, "PulseSpriteSensorHelper (PawnIO)", true, [], []))
        );
        byte[] latestJsonBytes = initialBytes;

        using var cts = new CancellationTokenSource();

        // Hardware polling task (1s cadence). Open() runs here, after the HTTP listener is
        // already accepting requests: some systems take many seconds (or hang) in driver
        // initialization, and /health must respond immediately either way.
        var pollTask = Task.Run(async () =>
        {
            try
            {
                computer.Open();
            }
            catch
            {
                // Keep serving /health even when hardware initialization is restricted.
            }

            while (!cts.IsCancellationRequested)
            {
                try
                {
                    computer.Accept(visitor);
                    var fans = new List<FanEntry>();
                    var temps = new List<TempEntry>();
                    foreach (var hw in computer.Hardware)
                    {
                        CollectHardware(hw, hw.Name, fans, temps);
                    }
                    var payload = new SensorPayload(1, "PulseSpriteSensorHelper (PawnIO)", true, fans, temps);
                    Volatile.Write(ref latestJsonBytes, Encoding.UTF8.GetBytes(JsonSerializer.Serialize(payload)));
                }
                catch
                {
                    // Ignore transient polling exceptions and continue next tick.
                }

                try
                {
                    await Task.Delay(1000, cts.Token);
                }
                catch (OperationCanceledException)
                {
                    break;
                }
            }
        }, cts.Token);

        // Parent watchdog task
        var watchdogTask = Task.Run(async () =>
        {
            if (parentPid is null)
            {
                return;
            }
            while (!cts.IsCancellationRequested)
            {
                try
                {
                    using var proc = Process.GetProcessById(parentPid.Value);
                    if (proc.HasExited)
                    {
                        cts.Cancel();
                        break;
                    }
                }
                catch
                {
                    cts.Cancel();
                    break;
                }

                try
                {
                    await Task.Delay(1000, cts.Token);
                }
                catch (OperationCanceledException)
                {
                    break;
                }
            }
        }, cts.Token);

        using var cancelReg = cts.Token.Register(() =>
        {
            try { listener.Stop(); } catch { }
        });

        try
        {
            while (!cts.IsCancellationRequested)
            {
                TcpClient client;
                try
                {
                    client = await listener.AcceptTcpClientAsync(cts.Token);
                }
                catch (OperationCanceledException)
                {
                    break;
                }
                catch (SocketException)
                {
                    break;
                }

                _ = Task.Run(() => HandleClientAsync(client, () => Volatile.Read(ref latestJsonBytes), cts));
            }
        }
        finally
        {
            try { listener.Stop(); } catch { }
            // Open()/Accept() may be stuck inside a driver; do not let a hung poll task keep
            // the process alive after /shutdown or when the parent exits.
            try { await Task.WhenAny(Task.WhenAll(pollTask, watchdogTask), Task.Delay(2000)); } catch { }
            try { computer.Close(); } catch { }
        }

        return 0;
    }

    private static void CollectHardware(
        IHardware hw,
        string rootName,
        List<FanEntry> fans,
        List<TempEntry> temps)
    {
        string parent = string.IsNullOrWhiteSpace(hw.Name) ? rootName : hw.Name;
        foreach (var sensor in hw.Sensors)
        {
            if (sensor.Value is not float val || !float.IsFinite(val))
            {
                continue;
            }
            if (sensor.SensorType == SensorType.Fan && val >= 0f && val <= 20000f)
            {
                fans.Add(new FanEntry(parent, sensor.Name, (int)MathF.Round(val)));
            }
            else if (sensor.SensorType == SensorType.Temperature && val >= 0f && val <= 150f)
            {
                temps.Add(new TempEntry(parent, sensor.Name, Math.Round(val, 2)));
            }
        }
        foreach (var sub in hw.SubHardware)
        {
            CollectHardware(sub, parent, fans, temps);
        }
    }

    private static async Task HandleClientAsync(
        TcpClient client,
        Func<byte[]> getJsonBytes,
        CancellationTokenSource cts)
    {
        using (client)
        {
            client.ReceiveTimeout = 1000;
            client.SendTimeout = 1000;
            try
            {
                using var stream = client.GetStream();
                var buf = new byte[1024];
                int read = await stream.ReadAsync(buf.AsMemory(0, buf.Length));
                if (read <= 0)
                {
                    return;
                }
                string req = Encoding.ASCII.GetString(buf, 0, read);
                int lineEnd = req.IndexOf('\n');
                string firstLine = lineEnd >= 0 ? req[..lineEnd].Trim() : req.Trim();
                string[] parts = firstLine.Split(' ', StringSplitOptions.RemoveEmptyEntries);
                string path = parts.Length >= 2 ? parts[1] : "/";

                if (path == "/health")
                {
                    await WriteJsonResponseAsync(stream, "{\"ok\":true}"u8.ToArray());
                }
                else if (path == "/shutdown")
                {
                    await WriteJsonResponseAsync(stream, "{\"stopping\":true}"u8.ToArray());
                    cts.Cancel();
                }
                else if (path == "/sensors.json" || path == "/")
                {
                    await WriteJsonResponseAsync(stream, getJsonBytes());
                }
                else
                {
                    byte[] notFound = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"u8.ToArray();
                    await stream.WriteAsync(notFound);
                }
            }
            catch
            {
                // Ignore client socket disconnects.
            }
        }
    }

    private static async Task WriteJsonResponseAsync(NetworkStream stream, byte[] body)
    {
        byte[] header = Encoding.ASCII.GetBytes(
            $"HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n"
        );
        await stream.WriteAsync(header);
        await stream.WriteAsync(body);
    }
}
