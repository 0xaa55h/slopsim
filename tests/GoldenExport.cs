using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text.Json;
using Godot;
using Slopsim.Map;
using Slopsim.Saves;
using Slopsim.Signals;
using Slopsim.Tracks;
using Slopsim.Trains;

namespace Slopsim.Tests;

/// <summary>
/// Writes down what the game computes for the station of Jihlava, into tests/golden, so that a
/// rewrite in another language can be compared with it. Points are [x, z], travels [segment, forward].
/// godot-mono --headless --path . res://tests/GoldenExport.tscn
/// </summary>
public partial class GoldenExport : Node
{
    private const int Seed = 1;
    // Trains are advanced by this many seconds at a time, and written down after so many of these steps.
    private const float Tick = 0.1f;
    private const int TicksPerRow = 10;
    private const int Rows = 240;
    // The game is saved in this row, with trains under way.
    private const int SavedRow = 60;

    private static readonly JsonSerializerOptions Options = new() { Encoder = System.Text.Encodings.Web.JavaScriptEncoder.UnsafeRelaxedJsonEscaping };

    private static readonly string Folder = ProjectSettings.GlobalizePath("res://tests/golden");

    private Dictionary<string, Vector2> _tracks = [];
    private Dictionary<string, Vector2> _signals = [];

    public override void _Ready()
    {
        try
        {
            Run();
            GetTree().Quit();
        }
        catch (Exception e)
        {
            GD.PrintErr(e);
            GetTree().Quit(1);
        }
    }

    private void Run()
    {
        Directory.CreateDirectory(Folder);
        ReadNames();
        // Everything is set up before the first frame, so no time has passed for its trains.
        var demo = new JihlavaDemo();
        AddChild(demo);
        var scene = demo.GetChild(0).GetNode<FleetView>("Trains").Fleet;
        string start = Saved(scene);
        File.WriteAllText($"{Folder}/jihlava_start.json", start);

        var fleet = Load(start);
        WriteOverhead(fleet.Network);
        WriteVegetation(fleet.Network);
        WritePaths(fleet.Network);
        WritePlans(fleet);
        WriteDrive(fleet);
    }

    /// <summary>A saved game that is the same every time: a set of cells comes out in another order in every run.</summary>
    private static string Saved(Fleet fleet)
    {
        var game = SavedGame.Of(Seed, null, fleet);
        return (game with { Network = game.Network with { Felled = game.Network.Felled!.OrderBy(c => c.Y).ThenBy(c => c.X).ToList() } }).Write();
    }

    private static Fleet Load(string text)
    {
        var fleet = new Fleet(new Interlocking(new TrackNetwork()));
        SavedGame.Read(text).Play(fleet);
        return fleet;
    }

    /// <summary>Where the numbered tracks and the named signals are.</summary>
    private void ReadNames()
    {
        using var document = JsonDocument.Parse(Godot.FileAccess.GetFileAsString("res://tests/data/jihlava.json"));
        var root = document.RootElement;
        var joints = root.GetProperty("joints").EnumerateArray().Select(j => new Vector2(j[0].GetSingle(), j[1].GetSingle())).ToList();
        _tracks = root.GetProperty("tracks").EnumerateArray().ToDictionary(t => t[0].GetString()!, t => new Vector2(t[1].GetSingle(), t[2].GetSingle()));
        foreach (var signal in root.GetProperty("signals").EnumerateArray())
            _signals.TryAdd(signal[3].GetString()!, joints[signal[0].GetInt32()]);
    }

    private static int NodeNear(TrackNetwork network, Vector2 point) =>
        network.Nodes.Values.OrderBy(n => n.Id).MinBy(n => n.Position.DistanceSquaredTo(point))!.Id;

    private static float[] Of(Vector2 point) => [point.X, point.Y];

    private static object[] Of(TrackTravel travel) => [travel.SegmentId, travel.Forward];

    private static void Write(string name, IEnumerable<object> entries)
    {
        var lines = entries.Select(e => JsonSerializer.Serialize(e, Options)).ToList();
        File.WriteAllText($"{Folder}/{name}.json", $"[\n{string.Join(",\n", lines)}\n]\n");
        GD.Print($"{name}: {lines.Count} entries");
    }

    private static void WriteOverhead(TrackNetwork network) =>
        Write("jihlava_overhead", OverheadPlanner.Plan(network).OrderBy(l => l.Key).Select(l => (object)new
        {
            segment = l.Key, wireFrom = l.Value.WireFrom, wireTo = l.Value.WireTo, cutAtStart = l.Value.IsCutAtStart, cutAtEnd = l.Value.IsCutAtEnd,
            supports = l.Value.Supports.Select(s => new { along = s.Along, feet = s.Feet, beamFrom = s.BeamFrom, beamTo = s.BeamTo, tension = s.Tension }),
            hangs = l.Value.Hangs.Select(h => new { along = h.Along, holder = h.Holder, fromBeam = h.IsFromBeam }),
        }));

    /// <summary>Whole squares near the station and at the edges of the map, and for all others how many trees there are.</summary>
    private static void WriteVegetation(TrackNetwork network)
    {
        static object[] Listed(Plant p) => [p.Kind.ToString(), p.Place.X, p.Place.Y, p.Size, p.Turn, p.Tone];
        var plants = new Vegetation(Seed);
        int half = Mathf.RoundToInt(TileGrid.HalfWorldSize / Vegetation.WoodSquare);
        var entries = new List<object>();
        for (int y = -half; y < half; y++)
            for (int x = -half; x < half; x++)
            {
                var square = new Vector2I(x, y);
                var trees = plants.TreesIn(square);
                var clearing = new Clearing(network, square, Vegetation.WoodSquare);
                bool isWhole = square == new Vector2I(-half, -half) || square == new Vector2I(half - 1, 0) || square == Vector2I.Zero || square == new Vector2I(-1, -2);
                entries.Add(new
                {
                    kind = "wood", x, y, count = trees.Count, free = trees.Count(clearing.IsFree), plants = isWhole ? trees.Select(Listed) : null,
                });
            }
        foreach (var square in new Vector2I[] { new(0, 0), new(-1, -1), new(20, -33), new(-64, 63) })
        {
            var grass = plants.GrassIn(square);
            var clearing = new Clearing(network, square, Vegetation.GrassSquare);
            entries.Add(new { kind = "grass", x = square.X, y = square.Y, count = grass.Count, free = grass.Count(clearing.IsFree), plants = grass.Select(Listed) });
        }
        Write("vegetation", entries);
    }

    /// <summary>The shortest ways from every numbered track to the ends of the three lines.</summary>
    private void WritePaths(TrackNetwork network)
    {
        var lines = new Vector2[] { new(-256, -1716), new(-929, 1073), new(1354, 831) }.Select(p => NodeNear(network, p)).ToList();
        Write("jihlava_paths",
            from track in _tracks.OrderBy(t => t.Key, StringComparer.Ordinal)
            let at = network.Find(track.Value, 5f)!.Value
            from forward in new[] { true, false }
            from line in lines
            let path = PathFinder.Search(network, [new TrackTravel(at.SegmentId, forward)], t => network.NodeAtEnd(t).Id == line, _ => false)
            select (object)new
            {
                track = track.Key, @from = Of(new TrackTravel(at.SegmentId, forward)), toNode = line, length = path?.Length, travels = path?.Travels.Select(Of),
            });
    }

    /// <summary>What every locomotive is told about a trip to every named signal.</summary>
    private void WritePlans(Fleet fleet) =>
        Write("jihlava_plans",
            from train in fleet.Trains.Values.OrderBy(t => t.Id)
            where train.IsPowered
            from signal in _signals.OrderBy(s => s.Key, StringComparer.Ordinal)
            let node = NodeNear(fleet.Network, signal.Value)
            let plan = fleet.PlanTrip(train, Destination.Joint(node))
            select (object)new
            {
                train = train.Id, signal = signal.Key, node, problem = plan.Problem, lacksPower = plan.LacksPower, reverses = plan.Reverses,
                stop = plan.Stop, length = plan.Length, path = plan.Path.Select(Of),
            });

    /// <summary>Sends several trains at once, so that they have to wait for each other, and follows them.</summary>
    private void WriteDrive(Fleet fleet)
    {
        var entries = new List<object>();
        void Send(VehicleType type, Vector2 to)
        {
            var train = fleet.Trains.Values.OrderBy(t => t.Id).First(t => t.Vehicles[0].Icon == type.Icon);
            int node = NodeNear(fleet.Network, to);
            // The express is under way in the start already.
            var plan = train.Trip == null ? fleet.Send(train, Destination.Joint(node)) : null;
            entries.Add(new { send = train.Id, type = type.Icon, node, problem = plan?.Problem });
        }
        Send(VehicleType.Vectron, _signals["S1"]);
        Send(VehicleType.Kocour, _signals["Lc18"]);
        Send(VehicleType.Orchestrion, new(1354, 831));
        Send(VehicleType.VectronDb, _signals["L4"]);
        Send(VehicleType.BrejlovecCeskeDrahy, new(-256, -1716));

        var shown = new Dictionary<int, string>();
        for (int row = 0; row <= Rows; row++)
        {
            for (int i = 0; row > 0 && i < TicksPerRow; i++)
                fleet.Advance(Tick);
            if (row == SavedRow)
                File.WriteAllText($"{Folder}/jihlava_running.json", Saved(fleet));
            // Only signals that show something else than in the row before.
            var changed = new SortedDictionary<int, string>();
            foreach (var signal in fleet.Network.Signals.Values)
                if (fleet.Interlocking.AspectOf(signal).Describe() is var aspect && (!shown.TryGetValue(signal.Id, out var before) || before != aspect))
                    shown[signal.Id] = changed[signal.Id] = aspect;
            entries.Add(new
            {
                row, routes = fleet.Interlocking.Routes.Count, signals = changed,
                trains = Listed(fleet),
            });
        }
        Write("jihlava_drive", entries);

        // The saved game has to go on exactly like this too, or it would be no measure for others.
        var copy = Load(File.ReadAllText($"{Folder}/jihlava_running.json"));
        for (int i = 0; i < (Rows - SavedRow) * TicksPerRow; i++)
            copy.Advance(Tick);
        if (JsonSerializer.Serialize(Listed(copy), Options) != JsonSerializer.Serialize(Listed(fleet), Options))
            throw new InvalidOperationException("The saved game went on in another way");
        foreach (var train in fleet.Trains.Values.Where(t => t.Driven > 0f))
            GD.Print($"  {train.Name} ({train.Vehicles[0].Icon}): {train.Driven:0} m, {train.Trip?.Problem ?? train.Notice ?? "on its way"}");
    }

    /// <summary>Where the trains with a locomotive are and what they are doing.</summary>
    private static List<object> Listed(Fleet fleet) => fleet.Trains.Values.OrderBy(t => t.Id).Where(t => t.IsPowered).Select(t => (object)new
    {
        id = t.Id, on = Of(t.Way[^1].Travel), front = t.Front, speed = t.Speed, allowed = t.AllowedSpeed, reversed = t.IsReversed,
        driven = t.Driven, going = t.Trip != null, waits = t.Trip?.Problem, notice = t.Notice, middle = Of(fleet.StancesOf(t)[0].Middle),
    }).ToList();
}
