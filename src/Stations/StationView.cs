using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Tracks;

namespace Slopsim.Stations;

/// <summary>Keeps the models of platforms, crosswalks and buffer stops up to date.</summary>
public partial class StationView : Node3D
{
    [Export] public TrackView Tracks { get; set; } = null!;

    private readonly Dictionary<int, (Platform Platform, IReadOnlyList<Vector2> Dips, Node3D Model)> _platforms = new();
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
        RefreshCrosswalks();
        RefreshStops();
    }

    private void RefreshPlatforms()
    {
        foreach (var (id, shown) in _platforms.ToList())
        {
            if (ReferenceEquals(Network.Platforms.GetValueOrDefault(id), shown.Platform)
                && shown.Platform.DipsAt(Network.Crosswalks.Values).SequenceEqual(shown.Dips))
                continue;
            shown.Model.QueueFree();
            _platforms.Remove(id);
        }
        foreach (var platform in Network.Platforms.Values)
        {
            if (_platforms.ContainsKey(platform.Id))
                continue;
            var dips = platform.DipsAt(Network.Crosswalks.Values);
            var model = new PlatformModel(platform, dips);
            AddChild(model);
            _platforms[platform.Id] = (platform, dips, model);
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
