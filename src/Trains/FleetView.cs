using System;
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
    // The warning over a locomotive without power: metres up to its lower edge, and its size on the screen in pixels.
    private const float WarningHeight = 5.5f;
    private const float WarningPixels = 40f;

    [Export] public SignalView Signals { get; set; } = null!;

    public Fleet Fleet { get; private set; } = null!;

    // By the number of the vehicle, so that they stay when trains are joined or divided.
    private readonly Dictionary<int, VehicleModel> _models = new();
    private readonly Dictionary<int, TrainSound> _sounds = new();
    private readonly Dictionary<int, Sprite3D> _warnings = new();
    // Holds them, so that they can be hidden together.
    private readonly Node3D _warningLayer = new() { Name = "Warnings" };
    private readonly List<VehicleModel> _ghost = [];
    private IReadOnlyList<VehicleType> _ghostVehicles = [];

    public override void _Ready()
    {
        Fleet = new Fleet(Signals.Interlocking);
        Fleet.Changed += Refresh;
        // Refitting track may put up or take down the wire.
        Signals.Tracks.Network.Changed += Refresh;
        AddChild(_warningLayer);
        GetViewport().SizeChanged += ScaleWarnings;
        TreeExiting += () => GetViewport().SizeChanged -= ScaleWarnings;
    }

    /// <summary>Whether locomotives without power are marked.</summary>
    public bool ShowsWarnings
    {
        get => _warningLayer.Visible;
        set => _warningLayer.Visible = value;
    }

    /// <summary>Whether a vehicle is marked as having no power.</summary>
    public bool IsWarned(int carId) => _warnings.TryGetValue(carId, out var warning) && warning.IsVisibleInTree();

    /// <summary>How many times faster than real the time may pass. The first one is a pause.</summary>
    public static readonly int[] TimeSpeeds = [0, 1, 3, 10];

    public event Action? TimeChanged;

    /// <summary>How many times faster than real the time passes; 0 while the game is paused.</summary>
    public int TimeSpeed
    {
        get => _timeSpeed;
        set
        {
            if (_timeSpeed == value)
                return;
            if (value == 0)
                _speedBeforePause = _timeSpeed;
            _timeSpeed = value;
            foreach (var sound in _sounds.Values)
                sound.TimeSpeed = value;
            TimeChanged?.Invoke();
        }
    }

    private int _timeSpeed = 1;
    private int _speedBeforePause = 1;

    /// <summary>Stops the time, or lets it pass as fast as before.</summary>
    public void TogglePause() => TimeSpeed = TimeSpeed == 0 ? _speedBeforePause : 0;

    public override void _UnhandledInput(InputEvent @event)
    {
        if (@event is not InputEventKey { Pressed: true, CtrlPressed: false } key || key.IsEcho())
            return;
        // By place, as the number row gives letters on a Czech keyboard.
        if (key.PhysicalKeycode == Key.Space)
            TogglePause();
        else if ((int)key.PhysicalKeycode - (int)Key.Key0 is var number && number > 0 && number < TimeSpeeds.Length)
            TimeSpeed = TimeSpeeds[number];
    }

    public override void _Process(double delta)
    {
        if (TimeSpeed == 0)
            return;
        foreach (var train in Fleet.Advance((float)delta * TimeSpeed))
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
        for (int i = 0; i < _ghost.Count; i++)
            Stand(_ghost[i], vehicles[i], stances[i]);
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
            if (_warnings.Remove(id, out var warning))
                warning.QueueFree();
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
                sound.TimeSpeed = TimeSpeed;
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
            // Pantographs are only raised to a wire the vehicle can use.
            _models[train.Cars[i].Id].Stand(train.Cars[i].IsTurned ? stances[i].Turned : stances[i],
                train.Vehicles[i].Supplies.Count > 0 && Fleet.Power.IsFed(train, i));
        Warn(train, stances);
        if (_sounds.TryGetValue(train.Id, out var sound))
            sound.Position = TrackMesher.ToWorld(stances[train.IsReversed ? ^1 : 0].Middle, SoundHeight);
    }

    /// <summary>Marks the locomotives of a train that cannot go because none of them has power.</summary>
    private void Warn(Train train, IReadOnlyList<Stance> stances)
    {
        // One that moves is coasting through a neutral section.
        bool isDead = train is { IsPowered: true, Speed: 0f } && !Fleet.HasPower(train);
        for (int i = 0; i < stances.Count; i++)
        {
            bool isMarked = isDead && train.Vehicles[i].IsPowered;
            if (!_warnings.TryGetValue(train.Cars[i].Id, out var warning))
            {
                if (!isMarked)
                    continue;
                _warnings[train.Cars[i].Id] = warning = CreateWarning();
                _warningLayer.AddChild(warning);
            }
            warning.Visible = isMarked;
            if (isMarked)
                warning.Position = TrackMesher.ToWorld(stances[i].Middle, WarningHeight);
        }
    }

    private Sprite3D CreateWarning()
    {
        var picture = GD.Load<Texture2D>("res://icons/no_power.svg");
        return new Sprite3D
        {
            Texture = picture, Billboard = BaseMaterial3D.BillboardModeEnum.Enabled, FixedSize = true, PixelSize = WarningScale(picture),
            NoDepthTest = true, RenderPriority = 1, Shaded = false, TextureFilter = BaseMaterial3D.TextureFilterEnum.LinearWithMipmaps,
            // Its lower edge is at the place, so that it stays above the roof from any distance.
            Offset = new Vector2(0f, picture.GetHeight() / 2f),
        };
    }

    private void ScaleWarnings()
    {
        foreach (var warning in _warnings.Values)
            warning.PixelSize = WarningScale(warning.Texture);
    }

    /// <summary>The engine measures sprites of a fixed size by half the height of the screen, but the interface keeps its size in pixels.</summary>
    private float WarningScale(Texture2D picture) => 2f * WarningPixels / picture.GetHeight() / GetViewport().GetVisibleRect().Size.Y;

    /// <summary>One that is not on the track yet.</summary>
    private void Stand(VehicleModel model, VehicleType type, Stance stance) =>
        model.Stand(stance, type.Supplies.Contains(Signals.Tracks.Network.Segments[stance.SegmentId].Equipment.Catenary));
}
