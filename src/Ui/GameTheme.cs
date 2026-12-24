using Godot;

namespace Slopsim.Ui;

/// <summary>
/// Colours, shapes and lettering of the whole interface: slate plates with bevelled edges, title
/// bars in the wine red of old coaches, and what is chosen in the ivory of enamel station signs.
/// </summary>
public static class GameTheme
{
    public static readonly Color Ivory = new("#f1ecdd");
    public static readonly Color Muted = new("#bcc3c5");
    // States of trains, as signals show them.
    public static readonly Color Going = new("#7ddb8c");
    public static readonly Color Waiting = new("#ffc94d");

    private static readonly Color Plate = new("#4a5258");
    private static readonly Color Raised = new("#5e686f");
    private static readonly Color Sunken = new("#373e43");
    private static readonly Color Ink = new("#22272a");
    private static readonly Color Wine = new("#7d2a35");
    // Behind pictures of vehicles, so that their dark bogies can be seen.
    private static readonly Color Daylight = new("#a3adaf");

    public static FontFile Bold => GD.Load<FontFile>("res://fonts/BarlowSemiCondensed-SemiBold.ttf");

    public static Theme Create()
    {
        var theme = new Theme { DefaultFontSize = 14, DefaultFont = GD.Load<FontFile>("res://fonts/BarlowSemiCondensed-Medium.ttf") };
        theme.SetStylebox("panel", "PanelContainer", Out(Plate).With(6f, 6f));
        Vary(theme, "GameWindow", "PanelContainer", Out(Plate).With(1f, 1f));
        Vary(theme, "Bar", "PanelContainer", Out(Plate).With(4f, 4f));
        Vary(theme, "TitleBar", "PanelContainer", Out(Wine).With(1f, 1f));
        Vary(theme, "Well", "PanelContainer", In(Sunken).With(8f, 2f));
        Vary(theme, "Siding", "PanelContainer", In(Daylight).With(4f, 3f));

        AddButton(theme, "Button", Out(Raised), Out(Raised.Lightened(0.12f)), Out(Plate), 8f, 2f);
        // Without edges until pointed at, for rows of a list and vehicles in a train.
        theme.SetTypeVariation("RowButton", "Button");
        AddButton(theme, "RowButton", new StyleBoxEmpty(), Out(Raised), new StyleBoxEmpty(), 6f, 1f);
        theme.SetTypeVariation("CarButton", "Button");
        AddButton(theme, "CarButton", new StyleBoxEmpty(), Plain(Ivory with { A = 0.45f }), new StyleBoxEmpty(), 0f, 0f);
        theme.SetTypeVariation("TitleButton", "Button");
        AddButton(theme, "TitleButton", Out(Wine), Out(Wine.Lightened(0.15f)), Out(Wine), 4f, 2f);

        theme.SetColor("font_color", "Label", Ivory);
        theme.SetStylebox("panel", "TooltipPanel", Out(Ink).With(8f, 5f));
        theme.SetColor("font_color", "TooltipLabel", Ivory);
        theme.SetStylebox("separator", "VSeparator", new StyleBoxLine { Color = Plate.Darkened(0.4f), Vertical = true, GrowBegin = -2f, GrowEnd = -2f });
        theme.SetStylebox("separator", "HSeparator", new StyleBoxLine { Color = Plate.Darkened(0.4f) });

        foreach (string state in new[] { "normal", "read_only" })
            theme.SetStylebox(state, "LineEdit", In(Sunken).With(8f, 2f));
        theme.SetStylebox("focus", "LineEdit", new StyleBoxFlat { DrawCenter = false, BorderColor = Ivory, BorderWidthLeft = 1, BorderWidthTop = 1, BorderWidthRight = 1, BorderWidthBottom = 1 });
        theme.SetColor("font_color", "LineEdit", Ivory);
        theme.SetColor("caret_color", "LineEdit", Ivory);
        theme.SetColor("font_selected_color", "LineEdit", Ink);
        theme.SetColor("selection_color", "LineEdit", Ivory);
        theme.SetColor("font_placeholder_color", "LineEdit", Muted with { A = 0.6f });

        theme.SetStylebox("panel", "ScrollContainer", new StyleBoxEmpty());
        foreach (string bar in new[] { "VScrollBar", "HScrollBar" })
        {
            theme.SetStylebox("scroll", bar, In(Sunken).With(5f, 5f));
            foreach (string state in new[] { "grabber", "grabber_highlight", "grabber_pressed" })
                theme.SetStylebox(state, bar, Out(state == "grabber" ? Raised : Raised.Lightened(0.12f)).With(5f, 5f));
        }
        return theme;
    }

    private static void Vary(Theme theme, string name, string of, StyleBox box)
    {
        theme.SetTypeVariation(name, of);
        theme.SetStylebox("panel", name, box);
    }

    private static void AddButton(Theme theme, string type, StyleBox normal, StyleBox hover, StyleBox disabled, float sideways, float upright)
    {
        foreach (var (state, box) in new[]
        {
            ("normal", normal), ("hover", hover), ("disabled", disabled), ("pressed", In(Ivory)), ("hover_pressed", In(Ivory)), ("focus", new StyleBoxEmpty()),
        })
        {
            box.ContentMarginLeft = box.ContentMarginRight = sideways;
            box.ContentMarginTop = box.ContentMarginBottom = upright;
            theme.SetStylebox(state, type, box);
        }
        foreach (string state in new[] { "", "_hover", "_focus" })
        {
            theme.SetColor($"font{state}_color", type, Ivory);
            theme.SetColor(state == "" ? "icon_normal_color" : $"icon{state}_color", type, Ivory);
        }
        foreach (string state in new[] { "pressed", "hover_pressed" })
        {
            theme.SetColor($"font_{state}_color", type, Ink);
            theme.SetColor($"icon_{state}_color", type, Ink);
        }
        theme.SetColor("font_disabled_color", type, Muted with { A = 0.45f });
        theme.SetColor("icon_disabled_color", type, Muted with { A = 0.45f });
    }

    private static Bevel Out(Color face) => new() { Face = face, Lit = face.Lightened(0.22f), Shade = face.Darkened(0.45f) };
    private static Bevel In(Color face) => new() { Face = face, Lit = face.Darkened(0.45f), Shade = face.Lightened(0.22f) };
    private static StyleBoxFlat Plain(Color face) => new() { BgColor = face };
}
