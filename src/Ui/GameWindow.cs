using System;
using Godot;

namespace Slopsim.Ui;

/// <summary>A window with a title bar to drag it by and a button that closes it.</summary>
public abstract partial class GameWindow : PanelContainer
{
    private const float FromEdge = 8f;

    public event Action? Closed;

    protected VBoxContainer Rows { get; } = Widgets.Spaced(new VBoxContainer(), 6);
    /// <summary>It keeps to the right side of the screen until the player moves it.</summary>
    protected bool IsOnRight { get; init; }

    private readonly Label _title = new()
    {
        SizeFlagsHorizontal = SizeFlags.ExpandFill, HorizontalAlignment = HorizontalAlignment.Center, MouseFilter = MouseFilterEnum.Ignore,
    };
    private bool _isDragged;
    private bool _isMoved;

    public override void _Ready()
    {
        ThemeTypeVariation = "GameWindow";
        Visible = false;
        var all = Widgets.Spaced(new VBoxContainer(), 0);
        AddChild(all);

        var bar = new PanelContainer { Name = "TitleBar", ThemeTypeVariation = "TitleBar", MouseDefaultCursorShape = CursorShape.Move };
        var row = Widgets.Spaced(new HBoxContainer { MouseFilter = MouseFilterEnum.Ignore }, 0);
        bar.AddChild(row);
        var close = Widgets.Icon($"Close{Name}", "close", "Zavřít (Esc)", 22);
        close.ThemeTypeVariation = "TitleButton";
        close.Pressed += () => Closed?.Invoke();
        row.AddChild(close);
        _title.AddThemeFontOverride("font", GameTheme.Bold);
        row.AddChild(_title);
        row.AddChild(new Control { CustomMinimumSize = new Vector2(26, 0), MouseFilter = MouseFilterEnum.Ignore });
        bar.GuiInput += Drag;
        all.AddChild(bar);

        var body = new MarginContainer();
        foreach (string side in new[] { "left", "right", "top", "bottom" })
            body.AddThemeConstantOverride($"margin_{side}", 7);
        body.AddChild(Rows);
        all.AddChild(body);
        Resized += Place;
        GetViewport().SizeChanged += Place;
        TreeExiting += () => GetViewport().SizeChanged -= Place;
    }

    public override void _GuiInput(InputEvent @event)
    {
        if (@event is InputEventMouseButton { Pressed: true })
            MoveToFront();
    }

    // Labels ignore a text they already have, so nothing is drawn again needlessly.
    protected void SetTitle(string title) => _title.Text = title;

    protected void Appear()
    {
        if (!Visible)
        {
            Visible = true;
            MoveToFront();
        }
        // Containers grow by themselves but do not shrink.
        if (Size != GetCombinedMinimumSize())
            ResetSize();
    }

    private void Drag(InputEvent @event)
    {
        switch (@event)
        {
            case InputEventMouseButton { ButtonIndex: MouseButton.Left } button:
                _isDragged = button.Pressed;
                MoveToFront();
                break;
            case InputEventMouseMotion motion when _isDragged:
                _isMoved = true;
                Position += motion.Relative;
                Place();
                break;
        }
    }

    /// <summary>Keeps it on the screen, above the bar.</summary>
    private void Place()
    {
        var most = GetParentControl().Size - Size - new Vector2(0f, TrackBarHeight);
        var place = _isMoved ? Position : new Vector2(IsOnRight ? most.X - FromEdge : FromEdge, FromEdge);
        place = new Vector2(Mathf.Clamp(place.X, 0f, Mathf.Max(0f, most.X)), Mathf.Clamp(place.Y, 0f, Mathf.Max(0f, most.Y))).Round();
        if (Position != place)
            Position = place;
    }

    /// <summary>The bar along the bottom of the screen, which windows stay clear of.</summary>
    public const float TrackBarHeight = 48f;
}
