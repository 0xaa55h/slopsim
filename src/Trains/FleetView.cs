using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Signals;
using Slopsim.Tracks;

namespace Slopsim.Trains;

/// <summary>Owns the fleet, lets it drive, draws it and makes it heard.</summary>
public partial class FleetView : Node3D
{
    private const float SoundHeight = 2f;

    [Export] public SignalView Signals { get; set; } = null!;

    public Fleet Fleet { get; private set; } = null!;

    // By the number of the vehicle, so that they stay when trains are joined or divided.
    private readonly Dictionary<int, VehicleModel> _models = new();
    private readonly Dictionary<int, TrainSound> _sounds = new();
    private readonly List<VehicleModel> _ghost = [];
    private IReadOnlyList<VehicleType> _ghostVehicles = [];

    public override void _Ready()
    {
        Fleet = new Fleet(Signals.Interlocking);
        Fleet.Changed += Refresh;
        // Refitting track may put up or take down the wire.
        Signals.Tracks.Network.Changed += Refresh;
    }

    public override void _Process(double delta)
    {
        foreach (var train in Fleet.Advance((float)delta))
            Stand(train);
    }

    /// <summary>The vehicle at the leading end of a train, and whether it goes with its rear end first.</summary>
    public (VehicleModel Model, bool IsRearFirst) LeaderOf(Train train)
    {
        var car = train.Cars[train.IsReversed ? ^1 : 0];
        return (_models[car.Id], car.IsTurned != train.IsReversed);
    }

    /// <summary>Shows how a train would stand, before it is placed.</summary>
    public void ShowGhost(TrackPosition position, bool forward, IReadOnlyList<VehicleType> vehicles)
    {
        if (Fleet.StancesAt(position, forward, vehicles) is not { } stances)
            return;
        if (!_ghostVehicles.SequenceEqual(vehicles))
        {
            foreach (var model in _ghost)
                model.QueueFree();
            _ghost.Clear();
            _ghostVehicles = vehicles.ToList();
            _ghost.AddRange(Create(_ghostVehicles));
        }
        Stand(_ghost, stances);
        foreach (var model in _ghost)
            model.Visible = true;
    }

    public void HideGhost()
    {
        foreach (var model in _ghost)
            model.Visible = false;
    }

    private void Refresh()
    {
        var present = Fleet.Trains.Values.SelectMany(t => t.Cars).Select(c => c.Id).ToHashSet();
        foreach (int id in _models.Keys.Where(id => !present.Contains(id)).ToList())
        {
            _models.Remove(id, out var model);
            model!.QueueFree();
        }
        foreach (int id in _sounds.Keys.Where(id => !Fleet.Trains.ContainsKey(id)).ToList())
        {
            _sounds.Remove(id, out var sound);
            sound!.QueueFree();
        }
        foreach (var train in Fleet.Trains.Values)
        {
            foreach (var car in train.Cars)
                if (!_models.ContainsKey(car.Id))
                    _models[car.Id] = Create([car.Type])[0];
            if (!_sounds.ContainsKey(train.Id) && TrainSound.For(train) is { } sound)
            {
                _sounds[train.Id] = sound;
                AddChild(sound);
            }
            Stand(train);
        }
    }

    private List<VehicleModel> Create(IReadOnlyList<VehicleType> vehicles)
    {
        var models = vehicles.Select(v => v.CreateModel()).ToList();
        foreach (var model in models)
            AddChild(model);
        return models;
    }

    private void Stand(Train train)
    {
        var stances = Fleet.StancesOf(train);
        for (int i = 0; i < stances.Count; i++)
            Stand(_models[train.Cars[i].Id], train.Cars[i].IsTurned ? stances[i].Turned : stances[i]);
        if (_sounds.TryGetValue(train.Id, out var sound))
            sound.Position = TrackMesher.ToWorld(stances[train.IsReversed ? ^1 : 0].Middle, SoundHeight);
    }

    private void Stand(IReadOnlyList<VehicleModel> models, IReadOnlyList<Stance> stances)
    {
        for (int i = 0; i < models.Count; i++)
            Stand(models[i], stances[i]);
    }

    private void Stand(VehicleModel model, Stance stance) =>
        model.Stand(stance, Signals.Tracks.Network.Segments[stance.SegmentId].Equipment.Catenary != Catenary.None);
}
