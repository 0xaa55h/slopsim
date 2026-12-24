using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Stations;
using Slopsim.Tracks;

namespace Slopsim.Signals;

/// <summary>Owns the interlocking and draws signals, set routes and occupied track.</summary>
public partial class SignalView : Node3D
{
    /// <summary>Metres from the track's centre to a signal.</summary>
    public const float SideOffset = 2.5f;

    [Export] public TrackView Tracks { get; set; } = null!;

    public Interlocking Interlocking { get; private set; } = null!;
    public SignalPaint Paint { get; } = new();
    public ElectricSignView ElectricSigns { get; private set; } = null!;

    private readonly Dictionary<TrackSignal, (SignalMount Mount, float Ground, float? Room, bool IsFaced, SignalModel Model)> _models = new();
    // What the models were built for.
    private (object, object, object, object, object)? _built;
    private Node3D _ribbons = new();
    private double _time;
    private bool _showsRoutes = true;

    /// <summary>Whether set routes and occupied track are marked with ribbons.</summary>
    public bool ShowsRoutes
    {
        get => _showsRoutes;
        set => _ribbons.Visible = _showsRoutes = value;
    }

    private readonly StandardMaterial3D _locked = Ribbon(new Color(1f, 0.85f, 0.2f));
    private readonly StandardMaterial3D _occupied = Ribbon(new Color(1f, 0.15f, 0.1f));

    public override void _Ready()
    {
        Interlocking = new Interlocking(Tracks.Network);
        Interlocking.Changed += Refresh;
        AddChild(_ribbons);
        AddChild(ElectricSigns = new ElectricSignView(Tracks, Interlocking));
    }

    public override void _Process(double delta)
    {
        _time += delta;
        Paint.Flash(_time);
    }

    /// <summary>Where a signal stands on the ground.</summary>
    public Vector2 FootOf(TrackSignal signal) => Tracks.Network.Nodes[signal.NodeId].Position
        + TrackCurve.RightOf(Tracks.Network.HeadingOf(signal)) * SideOffset;

    /// <summary>Height of what a signal beside this place stands on, which may be a platform.</summary>
    public static float GroundBeside(TrackNetwork network, Vector2 onTrack, float heading) =>
        Ground.HeightAt(network, onTrack + TrackCurve.RightOf(heading) * SideOffset);

    /// <summary>Metres between that and a platform's roof above it, or null in the open.</summary>
    public static float? RoomBeside(TrackNetwork network, Vector2 onTrack, float heading) =>
        Ground.RoomAt(network, onTrack + TrackCurve.RightOf(heading) * SideOffset);

    /// <summary>Puts a model beside a place on the track, or up on what holds it there.</summary>
    public static Transform3D PlaceFor(SignalModel model, Vector2 onTrack, float heading, float ground)
    {
        var (forward, right) = model.Mount switch
        {
            // The catenary's mast takes the place of its own, behind the head.
            SignalMount.Pole => (SignalModel.MastDepth * model.Size, OverheadPlanner.PoleOffset),
            SignalMount.Beam => (-OverheadModel.BeamDepth / 2f - SignalModel.HangerDepth * model.Size, SideOffset),
            _ => (0f, SideOffset),
        };
        return TrackMesher.Place(new TrackCurve(onTrack, heading, 0f, 0f), forward, right,
            model.Mount switch { SignalMount.Beam => OverheadModel.BeamBottom - model.Top * model.Size, SignalMount.Pole => 0f, _ => ground })
            .ScaledLocal(Vector3.One * model.Size);
    }

    private void Refresh()
    {
        var network = Tracks.Network;
        // Trains change routes all the time, but not what signals stand on.
        var around = (network.Signals, network.Nodes, network.Platforms, network.Crosswalks, Tracks.Overheads);
        if (_built is not var (signals, nodes, platforms, crosswalks, overheads) || !ReferenceEquals(signals, around.Signals) || !ReferenceEquals(nodes, around.Nodes)
            || !ReferenceEquals(platforms, around.Platforms) || !ReferenceEquals(crosswalks, around.Crosswalks) || !ReferenceEquals(overheads, around.Overheads))
        {
            BuildModels();
            _built = around;
        }
        foreach (var (signal, built) in _models)
            built.Model.Show(Interlocking.AspectOf(signal));
        ShowRibbons();
    }

    private void BuildModels()
    {
        var network = Tracks.Network;
        // Signals never move, so a model stays right as long as its record and what holds it do.
        var current = network.Signals.Values.ToHashSet();
        foreach (var gone in _models.Keys.Where(s => !current.Contains(s)).ToList())
        {
            _models[gone].Model.QueueFree();
            _models.Remove(gone);
        }
        foreach (var signal in network.Signals.Values)
        {
            var mount = Tracks.MountOf(signal);
            bool isBuilt = _models.TryGetValue(signal, out var built);
            var (place, heading) = (network.Nodes[signal.NodeId].Position, network.HeadingOf(signal));
            float ground = GroundBeside(network, place, heading);
            var room = RoomBeside(network, place, heading);
            bool isFaced = network.SignalsAt(signal.NodeId).Any(s => s.Ahead != signal.Ahead && s.IsMain);
            if (!isBuilt || built.Mount != mount || built.Ground != ground || built.Room != room || built.IsFaced != isFaced)
            {
                if (isBuilt)
                    built.Model.QueueFree();
                var model = new SignalModel(signal.Type, signal.Speed, Paint, mount, room, isFaced);
                model.Transform = PlaceFor(model, place, heading, ground);
                AddChild(model);
                _models[signal] = (mount, ground, room, isFaced, model);
            }
        }
    }

    private void ShowRibbons()
    {
        var network = Tracks.Network;
        _ribbons.QueueFree();
        _ribbons = new Node3D { Name = "Ribbons", Visible = _showsRoutes };
        var marked = network.Segments.Values.ToLookup(
            s => Interlocking.Occupied.Contains(s.Id) ? _occupied : Interlocking.IsLocked(s.Id) ? _locked : null, s => s.Curve);
        foreach (var material in new[] { _occupied, _locked })
            if (marked[material].Any())
                _ribbons.AddChild(new MeshInstance3D
                {
                    Mesh = TrackMesher.Sweep(marked[material], material, new Vector2[] { new(-0.4f, 0.5f), new(0.4f, 0.5f) }),
                });
        AddChild(_ribbons);
    }

    private static StandardMaterial3D Ribbon(Color color) => new()
    {
        AlbedoColor = color, ShadingMode = BaseMaterial3D.ShadingModeEnum.Unshaded,
    };
}
