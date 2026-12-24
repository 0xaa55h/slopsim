using System;
using System.Collections.Generic;
using Godot;
using Slopsim.Trains;

namespace Slopsim.Ui;

/// <summary>A train from the side, to scale, its first vehicle on the left. Scrolls if it is longer than there is room.</summary>
public partial class Consist : PanelContainer
{
    private const int CouplerSize = 18;

    private readonly HBoxContainer _cars = Widgets.Spaced(new HBoxContainer { SizeFlagsVertical = SizeFlags.ShrinkCenter }, 0);
    private readonly List<Button> _couplers = [];
    private readonly ScrollContainer _scroll = new() { VerticalScrollMode = ScrollContainer.ScrollMode.Disabled };
    private readonly float _scale;

    /// <param name="scale">Pixels per metre.</param>
    public Consist(float scale, float width)
    {
        _scale = scale;
        ThemeTypeVariation = "Siding";
        CustomMinimumSize = new Vector2(width, VehicleType.PictureHeight * scale + 24f);
        _scroll.AddChild(_cars);
        AddChild(_scroll);
    }

    // Godot needs one without parameters.
    public Consist() : this(3f, 100f)
    {
    }

    /// <param name="picked">Called with the index of a vehicle that is clicked.</param>
    /// <param name="uncoupled">Called with the index of the vehicle behind a coupling that is clicked. Couplings are only shown with this, and never inside a unit.</param>
    public void Show(IReadOnlyList<Car> cars, string help, Action<int> picked, Action<int>? uncoupled = null)
    {
        foreach (var child in _cars.GetChildren())
        {
            // The names are used again at once.
            _cars.RemoveChild(child);
            child.QueueFree();
        }
        _couplers.Clear();
        for (int i = 0; i < cars.Count; i++)
        {
            int at = i;
            if (i > 0 && uncoupled != null && !cars[i - 1].IsJoinedTo(cars[i]))
            {
                var coupler = Widgets.Icon($"Uncouple{i}", "uncouple", "", CouplerSize);
                coupler.AddThemeConstantOverride("icon_max_width", CouplerSize - 2);
                coupler.SizeFlagsVertical = SizeFlags.ShrinkCenter;
                coupler.Pressed += () => uncoupled(at);
                _couplers.Add(coupler);
                _cars.AddChild(coupler);
            }
            var car = PictureOf(cars[i].Type, cars[i].IsTurned, _scale);
            car.Name = $"Car{i}";
            car.TooltipText = $"{(cars[i].Id > 0 ? $"Vůz {cars[i].Id}: " : "")}{cars[i].Type.Name}\n{cars[i].Type.Specification}{(help == "" ? "" : $"\n{help}")}";
            car.Pressed += () => picked(at);
            _cars.AddChild(car);
        }
    }

    /// <summary>Marks one vehicle, or none, and scrolls to it.</summary>
    public void Mark(int? index)
    {
        foreach (var child in _cars.GetChildren())
            if (child is Button car && car.Name.ToString().StartsWith("Car"))
            {
                bool isMarked = car.Name == $"Car{index}";
                car.SetPressedNoSignal(isMarked);
                // Once the containers have put it in its place.
                if (isMarked)
                    Callable.From(() =>
                    {
                        if (IsInstanceValid(car) && car.IsInsideTree())
                            _scroll.EnsureControlVisible(car);
                    }).CallDeferred();
            }
    }

    /// <param name="problem">Why it cannot be uncoupled now, if anything.</param>
    public void AllowUncoupling(string? problem)
    {
        foreach (var coupler in _couplers)
        {
            string tooltip = problem ?? "Rozpojit tady";
            if (coupler.TooltipText == tooltip)
                continue;
            coupler.TooltipText = tooltip;
            coupler.Disabled = problem != null;
        }
    }

    /// <summary>A vehicle to click on.</summary>
    public static Button PictureOf(VehicleType type, bool isTurned, float scale)
    {
        var size = new Vector2(type.Length, VehicleType.PictureHeight) * scale;
        var button = new Button { ThemeTypeVariation = "CarButton", CustomMinimumSize = size, FocusMode = FocusModeEnum.None, ToggleMode = true };
        var image = ImageOf(type, isTurned, scale);
        image.SetAnchorsPreset(LayoutPreset.FullRect);
        button.AddChild(image);
        return button;
    }

    public static TextureRect ImageOf(VehicleType type, bool isTurned, float scale) => new()
    {
        // First, or its size could not be less than that of the texture.
        ExpandMode = TextureRect.ExpandModeEnum.IgnoreSize, Texture = type.PictureOf(isTurned),
        CustomMinimumSize = new Vector2(type.Length, VehicleType.PictureHeight) * scale,
        TextureFilter = TextureFilterEnum.LinearWithMipmaps, MouseFilter = MouseFilterEnum.Ignore,
    };
}
