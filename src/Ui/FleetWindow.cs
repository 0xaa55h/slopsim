using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Trains;

namespace Slopsim.Ui;

/// <summary>Every vehicle on the map, listed by the trains they are in.</summary>
public partial class FleetWindow : GameWindow
{
    private const float PictureScale = 3.2f;
    private const float ListHeight = 330f;

    private static readonly (string Name, Func<Train, Car, bool> Shows)[] Filters =
    [
        ("Vše", (_, _) => true), ("Lokomotivy", (_, car) => car.Type.IsPowered), ("Vagony", (_, car) => !car.Type.IsPowered),
        ("Odstavené", (train, _) => !train.IsPowered),
    ];

    /// <summary>The player has picked a vehicle, given by the numbers of its train and its own.</summary>
    public event Action<int, int>? CarPicked;

    private readonly VBoxContainer _list = Widgets.Spaced(new VBoxContainer { SizeFlagsHorizontal = SizeFlags.ExpandFill }, 1);
    private readonly Label _total = Widgets.Note();
    private readonly Dictionary<int, Label> _states = new();
    private readonly Dictionary<int, Button> _rows = new();
    private int _filter;
    // What the list was made of.
    private List<(int Train, IReadOnlyList<Car> Cars)>? _listed;
    private int? _marked;

    public override void _Ready()
    {
        base._Ready();
        SetTitle("Správce vozů");
        Widgets.TextChoice(Rows, "Filter", "", Filters.Select(f => f.Name), 0, i => (_filter, _listed) = (i, null));
        var scroll = new ScrollContainer { CustomMinimumSize = new Vector2(372f, ListHeight), HorizontalScrollMode = ScrollContainer.ScrollMode.Disabled };
        var beside = new MarginContainer { SizeFlagsHorizontal = SizeFlags.ExpandFill };
        beside.AddThemeConstantOverride("margin_right", 6);
        beside.AddChild(_list);
        scroll.AddChild(beside);
        var well = new PanelContainer { ThemeTypeVariation = "Well" };
        well.AddChild(scroll);
        Rows.AddChild(well);
        Rows.AddChild(_total);
    }

    /// <summary>Opens it if it is closed and the other way round.</summary>
    public void Toggle()
    {
        if (Visible)
        {
            Visible = false;
            return;
        }
        _listed = null;
        Appear();
    }

    public void Refresh(Fleet fleet, int? marked)
    {
        if (!Visible)
            return;
        var trains = fleet.Trains.Values.OrderBy(t => !t.IsPowered).ThenBy(t => t.Id).ToList();
        if (_listed == null || !_listed.SequenceEqual(trains.Select(t => (t.Id, t.Cars))))
        {
            _listed = trains.Select(t => (t.Id, t.Cars)).ToList();
            _marked = null;
            List(trains);
        }
        foreach (var train in trains)
            if (_states.TryGetValue(train.Id, out var state))
                InfoPanel.ShowState(state, train, fleet.DistanceLeft(train));
        if (_marked != marked)
            foreach (var (id, row) in _rows)
                row.SetPressedNoSignal(id == marked);
        _marked = marked;
    }

    private void List(IReadOnlyList<Train> trains)
    {
        foreach (var child in _list.GetChildren())
        {
            _list.RemoveChild(child);
            child.QueueFree();
        }
        _states.Clear();
        _rows.Clear();
        foreach (var train in trains)
        {
            var cars = train.Cars.Where(c => Filters[_filter].Shows(train, c)).ToList();
            if (cars.Count == 0)
                continue;
            if (_rows.Count > 0)
                _list.AddChild(new HSeparator());
            var heading = Widgets.Spaced(new HBoxContainer { CustomMinimumSize = new Vector2(0f, 24f) }, 10);
            var name = new Label { Text = train.Name };
            name.AddThemeFontOverride("font", GameTheme.Bold);
            heading.AddChild(name);
            _states[train.Id] = new Label { SizeFlagsHorizontal = SizeFlags.ExpandFill, ClipText = true, HorizontalAlignment = HorizontalAlignment.Right };
            heading.AddChild(_states[train.Id]);
            _list.AddChild(heading);
            foreach (var car in cars)
                _list.AddChild(_rows[car.Id] = CreateRow(train.Id, car));
        }
        if (_rows.Count == 0)
            _list.AddChild(Widgets.Note(trains.Count == 0 ? "Na mapě zatím nic nestojí. Vlak postavíš nástrojem Vlaky (L)." : "Takové vozy na mapě nejsou."));
        var all = trains.SelectMany(t => t.Cars).ToList();
        int engines = all.Count(c => c.Type.IsPowered);
        _total.Text = $"Na mapě: lokomotivy {engines}, vagony {all.Count - engines}, celkem {all.Sum(c => c.Type.Mass):0} t";
    }

    private Button CreateRow(int train, Car car)
    {
        var row = new Button
        {
            Name = $"Row{car.Id}", ThemeTypeVariation = "RowButton", ToggleMode = true, FocusMode = FocusModeEnum.None,
            CustomMinimumSize = new Vector2(0f, VehicleType.PictureHeight * PictureScale + 8f), TooltipText = $"{car.Type.Name}\n{car.Type.Specification}\nKlepnutím ho ukážeš na mapě",
        };
        row.Pressed += () =>
        {
            // It is marked by what is selected, not by the click itself.
            _marked = null;
            CarPicked?.Invoke(train, car.Id);
        };
        var columns = Widgets.Spaced(new HBoxContainer { MouseFilter = MouseFilterEnum.Ignore }, 8);
        columns.SetAnchorsAndOffsetsPreset(LayoutPreset.FullRect);
        (columns.OffsetLeft, columns.OffsetRight) = (4f, -4f);
        Label Column(string text, float width)
        {
            var label = new Label { Text = text, CustomMinimumSize = new Vector2(width, 0f), VerticalAlignment = VerticalAlignment.Center };
            // The row turns light when it is marked, and the button's colours do not reach inside.
            row.Draw += () => label.SelfModulate = row.ButtonPressed ? new Color(0.13f, 0.15f, 0.16f) : Colors.White;
            columns.AddChild(label);
            return label;
        }
        Column($"{car.Id}", 24f).HorizontalAlignment = HorizontalAlignment.Right;
        var siding = new PanelContainer { ThemeTypeVariation = "Siding", CustomMinimumSize = new Vector2(92f, 0f), MouseFilter = MouseFilterEnum.Ignore };
        var picture = Consist.ImageOf(car.Type, car.IsTurned, PictureScale);
        (picture.SizeFlagsHorizontal, picture.SizeFlagsVertical) = (SizeFlags.ShrinkCenter, SizeFlags.ShrinkCenter);
        siding.AddChild(picture);
        columns.AddChild(siding);
        var name = Column(car.Type.Name, 0f);
        (name.SizeFlagsHorizontal, name.ClipText, name.TextOverrunBehavior) = (SizeFlags.ExpandFill, true, TextServer.OverrunBehavior.TrimEllipsis);
        row.AddChild(columns);
        return row;
    }
}
