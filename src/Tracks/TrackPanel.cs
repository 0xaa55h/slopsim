using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using Godot;
using Slopsim.Signals;
using Slopsim.Stations;
using Slopsim.Trains;
using Slopsim.Ui;

namespace Slopsim.Tracks;

public enum TrackMode { Off, Lay, Paint, Remove, Signal, Route, Occupy, Crossover, Train, Destination, Couple, Platform, Crosswalk }

/// <summary>
/// The whole interface: a bar along the bottom of the screen with the tools and a line that says
/// what goes on, a tray above it with what the chosen tool offers, windows for what is selected
/// and for all vehicles, and a hint at the cursor.
/// </summary>
public partial class TrackPanel : CanvasLayer
{
    private sealed record Tool(TrackMode Mode, string Icon, string Name, string Key, string Help)
    {
        public string Tooltip => $"{Name} ({Key})\n{Help}";
    }

    /// <summary>Tools behind one button of the bar, which goes to the one used last.</summary>
    private sealed record Group(string Name, string Icon, string Caption, Tool[] Tools);

    private static readonly Group[] Groups =
    [
        new("Tracks", "lay", "Koleje",
        [
            new(TrackMode.Lay, "lay", "Kolej", "T", "Klepni na začátek a konec, nebo táhni. R změní stranu souběžných kolejí, Ctrl vypne přichytávání."),
            new(TrackMode.Crossover, "crossover", "Spojka", "V", "Klepni mezi dvě rovnoběžné koleje. R zvolí druhou úhlopříčku."),
            new(TrackMode.Paint, "refit", "Vybavení", "P", "Klepni na kolej, kterou chceš přestavět."),
        ]),
        new("Signals", "signal", "Návěstidla", [new(TrackMode.Signal, "signal", "Návěstidla", "N", "Klepni vedle koleje. R zvolí opačný směr.")]),
        new("Traffic", "route", "Doprava",
        [
            new(TrackMode.Route, "route", "Cesta", "C", "Klepni na návěstidlo a potom na cíl. Klepnutím na začátek cestu zrušíš."),
            new(TrackMode.Occupy, "occupy", "Obsadit", "O", "Klepnutím úsek obsadíš nebo uvolníš."),
        ]),
        new("Trains", "train", "Vlaky", [new(TrackMode.Train, "train", "Vlaky", "L", "Slož vlak a klepni na kolej. R ho otočí.")]),
        new("Stations", "platform", "Nádraží",
        [
            new(TrackMode.Platform, "platform", "Nástupiště", "B", "Klepni vedle koleje na začátek a konec, nebo táhni."),
            new(TrackMode.Crosswalk, "crosswalk", "Přechod", "M", "Klepni před koleje a za ně, nebo táhni. Nástupiště se u něj samo sníží."),
        ]),
        new("Demolition", "remove", "Odstranit",
            [new(TrackMode.Remove, "remove", "Odstranit", "X", "Klepni na kolej, návěstidlo, sloup troleje, vlak, nástupiště nebo přechod.")]),
    ];

    // Chosen from the window of a train, not from the bar.
    private static readonly Tool[] Errands =
    [
        new(TrackMode.Destination, "", "Naplánovat cestu", "J", "Klepni na kolej, návěstidlo nebo nástupiště, kde má vlak zastavit, nebo na vozy, které má zapřáhnout."),
        new(TrackMode.Couple, "", "Zapřáhnout", "U", "Klepni na stojící vozy. Vlak k nim dojede a zapřáhne je."),
    ];

    private const int BarButton = 38;
    private const int TabButton = 28;
    private const float TitleWidth = 62f;
    // Pixels per metre of vehicles in the planner.
    private const float PictureScale = 4f;

    private static readonly int[] TrackCounts = [1, 2, 3, 4, 5, 6];
    // 4 m on open line, 4.75 and 5 m in stations, the rest leaves room for platforms.
    private static readonly float[] Spacings = [4f, 4.75f, 5f, 6f, 10f, 12f];
    // None is up to the next track.
    private static readonly float?[] PlatformWidths = [null, 3f, 4.5f, 6f, 8f];

    public event Action<TrackMode>? ModePicked;
    public event Action? TunnelPicked;
    public event Action? UndoPicked;
    public event Action? RosterPicked;
    /// <summary>The planned train has other vehicles now.</summary>
    public event Action? VehiclesChanged;

    /// <summary>How many parallel tracks to lay at once, and metres between their centres.</summary>
    public int TrackCount { get; private set; } = 1;
    public float TrackSpacing { get; private set; } = 5f;

    /// <summary>Curve radius of a crossover, in metres.</summary>
    public float CrossoverRadius { get; private set; } = CrossoverPlanner.Choices[0].Radius;

    /// <summary>The kind of platform to build.</summary>
    public PlatformWish PlatformWish { get; private set; }
    public StationStyle CrosswalkStyle { get; private set; }

    /// <summary>The train put together in the planner.</summary>
    public IReadOnlyList<VehicleType> Vehicles => _vehicles;

    public TrackEquipment Equipment { get; private set; }
    public SignalType SignalType => _signal.Type;
    /// <summary>The chosen speed in km/h, or 0 where the type has none or it is left to the switches.</summary>
    public int SignalSpeed => _signal.Speed;
    public bool IsSignalHung => _signal.IsHung;

    public InfoPanel Info { get; } = new() { Name = "Info" };
    public FleetWindow Roster { get; } = new() { Name = "Roster" };

    private readonly Control _root = new() { Name = "Root", MouseFilter = Control.MouseFilterEnum.Ignore };
    private readonly PanelContainer _hint = new() { Name = "Hint", MouseFilter = Control.MouseFilterEnum.Ignore, Visible = false };
    // The interface keeps its size in pixels, so both windows have to fit side by side.
    private static readonly Vector2I LeastWindow = new(760, 500);
    private readonly Label _hintText = new();
    private readonly PanelContainer _strip = new() { Name = "Options" };
    private readonly Dictionary<Group, Button> _groups = new();
    private readonly Dictionary<Group, TrackMode> _lastUsed = new();
    private readonly Dictionary<TrackMode, Button> _tabs = new();
    private readonly List<(Control Options, TrackMode[] Modes)> _options = [];
    private readonly List<VehicleType> _vehicles = [VehicleType.All[0]];
    private readonly Consist _train = new(PictureScale, 640f);
    private readonly Label _trainFacts = Widgets.Note();
    private readonly Label _statusName = new();
    private readonly Label _statusText = new()
    {
        SizeFlagsHorizontal = Control.SizeFlags.ExpandFill, ClipText = true, TextOverrunBehavior = TextServer.OverrunBehavior.TrimEllipsis,
    };
    private Button _roster = null!;
    private TrackMode _mode;
    private SignalSettings _signal = null!;

    public override void _Ready()
    {
        _root.Theme = GameTheme.Create();
        _root.SetAnchorsPreset(Control.LayoutPreset.FullRect);
        AddChild(_root);
        GetWindow().MinSize = LeastWindow;

        // Only these catch the mouse; beside them it reaches the map.
        var bar = CreateBar();
        bar.SetAnchorsPreset(Control.LayoutPreset.BottomWide);
        bar.OffsetTop = -GameWindow.TrackBarHeight;
        _root.AddChild(bar);
        _strip.SetAnchorsPreset(Control.LayoutPreset.BottomLeft);
        _strip.GrowVertical = Control.GrowDirection.Begin;
        _strip.OffsetTop = _strip.OffsetBottom = -GameWindow.TrackBarHeight;
        _root.AddChild(_strip);
        FillStrip();
        _root.AddChild(Roster);
        _root.AddChild(Info);
        Roster.Closed += ToggleRoster;

        _hint.AddChild(_hintText);
        _root.AddChild(_hint);
        ShowMode(TrackMode.Off);
    }

    /// <summary>Shows a hint beside the cursor, or none if empty.</summary>
    public void ShowHint(string text, Vector2 mouse)
    {
        _hint.Visible = text != "";
        _hintText.Text = text;
        _hint.ResetSize();
        // On the other side of the cursor where it would leave the screen.
        var place = mouse + new Vector2(20, 18);
        if (place.X + _hint.Size.X > _root.Size.X)
            place.X = mouse.X - _hint.Size.X - 12f;
        _hint.Position = place;
    }

    /// <summary>Opens or closes the list of all vehicles.</summary>
    public void ToggleRoster()
    {
        Roster.Toggle();
        _roster.SetPressedNoSignal(Roster.Visible);
    }

    /// <summary>Keeps the list of vehicles and, while no tool is chosen, the line in the bar up to date.</summary>
    /// <param name="marked">The number of the selected vehicle.</param>
    public void ShowFleet(Fleet fleet, int? marked)
    {
        Roster.Refresh(fleet, marked);
        if (_mode != TrackMode.Off)
            return;
        int trains = 0, going = 0, waiting = 0, parked = 0;
        foreach (var train in fleet.Trains.Values)
        {
            if (!train.IsPowered)
                parked += train.Cars.Count;
            else
                trains++;
            if (train.Speed > 0f)
                going++;
            else if (train.Trip != null)
                waiting++;
        }
        _statusText.Text = fleet.Trains.Count == 0 ? "Vyber nástroj, nebo klepni na návěstidlo."
            : $"Vlaky: {trains}, jede {going}, čeká {waiting}. Odstavené vozy: {parked}.";
    }

    public void ShowMode(TrackMode mode)
    {
        _mode = mode;
        var tool = Groups.SelectMany(g => g.Tools).Concat(Errands).FirstOrDefault(t => t.Mode == mode);
        _statusName.Text = tool?.Name ?? "";
        _statusName.Visible = tool != null;
        _statusText.Text = tool?.Help ?? "";
        foreach (var (group, button) in _groups)
        {
            bool isOpen = group.Tools.Any(t => t.Mode == mode);
            button.SetPressedNoSignal(isOpen);
            if (isOpen)
                _lastUsed[group] = mode;
        }
        foreach (var (each, tab) in _tabs)
            tab.SetPressedNoSignal(each == mode);
        foreach (var (options, modes) in _options)
            options.Visible = modes.Contains(mode);
        _strip.Visible = _options.Any(o => o.Options.Visible);
        _strip.ResetSize();
        // It grows upwards from the bar.
        _strip.Position = new Vector2(0f, _root.Size.Y - GameWindow.TrackBarHeight - _strip.Size.Y);
    }

    private PanelContainer CreateBar()
    {
        var bar = new PanelContainer { Name = "Bar", ThemeTypeVariation = "Bar" };
        var row = Widgets.Spaced(new HBoxContainer(), 1);
        bar.AddChild(row);
        foreach (var group in Groups)
        {
            // A group of one is that tool.
            var button = group.Tools.Length == 1
                ? Widgets.Icon(group.Tools[0].Mode.ToString(), group.Icon, group.Tools[0].Tooltip, BarButton)
                : Widgets.Icon(group.Name, group.Icon, $"{group.Caption} ({string.Join(", ", group.Tools.Select(t => t.Key))})", BarButton);
            button.ToggleMode = true;
            _lastUsed[group] = group.Tools[0].Mode;
            button.Pressed += () => ModePicked?.Invoke(_lastUsed[group]);
            row.AddChild(button);
            _groups[group] = button;
        }
        row.AddChild(new Control { CustomMinimumSize = new Vector2(4, 0), MouseFilter = Control.MouseFilterEnum.Ignore });

        var well = new PanelContainer { ThemeTypeVariation = "Well", SizeFlagsHorizontal = Control.SizeFlags.ExpandFill };
        var status = Widgets.Spaced(new HBoxContainer(), 10);
        well.AddChild(status);
        _statusName.AddThemeFontOverride("font", GameTheme.Bold);
        status.AddChild(_statusName);
        status.AddChild(_statusText);
        row.AddChild(well);
        row.AddChild(new Control { CustomMinimumSize = new Vector2(4, 0), MouseFilter = Control.MouseFilterEnum.Ignore });

        _roster = Widgets.Icon("ShowRoster", "fleet", "Správce vozů (F)\nVšechny lokomotivy a vagony na mapě", BarButton);
        _roster.ToggleMode = true;
        _roster.Pressed += () => RosterPicked?.Invoke();
        row.AddChild(_roster);
        var tunnel = Widgets.Icon("Tunnel", "tunnel", "Další tunel (H)\nUkáže další tunel na okraji mapy", BarButton);
        tunnel.Pressed += () => TunnelPicked?.Invoke();
        row.AddChild(tunnel);
        var undo = Widgets.Icon("Undo", "undo", "Zpět (Ctrl+Z)", BarButton);
        undo.Pressed += () => UndoPicked?.Invoke();
        row.AddChild(undo);
        return bar;
    }

    private void FillStrip()
    {
        var rows = Widgets.Spaced(new VBoxContainer(), 6);
        _strip.AddChild(rows);
        foreach (var group in Groups)
        {
            if (group.Tools.Length == 1)
                continue;
            var tabs = Widgets.Spaced(new HBoxContainer(), 1);
            foreach (var tool in group.Tools)
            {
                var tab = Widgets.Icon(tool.Mode.ToString(), tool.Icon, tool.Tooltip, TabButton);
                (tab.Text, tab.IconAlignment) = (tool.Name, HorizontalAlignment.Left);
                tab.ToggleMode = true;
                tab.Pressed += () => ModePicked?.Invoke(tool.Mode);
                tabs.AddChild(tab);
                _tabs[tool.Mode] = tab;
            }
            rows.AddChild(tabs);
            _options.Add((tabs, group.Tools.Select(t => t.Mode).ToArray()));
        }

        // What belongs to a tool, in two columns.
        var grid = new GridContainer { Columns = 2 };
        grid.AddThemeConstantOverride("h_separation", 22);
        grid.AddThemeConstantOverride("v_separation", 4);
        rows.AddChild(grid);
        _options.Add((grid, [TrackMode.Lay, TrackMode.Paint, TrackMode.Crossover, TrackMode.Platform, TrackMode.Crosswalk]));
        void Offer(string key, string title, IEnumerable<string> captions, int chosen, Action<int> picked, params TrackMode[] modes) =>
            _options.Add((Widgets.TextChoice(grid, key, title, captions, chosen, picked, titleWidth: TitleWidth).Root, modes));
        static string Metres(float metres) => metres.ToString(CultureInfo.InvariantCulture).Replace('.', ',');

        Offer("Count", "Počet kolejí", TrackCounts.Select(c => c.ToString()), 0, i => TrackCount = TrackCounts[i], TrackMode.Lay);
        Offer("Spacing", "Rozteč (m)", Spacings.Select(Metres), 2, i => TrackSpacing = Spacings[i], TrackMode.Lay);
        TrackMode[] equipped = [TrackMode.Lay, TrackMode.Paint];
        Offer("Catenary", "Trolej", ["Žádná", "3 kV", "25 kV"], 0, i => Equipment = Equipment with { Catenary = (Catenary)i }, equipped);
        Offer("Etcs", "ETCS", ["Ne", "Balízy"], 0, i => Equipment = Equipment with { Etcs = i == 1 }, equipped);
        Offer("Sleepers", "Pražce", ["Beton", "Dřevo"], 0, i => Equipment = Equipment with { Sleepers = (Sleepers)i }, equipped);
        Offer("Bed", "Lože", ["Štěrk", "Pevné"], 0, i => Equipment = Equipment with { Bed = (TrackBed)i }, equipped);
        Offer("CrossoverSpeed", "Odbočkou", CrossoverPlanner.Choices.Select(c => $"{c.Speed} km/h"), 0,
            i => CrossoverRadius = CrossoverPlanner.Choices[i].Radius, TrackMode.Crossover);
        Offer("PlatformStyle", "Druh", ["Moderní", "Moderní se střechou", "Staré sypané"], 0,
            i => PlatformWish = PlatformWish with { Style = i == 2 ? StationStyle.Old : StationStyle.Modern, HasRoof = i == 1 }, TrackMode.Platform);
        Offer("PlatformWidth", "Šířka (m)", PlatformWidths.Select(w => w is { } width ? Metres(width) : "Podle místa"), 0,
            i => PlatformWish = PlatformWish with { Width = PlatformWidths[i] }, TrackMode.Platform);
        Offer("CrosswalkStyle", "Povrch", ["Moderní", "Staré panely"], 0, i => CrosswalkStyle = (StationStyle)i, TrackMode.Crosswalk);

        var signals = Widgets.Spaced(new VBoxContainer(), 6);
        rows.AddChild(signals);
        _options.Add((signals, [TrackMode.Signal]));
        _signal = new SignalSettings(signals, "", 12);

        FillPlanner(rows);
    }

    private void FillPlanner(Container rows)
    {
        var planner = Widgets.Spaced(new VBoxContainer(), 6);
        rows.AddChild(planner);
        _options.Add((planner, [TrackMode.Train]));

        var catalogue = Widgets.Spaced(new HBoxContainer(), 1);
        planner.AddChild(catalogue);
        foreach (var (type, i) in VehicleType.All.Select((t, i) => (t, i)))
        {
            var size = new Vector2(type.Length, VehicleType.PictureHeight) * PictureScale;
            var add = new Button
            {
                Name = $"Vehicle{i}", CustomMinimumSize = size + new Vector2(14f, 34f), FocusMode = Control.FocusModeEnum.None,
                TooltipText = $"{type.Name}\nKlepnutím přidáš na konec vlaku",
            };
            var siding = new PanelContainer { ThemeTypeVariation = "Siding", MouseFilter = Control.MouseFilterEnum.Ignore };
            siding.AddChild(Consist.ImageOf(type, false, PictureScale));
            siding.Position = new Vector2(3f, 3f);
            add.AddChild(siding);
            var name = Widgets.Note(type.Class);
            name.HorizontalAlignment = HorizontalAlignment.Center;
            name.SetAnchorsAndOffsetsPreset(Control.LayoutPreset.BottomWide);
            name.OffsetTop = -21f;
            add.AddChild(name);
            add.Pressed += () =>
            {
                if (_vehicles.Count == Fleet.MostVehicles)
                    return;
                _vehicles.Add(type);
                OnVehiclesChanged();
            };
            catalogue.AddChild(add);
        }

        planner.AddChild(_train);
        var foot = Widgets.Spaced(new HBoxContainer(), 8);
        _trainFacts.SizeFlagsHorizontal = Control.SizeFlags.ExpandFill;
        foot.AddChild(_trainFacts);
        foot.AddChild(Widgets.Text("ClearTrain", "Vyprázdnit", () =>
        {
            _vehicles.Clear();
            OnVehiclesChanged();
        }));
        planner.AddChild(foot);
        ShowVehicles();
    }

    private void OnVehiclesChanged()
    {
        // Not while a button that will be replaced is still handling its click.
        Callable.From(ShowVehicles).CallDeferred();
        VehiclesChanged?.Invoke();
    }

    private void ShowVehicles()
    {
        _train.Show(_vehicles.Select(v => new Car(0, v)).ToList(), "Klepnutím odebereš", i =>
        {
            _vehicles.RemoveAt(i);
            OnVehiclesChanged();
        });
        _trainFacts.Text = InfoPanel.FactsOf(_vehicles);
    }
}
