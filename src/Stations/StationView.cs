using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Tracks;

namespace Slopsim.Stations;

/// <summary>Keeps the models of platforms, crosswalks, buildings and buffer stops up to date.</summary>
public partial class StationView : Node3D
{
    [Export] public TrackView Tracks { get; set; } = null!;

    private readonly Dictionary<int, (Platform Platform, IReadOnlyList<Vector2> Dips, FarSide Far, string Station, Node3D Model)> _platforms = new();
    private readonly Dictionary<int, (StationBuilding Building, float Floor, string Station, Node3D Model)> _buildings = new();
    private readonly Dictionary<int, (Crosswalk Crosswalk, CrosswalkLayout Layout, Node3D Model)> _crosswalks = new();
    private readonly Dictionary<int, (Transform3D Place, bool IsOld, Node3D Model)> _stops = new();

    private TrackNetwork Network => Tracks.Network;

    public override void _Ready()
    {
        Network.Changed += Refresh;
        // The map may have its own track already.
        Refresh();
    }

    private void Refresh()
    {
        RefreshPlatforms();
        RefreshBuildings();
        RefreshCrosswalks();
        RefreshStops();
    }

    private void RefreshPlatforms()
    {
        // Track beside them may have come or gone, and their station may have another name.
        var sides = Network.Platforms.Values.ToDictionary(p => p.Id, p => p.FarSide(Network));
        foreach (var (id, shown) in _platforms.ToList())
        {
            if (ReferenceEquals(Network.Platforms.GetValueOrDefault(id), shown.Platform)
                && shown.Platform.DipsAt(Network.Crosswalks.Values).SequenceEqual(shown.Dips)
                && sides[id].IsSame(shown.Far) && NameOf(shown.Platform.StationId) == shown.Station)
                continue;
            shown.Model.QueueFree();
            _platforms.Remove(id);
        }
        foreach (var platform in Network.Platforms.Values)
        {
            if (_platforms.ContainsKey(platform.Id))
                continue;
            var dips = platform.DipsAt(Network.Crosswalks.Values);
            string station = NameOf(platform.StationId);
            var model = new PlatformModel(platform, dips, sides[platform.Id], station);
            AddChild(model);
            _platforms[platform.Id] = (platform, dips, sides[platform.Id], station, model);
        }
    }

    private string NameOf(int station) => Network.Stations.GetValueOrDefault(station)?.Name ?? "";

    private void RefreshBuildings()
    {
        foreach (var (id, shown) in _buildings.ToList())
        {
            if (ReferenceEquals(Network.Buildings.GetValueOrDefault(id), shown.Building)
                && BuildingModel.FloorOf(Network, shown.Building) == shown.Floor && NameOf(shown.Building.StationId) == shown.Station)
                continue;
            shown.Model.QueueFree();
            _buildings.Remove(id);
        }
        foreach (var building in Network.Buildings.Values)
        {
            if (_buildings.ContainsKey(building.Id))
                continue;
            float floor = BuildingModel.FloorOf(Network, building);
            string station = NameOf(building.StationId);
            var model = new BuildingModel(building, floor, station);
            AddChild(model);
            _buildings[building.Id] = (building, floor, station, model);
        }
    }

    private void RefreshCrosswalks()
    {
        // Tracks and platforms on the way decide what it looks like.
        var layouts = Network.Crosswalks.Values.ToDictionary(c => c.Id, c => CrosswalkLayout.Of(Network, c));
        foreach (var (id, shown) in _crosswalks.ToList())
        {
            if (layouts.TryGetValue(id, out var layout) && layout.IsSame(shown.Layout)
                && ReferenceEquals(Network.Crosswalks[id], shown.Crosswalk))
                continue;
            shown.Model.QueueFree();
            _crosswalks.Remove(id);
        }
        foreach (var crosswalk in Network.Crosswalks.Values)
        {
            if (_crosswalks.ContainsKey(crosswalk.Id))
                continue;
            var model = new MeshInstance3D { Name = $"Crosswalk{crosswalk.Id}", Mesh = CrosswalkModel.Build(crosswalk, layouts[crosswalk.Id]) };
            AddChild(model);
            _crosswalks[crosswalk.Id] = (crosswalk, layouts[crosswalk.Id], model);
        }
    }

    private void RefreshStops()
    {
        var wanted = Network.DeadEnds().ToDictionary(e => e.Node.Id, e => (
            Place: TrackMesher.Place(new TrackCurve(e.Node.Position, e.Heading, 0f, 0f), 0f),
            IsOld: e.Segment.Equipment.Sleepers == Sleepers.Wood));
        foreach (var (id, shown) in _stops.ToList())
        {
            if (wanted.TryGetValue(id, out var same) && same == (shown.Place, shown.IsOld))
                continue;
            shown.Model.QueueFree();
            _stops.Remove(id);
        }
        foreach (var (id, (place, isOld)) in wanted)
        {
            if (_stops.ContainsKey(id))
                continue;
            var model = new MeshInstance3D { Name = $"BufferStop{id}", Mesh = BufferStop.Model(isOld), Transform = place };
            AddChild(model);
            _stops[id] = (place, isOld, model);
        }
    }
}
