using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Map;
using Slopsim.Signals;
using Slopsim.Stations;
using Slopsim.Trains;
using Slopsim.Ui;

namespace Slopsim.Tracks;

/// <summary>
/// Lays, refits and removes track with the mouse, hands signal work to <see cref="SignalTool"/>
/// and station work to <see cref="StationTool"/>, and with no tool chosen selects signals and trains.
/// </summary>
public partial class TrackTool : Node3D
{
    private const float PickMetres = 3f;
    private const float PickPixels = 14f;
    private const float DragPixels = 25f;
    private const float MastPixels = 7f;
    private const float GuideShown = 60f;

    [Export] public TrackView View { get; set; } = null!;
    [Export] public SignalView SignalView { get; set; } = null!;
    [Export] public FleetView Trains { get; set; } = null!;
    [Export] public TrackPanel Panel { get; set; } = null!;
    [Export] public CameraRig Rig { get; set; } = null!;
    [Export] public VegetationView Plants { get; set; } = null!;

    public TrackMode Mode { get; private set; }
    /// <summary>Where the track being laid begins, or null before the first click.</summary>
    public TrackAnchor? Start { get; private set; }

    /// <summary>The player wants to watch this train.</summary>
    public event Action<Train>? FilmWanted;

    /// <summary>What the player has clicked on, if it is still there.</summary>
    public TrackSignal? SelectedSignal => _signalId is { } id && Network.Signals.TryGetValue(id, out var signal) ? signal : null;
    public Train? SelectedTrain => _trainId is { } id && Trains.Fleet.Trains.TryGetValue(id, out var train) ? train : null;

    public Platform? SelectedPlatform => Network.Platforms.GetValueOrDefault(_platformId ?? 0);
    public StationBuilding? SelectedBuilding => Network.Buildings.GetValueOrDefault(_buildingId ?? 0);

    private TrackNetwork Network => View.Network;

    private const float SignalPickMetres = 1.8f;

    private SignalTool _signals = null!;
    private StationTool _stations = null!;
    private PlantTool _plants = null!;
    private Vector2 _mouse;
    // Where the button went down, if that click started a track or a part of a station.
    private Vector2? _dragFrom;
    private bool _besideLeft;
    private bool _crossoverFlipped;
    private bool _trainTurned;
    private int? _signalId;
    private int? _trainId;
    private int? _platformId;
    private int? _buildingId;
    // The vehicle in it that was clicked, if any.
    private int? _carId;
    // Floats above what is selected.
    private readonly MeshInstance3D _pointer = new()
    {
        Mesh = new CylinderMesh { TopRadius = 1.3f, BottomRadius = 0f, Height = 2.2f, RadialSegments = 4 },
        MaterialOverride = Glow(new Color(0.35f, 0.8f, 1f, 0.95f)),
        Visible = false,
    };
    private Node3D? _tripLine;
    private IReadOnlyList<TrackTravel>? _tripShown;
    // The part on the train's own segment gets shorter as it goes.
    private MeshInstance3D? _tripStart;
    private float _tripFrom;
    // Placed since the last change to the track, so that undo takes them away first.
    private readonly Stack<int> _placed = new();
    // The preview only has to be made again when the mouse, the view or the track has changed.
    private bool _previewOutdated = true;
    private (Transform3D Place, float Size) _previewCamera;
    private readonly Node3D _preview = new();
    private readonly MeshInstance3D _marker = new()
    {
        Mesh = new CylinderMesh { TopRadius = 1.4f, BottomRadius = 1.4f, Height = 0.05f },
        MaterialOverride = Glow(new Color(1f, 0.85f, 0.2f, 0.8f)),
        Visible = false,
    };
    private readonly StandardMaterial3D _good = Glow(new Color(0.3f, 1f, 0.45f, 0.65f), true);
    // What is planned is seen through trees, which will go when it is built.
    private readonly StandardMaterial3D _guide = Glow(new Color(0.35f, 0.75f, 1f, 0.9f));
    // Where a train will stand, seen through the roofs of platforms.
    private readonly StandardMaterial3D _standing = Glow(new Color(0.35f, 0.75f, 1f, 0.7f), true);
    private readonly StandardMaterial3D _bad = Glow(new Color(1f, 0.25f, 0.2f, 0.65f), true);

    public override void _Ready()
    {
        AddChild(_preview);
        AddChild(_marker);
        AddChild(_pointer);
        Panel.Info.Closed += Deselect;
        Panel.Info.Removed += RemoveSelected;
        Panel.Info.SignalChanged += (type, speed, isHung) =>
        {
            if (SelectedSignal is not { } signal)
                return;
            string? problem = (type, speed) == (signal.Type, signal.Speed) ? null : Trains.Fleet.FindStoppingProblem(signal.Id);
            if (type == SignalType.Block && signal.Type != type)
                problem ??= SignalView.Interlocking.FindFault(signal with { Type = type });
            if ((signal with { Type = type }).IsMain && Electrification.IsInsideNeutral(Network, Network.AnchorAt(Network.Nodes[signal.NodeId])))
                problem ??= SignalTool.InNeutral;
            if (problem != null)
                Panel.Info.Refuse(problem);
            else
                Network.ChangeSignal(signal.Id, type, speed, isHung);
        };
        Panel.Info.SignalTurned += () =>
        {
            if (SelectedSignal is not { } signal || !Network.CanTurnSignal(signal.Id))
                return;
            if (Trains.Fleet.FindStoppingProblem(signal.Id) is { } problem)
                Panel.Info.Refuse(problem);
            else
                _signalId = Network.TurnSignal(signal.Id).Id;
        };
        Panel.Info.DestinationWanted += () => Toggle(TrackMode.Destination);
        Panel.Info.CouplingWanted += () => Toggle(TrackMode.Couple);
        Panel.Info.CarPicked += i => _carId = SelectedTrain?.Cars[i].Id;
        Panel.Info.Uncoupled += i =>
        {
            if (SelectedTrain is { } train && Fleet.FindUncouplingProblem(train) == null)
                Trains.Fleet.Uncouple(train, i);
        };
        Panel.RosterPicked += Panel.ToggleRoster;
        Panel.Roster.CarPicked += ShowCar;
        Panel.Info.FilmWanted += Film;
        Panel.Info.CallOnWanted += () =>
        {
            if (SelectedTrain is { } train)
                Trains.Fleet.CallOn(train);
        };
        Panel.Info.TripCancelled += () =>
        {
            if (SelectedTrain is { } train)
                Trains.Fleet.Stop(train);
        };
        Panel.VehiclesChanged += () => _previewOutdated = true;
        Panel.ModePicked += Toggle;
        Panel.UndoPicked += Undo;
        Panel.Info.StationRenamed += Network.RenameStation;
        Panel.TimePicked += speed => Trains.TimeSpeed = speed;
        Trains.TimeChanged += () => Panel.ShowTime(Trains.TimeSpeed);
        // Undoing would take away vehicles that are part of another train by now.
        Trains.Fleet.Recoupled += () =>
        {
            _previewOutdated = true;
            _placed.Clear();
        };
        Network.Changed += () =>
        {
            _previewOutdated = true;
            _placed.Clear();
        };
        SignalView.Interlocking.Changed += () => _previewOutdated = true;
        _signals = new SignalTool(SignalView, Panel, this, (curve, good) => Highlight(curve, good ? _good : _bad),
            id => Trains.Fleet.FindStoppingProblem(id));
        _stations = new StationTool(Network, Panel, this, (curve, good, width, height) => Highlight(curve, good ? _good : _bad, width, height));
        _plants = new PlantTool(Network, Plants, Panel, Encircle, model => _preview.AddChild(model));
    }

    public override void _Input(InputEvent @event)
    {
        _previewOutdated = true;
        if (@event is InputEventMouse mouse)
            _mouse = mouse.Position;
    }

    public override void _UnhandledInput(InputEvent @event)
    {
        switch (@event)
        {
            case InputEventMouseButton { Pressed: true, ButtonIndex: MouseButton.Left }:
                // Whoever clicks the map has finished writing.
                GetViewport().GuiReleaseFocus();
                bool wasBuilding = IsBuilding;
                Click();
                _dragFrom = !wasBuilding && IsBuilding ? _mouse : null;
                break;
            case InputEventMouseButton { Pressed: false, ButtonIndex: MouseButton.Left }:
                // Dragging from start to end is as good as two clicks.
                if (IsBuilding && _dragFrom is { } from && _mouse.DistanceTo(from) > DragPixels)
                    Click();
                _dragFrom = null;
                _plants.End();
                break;
            case InputEventMouseMotion when _plants.IsWorking:
                if (GroundUnderMouse() is { } under)
                    _plants.Drag(under, _mouse);
                break;
            case InputEventMouseButton { Pressed: true, ButtonIndex: MouseButton.Right }:
            case InputEventKey { Pressed: true, Keycode: Key.Escape }:
                if (Start != null)
                    Start = null;
                else if (Mode == TrackMode.Off)
                    Deselect();
                else if (!_signals.Cancel() && !_stations.Cancel())
                    SetMode(TrackMode.Off);
                break;
            // Label, not position: Z and Y trade places on Czech keyboards.
            case InputEventKey { Pressed: true, Keycode: Key.Z, CtrlPressed: true }:
                Undo();
                break;
            case InputEventKey { Pressed: true, CtrlPressed: false } key when !key.IsEcho():
                if (key.Keycode == Key.T)
                    Toggle(TrackMode.Lay);
                else if (key.Keycode == Key.P)
                    Toggle(TrackMode.Paint);
                else if (key.Keycode == Key.X)
                    Toggle(TrackMode.Remove);
                else if (key.Keycode == Key.V)
                    Toggle(TrackMode.Crossover);
                else if (key.Keycode == Key.L)
                    Toggle(TrackMode.Train);
                else if (key.Keycode == Key.J && SelectedTrain is { IsPowered: true })
                    Toggle(TrackMode.Destination);
                else if (key.Keycode == Key.U && SelectedTrain is { IsPowered: true })
                    Toggle(TrackMode.Couple);
                else if (key.Keycode == Key.F)
                    Panel.ToggleRoster();
                else if (key.Keycode == Key.K)
                    Film();
                else if (key.Keycode == Key.N)
                    Toggle(TrackMode.Signal);
                else if (key.Keycode == Key.C)
                    Toggle(TrackMode.Route);
                else if (key.Keycode == Key.B)
                    Toggle(TrackMode.Platform);
                else if (key.Keycode == Key.M)
                    Toggle(TrackMode.Crosswalk);
                else if (key.Keycode == Key.I)
                    Toggle(TrackMode.Building);
                else if (key.Keycode == Key.Y)
                    Toggle(TrackMode.Plant);
                else if (key.Keycode == Key.O)
                    Toggle(TrackMode.Occupy);
                else if (key.Keycode == Key.R && Mode == TrackMode.Lay)
                    _besideLeft = !_besideLeft;
                else if (key.Keycode == Key.R && Mode == TrackMode.Crossover)
                    _crossoverFlipped = !_crossoverFlipped;
                else if (key.Keycode == Key.R && Mode == TrackMode.Train)
                    _trainTurned = !_trainTurned;
                else if (key.Keycode == Key.R && Mode == TrackMode.Building)
                    _stations.Turn();
                else if (key.Keycode == Key.R && Mode == TrackMode.Plant)
                    _plants.Vary();
                else if (key.Keycode == Key.R)
                    _signals.Flip();
                break;
        }
    }

    public override void _Process(double delta)
    {
        ShowSelected();
        // The camera can move under a still mouse.
        var camera = GetViewport().GetCamera3D();
        var view = (camera.GlobalTransform, camera.Size);
        if (!_previewOutdated && view == _previewCamera)
            return;
        _previewOutdated = false;
        _previewCamera = view;

        foreach (var child in _preview.GetChildren())
            child.QueueFree();
        _marker.Visible = false;
        _signals.HideGhost();
        _stations.HideGhost();
        Trains.HideGhost();

        string hint = "";
        bool overPanel = GetViewport().GuiGetHoveredControl() != null;
        if (!overPanel && GroundUnderMouse() is { } ground)
            hint = Mode switch
            {
                TrackMode.Lay => PreviewLaying(ground),
                TrackMode.Paint or TrackMode.Remove => PreviewPicked(ground),
                TrackMode.Crossover => PreviewCrossover(ground),
                TrackMode.Train => PreviewTrain(ground),
                TrackMode.Destination or TrackMode.Couple => PreviewDestination(ground),
                TrackMode.Off => PreviewSelecting(ground),
                TrackMode.Platform or TrackMode.Crosswalk or TrackMode.Building => _stations.Preview(Mode, ground),
                TrackMode.Plant => _plants.PreviewPlanting(ground),
                _ => _signals.Preview(Mode, ground, PickRange()),
            };
        Panel.ShowHint(hint, _mouse);
    }

    private bool IsSending => Mode is TrackMode.Destination or TrackMode.Couple;

    /// <summary>Whether something has its start but not its end yet.</summary>
    private bool IsBuilding => Start != null || _stations.HasStart;

    private void Toggle(TrackMode mode) => SetMode(Mode == mode ? TrackMode.Off : mode);

    private void SetMode(TrackMode mode)
    {
        Mode = mode;
        _previewOutdated = true;
        Start = null;
        _signals.Cancel();
        _stations.Cancel();
        _plants.End();
        if (mode is not (TrackMode.Off or TrackMode.Destination or TrackMode.Couple))
            Deselect();
        Panel.ShowMode(mode);
    }

    /// <summary>Drops the tool and whatever is selected, before another game is loaded.</summary>
    public void Reset()
    {
        SetMode(TrackMode.Off);
        Deselect();
        _placed.Clear();
    }

    private void Film()
    {
        if (SelectedTrain is not { } train)
            return;
        SetMode(TrackMode.Off);
        FilmWanted?.Invoke(train);
    }

    private void Deselect()
    {
        (_signalId, _trainId, _carId, _platformId, _buildingId) = (null, null, null, null, null);
        if (IsSending)
            SetMode(TrackMode.Off);
    }

    private void RemoveSelected()
    {
        if (SelectedSignal is { } signal)
        {
            if (Trains.Fleet.FindStoppingProblem(signal.Id) is { } problem)
            {
                Panel.Info.Refuse(problem);
                return;
            }
            Network.RemoveSignal(signal.Id);
        }
        else if (SelectedTrain is { } train)
            Trains.Fleet.Remove(train.Id);
        else if (SelectedPlatform is { } platform)
            Network.RemovePlatform(platform.Id);
        else if (SelectedBuilding is { } building)
            Network.RemoveBuilding(building.Id);
        Deselect();
    }

    private void Select(Vector2 ground)
    {
        var train = Trains.Fleet.Find(ground);
        var signal = train == null ? _signals.FindSignal(ground, PickRange()) : null;
        bool isStation = train == null && signal == null;
        _buildingId = isStation ? _stations.FindBuilding(ground)?.Id : null;
        _platformId = isStation && _buildingId == null ? _stations.FindPlatform(ground)?.Id : null;
        (_trainId, _signalId, _carId) = (train?.Id, signal?.Id, null);
        if (train != null)
            _carId = Trains.Fleet.StancesOf(train).Zip(train.Cars).MinBy(c => c.First.Middle.DistanceTo(ground)).Second.Id;
    }

    /// <summary>Selects a vehicle from the list and looks at it.</summary>
    private void ShowCar(int trainId, int carId)
    {
        if (!Trains.Fleet.Trains.TryGetValue(trainId, out var train))
            return;
        SetMode(TrackMode.Off);
        Deselect();
        (_trainId, _carId) = (trainId, carId);
        Rig.JumpTo(TrackMesher.ToWorld(Trains.Fleet.StancesOf(train)[IndexOf(train, carId) ?? 0].Middle));
    }

    private static int? IndexOf(Train train, int? carId)
    {
        for (int i = 0; i < train.Cars.Count; i++)
            if (train.Cars[i].Id == carId)
                return i;
        return null;
    }

    /// <summary>Keeps the window, the pointer and the line of the trip up to date.</summary>
    private void ShowSelected()
    {
        var control = SignalView.Interlocking;
        var place = Vector3.Zero;
        Trip? trip = null;
        if (SelectedTrain is { } train)
        {
            int? car = IndexOf(train, _carId);
            Panel.Info.ShowTrain(train, Trains.Fleet, Mode, car);
            var stances = Trains.Fleet.StancesOf(train);
            place = TrackMesher.ToWorld(stances[car ?? stances.Count / 2].Middle, 7f);
            trip = train.Trip;
        }
        else if (SelectedSignal is { } signal)
        {
            bool isRouted = control.Routes.Any(r => r.StartSignal == signal.Id || r.Path.Any(t => Network.SignalAtEnd(t)?.Id == signal.Id));
            Panel.Info.ShowSignal(signal, control.AspectOf(signal).Describe(), isRouted, Network.CanTurnSignal(signal.Id), control.FindFault(signal));
            place = TrackMesher.ToWorld(SignalView.FootOf(signal), 9f);
        }
        else if (SelectedPlatform is { } platform && Network.Stations.TryGetValue(platform.StationId, out var station))
        {
            Panel.Info.ShowStation(station, $"Nástupiště {platform.Number}", $"{platform.Length:0} m, šířka {StationTool.Metres(platform.Width)}. {FactsOf(station)}");
            place = TrackMesher.ToWorld(platform.PointAt(platform.Length / 2f, platform.WidthAt(platform.Length / 2f) / 2f), 8f);
        }
        else if (SelectedBuilding is { } building && Network.Stations.TryGetValue(building.StationId, out var home))
        {
            Panel.Info.ShowStation(home, StationBuilding.NameOf(building.Kind), FactsOf(home));
            place = TrackMesher.ToWorld(building.Place, 17f);
        }
        else
        {
            if (IsSending)
                SetMode(TrackMode.Off);
            Panel.Info.Clear();
        }
        Panel.ShowFleet(Trains.Fleet, _carId);
        bool isAny = Panel.Info.Visible;
        // Writing even the same values would make the engine draw a new frame.
        if (_pointer.Visible != isAny)
            _pointer.Visible = isAny;
        if (isAny && _pointer.Position != place)
            _pointer.Position = place;

        ShowTrip(trip, SelectedTrain?.Front ?? 0f);
    }

    private string FactsOf(NamedStation station) => $"Ve stanici nástupišť: {Network.Platforms.Values.Count(p => p.StationId == station.Id)}, "
        + $"budov: {Network.Buildings.Values.Count(b => b.StationId == station.Id)}";

    private void ShowTrip(Trip? going, float from)
    {
        var trip = going?.Path;
        bool isSame = ReferenceEquals(trip, _tripShown);
        if (isSame && (trip == null || from == _tripFrom))
            return;
        (_tripShown, _tripFrom) = (trip, from);
        if (!isSame)
        {
            _tripLine?.QueueFree();
            (_tripLine, _tripStart) = (null, null);
            if (trip == null)
                return;
            AddChild(_tripLine = new Node3D());
            var parts = trip.Skip(1).Select((t, i) => Cut(t, 0f, i == trip.Count - 2 ? going!.Stop : float.PositiveInfinity)).OfType<TrackCurve>().ToList();
            if (parts.Count > 0)
                _tripLine.AddChild(CreateRibbon(parts, _guide, 1.2f, 0.62f));
        }
        _tripStart?.QueueFree();
        _tripStart = null;
        if (Cut(trip![0], from, trip.Count == 1 ? going!.Stop : float.PositiveInfinity) is { } rest)
            _tripLine!.AddChild(_tripStart = CreateRibbon([rest], _guide, 1.2f, 0.62f));
    }

    /// <summary>A part of a segment, in metres in the direction of travel. Null if nothing is left of it.</summary>
    private TrackCurve? Cut(TrackTravel travel, float from, float to)
    {
        var curve = Network.Segments[travel.SegmentId].Curve;
        (from, to) = (Mathf.Max(0f, from), Mathf.Min(curve.Length, to));
        if (to - from < 0.1f)
            return null;
        return travel.Forward ? curve.Slice(from, to) : curve.Slice(curve.Length - to, curve.Length - from);
    }

    private void Click()
    {
        if (GroundUnderMouse() is not { } ground)
            return;
        if (Mode == TrackMode.Off)
        {
            Select(ground);
            return;
        }
        if (IsSending)
        {
            if (SelectedTrain is { } traveller && PlanTo(traveller, ground) is { IsValid: true } trip
                && Trains.Fleet.Send(traveller, trip.Destination).IsValid)
                SetMode(TrackMode.Off);
            return;
        }
        if (Mode == TrackMode.Lay)
        {
            Lay(AnchorUnder(ground));
            return;
        }
        if (Mode == TrackMode.Train)
        {
            if (Trains.Fleet.Find(ground) != null)
            {
                Select(ground);
                return;
            }
            if (Network.Find(ground, PickRange()) is { } place && Trains.Fleet.FindProblem(place, Panel.Vehicles) == null)
            {
                int id = Trains.Fleet.Place(place, IsFacingForward(place), Panel.Vehicles).Id;
                _placed.Push(id);
                // The next step is to plan its trip.
                Deselect();
                _trainId = id;
            }
            return;
        }
        if (Mode == TrackMode.Remove && Trains.Fleet.Find(ground) is { } train)
        {
            Trains.Fleet.Remove(train.Id);
            _previewOutdated = true;
            return;
        }
        if (Mode == TrackMode.Crossover)
        {
            if (PlanCrossover(ground) is { IsValid: true } crossover)
                Network.Build([crossover.Job!], crossover.Equipment);
            return;
        }
        if (Mode is TrackMode.Signal or TrackMode.Route or TrackMode.Occupy)
        {
            _signals.Click(Mode, ground, PickRange());
            return;
        }
        if (Mode is TrackMode.Platform or TrackMode.Crosswalk or TrackMode.Building)
        {
            _stations.Click(Mode, ground);
            _previewOutdated = true;
            return;
        }
        if (Mode == TrackMode.Plant)
        {
            _plants.Begin(false, ground, _mouse);
            return;
        }
        if (Mode == TrackMode.Remove && _signals.FindSignal(ground, SignalPickMetres) is { } signal)
        {
            if (Trains.Fleet.FindStoppingProblem(signal.Id) == null)
                Network.RemoveSignal(signal.Id);
            return;
        }
        if (Mode == TrackMode.Remove && FindMast() is { } mast)
        {
            Network.RemoveMast(FeetOf(mast.Owner, mast.Support).First());
            return;
        }
        if (Mode == TrackMode.Remove && _stations.FindCrosswalk(ground) is { } crosswalk)
        {
            Network.RemoveCrosswalk(crosswalk.Id);
            return;
        }
        if (Mode == TrackMode.Remove && _stations.FindPlatform(ground) is { } platform)
        {
            Network.RemovePlatform(platform.Id);
            return;
        }
        if (Mode == TrackMode.Remove && _stations.FindBuilding(ground) is { } building)
        {
            Network.RemoveBuilding(building.Id);
            return;
        }
        // Trees do not hide track, but the ground beside it.
        if (Mode == TrackMode.Remove && Network.Find(ground, PickMetres) == null && _plants.Begin(true, ground, _mouse))
            return;
        if (Network.Find(ground, PickRange()) is not { } picked)
            return;
        if (Mode == TrackMode.Paint)
        {
            if (PlanRefit(picked) is { IsValid: true } refit)
                Network.Refit(refit.Parts);
        }
        else if (Network.StretchAt(picked.SegmentId) is var stretch && !Trains.Fleet.IsAnyOn(stretch))
            Network.Remove(stretch);
    }

    private void Lay(TrackAnchor anchor)
    {
        if (Start == null)
        {
            if (!anchor.IsAttached || anchor.Headings.Count > 0)
                Start = anchor;
            return;
        }
        var bundle = PlanTo(anchor);
        if (!bundle.IsValid)
            return;
        var end = Network.Build(bundle.Jobs, Panel.Equipment);
        // Joining existing track finishes the chain.
        Start = anchor.IsAttached ? null : Network.AnchorAt(end);
    }

    private string PreviewLaying(Vector2 ground)
    {
        var anchor = AnchorUnder(ground);
        _marker.Position = TrackMesher.ToWorld(anchor.Position, 0.7f);
        _marker.Visible = true;
        if (anchor.Guide is { } guide)
        {
            var reference = Network.Segments[guide.Reference.SegmentId].Curve;
            float from = Mathf.Max(0f, guide.Reference.Distance - GuideShown);
            float to = Mathf.Min(reference.Length, guide.Reference.Distance + GuideShown);
            if (reference.Slice(from, to).Offset(guide.Offset) is { } line)
                Highlight(line, _guide, 0.5f);
        }
        if (Start == null)
        {
            if (anchor.Guide != null)
                return "Rovnoběžně s kolejí. Klepnutím začneš";
            if (!anchor.IsAttached)
                return "Klepnutím začneš kolej";
            return anchor.Headings.Count > 0 ? "Klepnutím navážeš nebo odbočíš" : "Tady už je výhybka nebo návěstidlo";
        }

        var bundle = PlanTo(anchor);
        var plan = bundle.Main;
        foreach (var curve in bundle.Jobs.SelectMany(j => j.Curves))
            Highlight(curve, bundle.IsValid ? _good : _bad);
        if (!bundle.IsValid)
            return bundle.Problem!;
        string radius = float.IsInfinity(plan.MinRadius) ? "přímá" : $"poloměr {plan.MinRadius:0} m";
        return $"{plan.Length:0} m, {radius}{(anchor.Guide != null ? ", rovnoběžně" : "")}";
    }

    private void Undo()
    {
        // The joint a chain continues from may vanish.
        Start = null;
        _stations.Cancel();
        _plants.End();
        _previewOutdated = true;
        while (_placed.TryPop(out int id))
        {
            if (!Trains.Fleet.Trains.ContainsKey(id))
                continue;
            Trains.Fleet.Remove(id);
            return;
        }
        Network.Undo();
    }

    /// <summary>Keeps facing the same way on the map whichever way the track was laid.</summary>
    private bool IsFacingForward(TrackPosition place)
    {
        var direction = TrackCurve.Direction(Network.Segments[place.SegmentId].Curve.HeadingAt(place.Distance));
        bool east = Mathf.Abs(direction.X) > 0.01f ? direction.X > 0f : direction.Y > 0f;
        return east != _trainTurned;
    }

    private string PreviewTrain(Vector2 ground)
    {
        if (Trains.Fleet.Find(ground) is { } standing)
            return $"{standing.Name}. Klepnutím vybereš";
        if (Network.Find(ground, PickRange()) is not { } place)
            return "Klepni na kolej, kam chceš vlak postavit";
        if (Trains.Fleet.FindProblem(place, Panel.Vehicles) is { } problem)
            return problem;
        Trains.ShowGhost(place, IsFacingForward(place), Panel.Vehicles);
        return Trains.Fleet.FindMissingSupply(place, Panel.Vehicles) is { } supply
            ? $"Klepnutím postavíš, R otočí. Bez proudu nepojede, potřebuje trolej {supply}" : "Klepnutím postavíš, R otočí";
    }

    private string PreviewDestination(Vector2 ground)
    {
        if (SelectedTrain is not { } train || PlanTo(train, ground) is not { } plan)
            return Mode == TrackMode.Couple ? "Klepni na stojící vozy" : "Klepni na kolej, návěstidlo nebo nástupiště, kde má vlak zastavit";
        if (!plan.IsValid)
            return plan.Problem!;

        // Back from where it stops: the way, and wider where the train will stand.
        float to = plan.Stop, left = plan.Length;
        var (ways, stands) = (new List<TrackCurve>(), new List<TrackCurve>());
        for (int i = plan.Path.Count - 1; i >= 0 && left > 0f; i--)
        {
            float from = Mathf.Max(0f, to - left), tail = to - (train.Length - (plan.Length - left));
            if (Cut(plan.Path[i], from, to) is { } way)
                ways.Add(way);
            if (Cut(plan.Path[i], Mathf.Max(from, tail), to) is { } under)
                stands.Add(under);
            left -= to - from;
            if (i > 0)
                to = Network.Segments[plan.Path[i - 1].SegmentId].Curve.Length;
        }
        if (ways.Count > 0)
            _preview.AddChild(CreateRibbon(ways, _good, 1.6f, 0.6f));
        if (stands.Count > 0)
            _preview.AddChild(CreateRibbon(stands, _standing, 3.2f, 0.58f));
        if (plan.Destination.CoupleTo is { } target)
            return $"{InfoPanel.Metres(plan.Length)}{(plan.Reverses ? ", vlak změní směr" : "")}. Klepnutím dojede a zapřáhne {Trains.Fleet.Trains[target].Name}";
        string where = plan.Destination.PlatformNumber is { } number
            ? $", {(Network.Stations.GetValueOrDefault(plan.Destination.StationId ?? 0) is { } station ? $"{station.Name}, " : "")}nástupiště {number}" : "";
        return $"{InfoPanel.Metres(plan.Length)}{where}{(plan.Reverses ? ", vlak změní směr" : "")}. Klepnutím vlak vypravíš";
    }

    /// <summary>A trip to the vehicles under a point, to a signal, track end or platform near a point, or else to the nearest place on the track.</summary>
    private TripPlan? PlanTo(Train train, Vector2 ground)
    {
        if (Trains.Fleet.Find(ground) is { } other && (other != train || Mode == TrackMode.Couple))
            return Trains.Fleet.PlanCoupling(train, other);
        if (Mode == TrackMode.Couple)
            return null;
        float range = PickRange();
        var place = Network.Find(ground, range);
        bool onPlatform = Network.Platforms.Values.Any(p => p.Locate(ground) != null);
        var destinations = new List<Destination>();
        if (_signals.FindEnd(ground, onPlatform ? SignalPickMetres : range) is { } joint)
            destinations.Add(Destination.Joint(joint));
        if (Destination.AtPlatform(Network, ground, place, train.Length) is { } platform)
            destinations.Add(platform);
        if (place is { } spot)
            destinations.Add(Destination.OnTrack(Network, spot));

        TripPlan? first = null;
        foreach (var destination in destinations)
        {
            var plan = Trains.Fleet.PlanTrip(train, destination);
            // A signal may be for the other direction only, then the train can still stop there.
            if (plan.Path.Count > 0)
                return plan;
            if (first == null || plan.LacksPower)
                first = plan;
        }
        return first;
    }

    private string PreviewSelecting(Vector2 ground)
    {
        if (Trains.Fleet.Find(ground) is { } train)
            return $"{train.Name}. Klepnutím vybereš";
        if (_signals.FindSignal(ground, PickRange()) is not { } signal)
            return _stations.FindBuilding(ground) is { } building && Network.Stations.TryGetValue(building.StationId, out var home)
                    ? $"{StationBuilding.NameOf(building.Kind)}, stanice {home.Name}. Klepnutím vybereš"
                : _stations.FindPlatform(ground) is { } platform && Network.Stations.TryGetValue(platform.StationId, out var station)
                    ? $"Nástupiště {platform.Number}, stanice {station.Name}. Klepnutím vybereš"
                : SignalView.ElectricSigns.FindUnder(_mouse, GetViewport().GetCamera3D()) is { } sign ? ElectricSigns.Describe(sign) : "";
        string shows = SignalView.Interlocking.AspectOf(signal).Describe();
        string name = SignalSettings.NameOf(signal.Type);
        return TrackSignal.IsSpeedBoard(signal.Type) ? $"{name}, {signal.Speed} km/h"
            : signal.Type == SignalType.EtcsLocation ? name : $"{name}: {shows}";
    }

    private Crossover PlanCrossover(Vector2 ground)
    {
        var plan = CrossoverPlanner.Plan(Network, ground, Panel.CrossoverRadius, _crossoverFlipped);
        return plan is { IsValid: true, Job: { } job }
            ? plan with { Problem = Electrification.FindProblem(Network, [job], plan.Equipment.Catenary) } : plan;
    }

    private string PreviewCrossover(Vector2 ground)
    {
        var crossover = PlanCrossover(ground);
        foreach (var curve in crossover.Job?.Curves ?? [])
            Highlight(curve, crossover.IsValid ? _good : _bad);
        return crossover.Problem ?? $"Spojka {crossover.Length:0} m, {crossover.Speed} km/h. Klepnutím postavíš, R otočí";
    }

    private string PreviewPicked(Vector2 ground)
    {
        bool painting = Mode == TrackMode.Paint;
        if (!painting && Trains.Fleet.Find(ground) is { } train)
        {
            foreach (var stance in Trains.Fleet.StancesOf(train))
                Highlight(TrackCurve.Straight(stance.Rear, stance.Front), _bad);
            return "Klepnutím odstraníš vlak";
        }
        if (!painting && _signals.FindSignal(ground, SignalPickMetres) is { } signal)
        {
            _marker.Position = TrackMesher.ToWorld(SignalView.FootOf(signal), 0.1f);
            _marker.Visible = true;
            return Trains.Fleet.FindStoppingProblem(signal.Id) is { } problem ? $"Teď odstranit nejde: {problem}" : "Klepnutím odstraníš návěstidlo";
        }
        if (!painting && FindMast() is { } mast)
        {
            foreach (var foot in FeetOf(mast.Owner, mast.Support))
                _preview.AddChild(new MeshInstance3D
                {
                    Mesh = new BoxMesh { Size = new Vector3(0.9f, OverheadModel.PoleHeight, 0.9f), Material = _bad },
                    Position = TrackMesher.ToWorld(foot, OverheadModel.PoleHeight / 2f),
                });
            if (!mast.Support.HasBeam)
                return "Klepnutím odstraníš sloup trakčního vedení";
            var (from, to) = BeamOf(mast.Owner, mast.Support);
            Highlight(TrackCurve.Straight(from, to), _bad, 1.2f, OverheadModel.BeamTop + 0.1f);
            return "Klepnutím odstraníš bránu trakčního vedení";
        }
        if (!painting && _stations.FindCrosswalk(ground) is { } crosswalk)
        {
            _stations.Highlight(crosswalk, false);
            return "Klepnutím odstraníš přechod";
        }
        if (!painting && _stations.FindPlatform(ground) is { } platform)
        {
            _stations.Highlight(platform, false);
            return $"Klepnutím odstraníš nástupiště {platform.Number}";
        }
        if (!painting && _stations.FindBuilding(ground) is { } building)
        {
            _stations.Highlight(building, false);
            return $"Klepnutím odstraníš budovu: {StationBuilding.NameOf(building.Kind)}";
        }
        if (!painting && Network.Find(ground, PickMetres) == null && _plants.PreviewFelling(ground, _mouse) is { } felling)
            return felling;
        if (Network.Find(ground, PickRange()) is not { } picked)
            return painting ? "Klepni na kolej, kterou chceš přestavět" : "Klepni na to, co chceš odstranit";
        if (!painting && Network.Segments[picked.SegmentId].Fixed)
            return "Kolej z tunelu odstranit nejde";
        if (!painting && Trains.Fleet.IsAnyOn(Network.StretchAt(picked.SegmentId)))
            return "Na koleji je vlak";
        if (painting)
            return PreviewRefit(picked);
        float length = 0f;
        foreach (int id in Network.StretchAt(picked.SegmentId))
        {
            var curve = Network.Segments[id].Curve;
            Highlight(curve, _bad);
            length += curve.Length;
        }
        return $"{length:0} m";
    }

    private string PreviewRefit(TrackPosition picked)
    {
        var refit = PlanRefit(picked);
        foreach (var part in refit.Parts)
            Highlight(Network.Segments[part.SegmentId].Curve.Slice(part.From, part.To), refit.IsValid ? _good : _bad);
        if (!refit.IsValid)
            return refit.Problem!;
        var (now, then) = (Network.Segments[picked.SegmentId].Equipment.Catenary, Panel.Equipment.Catenary);
        return then == Catenary.Neutral ? now == then ? $"Neutrální úsek, {refit.Length:0} m" : $"Klepnutím vložíš neutrální úsek, {refit.Length:0} m"
            : now.IsLive() && then.IsLive() && now != then ? $"{refit.Length:0} m, celý napájený úsek přejde na {then.Voltage()}"
            : $"{refit.Length:0} m";
    }

    private RefitPlan PlanRefit(TrackPosition picked)
    {
        var plan = Electrification.Plan(Network, picked, Panel.Equipment);
        bool isInserted = Panel.Equipment.Catenary == Catenary.Neutral
            && Network.Segments[picked.SegmentId].Equipment.Catenary != Catenary.Neutral;
        return isInserted && plan.IsValid && Trains.Fleet.IsAnyOn(plan.Parts.Select(p => p.SegmentId)) ? plan with { Problem = "Na koleji je vlak" } : plan;
    }

    private static IEnumerable<Vector2> FeetOf(TrackCurve owner, WireSupport support) => support.Feet.Select(f => Across(owner, support, f));

    private static (Vector2 From, Vector2 To) BeamOf(TrackCurve owner, WireSupport support) =>
        (Across(owner, support, support.BeamFrom), Across(owner, support, support.BeamTo));

    private static Vector2 Across(TrackCurve owner, WireSupport support, float offset) =>
        owner.PointAt(support.Along) + TrackCurve.RightOf(owner.HeadingAt(support.Along)) * offset;

    /// <summary>The mast or gantry under the mouse. It is tall, so what counts is where it is seen, not where it stands.</summary>
    private (WireSupport Support, TrackCurve Owner)? FindMast()
    {
        var camera = GetViewport().GetCamera3D();
        (WireSupport, TrackCurve)? best = null;
        float nearest = MastPixels;
        foreach (var line in View.Overheads.Values)
            foreach (var support in line.Supports)
            {
                var owner = line.Segment.Curve;
                var parts = FeetOf(owner, support)
                    .Select(foot => (TrackMesher.ToWorld(foot), TrackMesher.ToWorld(foot, OverheadModel.PoleHeight)));
                if (support.HasBeam && BeamOf(owner, support) is var (from, to))
                    parts = parts.Append((TrackMesher.ToWorld(from, OverheadModel.BeamBottom), TrackMesher.ToWorld(to, OverheadModel.BeamBottom)));
                foreach (var (a, b) in parts)
                {
                    var on = Geometry2D.GetClosestPointToSegment(_mouse, camera.UnprojectPosition(a), camera.UnprojectPosition(b));
                    if (on.DistanceTo(_mouse) >= nearest)
                        continue;
                    nearest = on.DistanceTo(_mouse);
                    best = (support, owner);
                }
            }
        return best;
    }

    private TrackBundle PlanTo(TrackAnchor end)
    {
        var bundle = TrackPlanner.PlanBundle(
            Network, Start!, end, Panel.TrackCount, _besideLeft ? -Panel.TrackSpacing : Panel.TrackSpacing, !Input.IsKeyPressed(Key.Ctrl));
        return bundle.IsValid ? bundle with { Problem = Electrification.FindProblem(Network, bundle.Jobs, Panel.Equipment.Catenary) } : bundle;
    }

    private void Encircle(Vector2 centre, float radius, bool isGood)
    {
        float width = 3f * GetViewport().GetCamera3D().Size / GetViewport().GetVisibleRect().Size.Y;
        _preview.AddChild(new MeshInstance3D
        {
            Mesh = new TorusMesh { InnerRadius = radius - width, OuterRadius = radius, Rings = 48, RingSegments = 4, Material = isGood ? _good : _bad },
            Position = TrackMesher.ToWorld(centre, 0.3f),
        });
    }

    private void Highlight(TrackCurve curve, Material material, float width = 3f, float height = 0.6f) =>
        _preview.AddChild(CreateRibbon([curve], material, width, height));

    private static MeshInstance3D CreateRibbon(IEnumerable<TrackCurve> curves, Material material, float width, float height) => new()
    {
        Mesh = TrackMesher.Sweep(curves, material, new Vector2[] { new(-width / 2f, height), new(width / 2f, height) }),
    };

    private TrackAnchor AnchorUnder(Vector2 ground)
    {
        var anchor = Input.IsKeyPressed(Key.Ctrl)
            ? Network.AnchorAt(ground, PickMetres)
            : TrackGuides.Snap(Network, ground, PickRange(), Panel.TrackSpacing);
        if (anchor.Headings.Count > 0 || anchor.IsAttached || !Input.IsKeyPressed(Key.Shift))
            return anchor;
        var snapped = TileGrid.SnapToTile(TrackMesher.ToWorld(ground));
        return TrackAnchor.Free(new Vector2(snapped.X, snapped.Z));
    }

    /// <summary>Easier to hit when zoomed out.</summary>
    private float PickRange()
    {
        float metresPerPixel = GetViewport().GetCamera3D().Size / GetViewport().GetVisibleRect().Size.Y;
        return Mathf.Max(PickMetres, PickPixels * metresPerPixel);
    }

    private Vector2? GroundUnderMouse()
    {
        var camera = GetViewport().GetCamera3D();
        var hit = Plane.PlaneXZ.IntersectsRay(camera.ProjectRayOrigin(_mouse), camera.ProjectRayNormal(_mouse));
        return hit is { } point ? new Vector2(point.X, point.Z) : null;
    }

    private static StandardMaterial3D Glow(Color color, bool isOnTop = false) => new()
    {
        AlbedoColor = color,
        Transparency = BaseMaterial3D.TransparencyEnum.Alpha,
        ShadingMode = BaseMaterial3D.ShadingModeEnum.Unshaded,
        NoDepthTest = isOnTop,
    };
}
