using System.Collections.Generic;
using Godot;
using static Slopsim.ModelBuilder;

namespace Slopsim.Trains;

public enum Livery210
{
    /// <summary>Blue with a dark cab, as on 210 047-7 of ČD Cargo.</summary>
    Cargo,
    /// <summary>Red with a cream cab, as on S 458.0044 of ČSD.</summary>
    Red,
    /// <summary>The blue one with the number of a class 111.</summary>
    Cargo111,
}

/// <summary>
/// Škoda S 458.0 and E 458.1, classes 210 and 111 "Žehlička": electric shunters with a cab in the middle, the first for
/// 25 kV and the second for 3 kV in the same body. Heights are above the rail top, lengths from the middle. From the
/// maker's drawing: 14.4 m over buffers, frame 13.16 m, pivots 6.3 m and axles 2.8 m apart, wheels of 1.05 m, buffers
/// 1.06 m high. The rest is measured on that drawing, colours and widths on photographs of both liveries.
/// </summary>
public partial class Class210Model : VehicleModel
{
    public const float Length = 14.40f;
    public const float PivotSpacing = 6.3f;
    private const float HalfFrame = 6.58f;
    private const float FrameBottom = 0.91f;
    private const float FrameTop = 1.51f;
    // The frame is lower on the platforms at its ends.
    private const float PlatformTop = 1.30f;
    private const float PlatformFrom = 6.02f;

    private const float CabHalf = 1.33f;
    internal const float Waist = 2.97f;
    private const float CabTop = 3.79f;
    private const float RoofTop = 3.95f;
    private const float HoodTop = 2.95f;
    private const float HoodWidth = 1.18f;
    // The cabinets beside the hood are as wide as the cab.
    private const float CabinetWidth = 1.42f;
    private const float StripeFrom = 2.12f;
    private const float StripeTo = 2.42f;

    private sealed record Paint(string Number, string Registration, Color Hood, Color HoodRoof, Color? Stripe, Color CabWall, Color CabWindows, Color Roof, Color Frame, Color Plough,
        Color Pantograph, Color StepEdge)
    {
        public bool IsHistoric { get; init; }
    }

    private static readonly Color Navy = new("#1f2f66");
    private static readonly Color Light = new("#3a7de2");
    private static readonly Color Yellow = new("#e8bb2c");
    private static readonly Color OldRed = new("#d63420");
    private static readonly Color Metal = new(0.42f, 0.43f, 0.44f);

    private static readonly Paint Blue =
        new("210 047-7", "CZ-ČDC 91 54 7 210 047-7", Light, Light.Lightened(0.22f), Navy, Navy, Navy, Navy.Lightened(0.05f), new("#4b4d50"), Yellow, Metal, Yellow);

    // In the order of the liveries.
    private static readonly Paint[] Paints =
    [
        Blue,
        new("S 458.0044", "S 458.0044", OldRed, OldRed, null, OldRed, new("#efe3bb"), new("#a9afae"), new("#7b8486"), OldRed, new("#d9692a"), new("#7b8486")) { IsHistoric = true },
        Blue with { Number = "111 012-1", Registration = "CZ-ČDC 91 54 7 111 012-1" },
    ];

    private static readonly Color Dark = new(0.14f, 0.14f, 0.15f);
    private static readonly Color Glass = new(0.17f, 0.22f, 0.24f);
    private static readonly Color White = new(0.92f, 0.92f, 0.90f);
    private static readonly Color Plate = new("#c22f2a");
    private static readonly Color Steel = new(0.46f, 0.46f, 0.46f);

    private static readonly Dictionary<Color, Mesh[]> Pantographs = new();
    private static readonly Mesh?[] Bodies = new Mesh?[Paints.Length];
    private static Mesh? _bogie;

    private readonly Paint _paint;
    private readonly MeshInstance3D _pantograph = new() { Name = "Pantograph" };

    public Class210Model(Livery210 livery)
    {
        _paint = Paints[(int)livery];
        Assemble(Bodies[(int)livery] ??= BuildBody(_paint), _bogie ??= ShunterParts.BuildBogie(2.8f, 0.525f, new Color(0.22f, 0.22f, 0.23f)));
        Body.AddChild(_pantograph);
        AddText();
    }

    // Godot needs one without parameters.
    public Class210Model() : this(Livery210.Cargo)
    {
    }

    protected override CabShape? Cab => CabShape.Class210;

    public override void Stand(Stance stance, bool underWire)
    {
        base.Stand(stance, underWire);
        if (!Pantographs.TryGetValue(_paint.Pantograph, out var meshes))
            Pantographs[_paint.Pantograph] = meshes = [ShunterParts.BuildPantograph(false, RoofTop, 1.05f, _paint.Pantograph), ShunterParts.BuildPantograph(true, RoofTop, 1.05f, _paint.Pantograph)];
        _pantograph.Mesh = meshes[underWire ? 1 : 0];
    }

    /// <summary>Half width and half length of the cab, which gets smaller above the waist.</summary>
    internal static (float Width, float Length) CabAt(float height)
    {
        float up = Mathf.Max(0f, height - Waist) / (CabTop - Waist);
        return (CabinetWidth + 0.02f - 0.15f * up, CabHalf - 0.17f * up);
    }

    private static Mesh BuildBody(Paint paint)
    {
        var model = new ModelBuilder();
        foreach (int end in new[] { -1, 1 })
        {
            AddHood(model, end, paint);
            AddPlatform(model, end, paint);
        }
        AddCab(model, paint);
        AddFrame(model, paint);
        return model.Build();
    }

    private static void AddHood(ModelBuilder model, int end, Paint paint)
    {
        // The end leans out towards the top.
        static float EndAt(float height) => 5.97f + (height - FrameTop) * 0.09f;
        var bands = paint.Stripe is { } stripe
            ? new[] { (FrameTop, StripeFrom, paint.Hood), (StripeFrom, StripeTo, stripe), (StripeTo, HoodTop, paint.Hood) } : [(FrameTop, HoodTop, paint.Hood)];
        foreach (int side in new[] { -1, 1 })
        {
            foreach (var (low, high, color) in bands)
            {
                model.Face(At(side * HoodWidth, low, end * CabHalf), At(side * HoodWidth, low, end * EndAt(low)), At(side * HoodWidth, high, end * EndAt(high)),
                    At(side * HoodWidth, high, end * CabHalf), At(side, 0f, 0f), color);
                model.Face(At(0f, low, end * EndAt(low)), At(side * HoodWidth, low, end * EndAt(low)), At(side * HoodWidth, high, end * EndAt(high)), At(0f, high, end * EndAt(high)),
                    At(0f, 0f, end), color);
            }
            var wall = SideWall(side, HoodWidth);
            // To the right of someone looking at the side.
            int way = side * end;
            // Tall cabinet beside the cab, and a low one with a sloping top.
            Vector2 Out(float along, float height) => new(way * along, height);
            model.Slab(wall, [Out(CabHalf, FrameTop), Out(2.40f, FrameTop), Out(2.40f, HoodTop - 0.02f), Out(CabHalf, HoodTop - 0.02f)], 0f, CabinetWidth - HoodWidth, paint.Hood);
            model.Slab(wall, [Out(2.40f, FrameTop), Out(5.15f, FrameTop), Out(5.15f, 1.82f), Out(3.70f, 2.41f), Out(3.05f, 2.41f), Out(2.40f, 2.41f)], 0f, CabinetWidth - HoodWidth, paint.Hood);
            var louvre = paint.Hood.Lightened(0.04f);
            void Louvre(float along, float height, float width, float tall, bool isOuter) =>
                ShunterParts.AddLouvre(model, wall, way * along, height, width, tall, louvre, isOuter ? CabinetWidth - HoodWidth : 0f);
            Louvre(1.90f, 2.20f, 0.60f, 1.28f, true);
            foreach (float at in new[] { 2.76f, 3.42f, 4.06f, 4.72f })
                Louvre(at, 2.66f, 0.50f, 0.40f, false);
            foreach (float at in new[] { 2.76f, 3.42f })
                Louvre(at, 2.13f, 0.50f, 0.46f, true);
            Louvre(4.08f, 1.77f, 0.52f, 0.40f, true);
            Louvre(5.62f, 2.04f, 0.42f, 0.92f, false);
            foreach (float seam in new[] { 3.09f, 3.76f })
                model.Box(wall * new Transform3D(Basis.Identity, new Vector3(way * seam, 1.95f, CabinetWidth - HoodWidth)), new Vector3(0.014f, 0.84f, 0.012f), paint.Hood.Darkened(0.5f));
            // A small window by the corner, and the maker's badge.
            model.Slab(wall, Rounded(0.05f, Out(5.55f, 2.70f), new Vector2(0.36f, 0.30f)), 0f, 0.02f, paint.Hood.Darkened(0.2f));
            model.Slab(wall, Rounded(0.04f, Out(5.55f, 2.70f), new Vector2(0.28f, 0.22f)), 0f, 0.03f, new Color("#c9c3a4"));
            model.Cylinder(wall * new Vector3(way * 4.75f, 1.74f, 0.2f), wall * new Vector3(way * 4.75f, 1.74f, CabinetWidth - HoodWidth + 0.012f), 0.09f, Plate, 16, Plate);
        }

        model.Box(At(0f, HoodTop, end * (CabHalf + EndAt(HoodTop)) / 2f), new Vector3(2f * HoodWidth + 0.06f, 0.05f, EndAt(HoodTop) - CabHalf + 0.05f), paint.Hood.Darkened(0.06f));
        // The covers on the roof have sloping edges.
        foreach (int side in new[] { -1, 1 })
        {
            Vector3 Cover(float right, float up, float along) => At(side * right, up, end * along);
            const float low = HoodTop + 0.02f, high = HoodTop + 0.19f;
            model.Face(Cover(0f, high, 1.75f), Cover(0.72f, high, 1.75f), Cover(0.72f, high, 4.10f), Cover(0f, high, 4.10f), Vector3.Up, paint.HoodRoof);
            model.Face(Cover(0.72f, high, 1.75f), Cover(0.72f, high, 4.10f), Cover(0.92f, low, 4.40f), Cover(0.92f, low, 1.55f), At(side, 0.6f, 0f), paint.HoodRoof);
            model.Face(Cover(0f, high, 4.10f), Cover(0.72f, high, 4.10f), Cover(0.92f, low, 4.40f), Cover(0f, low, 4.40f), At(0f, 0.6f, end), paint.HoodRoof);
            model.Face(Cover(0f, high, 1.75f), Cover(0.72f, high, 1.75f), Cover(0.92f, low, 1.55f), Cover(0f, low, 1.55f), At(0f, 0.6f, -end), paint.HoodRoof);
        }
        model.Cylinder(At(-0.8f, HoodTop, end * 3.95f), At(-0.8f, HoodTop + 0.42f, end * 3.95f), 0.025f, paint.HoodRoof, 8);

        // The end: two lamps behind one glass, louvres in the doors and small lights at the bottom.
        var face = new Transform3D(new Basis(At(-end, 0f, 0f), At(0f, 1f, 0.09f * end).Normalized(), At(0f, -0.09f, end).Normalized()), At(0f, 2.2f, end * EndAt(2.2f)));
        model.Slab(face, Rounded(0.05f, new Vector2(0f, 0.50f), new Vector2(0.52f, 0.30f)), 0f, 0.02f, paint.Hood.Darkened(0.3f));
        model.Slab(face, Rounded(0.04f, new Vector2(0f, 0.50f), new Vector2(0.44f, 0.23f)), 0f, 0.03f, Dark);
        foreach (int side in new[] { -1, 1 })
        {
            ShunterParts.AddLamp(model, face * new Transform3D(Basis.Identity, new Vector3(0f, 0f, 0.01f)), end, side * 0.105f, 0.50f, 0.095f, false);
            ShunterParts.AddLouvre(model, face, side * 0.42f, -0.12f, 0.58f, 0.76f, paint.Hood.Lightened(0.04f));
            ShunterParts.AddLamp(model, face, end, side * 0.98f, -0.40f, 0.085f, true);
            model.Box(face * new Transform3D(Basis.Identity, new Vector3(side * 0.42f, 0.29f, 0.02f)), new Vector3(0.62f, 0.03f, 0.05f), paint.Hood.Darkened(0.2f));
        }
    }

    private static void AddCab(ModelBuilder model, Paint paint)
    {
        Vector3 On(int side, float across, float height, int end, float along) => At(side * across, height, end * along);
        foreach (int side in new[] { -1, 1 })
        {
            var (wide, length) = CabAt(Waist);
            var (narrow, small) = CabAt(CabTop);
            var way = At(side, 0f, 0f);
            model.Face(At(side * wide, FrameTop, -length), At(side * wide, FrameTop, length), At(side * wide, Waist, length), At(side * wide, Waist, -length), way, paint.CabWall);
            model.Face(At(side * wide, Waist, -length), At(side * wide, Waist, length), At(side * narrow, CabTop, small), At(side * narrow, CabTop, -small), way, paint.CabWindows);
            foreach (int end in new[] { -1, 1 })
            {
                model.Face(On(side, 0f, FrameTop, end, length), On(side, wide, FrameTop, end, length), On(side, wide, Waist, end, length), On(side, 0f, Waist, end, length), At(0f, 0f, end), paint.CabWall);
                model.Face(On(side, 0f, Waist, end, length), On(side, wide, Waist, end, length), On(side, narrow, CabTop, end, small), On(side, 0f, CabTop, end, small), At(0f, 0f, end), paint.CabWindows);
                // One pane on either side, with a wiper out of the driver's sight.
                Vector3 Front(float right, float height, float proud) => On(side, right, height, end, CabAt(height).Length + proud);
                void Pane(float edge, float proud, Color color) =>
                    model.Face(Front(0.06f - edge, 3.04f - edge, proud), Front(1.20f + edge, 3.04f - edge, proud), Front(1.12f + edge, 3.66f + edge, proud), Front(0.06f - edge, 3.66f + edge, proud),
                        At(0f, 0f, end), color);
                Pane(0.03f, 0.008f, Dark);
                Pane(0f, 0.014f, Glass);
                model.Bar(Front(0.16f, 3.03f, 0.04f), Front(0.72f, 3.05f, 0.04f), 0.02f, Dark);
            }

            // Seen from beside it: a window, the door, two windows.
            Vector3 Wall(float x, float height, float proud) => At(side * (CabAt(height).Width + proud), height, side * x);
            void Patch(float left, float right, float topLeft, float low, float high, float proud, Color color) =>
                model.Face(Wall(left, low, proud), Wall(right, low, proud), Wall(right, high, proud), Wall(topLeft, high, proud), way, color);
            void Window(float left, float right, float lean, float topRight)
            {
                const float edge = 0.03f, low = 3.02f, high = 3.64f;
                model.Face(Wall(left - edge, low - edge, 0.008f), Wall(right + edge, low - edge, 0.008f), Wall(topRight + edge, high + edge, 0.008f), Wall(left + lean - edge, high + edge, 0.008f), way, Dark);
                model.Face(Wall(left, low, 0.014f), Wall(right, low, 0.014f), Wall(topRight, high, 0.014f), Wall(left + lean, high, 0.014f), way, Glass);
            }
            Window(-1.18f, -0.80f, 0.11f, -0.80f);
            Window(0.02f, 0.55f, 0f, 0.55f);
            Window(0.62f, 1.18f, 0f, 1.07f);
            var gap = paint.CabWall.Darkened(0.45f);
            foreach (float at in new[] { -0.735f, -0.055f })
                foreach (var (low, high) in new[] { (1.92f, Waist), (Waist, 3.68f) })
                    Patch(at - 0.01f, at + 0.01f, at - 0.01f, low, high, 0.008f, gap);
            Patch(-0.735f, -0.055f, -0.735f, 1.92f, 1.94f, 0.008f, gap);
            Patch(-0.735f, -0.055f, -0.735f, 3.66f, 3.68f, 0.008f, gap);
            Patch(-0.63f, -0.16f, -0.63f, 3.00f, 3.60f, 0.010f, Dark);
            Patch(-0.60f, -0.19f, -0.60f, 3.03f, 3.57f, 0.016f, Glass);
            Patch(-0.26f, -0.12f, -0.26f, 2.58f, 2.62f, 0.03f, Dark);
            // Rails beside the door follow the wall.
            foreach (float at in new[] { -0.80f, 0.0f })
                ShunterParts.AddRail(model, White, Wall(at, 1.62f, 0f), Wall(at, 1.66f, 0.09f), Wall(at, 2.90f, 0.09f), Wall(at, 2.98f, 0f));
            // Footholds under the door, down to the frame's own steps.
            Patch(-0.56f, -0.22f, -0.56f, 1.68f, 1.78f, 0.008f, Dark);
            Patch(-0.56f, -0.22f, -0.56f, 1.66f, 1.69f, 0.03f, paint.StepEdge);
            model.Box(SideWall(side, wide) * new Transform3D(Basis.Identity, new Vector3(0.68f, paint.IsHistoric ? 2.52f : 1.72f, 0.01f)), new Vector3(0.82f, 0.18f, 0.03f), paint.IsHistoric ? White : Plate);
            if (paint.IsHistoric)
                model.Box(SideWall(side, wide) * new Transform3D(Basis.Identity, new Vector3(0.68f, 2.52f, 0.015f)), new Vector3(0.78f, 0.14f, 0.03f), Plate);
        }

        // The roof stands out on all sides.
        model.Box(At(0f, (CabTop + RoofTop) / 2f + 0.03f, 0f), new Vector3(2.72f, RoofTop - CabTop - 0.06f, 2.64f), paint.Roof);
        foreach (int side in new[] { -1, 1 })
            model.Face(At(side * 1.50f, CabTop + 0.03f, -1.44f), At(side * 1.50f, CabTop + 0.03f, 1.44f), At(side * 1.30f, RoofTop - 0.02f, 1.28f), At(side * 1.30f, RoofTop - 0.02f, -1.28f), At(side * 0.3f, 1f, 0f), paint.Roof);
        foreach (int end in new[] { -1, 1 })
            model.Face(At(-1.50f, CabTop + 0.03f, end * 1.44f), At(1.50f, CabTop + 0.03f, end * 1.44f), At(1.30f, RoofTop - 0.02f, end * 1.28f), At(-1.30f, RoofTop - 0.02f, end * 1.28f), At(0f, 1f, end * 0.3f), paint.Roof);
        model.Box(At(0f, CabTop + 0.015f, 0f), new Vector3(3.0f, 0.04f, 2.88f), paint.Roof.Darkened(0.1f));

        // The main switch and its insulators beside the pantograph.
        model.Cylinder(At(-0.95f, 4.12f, -1.05f), At(-0.95f, 4.12f, -0.15f), 0.13f, Steel, 14);
        foreach (float at in new[] { 0.15f, 0.50f })
        {
            ShunterParts.AddInsulator(model, 0.95f, RoofTop, 4.38f, -at);
            ShunterParts.AddInsulator(model, -0.95f, RoofTop, 4.38f, at);
        }
        model.Bar(At(0.95f, 4.40f, -0.60f), At(0.95f, 4.40f, 0f), 0.05f, Steel);
        model.Bar(At(-0.95f, 4.40f, 0.05f), At(-0.95f, 4.40f, 0.60f), 0.05f, Steel);
        foreach (int end in new[] { -1, 1 })
            model.Cylinder(At(1.15f, 4.02f, end * 1.05f), At(1.15f, 4.02f, end * 1.38f), 0.05f, paint.IsHistoric ? paint.Pantograph : Dark, 10);
    }

    private static void AddPlatform(ModelBuilder model, int end, Paint paint)
    {
        Vector3 Place(float right, float up, float along) => At(right, up, end * along);
        model.Box(Place(0f, (FrameBottom + PlatformTop) / 2f, (PlatformFrom + HalfFrame) / 2f), new Vector3(2.96f, PlatformTop - FrameBottom, HalfFrame - PlatformFrom), paint.Frame);
        foreach (int side in new[] { -1, 1 })
        {
            // The frame comes down to the platform.
            model.Face(Place(side * 1.48f, PlatformTop - 0.01f, PlatformFrom), Place(side * 1.48f, PlatformTop - 0.01f, 6.30f), Place(side * 1.48f, FrameTop, PlatformFrom), Place(side * 1.48f, FrameTop, PlatformFrom), At(side, 0f, 0f), paint.Frame);
            model.Face(Place(0f, FrameTop, PlatformFrom), Place(side * 1.48f, FrameTop, PlatformFrom), Place(side * 1.48f, PlatformTop, 6.30f), Place(0f, PlatformTop, 6.30f), At(0f, 1f, end), paint.Frame.Lightened(0.05f));

            ShunterParts.AddSteps(model, side, end * 6.28f, 0.42f, [0.40f, 0.72f, 1.04f], paint.Frame, paint.StepEdge, 1.44f);
            // White railing: a frame across the end, a slanting bar around the corner and a post by the steps.
            ShunterParts.AddRail(model, White, Place(side * 0.42f, PlatformTop, 6.52f), Place(side * 0.42f, 2.36f, 6.52f), Place(side * 1.40f, 2.36f, 6.52f), Place(side * 1.40f, PlatformTop, 6.52f));
            ShunterParts.AddRail(model, White, Place(side * 0.42f, 1.86f, 6.52f), Place(side * 1.40f, 1.86f, 6.52f));
            ShunterParts.AddRail(model, White, Place(side * 1.40f, 2.30f, 6.52f), Place(side * 1.44f, 1.95f, 6.22f), Place(side * 1.44f, PlatformTop, 6.12f));
            ShunterParts.AddRail(model, White, Place(side * 1.45f, FrameTop, 5.72f), Place(side * 1.45f, 2.34f, 5.72f));
            // Plough with a painted edge.
            Vector3 Blade(float right, float up, float proud) => Place(side * right, up, 6.50f + proud + (0.6f - up) * 0.15f - right * 0.10f);
            model.Face(Blade(0f, 0.62f, 0f), Blade(1.10f, 0.62f, 0f), Blade(1.10f, 0.20f, 0f), Blade(0f, 0.20f, 0f), At(0f, 0f, end), paint.IsHistoric ? paint.Plough : Dark);
            model.Face(Blade(0f, 0.62f, -0.02f), Blade(1.10f, 0.62f, -0.02f), Blade(1.10f, 0.20f, -0.02f), Blade(0f, 0.20f, -0.02f), At(0f, 0f, -end), Dark);
            model.Face(Blade(0f, 0.36f, 0.01f), Blade(1.10f, 0.36f, 0.01f), Blade(1.10f, 0.20f, 0.01f), Blade(0f, 0.20f, 0.01f), At(0f, 0f, end), paint.Plough);
        }
        if (!paint.IsHistoric)
            model.Box(Place(0f, 1.62f, 6.54f), new Vector3(0.86f, 0.20f, 0.03f), Plate);
        ShunterParts.AddEndGear(model, end, HalfFrame, Length / 2f, 1.06f, paint.IsHistoric ? White : null);
        // Air tank across the frame.
        model.Cylinder(Place(-1.20f, 0.56f, 5.72f), Place(1.20f, 0.56f, 5.72f), 0.27f, Dark.Lightened(0.08f), 16);
    }

    private static void AddFrame(ModelBuilder model, Paint paint)
    {
        const float half = 1.48f;
        model.Box(At(0f, (FrameBottom + FrameTop) / 2f, 0f), new Vector3(2f * half, FrameTop - FrameBottom, 2f * PlatformFrom), paint.Frame);
        foreach (int side in new[] { -1, 1 })
        {
            var wall = SideWall(side, half);
            void Beam(float x, float y, float width, float height, float proud, Color color) =>
                model.Box(wall * new Transform3D(Basis.Identity, new Vector3(x, y, proud / 2f)), new Vector3(width, height, proud), color);
            // Flanges and ribs of the plate.
            foreach (float height in new[] { FrameBottom + 0.02f, FrameTop - 0.02f })
                Beam(0f, height, 2f * PlatformFrom, 0.045f, 0.045f, paint.Frame.Darkened(0.1f));
            for (int i = -5; i <= 5; i++)
                Beam(i * 1.10f, (FrameBottom + FrameTop) / 2f, 0.03f, FrameTop - FrameBottom, 0.03f, paint.Frame.Darkened(0.12f));
            // Footholds under the door.
            foreach (float height in new[] { 1.13f, 1.40f })
            {
                Beam(-0.39f, height, 0.34f, 0.10f, 0.012f, Dark);
                Beam(-0.39f, height - 0.055f, 0.34f, 0.02f, 0.05f, paint.StepEdge);
            }
            foreach (float at in new[] { -0.60f, -0.18f })
                model.Bar(wall * new Vector3(at, 0.40f, -0.02f), wall * new Vector3(at, FrameBottom, -0.02f), 0.035f, paint.Frame);
            foreach (float height in new[] { 0.42f, 0.68f })
                Beam(-0.39f, height, 0.42f, 0.03f, 0.03f, paint.StepEdge);
            // Cabinet beside them, and small signs.
            model.Box(At(side * 1.20f, 0.62f, side * 0.45f), new Vector3(0.50f, 0.50f, 0.90f), Dark.Lightened(0.10f));
            model.Box(At(side * 1.456f, 0.72f, side * 0.45f), new Vector3(0.012f, 0.09f, 0.34f), Yellow);
            Beam(4.95f, 1.20f, 0.36f, 0.36f, 0.035f, Dark);
        }
        model.Box(At(0f, 0.66f, 0f), new Vector3(1.9f, 0.52f, 1.5f), Dark);
    }

    private void AddText()
    {
        var narrow = Lettering(new Vector2(0.86f, 0f), 0.6f);
        foreach (int side in new[] { -1, 1 })
        {
            var wall = SideWall(side, CabinetWidth + 0.02f);
            float turn = Aside(side);
            void Write(string text, float x, float y, float height, Color color, float proud = 0.012f) => AddLabel(text, wall * new Vector3(x, y, proud), turn, height, color, narrow);
            if (_paint.IsHistoric)
            {
                Write("ČSD", 0.68f, 2.78f, 0.17f, White);
                Write(_paint.Number, 0.68f, 2.52f, 0.13f, White, 0.036f);
            }
            else
            {
                AddCargoLogo(wall * new Vector3(0.24f, 2.56f, 0.012f), turn, 0.32f, White, Light.Lightened(0.1f));
                AddLabel("Cargo", wall * new Vector3(0.45f, 2.56f, 0.012f), turn, 0.25f, Light.Lightened(0.1f), narrow).HorizontalAlignment = HorizontalAlignment.Left;
                Write("SOKV – ČESKÉ BUDĚJOVICE", 0.60f, 2.22f, 0.06f, White);
                Write(_paint.Number, 0.68f, 1.72f, 0.15f, White, 0.03f);
            }
            AddLabel(_paint.Registration, SideWall(side, 1.48f) * new Vector3(2.75f, 1.20f, 0.036f), turn, 0.12f, White, narrow);
        }
        if (_paint.IsHistoric)
            return;
        foreach (int end in new[] { -1, 1 })
        {
            AddLabel(_paint.Number, At(0f, 1.62f, end * 6.56f), Ahead(end), 0.165f, White, narrow);
            AddCargoLogo(At(-end * 0.72f, 2.72f, end * 6.09f), Ahead(end), 0.20f, White, Navy);
        }
    }
}
