using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Trains;

namespace Slopsim.Ui;

/// <summary>
/// Everything that can be put in a train: locomotives and railcars by what drives them and wagons by what they
/// carry, then the classes of that kind, then the liveries of the chosen class.
/// </summary>
public partial class VehicleCatalogue : VBoxContainer
{
    /// <summary>A vehicle was clicked.</summary>
    public event Action<VehicleType>? Picked;

    private static readonly (string Name, (VehicleKind Kind, string Name)[] Kinds)[] Families =
    [
        ("Hnací vozy", [(VehicleKind.Electric, "Elektrické"), (VehicleKind.Diesel, "Dieselové"), (VehicleKind.Railcar, "Motorové vozy")]),
        ("Vagony", [(VehicleKind.Passenger, "Osobní"), (VehicleKind.Freight, "Nákladní")]),
    ];

    // Pixels per metre of the pictures.
    private const float PictureScale = 6f;
    private const float NameHeight = 20f;
    private const float ButtonMargin = 4f;

    private readonly float _titleWidth;
    private readonly List<Control> _kindRows = [];
    private readonly Dictionary<VehicleKind, Control> _pages = new();
    // The kind last looked at in each family.
    private readonly VehicleKind[] _kinds = Families.Select(f => f.Kinds[0].Kind).ToArray();
    private int _family;

    public VehicleCatalogue(float titleWidth)
    {
        _titleWidth = titleWidth;
        Widgets.Spaced(this, 4);
        var row = Widgets.Spaced(new HBoxContainer(), 16);
        AddChild(row);
        Widgets.TextChoice(row, "Family", "Druh", Families.Select(f => f.Name), 0, i => Show(i, _kinds[i]), titleWidth: titleWidth);
        for (int i = 0; i < Families.Length; i++)
        {
            int family = i;
            var kinds = Families[i].Kinds;
            _kindRows.Add(Widgets.TextChoice(row, $"Kind{Families[i].Kinds[0].Kind}", "", kinds.Select(k => k.Name), 0, k => Show(family, kinds[k].Kind)).Root);
        }
        foreach (var (kind, name) in Families.SelectMany(f => f.Kinds))
        {
            _pages[kind] = CreatePage(kind, name);
            AddChild(_pages[kind]);
        }
        Show(0, _kinds[0]);
    }

    // Godot needs one without parameters.
    public VehicleCatalogue() : this(0f)
    {
    }

    private void Show(int family, VehicleKind kind)
    {
        (_family, _kinds[family]) = (family, kind);
        for (int i = 0; i < _kindRows.Count; i++)
            _kindRows[i].Visible = i == _family;
        foreach (var (each, page) in _pages)
            page.Visible = each == kind;
    }

    /// <summary>The classes of a kind, and under them the liveries of the chosen one.</summary>
    private Control CreatePage(VehicleKind kind, string name)
    {
        // All pages are equally high, so that the tray does not jump.
        const float liveryHeight = VehicleType.PictureHeight * PictureScale + 6f + NameHeight + 2f * ButtonMargin;
        var page = Widgets.Spaced(new VBoxContainer { CustomMinimumSize = new Vector2(0f, Widgets.RowHeight + 4f + liveryHeight) }, 4);
        var classes = VehicleType.All.Where(t => t.Kind == kind).GroupBy(t => t.Class).Select(g => g.ToList()).ToList();
        if (classes.Count == 0)
        {
            var note = Widgets.Note($"{name} vozy v nabídce zatím nejsou.");
            note.SizeFlagsVertical = SizeFlags.ExpandFill;
            page.AddChild(note);
            return page;
        }
        var liveries = classes.Select(CreateLiveries).ToList();
        Widgets.TextChoice(page, $"Model{kind}", "Model", classes.Select(c => c[0].Class), 0, chosen =>
        {
            for (int i = 0; i < liveries.Count; i++)
                liveries[i].Visible = i == chosen;
        }, classes.Select(c => $"{c[0].Class}\n{c[0].UnitSpecification}").ToList(), _titleWidth);
        foreach (var row in liveries)
            page.AddChild(row);
        return page;
    }

    private HBoxContainer CreateLiveries(IReadOnlyList<VehicleType> types, int index)
    {
        var row = Widgets.Spaced(new HBoxContainer { Visible = index == 0 }, 1);
        var title = Widgets.Note("Nátěr");
        title.CustomMinimumSize = new Vector2(_titleWidth, 0f);
        row.AddChild(title);
        row.AddChild(new Control { CustomMinimumSize = new Vector2(6, 0) });
        foreach (var type in types)
            row.AddChild(CreateVehicle(type));
        return row;
    }

    private Button CreateVehicle(VehicleType type)
    {
        var picture = new Vector2(type.Unit.Sum(v => v.Length), VehicleType.PictureHeight) * PictureScale;
        var button = new Button
        {
            Name = $"Vehicle{type.Icon}", FocusMode = FocusModeEnum.None, TooltipText = $"{type.Name}\n{type.UnitSpecification}\nKlepnutím přidáš na konec vlaku",
            CustomMinimumSize = new Vector2(Mathf.Max(picture.X + 8f, 124f) + 2f * ButtonMargin, picture.Y + 6f + NameHeight + 2f * ButtonMargin),
        };
        button.Pressed += () => Picked?.Invoke(type);
        var siding = new PanelContainer { ThemeTypeVariation = "Siding", MouseFilter = MouseFilterEnum.Ignore };
        siding.SetAnchorsAndOffsetsPreset(LayoutPreset.TopWide);
        (siding.OffsetLeft, siding.OffsetRight, siding.OffsetTop) = (ButtonMargin, -ButtonMargin, ButtonMargin);
        var images = Widgets.Spaced(new HBoxContainer { SizeFlagsHorizontal = SizeFlags.ShrinkCenter, MouseFilter = MouseFilterEnum.Ignore }, 0);
        foreach (var car in type.Unit)
            images.AddChild(Consist.ImageOf(car, false, PictureScale));
        siding.AddChild(images);
        button.AddChild(siding);
        var livery = Widgets.Note(type.Livery);
        livery.HorizontalAlignment = HorizontalAlignment.Center;
        livery.SetAnchorsAndOffsetsPreset(LayoutPreset.BottomWide);
        livery.OffsetTop = -NameHeight - 1f;
        button.AddChild(livery);
        return button;
    }
}
