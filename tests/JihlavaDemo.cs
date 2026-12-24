using System;
using System.Collections.Generic;
using System.Linq;
using System.Text.Json;
using System.Threading.Tasks;
using Godot;
using Slopsim.Map;
using Slopsim.Signals;
using Slopsim.Stations;
using Slopsim.Tracks;
using Slopsim.Trains;

namespace Slopsim.Tests;

/// <summary>
/// The main station of Jihlava with its real track, signals and platforms, from OpenStreetMap by
/// way of tools/osm. Given a folder it sends some trains, saves screenshots and quits:
/// godot-mono --path . res://tests/JihlavaDemo.tscn -- /some/folder
/// </summary>
public partial class JihlavaDemo : Node
{
    private const string DataPath = "res://tests/data/jihlava.json";
    // In its place stands one of the game's own station buildings.
    private const long StationBuildingId = 37604098;

    private sealed record Station(
        IReadOnlyList<float[]> Joints, IReadOnlyList<float[]> Segments, IReadOnlyList<Signal> Signals, IReadOnlyDictionary<string, Vector2> Tracks,
        IReadOnlyList<(bool HasRoof, Vector2[] Outline)> Platforms, IReadOnlyList<Block> Buildings);

    private sealed record Signal(int Joint, bool Ahead, SignalType Type, string Name);

    private sealed record Block(long Id, string Kind, int Levels, Vector2[] Outline);

    private readonly Dictionary<string, TrackSignal> _signals = [];
    private Station _station = null!;
    private TrackNetwork _network = null!;
    private Fleet _fleet = null!;

    public override async void _Ready()
    {
        try
        {
            await Run();
        }
        catch (Exception e)
        {
            GD.PushError(e.ToString());
            GetTree().Quit(1);
        }
    }

    private async Task Run()
    {
        var folder = OS.GetCmdlineUserArgs().FirstOrDefault();
        // Screenshots wait for frames that would otherwise not be drawn.
        if (folder != null)
            OS.LowProcessorUsageMode = false;
        var main = GD.Load<PackedScene>("res://scenes/Main.tscn").Instantiate();
        AddChild(main);
        _network = main.GetNode<TrackView>("Tracks").Network;
        _fleet = main.GetNode<FleetView>("Trains").Fleet;
        _station = Read(FileAccess.GetFileAsString(DataPath));

        LoadTrack(main.GetNode<Terrain>("Terrain").Seed);
        foreach (var (hasRoof, outline) in _station.Platforms)
            AddPlatform(hasRoof, outline);
        var building = BuildingPlanner.Plan(_network, Middle(_station.Buildings.Single(b => b.Id == StationBuildingId).Outline), BuildingKind.Town, 0);
        if (building.Problem == null)
            _network.Add(building.Building);
        else
            GD.PushError($"Station building: {building.Problem}");
        foreach (int id in _network.Stations.Keys.ToList())
            _network.RenameStation(id, "Jihlava");
        AddChild(BuildBlocks());

        PlaceTrains();
        // The express from the north comes in on track 1.
        var express = Place(new Vector2(-331, -1310), true, VehicleType.Vectron, VehicleType.Bmpz, VehicleType.Bmpz, VehicleType.Bmpz, VehicleType.Bmpz);
        if (express != null && _fleet.Send(express, Destination.Joint(_signals["S1"].NodeId)) is { IsValid: false } refused)
            GD.PushError($"Express: {refused.Problem}");

        var rig = main.GetNode<CameraRig>("CameraRig");
        rig.JumpTo(new Vector3(-30, 0, -60), 190f);
        if (folder != null)
            await Shoot(folder, main, rig, express);
    }

    private void LoadTrack(int seed)
    {
        // The map's own track into its tunnels stays.
        var saved = _network.Save();
        int id = saved.NextId;
        var nodes = _station.Joints.Select(j => new TrackNode(id++, new Vector2(j[0], j[1]), j[2])).ToList();
        var segments = _station.Segments.Select(s => new TrackSegment(
            id++, new TrackCurve(new Vector2(s[2], s[3]), s[4], s[5], s[6]), nodes[(int)s[0]].Id, nodes[(int)s[1]].Id,
            new TrackEquipment(s[7] > 0f ? Catenary.Ac25kV : Catenary.None, Sleepers: s[8] > 0f ? Sleepers.Wood : Sleepers.Concrete))).ToList();
        var signals = new List<TrackSignal>();
        foreach (var signal in _station.Signals)
        {
            var placed = new TrackSignal(id++, nodes[signal.Joint].Id, signal.Ahead, signal.Type);
            // The next station has an S of its own.
            _signals.TryAdd(signal.Name, placed);
            signals.Add(placed);
        }

        // No tree grows through a roof.
        var plants = new Vegetation(seed);
        var areas = _station.Buildings.Select(b => (b.Outline, Bounds: Bounds(b.Outline).Grow(2f))).ToList();
        var squares = areas.SelectMany(a => new[] { a.Bounds.Position, a.Bounds.End, new(a.Bounds.Position.X, a.Bounds.End.Y), new(a.Bounds.End.X, a.Bounds.Position.Y) })
            .Select(p => Vegetation.SquareAt(p, Vegetation.WoodSquare)).Distinct();
        var felled = squares.SelectMany(plants.TreesIn).Where(t => areas.Any(a => a.Bounds.HasPoint(t.Place)))
            .Select(t => (Vector2)Vegetation.CellOf(t.Place)).Distinct().ToList();

        _network.Load(saved with
        {
            Nodes = [.. saved.Nodes, .. nodes], Segments = [.. saved.Segments, .. segments],
            Signals = [.. saved.Signals, .. signals], Felled = felled, NextId = id,
        });
    }

    private void AddPlatform(bool hasRoof, Vector2[] outline)
    {
        // Along its longest direction, from a little inside one end to the other.
        var (first, last) = outline.SelectMany(a => outline.Select(b => (a, b))).MaxBy(p => p.a.DistanceSquaredTo(p.b));
        var along = (last - first).Normalized();
        Vector2 Across(float metres)
        {
            var near = outline.Where(p => Mathf.Abs((p - first).Dot(along) - metres) < 25f).ToList();
            var side = TrackCurve.RightOf(along.Angle());
            return first + along * metres + side * (near.Max(p => (p - first).Dot(side)) + near.Min(p => (p - first).Dot(side))) / 2f;
        }
        // Beside a single track it is as wide as it really is; between two it fills the room.
        float length = first.DistanceTo(last);
        float area = Mathf.Abs(Enumerable.Range(0, outline.Length).Sum(i => outline[i].Cross(outline[(i + 1) % outline.Length]))) / 2f;
        float width = Mathf.Clamp(area / length, 2.5f, 8f);
        // Where the tracks come together at its ends, the game's platforms need more room than there is.
        var plans = from style in new[] { StationStyle.Modern, StationStyle.Old }
                    from cut in new[] { 4f, 12f, 20f, 30f, 45f }
                    select PlanPlatform(Across(cut), Across(length - cut), new PlatformWish(style, hasRoof && style == StationStyle.Modern, width));
        if (plans.FirstOrDefault(p => p.IsValid) is { } plan)
            _network.Add(plan.Platform!);
        else
            GD.PushError($"No platform fits at {first}");
    }

    private PlatformPlan PlanPlatform(Vector2 from, Vector2 to, PlatformWish wish)
    {
        if (_network.Find(from, 12f) is not { } beside)
            return new PlatformPlan(null, "No track");
        var start = _network.Segments[beside.SegmentId].Curve.PointAt(beside.Distance);
        return PlatformPlanner.Plan(_network, start, from - start, to, wish);
    }

    private void PlaceTrains()
    {
        PlaceOn("5b", VehicleType.Orchestrion, VehicleType.Trailer010);
        PlaceOn("7", VehicleType.EsoCeskeDrahy, VehicleType.Bpee, VehicleType.Bpee, VehicleType.Bpee);
        PlaceOn("9", [.. VehicleType.RegionovaTrio.Unit]);
        PlaceOn("11", [.. VehicleType.Regionova814.Unit]);
        PlaceOn("13", VehicleType.BrejlovecCeskeDrahy, VehicleType.Bpee, VehicleType.Bpee);
        PlaceOn("6", VehicleType.VectronDb, VehicleType.OpenWagon, VehicleType.OpenWagon, VehicleType.OpenWagon, VehicleType.OpenWagon, VehicleType.OpenWagon, VehicleType.OpenWagon);
        PlaceOn("8", [.. Enumerable.Repeat(VehicleType.FlatWagon, 6)]);
        PlaceOn("12", [.. Enumerable.Repeat(VehicleType.OpenWagon, 9)]);
        PlaceOn("14", VehicleType.OpenWagon, VehicleType.OpenWagon, VehicleType.FlatWagon, VehicleType.FlatWagon, VehicleType.OpenWagon);
        PlaceOn("18", VehicleType.Kocour);
        PlaceOn("16a", VehicleType.KocourRebuilt);
        PlaceOn("17", VehicleType.EsoOriginal);
        PlaceOn("3a", VehicleType.BrejlovecWhiteCabs);
    }

    private Train? PlaceOn(string track, params VehicleType[] vehicles) => Place(_station.Tracks[track], true, vehicles);

    /// <param name="south">Which way the first vehicle looks.</param>
    private Train? Place(Vector2 near, bool south, params VehicleType[] vehicles)
    {
        var at = _network.Find(near, 5f)!.Value;
        bool leads = Mathf.Sin(_network.Segments[at.SegmentId].Curve.HeadingAt(at.Distance)) > 0f;
        try
        {
            return _fleet.Place(at, leads == south, vehicles);
        }
        catch (ArgumentException e)
        {
            GD.PushError($"{vehicles[0].Name} at {near}: {e.Message}");
            return null;
        }
    }

    /// <summary>Plain bodies on the outlines of the buildings around.</summary>
    private MeshInstance3D BuildBlocks()
    {
        var plaster = new Color[] { new("d9cdb4"), new("cfc3b0"), new("d8d3c8"), new("c9b79c"), new("bfb8ae") };
        var roofs = new Color[] { new("6d5148"), new("5d5a58"), new("77604f") };
        var tool = new SurfaceTool();
        tool.Begin(Mesh.PrimitiveType.Triangles);
        void Add(Vector3 point, Vector3 normal, Color color)
        {
            tool.SetNormal(normal);
            tool.SetColor(color);
            tool.AddVertex(point);
        }
        // One quad on a wall, a little before it.
        void AddPane(Vector2 from, Vector2 to, Vector2 facing, float bottom, float top, Color color)
        {
            var (a, b) = (from + facing * 0.04f, to + facing * 0.04f);
            var normal = new Vector3(facing.X, 0f, facing.Y);
            foreach (var (p, y) in new[] { (b, bottom), (b, top), (a, bottom), (b, top), (a, top), (a, bottom) })
                Add(new Vector3(p.X, y, p.Y), normal, color);
        }
        // Halls have a strip of glass below the roof, houses rows of windows.
        void AddWindows(Vector2 a, Vector2 b, Vector2 facing, float height, bool isHall)
        {
            float length = a.DistanceTo(b);
            var along = (b - a) / length;
            var glass = new Color("3d4a55");
            if (height < 4f || length < 3f)
                return;
            if (isHall)
            {
                AddPane(a + along, b - along, facing, height - 2.6f, height - 1.2f, glass);
                return;
            }
            int count = Mathf.FloorToInt(length / 3f);
            for (float floor = 0.9f; floor + 2.2f < height; floor += 3.2f)
                for (int i = 0; i < count; i++)
                {
                    var middle = a + along * length * (i + 0.5f) / count;
                    AddPane(middle - along * 0.6f, middle + along * 0.6f, facing, floor, floor + 1.5f, glass);
                }
        }
        // The roofs over the platforms are not houses, the platforms have their own.
        foreach (var block in _station.Buildings.Where(b => b.Id != StationBuildingId && b.Kind != "roof"))
        {
            var outline = Geometry2D.IsPolygonClockwise(block.Outline) ? block.Outline.Reverse().ToArray() : block.Outline;
            var triangles = Geometry2D.TriangulatePolygon(outline);
            if (triangles.Length == 0)
                continue;
            var size = Bounds(outline).Size;
            float room = size.X * size.Y;
            float height = block.Levels > 0 ? block.Levels * 3.3f + 1f : room switch { < 60f => 2.8f, < 400f => 6.5f, < 4000f => 8f, _ => 10f };
            var wall = room > 4000f ? new Color("a9adb0") : plaster[block.Id % plaster.Length];
            var roof = room > 1500f ? new Color("6f7377") : roofs[block.Id % roofs.Length];
            for (int i = 0; i < triangles.Length; i += 3)
            {
                var corners = new[] { outline[triangles[i]], outline[triangles[i + 1]], outline[triangles[i + 2]] };
                // The front of a triangle is where its corners go round clockwise, here seen from above.
                if ((corners[1] - corners[0]).Cross(corners[2] - corners[0]) < 0f)
                    Array.Reverse(corners);
                foreach (var corner in corners)
                    Add(new Vector3(corner.X, height, corner.Y), Vector3.Up, roof);
            }
            for (int i = 0; i < outline.Length; i++)
            {
                var (a, b) = (outline[i], outline[(i + 1) % outline.Length]);
                var along = (b - a).Normalized();
                var out2 = new Vector2(along.Y, -along.X);
                if (Geometry2D.IsPointInPolygon((a + b) / 2f + out2 * 0.05f, outline))
                    (out2, a, b) = (-out2, b, a);
                var normal = new Vector3(out2.X, 0f, out2.Y);
                Vector3 At(Vector2 p, float y) => new(p.X, y, p.Y);
                AddWindows(a, b, out2, height, room > 1500f);
                foreach (var point in new[] { At(a, 0f), At(a, height), At(b, height), At(a, 0f), At(b, height), At(b, 0f) }.Reverse())
                    Add(point, normal, wall);
            }
        }
        return new MeshInstance3D
        {
            Name = "Town", Mesh = tool.Commit(),
            MaterialOverride = new StandardMaterial3D { VertexColorUseAsAlbedo = true, VertexColorIsSrgb = true, Roughness = 0.9f },
        };
    }

    private async Task Shoot(string folder, Node main, CameraRig rig, Train? express)
    {
        async Task Shot(string name)
        {
            await ToSignal(GetTree().CreateTimer(0.6), SceneTreeTimer.SignalName.Timeout);
            await ToSignal(RenderingServer.Singleton, RenderingServer.SignalName.FramePostDraw);
            GetViewport().GetTexture().GetImage().SavePng($"{folder}/jihlava_{name}.png");
        }
        int EndNear(float x, float z) => _network.Nodes.Values.MinBy(n => n.Position.DistanceSquaredTo(new Vector2(x, z)))!.Id;
        void Drive(string what, Train? train, string signal, int? node = null)
        {
            if (train == null)
                return;
            var plan = train.Trip == null ? _fleet.Send(train, Destination.Joint(node ?? _signals[signal].NodeId)) : null;
            float time = 0f;
            for (; time < 600f && train.Trip != null; time += 0.1f)
                _fleet.Advance(0.1f);
            GD.Print($"{what} to {signal}: {plan?.Problem ?? train.Notice ?? train.Trip?.Problem} after {time:0} s");
        }

        await Shot("start");
        rig.JumpTo(new Vector3(-60, 0, -300), 900f);
        await Shot("whole");
        rig.JumpTo(new Vector3(-20, 0, 60), 130f);
        await Shot("south");
        rig.JumpTo(new Vector3(-130, 0, -600), 150f);
        await Shot("north");
        rig.JumpTo(new Vector3(-20, 0, -20), 60f);
        await Shot("building");
        Drive("express", express, "S1");
        var trains = _fleet.Trains.Values.Where(t => t.IsPowered).ToDictionary(t => t.Vehicles[0]);
        Drive("shunter", trains.GetValueOrDefault(VehicleType.Kocour), "Lc18");
        Drive("railcar", trains.GetValueOrDefault(VehicleType.Orchestrion), "the line south-east", EndNear(1354, 831));
        Drive("freight", trains.GetValueOrDefault(VehicleType.VectronDb), "L4");
        Drive("diesel", trains.GetValueOrDefault(VehicleType.BrejlovecCeskeDrahy), "the line north", EndNear(-256, -1716));
        CheckWays(EndNear);
        rig.JumpTo(new Vector3(-20, 0, -90), 110f);
        await Shot("arrived");
        double before = Time.GetTicksMsec();
        int drawn = Engine.GetFramesDrawn();
        await ToSignal(GetTree().CreateTimer(3), SceneTreeTimer.SignalName.Timeout);
        GD.Print($"frames: {(Engine.GetFramesDrawn() - drawn) * 1000 / (Time.GetTicksMsec() - before):0}, draw calls: {RenderingServer.GetRenderingInfo(RenderingServer.RenderingInfo.TotalDrawCallsInFrame)}");
        main.GetNode<CanvasLayer>("TrackPanel").Visible = false;
        var camera = new Camera3D { Fov = 55f, Far = 4000f, Environment = FilmView.CreateDaylight() };
        AddChild(camera);
        camera.MakeCurrent();
        foreach (var (name, from, to) in new (string, Vector3, Vector3)[]
        {
            ("near_throat", new(66, 13, 262), new(28, 0, 90)), ("near_platforms", new(4, 4, -8), new(-45, 1, -190)),
            ("near_yard", new(40, 12, -60), new(-30, 0, -260)), ("near_north", new(-170, 16, -740), new(-120, 0, -560)),
        })
        {
            camera.LookAtFromPosition(from, to);
            await Shot(name);
        }
        GetTree().Quit();
    }

    /// <summary>Tells from which numbered tracks a train cannot leave the station.</summary>
    private void CheckWays(Func<float, float, int> endNear)
    {
        var lines = new[] { endNear(-256, -1716), endNear(-929, 1073), endNear(1354, 831) };
        foreach (var (name, place) in _station.Tracks.OrderBy(t => t.Key))
        {
            var at = _network.Find(place, 5f)!.Value;
            var ways = new[] { true, false }.SelectMany(forward => lines.Where(line => PathFinder.Search(
                _network, [new TrackTravel(at.SegmentId, forward)], t => _network.NodeAtEnd(t).Id == line, _ => false) != null)).Distinct().Count();
            if (ways < 3)
                GD.Print($"track {name}: {ways} of 3 lines");
        }
    }

    private static Vector2 Middle(Vector2[] outline) => Bounds(outline).GetCenter();

    private static Rect2 Bounds(Vector2[] outline) => outline.Aggregate(new Rect2(outline[0], Vector2.Zero), (box, p) => box.Expand(p));

    private static Station Read(string text)
    {
        using var document = JsonDocument.Parse(text);
        var root = document.RootElement;
        static Vector2 Point(JsonElement e) => new(e[0].GetSingle(), e[1].GetSingle());
        static Vector2[] Outline(JsonElement e) => e.GetProperty("outline").EnumerateArray().Select(Point).ToArray();
        List<float[]> Numbers(string name) => root.GetProperty(name).EnumerateArray().Select(row => row.EnumerateArray().Select(v => v.GetSingle()).ToArray()).ToList();
        return new Station(
            Numbers("joints"), Numbers("segments"),
            root.GetProperty("signals").EnumerateArray().Select(s => new Signal(s[0].GetInt32(), s[1].GetBoolean(), Enum.Parse<SignalType>(s[2].GetString()!), s[3].GetString()!)).ToList(),
            root.GetProperty("tracks").EnumerateArray().ToDictionary(t => t[0].GetString()!, t => new Vector2(t[1].GetSingle(), t[2].GetSingle())),
            root.GetProperty("platforms").EnumerateArray().Select(p => (p.GetProperty("roof").GetBoolean(), Outline(p))).ToList(),
            root.GetProperty("buildings").EnumerateArray().Select(b => new Block(
                b.GetProperty("id").GetInt64(), b.GetProperty("kind").GetString()!, b.GetProperty("levels").GetInt32(), Outline(b))).ToList());
    }
}
