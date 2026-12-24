using System;
using System.Collections.Generic;
using Godot;
using static Slopsim.ModelBuilder;

namespace Slopsim.Trains;

/// <summary>The cars of the units. Those that end a unit have their cab at the rear.</summary>
public enum RegionovaCar { Motor, Control, TrioFront, TrioMiddle, TrioRear }

/// <summary>
/// Units 814 + 914 "Regionova" and 814.2 + 014 + 814.2 "Regionova Trio", rebuilt by Pars nova from class 810. From the maker's
/// drawing of the shorter one: 28.44 m over buffers, axles 8 m apart, 3.42 m high and 3.073 m wide; the rest is measured on it. The
/// axles are drawn in the middle of each car, 12 cm from where they are. The livery, and the middle car, are from a photograph
/// of 814 202-8.
/// </summary>
public partial class RegionovaModel : VehicleModel
{
    public const float EndLength = 14.22f;
    public const float MiddleLength = 13.97f;

    private const float DoorBottom = 0.53f;
    private const float LowBottom = 0.40f;
    private const float WindowBottom = 2.02f;
    private const float WindowTop = 2.91f;
    private const float WindowBar = 2.46f;
    // Between these the paint is of a lighter yellow.
    private const float LightFrom = -4.55f;
    private const float LightTo = 4.50f;
    private const float GreenHalf = 4.38f;
    private const float WindscreenBottom = 2.05f;
    private const float WindscreenTop = 3.07f;
    private const float PanelBottom = 1.44f;

    private static readonly RailcarShell Shell = new(
        [new(1.53f, 3.00f), new(1.50f, 3.13f), new(1.38f, 3.26f), new(1.10f, 3.34f), new(0.60f, 3.40f), new(0f, 3.42f)],
        [new(0f, 0f), new(0.60f, 0.01f), new(1.02f, 0.06f), new(1.24f, 0.13f), new(1.42f, 0.27f), new(1.53f, 0.48f)],
        [new(0.18f, 6.58f), new(0.55f, 6.62f), new(1.30f, 6.68f), new(2.05f, 6.68f), new(2.60f, 6.56f), new(3.07f, 6.36f), new(3.24f, 6.18f), new(3.34f, 5.98f), new(3.42f, 5.70f)]);

    private static readonly Color Orange = new("#f5ac17");
    private static readonly Color Yellow = new("#fbdf4c");
    private static readonly Color Green = new("#15935b");
    private static readonly Color Silver = new("#a3abb2");
    private static readonly Color RoofTop = new("#c6bd9c");
    private static readonly Color WindowFrame = new(0.62f, 0.64f, 0.64f);
    private static readonly Color Dark = new(0.12f, 0.12f, 0.13f);
    private static readonly Color Under = new(0.24f, 0.24f, 0.24f);
    private static readonly Color Glass = new(0.16f, 0.20f, 0.22f);
    private static readonly Color White = new(0.95f, 0.95f, 0.93f);

    private static readonly Dictionary<RegionovaCar, Mesh> Bodies = new();
    private static Mesh? _axle;

    private readonly RegionovaCar _car;

    public RegionovaModel(RegionovaCar car)
    {
        _car = car;
        if (!Bodies.TryGetValue(car, out var body))
            Bodies[car] = body = BuildBody(car);
        Assemble(body, _axle ??= RailcarShell.BuildAxle());
        AddText();
    }

    // Godot needs one without parameters.
    public RegionovaModel() : this(RegionovaCar.Motor)
    {
    }

    private static bool HasLowFloor(RegionovaCar car) => car is RegionovaCar.Control or RegionovaCar.TrioMiddle;

    /// <summary>The end with the cab: front (1), rear (-1) or none.</summary>
    private static int CabEnd(RegionovaCar car) => car switch { RegionovaCar.Motor or RegionovaCar.TrioFront => 1, RegionovaCar.TrioMiddle => 0, _ => -1 };

    protected override CabShape? Cab => CabEnd(_car) > 0 ? CabShape.Regionova : null;
    protected override CabShape? RearCab => CabEnd(_car) < 0 ? CabShape.Regionova : null;

    internal static (float Width, float Length) CabAt(float height) => (Shell.HalfWidth, Shell.ReachAt(0.6f, height));

    /// <summary>Upper edge of the green, a hill on motor cars and a valley on the others.</summary>
    private static float GreenAt(float along, bool isLow)
    {
        float part = along / GreenHalf;
        return isLow ? 1.02f + 0.96f * part * part : 1.96f - 0.96f * part * part;
    }

    private static Mesh BuildBody(RegionovaCar car)
    {
        var model = new ModelBuilder();
        bool isLow = HasLowFloor(car);
        // Built with the cab ahead, then everything is turned round to its place.
        int way = CabEnd(car) == 0 ? 1 : CabEnd(car);
        float half = (car == RegionovaCar.TrioMiddle ? MiddleLength : EndLength) / 2f, flat = half - 0.42f;
        var end = Shell with { Plan = [new(0f, 0f), new(1.53f, 0f)], Nose = [new(0f, flat), new(4f, flat)] };
        bool hasCab = CabEnd(car) != 0;
        var (front, rear) = !hasCab ? (end, end) : way > 0 ? (Shell, end) : (end, Shell);

        static Color OnTop(float height, Color side) => height > 3.36f ? RoofTop : side;
        var (lightFrom, lightTo) = way > 0 ? (LightFrom, LightTo) : (-LightTo, -LightFrom);
        front.AddRoof(model, rear, -9f, lightFrom, h => OnTop(h, Orange));
        front.AddRoof(model, rear, lightFrom, lightTo, h => OnTop(h, Yellow));
        front.AddRoof(model, rear, lightTo, 9f, h => OnTop(h, Orange));

        foreach (int side in new[] { -1, 1 })
            AddSide(model, side, way, hasCab, isLow, flat);
        foreach (int at in hasCab ? new[] { -way } : [-1, 1])
        {
            end.AddEndPanel(model, at, -Shell.HalfWidth, Shell.HalfWidth, DoorBottom, Shell.Eave, 0f, Orange);
            end.AddGable(model, at, Orange);
            RailcarShell.AddBellows(model, at, flat, half + 0.02f);
        }
        if (hasCab)
            AddFront(model, way, half);
        AddUnderframe(model, way, isLow, flat);
        foreach (float at in new[] { 1.35f, -1.4f })
            model.Cylinder(At(0f, 3.39f, at), At(0f, 3.50f, at), 0.22f, RoofTop.Darkened(0.12f), 14);
        if (!isLow)
            foreach (int side in new[] { -1, 1 })
                model.Cylinder(At(side * 0.5f, 3.36f, way * -5.7f), At(side * 0.5f, 3.72f, way * -5.7f), 0.035f, new Color("#2f7fb8"), 8);
        return model.Build();
    }

    private static void AddSide(ModelBuilder model, int side, int way, bool hasCab, bool isLow, float flat)
    {
        float half = Shell.HalfWidth, ahead = hasCab ? 5.50f : flat;
        var outward = At(side, 0f, 0f);
        // Seen from the cab: where the wall changes its lower edge.
        (float From, float To, float Bottom)[] parts = isLow
            ? [(-flat, -4.72f, DoorBottom), (-4.72f, -3.22f, 0.92f), (-3.22f, 3.22f, LowBottom), (3.22f, 4.72f, 0.92f), (4.72f, ahead, DoorBottom)]
            : [(-flat, -4.68f, DoorBottom), (-4.68f, 4.58f, 0.92f), (4.58f, ahead, DoorBottom)];
        foreach (var (from, to, bottom) in parts)
        {
            // In strips, for the curve of the green.
            int strips = Mathf.CeilToInt((to - from) / 0.2f);
            for (int i = 0; i < strips; i++)
            {
                float a = Mathf.Lerp(from, to, (float)i / strips), b = Mathf.Lerp(from, to, (i + 1f) / strips);
                void Piece(float x1, float x2, bool isGreen, Color above)
                {
                    float low1 = isGreen ? Mathf.Max(bottom, GreenAt(x1, isLow)) : bottom, low2 = isGreen ? Mathf.Max(bottom, GreenAt(x2, isLow)) : bottom;
                    if (isGreen)
                        model.Face(At(side * half, bottom, way * x1), At(side * half, bottom, way * x2), At(side * half, low2, way * x2), At(side * half, low1, way * x1), outward, Green);
                    model.Face(At(side * half, low1, way * x1), At(side * half, low2, way * x2), At(side * half, Shell.Eave, way * x2), At(side * half, Shell.Eave, way * x1), outward, above);
                }
                // Cut where the colours change.
                float[] cuts = [a, .. Array.FindAll([LightFrom, -GreenHalf, GreenHalf, LightTo], c => c > a && c < b), b];
                for (int j = 0; j + 1 < cuts.Length; j++)
                {
                    float middle = (cuts[j] + cuts[j + 1]) / 2f;
                    Piece(cuts[j], cuts[j + 1], Mathf.Abs(middle) < GreenHalf, middle is > LightFrom and < LightTo ? Yellow : Orange);
                }
            }
        }

        var wall = SideWall(side, half);
        void Window(float along, float bottom, float top, float width, float? bar = null) => RailcarShell.AddWindow(model, wall, side * way * along, bottom, top, width, WindowFrame, bar, 0.06f);
        void Patch(float along, float height, float width, float tall, float proud, Color color) =>
            model.Box(wall * new Transform3D(Basis.Identity, new Vector3(side * way * along, height, proud / 2f)), new Vector3(width, tall, proud), color);
        void Pane(float along, float bottom, float top, float width) =>
            model.Slab(wall, Rounded(0.07f, new Vector2(side * way * along, (bottom + top) / 2f), new Vector2(width, top - bottom)), 0f, 0.02f, Glass, false);
        Patch(0f, 1.02f, 2f * GreenHalf, 0.012f, 0.008f, Green.Darkened(0.3f));
        model.Box(At(side * (half + 0.005f), Shell.Eave, way * (ahead - flat) / 2f), new Vector3(0.02f, 0.02f, ahead + flat), Orange.Darkened(0.25f));

        if (isLow)
        {
            // Wide doors in the middle, on the low floor.
            foreach (var (from, to) in new[] { (-0.70f, 0.10f), (0.10f, 0.90f) })
            {
                model.Face(At(side * (half + 0.008f), 1.03f, way * from), At(side * (half + 0.008f), 1.03f, way * to), At(side * (half + 0.008f), 2.74f, way * to), At(side * (half + 0.008f), 2.74f, way * from), outward, Orange);
                Pane((from + to) / 2f, 1.48f, 2.60f, 0.44f);
            }
            foreach (float at in new[] { -0.70f, 0.10f, 0.90f })
                Patch(at, 1.59f, 0.018f, 2.30f, 0.014f, Dark);
            Patch(0.10f, 2.75f, 1.60f, 0.018f, 0.014f, Dark);
            Window(-2.02f, 1.46f, 2.68f, 1.30f);
            Window(-3.69f, WindowBottom, WindowTop, 1.32f, WindowBar);
            Window(-5.27f, WindowBottom, WindowTop, 1.32f, WindowBar);
            Window(3.69f, WindowBottom, WindowTop, 1.32f, WindowBar);
            if (hasCab)
            {
                Window(2.02f, 1.46f, 2.68f, 1.30f);
                Window(4.93f, WindowBottom, WindowTop, 0.60f);
            }
            else
                Window(5.27f, WindowBottom, WindowTop, 1.32f, WindowBar);
        }
        else
        {
            for (int i = 0; i < 5; i++)
                Window(-3.69f + i * 1.483f, WindowBottom, WindowTop, 1.33f, WindowBar);
            Window(3.72f, WindowBottom, WindowTop, 1.33f);
            Window(-4.94f, WindowBottom, WindowTop, 0.58f);
            foreach (float at in new[] { 5.06f, -5.85f })
            {
                foreach (float edge in new[] { -0.45f, 0.45f })
                    Patch(at + edge, 1.75f, 0.018f, 2.42f, 0.012f, Orange.Darkened(0.5f));
                Patch(at, 2.96f, 0.90f, 0.018f, 0.012f, Orange.Darkened(0.5f));
                Pane(at, 1.65f, 2.74f, 0.40f);
                Patch(at + 0.36f, 1.42f, 0.05f, 0.16f, 0.03f, Dark);
                Patch(at, 0.62f, 0.86f, 0.16f, 0.012f, Under);
                model.Box(At(side * 1.46f, 0.42f, way * at), new Vector3(0.22f, 0.04f, 0.92f), Under);
            }
            // The cover of the engine is painted like the wall above it.
            var cover = SideWall(side, half - 0.02f);
            float X(float along) => side * way * along;
            model.Slab(cover, [new(X(2.60f), 0.94f), new(X(-2.20f), 0.94f), new(X(-2.02f), 0.42f), new(X(2.45f), 0.42f)], -0.12f, 0f, Green.Darkened(0.04f));
        }
        if (!hasCab)
            return;

        // The cab: its side goes round to the front, with a window that leans with it.
        Shell.AddCorner(model, side, way, ahead, 0.55f, Shell.Eave, Orange);
        Vector3 On(float along, float height, float proud) => At(side * (half + proud), height, way * along);
        void Side(float grow, float proud, Color color) =>
            model.Face(On(5.58f - grow, 2.02f - grow, proud), On(6.05f + grow, 2.02f - grow, proud), On(5.88f + grow, 2.88f + grow, proud), On(5.58f - grow, 2.88f + grow, proud), outward, color);
        Side(0.03f, 0.008f, Dark);
        Side(0f, 0.014f, Glass);
        foreach (float height in new[] { 2.16f, 2.72f })
            model.Bar(On(5.95f, height, 0f), On(6.10f, height, 0.18f), 0.022f, Dark);
        model.Box(On(6.10f, 2.46f, 0.18f), new Vector3(0.16f, 0.40f, 0.09f), Dark);
    }

    private static void AddFront(ModelBuilder model, int end, float half)
    {
        float wide = Shell.HalfWidth;
        void Panel(Func<float, float> across, float bottom, float top, float proud, Color color) => Shell.AddEndPanel(model, end, h => -across(h), across, bottom, top, proud, color);
        Panel(_ => wide, 0.55f, Shell.Eave, 0f, Orange);
        Shell.AddGable(model, end, Orange);
        Shell.AddApron(model, end, 0.55f, 0.18f, 1.14f, 5.50f, Orange);

        // Silver around the windscreen, wider towards the top.
        float Edge(float height) => Mathf.Lerp(0.98f, 1.20f, (height - PanelBottom) / (WindscreenTop - PanelBottom));
        Panel(h => Edge(h) - Mathf.Max(0f, 1f - (h - PanelBottom) / 0.12f) * 0.12f, PanelBottom, PanelBottom + 0.12f, 0.010f, Silver);
        Panel(Edge, PanelBottom + 0.12f, WindscreenBottom, 0.010f, Silver);
        Panel(Edge, WindscreenBottom, WindscreenTop, 0.010f, Dark);
        Panel(h => Edge(h) - 0.07f, WindscreenBottom + 0.10f, WindscreenTop - 0.06f, 0.016f, Glass);
        Panel(_ => 1.20f, WindscreenTop, 3.22f, 0.010f, Silver);
        Panel(_ => 0.94f, WindscreenBottom - 0.07f, WindscreenBottom - 0.03f, 0.022f, Silver.Darkened(0.35f));
        ShunterParts.AddLamp(model, Shell.EndAt(end, 0f, 3.16f), end, 0f, 3.16f, 0.085f, false);
        var wiper = Shell.EndAt(end, 0f, 2.20f);
        model.Bar(wiper * new Vector3(0.10f, 2.13f, 0.03f), wiper * new Vector3(0.92f, 2.19f, -0.03f), 0.02f, Dark);

        foreach (int side in new[] { -1, 1 })
        {
            ShunterParts.AddLamp(model, Shell.EndAt(end, 0.85f, 1.86f), end, side * 0.85f, 1.86f, 0.095f, false);
            ShunterParts.AddLamp(model, Shell.EndAt(end, 0.83f, 1.61f), end, side * 0.83f, 1.61f, 0.085f, true);
            model.Slab(Shell.EndAt(end, 1.30f, 0.66f), Rounded(0.03f, new Vector2(side * 1.27f, 0.70f), new Vector2(0.24f, 0.12f)), -0.05f, 0.03f, Dark);
            var frame = Shell.EndAt(end, 0.80f, 0.80f);
            ShunterParts.AddRail(model, Orange, frame * new Vector3(side * 0.50f, 0.92f, 0.03f), frame * new Vector3(side * 0.50f, 0.72f, 0.16f), frame * new Vector3(side * 1.08f, 0.72f, 0.16f),
                frame * new Vector3(side * 1.08f, 0.92f, 0.03f));
        }
        model.Box(At(0f, 1.14f, end * 6.69f), new Vector3(1.9f, 0.03f, 0.06f), Orange.Darkened(0.2f));
        ShunterParts.AddEndGear(model, end, 6.66f, half, 1.06f);
    }

    private static void AddUnderframe(ModelBuilder model, int way, bool isLow, float flat)
    {
        model.Box(At(0f, 0.94f, 0f), new Vector3(2.96f, 0.05f, 2f * flat - 0.9f), Under);
        model.Box(At(0f, 0.80f, 0f), new Vector3(1.0f, 0.20f, 2f * flat - 0.3f), Under);
        if (isLow)
        {
            // The low floor, with a tank before it.
            model.Box(At(0f, 0.66f, 0f), new Vector3(3.0f, 0.52f, 6.40f), Under);
            model.Box(At(0f, 0.35f, 0f), new Vector3(2.7f, 0.14f, 5.8f), Under.Lightened(0.08f));
            foreach (int side in new[] { -1, 1 })
                model.Cylinder(At(side * 1.05f, 0.68f, way * -5.0f), At(side * 1.05f, 0.68f, way * -5.9f), 0.17f, new Color(0.6f, 0.6f, 0.58f), 14);
            return;
        }
        model.Box(At(0f, 0.62f, way * 0.2f), new Vector3(2.7f, 0.42f, 4.2f), Dark);
        foreach (int side in new[] { -1, 1 })
        {
            // Wrapped exhaust pipes behind the engine, boxes before it.
            model.Bar(At(side * 1.25f, 0.84f, way * -2.95f), At(side * 1.20f, 0.52f, way * -2.10f), 0.17f, new Color(0.70f, 0.69f, 0.66f));
            model.Box(At(side * 1.20f, 0.66f, way * 2.92f), new Vector3(0.42f, 0.40f, 0.36f), Under.Lightened(0.12f));
        }
    }

    private void AddText()
    {
        var narrow = Lettering(new Vector2(0.84f, 0f), 0.6f);
        string number = _car switch
        {
            RegionovaCar.Motor => "814 001-4", RegionovaCar.Control => "914 001-3", RegionovaCar.TrioFront => "814 202-8", RegionovaCar.TrioMiddle => "014 001-2", _ => "814 201-0",
        };
        bool isLow = HasLowFloor(_car);
        int way = CabEnd(_car) == 0 ? 1 : CabEnd(_car);
        foreach (int side in new[] { -1, 1 })
        {
            var wall = SideWall(side, Shell.HalfWidth);
            float turn = Aside(side);
            Vector3 Place(float along, float height) => wall * new Vector3(side * way * along, height, 0.014f);
            AddCeskeDrahyLogo(Place(isLow ? -4.02f : 2.10f, 1.42f), turn, 0.50f, White);
            if (isLow)
                AddLabel(number, Place(-1.75f, 1.13f), turn, 0.13f, White, narrow);
            else
            {
                AddLabel(number, Place(0f, 1.70f), turn, 0.17f, White, narrow);
                foreach (float at in new[] { 5.06f, -5.85f })
                    AddLabel("2", Place(at, 1.24f), turn, 0.26f, White, narrow);
            }
            AddLabel($"CZ-ČD 95 54 5 {number}", Place(isLow ? 2.4f : -3.0f, 0.97f), turn, 0.075f, White, narrow);
        }
        if (CabEnd(_car) is var end && end != 0)
            AddLabel(number, Shell.EndAt(end, 0.60f, 1.33f) * new Vector3(-0.62f, 1.33f, 0.02f), Ahead(end), 0.14f, White, Lettering(new Vector2(1f, 0f), 0.8f));
    }
}
