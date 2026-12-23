using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using Godot;
using Slopsim.Signals;
using Slopsim.Tracks;
using Slopsim.Trains;

namespace Slopsim.Ui;

/// <summary>The window that describes the selected signal or train and lets the player change it.</summary>
public partial class InfoPanel : GameWindow
{
    public event Action<SignalType, int, bool>? SignalChanged;
    public event Action? SignalTurned;
    public event Action? DestinationWanted;
    public event Action? CouplingWanted;
    /// <summary>The train is to be divided before the vehicle with this index.</summary>
    public event Action<int>? Uncoupled;
    /// <summary>A vehicle of the train was clicked, given by its index.</summary>
    public event Action<int>? CarPicked;
    public event Action? FilmWanted;
    public event Action? TripCancelled;
    public event Action? Removed;

    private const float ContentWidth = 300f;
    private const float PictureScale = 3.4f;

    private readonly Label _state = new() { AutowrapMode = TextServer.AutowrapMode.WordSmart, CustomMinimumSize = new Vector2(ContentWidth, 0) };

    private readonly VBoxContainer _signal = Widgets.Spaced(new VBoxContainer(), 6);
    private readonly Label _warning = Widgets.Note("Vede tudy postavená cesta. Změna typu nebo směru ji může zrušit.");
    private SignalSettings _settings = null!;
    private Button _turn = null!;

    private readonly VBoxContainer _train = Widgets.Spaced(new VBoxContainer(), 6);
    private readonly Consist _consist = new(PictureScale, ContentWidth);
    private readonly Label _car = Widgets.Note();
    private readonly Label _facts = Widgets.Note();
    private readonly GridContainer _table = new() { Columns = 2 };
    private readonly Dictionary<string, (Label Title, Label Value)> _values = new();
    private Button _send = null!;
    private Button _couple = null!;
    private Button _stop = null!;

    private readonly Label _fault = new();
    private const ulong RefusalShownFor = 6000;
    private string? _refusal;
    // When it was refused, in milliseconds.
    private ulong _refusedAt;
    private TrackSignal? _shownSignal;
    private Train? _shownTrain;
    private IReadOnlyList<Car>? _shownCars;
    private int? _marked;

    public InfoPanel() => IsOnRight = true;

    public override void _Ready()
    {
        base._Ready();
        var rows = Rows;
        rows.AddChild(_state);
        rows.AddChild(_signal);
        rows.AddChild(_train);

        _settings = new SignalSettings(_signal, "Selected", 8);
        _settings.Changed += () => SignalChanged?.Invoke(_settings.Type, _settings.Speed, _settings.IsHung);
        _warning.AutowrapMode = TextServer.AutowrapMode.WordSmart;
        _signal.AddChild(_warning);
        _fault.AutowrapMode = TextServer.AutowrapMode.WordSmart;
        _fault.SelfModulate = GameTheme.Waiting;
        _signal.AddChild(_fault);
        _turn = Widgets.Text("TurnSignal", "Otočit směr", () => SignalTurned?.Invoke());
        AddButtons(_signal, _turn, Widgets.Text("RemoveSignal", "Odstranit", () => Removed?.Invoke()));

        _train.AddChild(_consist);
        _car.ClipText = true;
        _train.AddChild(_car);
        _train.AddChild(_facts);
        _table.AddThemeConstantOverride("h_separation", 12);
        _table.AddThemeConstantOverride("v_separation", 0);
        _train.AddChild(_table);
        _send = Widgets.Text("SendTrain", "Naplánovat cestu", () => DestinationWanted?.Invoke(), "Pak klepni na kolej, návěstidlo nebo nástupiště (J)");
        _couple = Widgets.Text("CoupleTrain", "Zapřáhnout", () => CouplingWanted?.Invoke(), "Pak klepni na stojící vozy. Vlak k nim dojede a zapřáhne je (U)");
        _send.ToggleMode = _couple.ToggleMode = true;
        _stop = Widgets.Text("StopTrain", "Zrušit cestu", () => TripCancelled?.Invoke(), "Vlak zastaví a uvolní postavené cesty");
        AddButtons(_train, _send, _couple, _stop);
        AddButtons(_train, Widgets.Text("FilmTrain", "Filmový pohled", () => FilmWanted?.Invoke(), "Sleduj vlak kamerou (K)"),
            Widgets.Text("RemoveTrain", "Odstranit", () => Removed?.Invoke()));
    }

    /// <summary>Shows what a train is doing in the colour a signal would show it.</summary>
    public static void ShowState(Label label, Train train, float left)
    {
        label.Text = Describe(train, left);
        var colour = train.Speed > 0f ? GameTheme.Going : train.Trip != null ? GameTheme.Waiting : GameTheme.Muted;
        // Even the same colour would make the engine draw a new frame.
        if (label.SelfModulate != colour)
            label.SelfModulate = colour;
    }

    /// <summary>What a train is doing, in a few words.</summary>
    public static string Describe(Train train, float left)
    {
        if (train.Trip is not { } trip)
            return train.Notice ?? "Stojí";
        if (trip.IsCancelled)
            return $"Zastavuje, {SpeedOf(train)} km/h";
        if (train.Speed == 0f)
            return trip.Problem is { } problem ? $"Čeká: {char.ToLower(problem[0])}{problem[1..]}" : "Rozjíždí se";
        return $"{SpeedOf(train)} km/h, do cíle {Metres(left)}";
    }

    public static string Metres(float metres) => metres < 1000f
        ? $"{Mathf.Round(metres / 10f) * 10f:0} m" : $"{(metres / 1000f).ToString("0.0", CultureInfo.InvariantCulture).Replace('.', ',')} km";

    /// <summary>Tells why the signal shown cannot be changed as the player wished.</summary>
    public void Refuse(string reason)
    {
        if (_shownSignal is not { } signal)
            return;
        (_refusal, _refusedAt) = (reason, Godot.Time.GetTicksMsec());
        _settings.Show(signal.Type, signal.Speed, signal.IsHung);
    }

    /// <param name="fault">What is wrong with where it stands, if anything.</param>
    public void ShowSignal(TrackSignal signal, string aspect, bool isRouted, bool canTurn, string? fault)
    {
        if (_shownSignal != signal)
            _settings.Show(signal.Type, signal.Speed, signal.IsHung);
        if (_shownSignal != signal || Godot.Time.GetTicksMsec() - _refusedAt > RefusalShownFor)
            _refusal = null;
        (_shownSignal, _shownTrain) = (signal, null);
        string note = _refusal ?? fault ?? "";
        if (_fault.Text != note)
            _fault.Text = note;
        SetShown(_fault, note != "");
        SetTitle(SignalSettings.NameOf(signal.Type));
        _state.Text = $"Návěst: {aspect}";
        if (_state.SelfModulate != Colors.White)
            _state.SelfModulate = Colors.White;
        SetShown(_state, !TrackSignal.IsSpeedBoard(signal.Type) && signal.Type != SignalType.EtcsLocation);
        SetShown(_warning, isRouted);
        if (_turn.Disabled == canTurn)
        {
            _turn.Disabled = !canTurn;
            _turn.TooltipText = canTurn ? "" : "Pro opačný směr už tu jedno návěstidlo stojí";
        }
        SetShown(_signal, true);
        SetShown(_train, false);
        Appear();
    }

    /// <param name="picking">What the player is about to pick for it, if anything.</param>
    /// <param name="selected">The index of the vehicle that is selected in it.</param>
    public void ShowTrain(Train train, Fleet fleet, TrackMode picking, int? selected)
    {
        if (_shownTrain != train || _shownCars != train.Cars)
        {
            _consist.Show(train.Cars, "", i => CarPicked?.Invoke(i), i => Uncoupled?.Invoke(i));
            _facts.Text = FactsOf(train.Vehicles);
            _shownCars = train.Cars;
            _marked = null;
        }
        (_shownTrain, _shownSignal) = (train, null);
        SetTitle(train.Name);
        ShowState(_state, train, fleet.DistanceLeft(train));
        if (_marked != (selected ?? -1))
        {
            _marked = selected ?? -1;
            _consist.Mark(selected);
        }
        _car.Text = selected is { } at ? $"Vůz {train.Cars[at].Id}: {train.Cars[at].Type.Name}" : "";
        SetShown(_car, selected != null);
        _consist.AllowUncoupling(Fleet.FindUncouplingProblem(train));
        ShowStatistics(train, fleet);
        SetShown(_state, true);
        _send.SetPressedNoSignal(picking == TrackMode.Destination);
        _couple.SetPressedNoSignal(picking == TrackMode.Couple);
        foreach (var button in new[] { _send, _couple })
            if (button.Disabled == train.IsPowered)
                button.Disabled = !train.IsPowered;
        SetShown(_table, train.IsPowered);
        bool canStop = train.Trip is { IsCancelled: false };
        if (_stop.Disabled == canStop)
            _stop.Disabled = !canStop;
        SetShown(_signal, false);
        SetShown(_train, true);
        Appear();
    }

    private void ShowStatistics(Train train, Fleet fleet)
    {
        // Only what there is something to say about.
        void Set(string name, string value)
        {
            if (!_values.TryGetValue(name, out var row))
            {
                var title = Widgets.Note(name);
                var text = new Label
                {
                    // Some aspects have long names.
                    AutowrapMode = TextServer.AutowrapMode.WordSmart, CustomMinimumSize = new Vector2(180, 0),
                };
                _table.AddChild(title);
                _table.AddChild(text);
                _values[name] = row = (title, text);
            }
            row.Value.Text = value;
            SetShown(row.Title, value != "");
            SetShown(row.Value, value != "");
        }

        Set("Povolená rychlost", $"{train.AllowedSpeed} km/h");
        Set("Další návěst", fleet.NextSignal(train) is { } next
            ? $"{fleet.Interlocking.AspectOf(next.Signal).Describe()}, {Metres(Mathf.Max(0f, next.Distance))}" : "Žádná");
        Set("Cíl", train.Trip is not { } trip ? ""
            : trip.Destination.CoupleTo is { } other && fleet.Trains.TryGetValue(other, out var target) ? target.Name
            : trip.Destination.PlatformNumber is { } number ? $"Nástupiště {number}"
            : trip.Destination.NodeId == null ? "Místo na trati"
            : fleet.Network.SignalAtEnd(trip.Path[^1]) is { } end ? SignalSettings.NameOf(end.Type) : "Konec koleje");
        Set("Dojezd", train.Trip != null && train.Speed > 1f ? $"asi za {Time(fleet.DistanceLeft(train) / train.Speed)}" : "");
        Set("Ujeto", train.Driven > 0f ? $"{Metres(train.Driven)} za {Time(train.DrivingTime)}" : "");
        Set("Průměrná rychlost", train.DrivingTime > 0f ? $"{train.Driven / train.DrivingTime * 3.6f:0} km/h" : "");
        Set("Výkon a tah", $"{train.Power:0} kW, {train.Pull:0} kN");
        var equipment = fleet.Network.Segments[train.Way[^1].Travel.SegmentId].Equipment;
        string wire = equipment.Catenary switch { Catenary.Dc3kV => "3 kV", Catenary.Ac25kV => "25 kV", _ => "bez troleje" };
        Set("Kolej pod vlakem", equipment.Etcs ? $"{wire}, ETCS" : wire);
    }

    private static string Time(float seconds)
    {
        int whole = Mathf.RoundToInt(seconds);
        return whole < 3600 ? $"{whole / 60}:{whole % 60:00}" : $"{whole / 3600}:{whole / 60 % 60:00}:{whole % 60:00}";
    }

    public void Clear()
    {
        (_shownSignal, _shownTrain, _shownCars) = (null, null, null);
        SetShown(this, false);
    }

    /// <summary>Length, weight and top speed of a train.</summary>
    public static string FactsOf(IReadOnlyCollection<VehicleType> vehicles) => vehicles.Count == 0 ? "Prázdný vlak"
        : $"{vehicles.Sum(v => v.Length):0} m, {vehicles.Sum(v => v.Mass):0} t, nejvýš {vehicles.Min(v => v.TopSpeed)} km/h";

    private static int SpeedOf(Train train) => Mathf.RoundToInt(train.Speed * 3.6f);

    private static void SetShown(Control control, bool shown)
    {
        if (control.Visible != shown)
            control.Visible = shown;
    }

    private static void AddButtons(Container parent, params Button[] buttons)
    {
        var row = Widgets.Spaced(new HBoxContainer(), 2);
        foreach (var button in buttons)
            row.AddChild(button);
        parent.AddChild(row);
    }
}
