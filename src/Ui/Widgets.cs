using System;
using System.Collections.Generic;
using System.Linq;
using Godot;

namespace Slopsim.Ui;

/// <summary>Buttons of which one is always chosen.</summary>
public sealed class Choice
{
    public Control Root { get; }

    private readonly List<Button> _buttons;

    internal Choice(Control root, List<Button> buttons) => (Root, _buttons) = (root, buttons);

    /// <summary>Shows another one as chosen, without telling anyone.</summary>
    public void Show(int chosen)
    {
        for (int i = 0; i < _buttons.Count; i++)
            _buttons[i].SetPressedNoSignal(i == chosen);
    }
}

/// <summary>Small building blocks of the interface. Nothing takes keyboard focus, so WASD keeps moving the camera.</summary>
public static class Widgets
{
    public const int RowHeight = 24;
    private const int SmallFont = 13;

    /// <summary>A picture in a button of this height, explained by a tooltip.</summary>
    public static Button Icon(string name, string icon, string tooltip, int size)
    {
        var button = new Button
        {
            Name = name,
            Icon = GD.Load<Texture2D>($"res://icons/{icon}.svg"),
            IconAlignment = HorizontalAlignment.Center,
            TooltipText = tooltip,
            CustomMinimumSize = new Vector2(size + 4, size),
            FocusMode = Control.FocusModeEnum.None,
            // Icons are drawn larger than shown, to stay sharp on big screens.
            TextureFilter = CanvasItem.TextureFilterEnum.LinearWithMipmaps,
        };
        button.AddThemeConstantOverride("icon_max_width", size - 8);
        return button;
    }

    public static Button Text(string name, string text, Action pressed, string tooltip = "")
    {
        var button = new Button
        {
            Name = name, Text = text, TooltipText = tooltip, FocusMode = Control.FocusModeEnum.None,
            CustomMinimumSize = new Vector2(28, RowHeight),
        };
        button.Pressed += pressed;
        return button;
    }

    /// <summary>A line to write in. It is the only thing that takes the keyboard, and gives it back when done.</summary>
    public static LineEdit Entry(string name, string hint, int longest)
    {
        var entry = new LineEdit
        {
            Name = name, PlaceholderText = hint, MaxLength = longest, FocusMode = Control.FocusModeEnum.Click, CustomMinimumSize = new Vector2(150, RowHeight),
            ContextMenuEnabled = false, SelectAllOnFocus = true,
        };
        entry.EditingToggled += isEditing =>
        {
            if (!isEditing && entry.HasFocus())
                entry.ReleaseFocus();
        };
        return entry;
    }

    public static Label Note(string text = "")
    {
        var label = new Label { Text = text, VerticalAlignment = VerticalAlignment.Center };
        label.AddThemeColorOverride("font_color", GameTheme.Muted);
        label.AddThemeFontSizeOverride("font_size", SmallFont);
        return label;
    }

    public static T Spaced<T>(T container, int separation) where T : BoxContainer
    {
        container.AddThemeConstantOverride("separation", separation);
        return container;
    }

    /// <summary>Buttons in a row behind their title, if it has one, named after the key and their number.</summary>
    public static Choice TextChoice(Container parent, string key, string title, IEnumerable<string> captions, int chosen, Action<int> picked,
        IReadOnlyList<string>? tooltips = null, float titleWidth = 0f)
    {
        var root = Spaced(new HBoxContainer(), 1);
        if (title != "")
        {
            var label = Note(title);
            label.CustomMinimumSize = new Vector2(titleWidth, RowHeight);
            root.AddChild(label);
            root.AddChild(new Control { CustomMinimumSize = new Vector2(6, 0) });
        }
        var buttons = captions.Select((caption, i) => Text($"{key}{i}", caption, () => picked(i), tooltips?[i] ?? "")).ToList();
        return Finish(parent, root, root, buttons, chosen);
    }

    /// <summary>Tiles in rows of so many columns, named after the key and their number.</summary>
    public static Choice IconChoice(
        Container parent, string key, IEnumerable<(string Icon, string Tooltip)> icons, int columns, int size, Action<int> picked)
    {
        var grid = new GridContainer { Columns = columns };
        grid.AddThemeConstantOverride("h_separation", 1);
        grid.AddThemeConstantOverride("v_separation", 1);
        var buttons = icons.Select((icon, i) =>
        {
            var button = Icon($"{key}{i}", icon.Icon, icon.Tooltip, size);
            // These have colours of their own.
            foreach (string state in new[] { "normal", "hover", "pressed", "hover_pressed" })
                button.AddThemeColorOverride($"icon_{state}_color", Colors.White);
            button.Pressed += () => picked(i);
            return button;
        }).ToList();
        return Finish(parent, grid, grid, buttons, 0);
    }

    private static Choice Finish(Container parent, Control root, Control holder, List<Button> buttons, int chosen)
    {
        var group = new ButtonGroup();
        foreach (var button in buttons)
        {
            button.ToggleMode = true;
            button.ButtonGroup = group;
            holder.AddChild(button);
        }
        buttons[chosen].SetPressedNoSignal(true);
        parent.AddChild(root);
        return new Choice(root, buttons);
    }
}
