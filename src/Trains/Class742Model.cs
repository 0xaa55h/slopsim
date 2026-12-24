using System.Linq;
using Godot;
using static Slopsim.ModelBuilder;

namespace Slopsim.Trains;

/// <summary>
/// ČKD T 466.2, class 742 "Kocour": a diesel for shunting and light trains, with one cab across a high hood. Heights
/// are above the rail top, lengths from the middle, the cab is nearer to the front. From the maker's drawing: 13.58 m
/// over buffers, frame 12.3 m, pivots 6.7 m and axles 2.4 m apart, wheels of 1 m, buffers 1.045 m high. The rest is
/// measured on that drawing, widths and colours on a photograph of 742 107-6.
/// </summary>
public partial class Class742Model : VehicleModel
{
    public const float Length = 13.58f;
    public const float PivotSpacing = 6.7f;
    internal const float HalfFrame = 6.15f;
    internal const float FrameTop = 1.64f;
    internal const float CabFront = 4.32f;
    internal const float CabBack = 2.37f;

    private const float HoodEnd = 5.98f;
    private const float HoodWidth = 0.95f;
    // Colours change at these heights: red, yellow, red, and grey under the roof.
    private const float YellowFrom = 2.12f;
    private const float YellowTo = 2.74f;
    private const float WallTop = 3.63f;
    private const float Eave = 3.58f;
    // Where the grey band ends and the roof begins, as (half width, height).
    private static readonly Vector2 Gutter = new(0.89f, 3.95f);
    private static readonly Vector2 Shoulder = new(0.62f, 4.09f);
    private const float RoofTop = 4.12f;

    private static readonly Color Red = new("#b32a26");
    private static readonly Color Yellow = new("#eeb52f");
    private static readonly Color Grey = new("#8b917c");
    private static readonly Color Roof = new("#5f463c");
    private static readonly Color Frame = new("#858672");
    private static readonly Color Rail = new("#54463c");
    private static readonly Color Dark = new(0.15f, 0.14f, 0.14f);
    private static readonly Color Glass = new(0.17f, 0.22f, 0.24f);
    private static readonly Color Plate = new("#c42a26");
    private static readonly Color Wood = new("#a97c4c");
    private static readonly Color White = new(0.90f, 0.90f, 0.88f);

    private static Mesh? _body, _bogie;

    public Class742Model()
    {
        Assemble(_body ??= BuildBody(), _bogie ??= ShunterParts.BuildBogie(2.4f, 0.5f, Frame));
        AddText();
    }

    protected override CabShape? Cab => CabShape.Class742;
    protected override CabShape? RearCab => CabShape.Class742Rear;

    /// <summary>Half width of the cab, whose walls lean a little.</summary>
    internal static float CabWidth(float height) => 1.50f - (height - FrameTop) * 0.03f;

    private static Mesh BuildBody()
    {
        var model = new ModelBuilder();
        // The hood goes on to both sides of the cab, the roof over it too.
        AddHood(model, CabFront, HoodEnd);
        AddHood(model, -HoodEnd, CabBack);
        AddHoodRoof(model);
        AddCab(model);
        foreach (int side in new[] { -1, 1 })
            AddHoodSide(model, side);
        foreach (int end in new[] { -1, 1 })
            AddEnd(model, end);
        AddFrame(model, Frame, Rail, Wood, Frame);
        AddTank(model, Frame);
        return model.Build();
    }

    private static (float Bottom, float Top, Color Color)[] Bands => [(FrameTop, YellowFrom, Red), (YellowFrom, YellowTo, Yellow), (YellowTo, WallTop, Red)];

    private static void AddHood(ModelBuilder model, float from, float to)
    {
        foreach (int side in new[] { -1, 1 })
        {
            foreach (var (bottom, top, color) in Bands)
                model.Face(At(side * HoodWidth, bottom, from), At(side * HoodWidth, bottom, to), At(side * HoodWidth, top, to), At(side * HoodWidth, top, from), At(side, 0f, 0f), color);
            model.Face(At(side * HoodWidth, WallTop, from), At(side * HoodWidth, WallTop, to), At(side * Gutter.X, Gutter.Y, to), At(side * Gutter.X, Gutter.Y, from), At(side, 0f, 0f), Grey);
        }
    }

    private static void AddHoodRoof(ModelBuilder model)
    {
        foreach (int side in new[] { -1, 1 })
        {
            Vector3 At1(Vector2 p, float along) => At(side * p.X, p.Y, along);
            Vector2 ridge = new(0f, RoofTop);
            foreach (var (low, high) in new[] { (Gutter, Shoulder), (Shoulder, ridge) })
                model.Face(At1(low, -HoodEnd), At1(low, HoodEnd), At1(high, HoodEnd), At1(high, -HoodEnd), At(side * 0.3f, 1f, 0f), Roof);
            foreach (int end in new[] { -1, 1 })
            {
                foreach (var (bottom, top, color) in Bands)
                    model.Face(At(0f, bottom, end * HoodEnd), At(side * HoodWidth, bottom, end * HoodEnd), At(side * HoodWidth, top, end * HoodEnd), At(0f, top, end * HoodEnd), At(0f, 0f, end), color);
                model.Face(At(0f, WallTop, end * HoodEnd), At(side * HoodWidth, WallTop, end * HoodEnd), At1(Gutter, end * HoodEnd), At(0f, Gutter.Y, end * HoodEnd), At(0f, 0f, end), Grey);
                model.Face(At(0f, Gutter.Y, end * HoodEnd), At1(Gutter, end * HoodEnd), At1(Shoulder, end * HoodEnd), At(0f, RoofTop, end * HoodEnd), At(0f, 0f, end), Grey);
            }
            // Hoops where the sections of the hood meet.
            foreach (float at in new[] { 4.76f, 2.16f, -2.89f, -4.84f })
            {
                model.Bar(At(side * HoodWidth, FrameTop, at), At(side * HoodWidth, WallTop, at), 0.025f, Dark);
                model.Bar(At(side * HoodWidth, WallTop, at), At1(Gutter, at), 0.05f, Grey.Darkened(0.15f));
                model.Bar(At1(Gutter, at), At1(Shoulder, at), 0.05f, Roof.Darkened(0.2f));
            }
        }
        // Exhaust, horns, and the fans over the radiators.
        model.Box(At(0f, 4.27f, 1.25f), new Vector3(0.46f, 0.34f, 0.42f), Dark);
        model.Bar(At(0f, RoofTop, 2.6f), At(0f, 4.30f, 2.6f), 0.05f, Dark);
        foreach (int end in new[] { -1, 1 })
        {
            model.Cylinder(At(0.1f * end, 4.30f, 2.6f), At(0.1f * end, 4.30f, 2.6f + end * 0.42f), 0.04f, Dark, 10);
            model.Cylinder(At(0.1f * end, 4.30f, 2.6f + end * 0.38f), At(0.1f * end, 4.30f, 2.6f + end * 0.46f), 0.10f, Dark, 12);
        }
        model.Box(At(0f, 4.16f, -3.87f), new Vector3(1.45f, 0.14f, 1.90f), Grey.Darkened(0.1f));
        foreach (float at in new[] { -3.40f, -4.34f })
        {
            model.Cylinder(At(0f, 4.2f, at), At(0f, 4.25f, at), 0.42f, Dark, 20);
            for (int i = 0; i < 4; i++)
            {
                var way = Vector3.Right.Rotated(Vector3.Up, Mathf.Pi * i / 4f) * 0.40f;
                model.Bar(At(0f, 4.26f, at) - way, At(0f, 4.26f, at) + way, 0.02f, Grey);
            }
        }
        model.Box(At(0f, 4.13f, -0.85f), new Vector3(0.9f, 0.05f, 2.85f), Roof.Lightened(0.06f));
        model.Cylinder(At(0.3f, RoofTop, 5.3f), At(0.3f, RoofTop + 0.22f, 5.3f), 0.025f, Dark, 8);
    }

    /// <summary>Doors, louvres and the shutters of the radiators, which are painted like the wall behind them.</summary>
    private static void AddHoodSide(ModelBuilder model, int side)
    {
        var wall = SideWall(side, HoodWidth);
        float X(float along) => side * along;
        foreach (float seam in new[] { 1.60f, 1.05f, 0.59f, 0.13f, -0.39f, -0.86f, -1.35f, -1.84f, -2.32f, -5.38f, 5.30f })
            model.Box(wall * new Transform3D(Basis.Identity, new Vector3(X(seam), (FrameTop + WallTop) / 2f, 0.002f)), new Vector3(0.014f, WallTop - FrameTop - 0.12f, 0.014f), Dark);
        foreach (float at in new[] { 0.82f, -0.62f, -1.10f, -1.60f, -2.08f, -2.60f, 5.62f, -5.12f, -5.66f, 4.54f })
            ShunterParts.AddLouvre(model, wall, X(at), 3.22f, at == 4.54f ? 0.20f : 0.28f, 0.46f, Red.Darkened(0.35f));
        // Tall ones beside the cab.
        foreach (float at in new[] { 1.86f, 1.33f })
            ShunterParts.AddLouvre(model, wall, X(at), 2.75f, 0.30f, 1.45f, Red.Darkened(0.45f));
        const float low = 2.36f, high = 3.51f;
        foreach (float at in new[] { -3.44f, -4.33f })
        {
            model.Box(wall * new Transform3D(Basis.Identity, new Vector3(X(at), (low + high) / 2f, 0.01f)), new Vector3(0.90f, high - low + 0.04f, 0.04f), Red.Darkened(0.4f));
            const int slats = 9;
            for (int i = 0; i < slats; i++)
            {
                float height = low + (high - low) * (i + 0.5f) / slats;
                model.Box(wall * new Transform3D(Basis.Identity, new Vector3(X(at), height, 0.035f)), new Vector3(0.84f, (high - low) / slats * 0.82f, 0.03f), height < YellowTo ? Yellow : Red);
            }
        }
    }

    private static void AddCab(ModelBuilder model)
    {
        foreach (int side in new[] { -1, 1 })
        {
            float bottom = CabWidth(FrameTop), top = CabWidth(Eave);
            model.Face(At(side * bottom, FrameTop, CabBack), At(side * bottom, FrameTop, CabFront), At(side * top, Eave, CabFront), At(side * top, Eave, CabBack), At(side, 0f, 0f), Red);
            foreach (var (at, end) in new[] { (CabFront, 1), (CabBack, -1) })
            {
                // Beside the hood, and up to the slope of the roof.
                model.Face(At(side * HoodWidth, FrameTop, at), At(side * bottom, FrameTop, at), At(side * top, Eave, at), At(side * HoodWidth, Eave, at), At(0f, 0f, end), Red);
                model.Face(At(side * HoodWidth, Eave, at), At(side * top, Eave, at), At(side * Gutter.X, Gutter.Y - 0.02f, at), At(side * Gutter.X, Eave, at), At(0f, 0f, end), Red);
                AddPane(model, EndWall(end, end * at), side * end * -1f * 1.20f, 3.10f, 0.36f, 0.78f);
            }
            // The roof slopes down from the hood and stands out over the windows.
            Vector2 edge = new(1.56f, 3.55f), start = new(Gutter.X - 0.02f, Gutter.Y + 0.02f);
            float from = CabBack - 0.08f, to = CabFront + 0.08f;
            Vector3 On(Vector2 p, float along, float down = 0f) => At(side * p.X, p.Y - down, along);
            model.Face(On(start, from), On(start, to), On(edge, to), On(edge, from), At(side * 0.5f, 1f, 0f), Roof);
            model.Face(On(start, from, 0.05f), On(start, to, 0.05f), On(edge, to, 0.05f), On(edge, from, 0.05f), At(side * -0.5f, -1f, 0f), Dark);
            model.Face(On(edge, from), On(edge, to), On(edge, to, 0.05f), On(edge, from, 0.05f), At(side, 0f, 0f), Roof.Darkened(0.2f));
            foreach (var (at, end) in new[] { (to, 1), (from, -1) })
                model.Face(On(start, at), On(edge, at), On(edge, at, 0.05f), On(start, at, 0.05f), At(0f, 0f, end), Roof.Darkened(0.2f));

            var wall = SideWall(side, CabWidth(3.1f));
            foreach (var (at, width) in new[] { (3.94f, 0.50f), (3.345f, 0.47f), (2.75f, 0.50f) })
                AddPane(model, wall, side * at, 3.11f, width, 0.76f);
            foreach (float at in new[] { 3.63f, 3.06f })
                model.Box(wall * new Transform3D(Basis.Identity, new Vector3(side * at, 3.11f, 0.04f)), new Vector3(0.03f, 0.84f, 0.08f), Roof);
            // A little awning over the middle window, ribs and the number under them.
            model.Box(wall * new Transform3D(new Basis(Vector3.Right, 0.5f), new Vector3(side * 3.345f, 3.56f, 0.10f)), new Vector3(0.62f, 0.03f, 0.24f), Roof);
            var lower = SideWall(side, CabWidth(2.2f));
            foreach (float height in new[] { 1.86f, 2.04f, 2.22f, 2.40f, 2.56f })
                model.Box(lower * new Transform3D(Basis.Identity, new Vector3(side * 3.345f, height, 0.0f)), new Vector3(1.86f, 0.035f, 0.05f), Red.Darkened(0.12f));
            model.Box(lower * new Transform3D(Basis.Identity, new Vector3(side * 3.345f, 2.13f, 0.015f)), new Vector3(0.88f, 0.23f, 0.05f), White.Darkened(0.1f));
            model.Box(lower * new Transform3D(Basis.Identity, new Vector3(side * 3.345f, 2.13f, 0.02f)), new Vector3(0.84f, 0.19f, 0.05f), Plate);
            model.Box(lower * new Transform3D(Basis.Identity, new Vector3(side * 3.345f, 2.42f, 0.02f)), new Vector3(0.25f, 0.23f, 0.05f), White);
        }
    }

    /// <summary>A window with a thin frame. Without a back, so that one can look out from inside.</summary>
    internal static void AddPane(ModelBuilder model, Transform3D wall, float x, float y, float width, float height)
    {
        model.Slab(wall, Rounded(0.07f, new Vector2(x, y), new Vector2(width + 0.05f, height + 0.05f)), 0f, 0.012f, White.Darkened(0.25f), false);
        model.Slab(wall, Rounded(0.06f, new Vector2(x, y), new Vector2(width, height)), 0f, 0.02f, Glass, false);
    }

    private static void AddEnd(ModelBuilder model, int end)
    {
        var wall = EndWall(end, HoodEnd);
        model.Box(wall * new Transform3D(Basis.Identity, new Vector3(0f, (FrameTop + WallTop) / 2f, 0f)), new Vector3(0.014f, WallTop - FrameTop - 0.1f, 0.02f), Dark);
        ShunterParts.AddLamp(model, wall, end, 0f, 3.80f, 0.13f, false);
        foreach (int side in new[] { -1, 1 })
        {
            ShunterParts.AddLamp(model, wall, end, side * 0.74f, 2.11f, 0.115f, false);
            ShunterParts.AddLamp(model, wall, end, side * 0.74f, 1.85f, 0.115f, true);
        }
        ShunterParts.AddRail(model, Rail, wall * new Vector3(0.12f, 2.98f, 0.06f), wall * new Vector3(0.55f, 2.98f, 0.06f));
        model.Box(wall * new Transform3D(Basis.Identity, new Vector3(-0.62f, 3.48f, 0.01f)), new Vector3(0.28f, 0.25f, 0.02f), White);
        ShunterParts.AddEndGear(model, end, HalfFrame, Length / 2f, 1.045f);
        model.Box(At(0f, 1.50f, end * (HalfFrame + 0.015f)), new Vector3(0.92f, 0.19f, 0.03f), Plate);

        // The plough leans forward and has rusted where the paint has gone.
        var rust = new Color("#6b4a3a");
        foreach (int side in new[] { -1, 1 })
        {
            Vector3 Blade(float right, float up, float forward) => At(side * right, up, end * forward);
            model.Face(Blade(0f, 0.80f, 6.05f), Blade(1.30f, 0.80f, 5.90f), Blade(1.42f, 0.16f, 6.12f), Blade(0f, 0.16f, 6.38f), At(0f, 0f, end), rust);
            model.Face(Blade(0f, 0.80f, 6.04f), Blade(1.30f, 0.80f, 5.89f), Blade(1.42f, 0.16f, 6.11f), Blade(0f, 0.16f, 6.37f), At(0f, 0f, -end), rust.Darkened(0.3f));
        }
    }

    /// <summary>The frame with walkways, steps at its corners and railings.</summary>
    internal static void AddFrame(ModelBuilder model, Color frame, Color rail, Color tread, Color end_)
    {
        const float half = 1.50f, bottom = 1.20f, steps = 5.55f, inner = 5.30f;
        // Up to the underside of the walkway. Two faces at one height would show through each other in turns.
        model.Box(At(0f, (bottom + FrameTop - 0.04f) / 2f, 0f), new Vector3(2f * half, FrameTop - 0.04f - bottom, 2f * inner), frame);
        model.Box(At(0f, FrameTop - 0.02f, 0f), new Vector3(2f * half + 0.06f, 0.04f, 2f * HalfFrame - 0.01f), frame.Darkened(0.35f));
        model.Box(At(0f, (bottom + FrameTop) / 2f - 0.02f, 0f), new Vector3(2.3f, FrameTop - bottom - 0.04f, 2f * HalfFrame - 0.1f), Dark);
        foreach (int end in new[] { -1, 1 })
        {
            model.Box(At(0f, 1.22f, end * (HalfFrame - 0.18f)), new Vector3(2f * half, 0.82f, 0.36f), end_);
            foreach (int side in new[] { -1, 1 })
            {
                ShunterParts.AddSteps(model, side, end * steps, 0.46f, [0.42f, 0.82f, 1.22f], end_, tread, 1.46f);
                // Around the corner of the platform, with a gap for the steps.
                Vector3 Corner(float right, float up, float along) => At(side * right, up, end * along);
                ShunterParts.AddRail(model, rail, Corner(1.46f, 0.9f, 5.84f), Corner(1.46f, 2.73f, 5.84f), Corner(1.46f, 2.73f, 6.10f), Corner(0.42f, 2.73f, 6.10f), Corner(0.42f, FrameTop, 6.10f));
                ShunterParts.AddRail(model, rail, Corner(1.46f, FrameTop, 6.10f), Corner(1.46f, 2.73f, 6.10f));
                ShunterParts.AddRail(model, rail, Corner(1.46f, 2.16f, 5.84f), Corner(1.46f, 2.16f, 6.10f), Corner(0.42f, 2.16f, 6.10f));
            }
        }
        foreach (int side in new[] { -1, 1 })
        {
            var wall = SideWall(side, half);
            void Fence(float from, float to, int posts)
            {
                ShunterParts.AddRail(model, rail, At(side * 1.46f, 1.0f, from), At(side * 1.46f, 2.73f, from), At(side * 1.46f, 2.73f, to), At(side * 1.46f, FrameTop, to));
                ShunterParts.AddRail(model, rail, At(side * 1.46f, 2.16f, from), At(side * 1.46f, 2.16f, to));
                for (int i = 1; i < posts; i++)
                    ShunterParts.AddRail(model, rail, At(side * 1.46f, FrameTop, Mathf.Lerp(from, to, (float)i / posts)), At(side * 1.46f, 2.73f, Mathf.Lerp(from, to, (float)i / posts)));
            }
            Fence(-5.26f, CabBack - 0.12f, 8);
            Fence(5.26f, CabFront + 0.12f, 1);
            // Pressed ribs, with the jacking points between them.
            foreach (float at in new[] { -4.35f, -2.05f, 0f, 2.05f, 4.35f })
                foreach (float height in new[] { 1.29f, 1.40f, 1.51f })
                    model.Box(wall * new Transform3D(Basis.Identity, new Vector3(at, height, 0.0f)), new Vector3(1.20f, 0.03f, 0.03f), frame.Darkened(0.18f));
            foreach (int end in new[] { -1, 1 })
                model.Cylinder(wall * new Vector3(end * 3.35f, 1.41f, -0.05f), wall * new Vector3(end * 3.35f, 1.41f, 0.07f), 0.11f, frame.Darkened(0.12f), 14);
        }
    }

    internal static void AddTank(ModelBuilder model, Color color)
    {
        foreach (int side in new[] { -1, 1 })
        {
            // Its lower half slopes inwards.
            Vector3 Point(float right, float up, float along) => At(side * right, up, along);
            const float long_ = 0.98f;
            model.Face(Point(1.36f, 1.03f, -long_), Point(1.36f, 1.03f, long_), Point(1.36f, 0.45f, long_), Point(1.36f, 0.45f, -long_), At(side, 0f, 0f), color);
            model.Face(Point(1.36f, 0.45f, -long_), Point(1.36f, 0.45f, long_), Point(1.10f, 0.27f, long_), Point(1.10f, 0.27f, -long_), At(side, -1f, 0f), color.Darkened(0.2f));
            model.Face(Point(1.36f, 1.03f, -long_), Point(1.36f, 1.03f, long_), Point(0f, 1.10f, long_), Point(0f, 1.10f, -long_), Vector3.Up, color.Darkened(0.1f));
            foreach (int end in new[] { -1, 1 })
            {
                model.Face(Point(0f, 1.03f, end * long_), Point(1.36f, 1.03f, end * long_), Point(1.36f, 0.45f, end * long_), Point(0f, 0.45f, end * long_), At(0f, 0f, end), color.Darkened(0.1f));
                model.Face(Point(0f, 0.45f, end * long_), Point(1.36f, 0.45f, end * long_), Point(1.10f, 0.27f, end * long_), Point(0f, 0.27f, end * long_), At(0f, 0f, end), color.Darkened(0.1f));
                model.Cylinder(Point(1.36f, 0.58f, end * 0.66f), Point(1.39f, 0.58f, end * 0.66f), 0.07f, color.Darkened(0.3f), 12);
            }
        }
        model.Box(At(0f, 1.12f, 0f), new Vector3(2.2f, 0.16f, 2.6f), Dark);
    }

    private void AddText()
    {
        var narrow = Lettering(new Vector2(0.86f, 0f), 0.6f);
        Color left = new("#1d2f63"), right = new("#1f86c8");
        foreach (int side in new[] { -1, 1 })
        {
            var lower = SideWall(side, CabWidth(2.2f));
            float turn = Aside(side);
            AddLabel("742 107-6", lower * new Vector3(side * 3.345f, 2.13f, 0.052f), turn, 0.17f, White, narrow);
            AddCargoLogo(lower * new Vector3(side * 3.345f, 2.42f, 0.052f), turn, 0.19f, left, right);
            AddLabel("SOKV OSTRAVA", lower * new Vector3(side * 3.345f + 0.35f, 1.74f, 0.03f), turn, 0.06f, White, narrow);
            AddLabel("CZ-ČDC 92 54 2 742 107-6", SideWall(side, 1.50f) * new Vector3(side * 1.05f, 1.56f, 0.025f), turn, 0.12f, White, narrow);
        }
        foreach (int end in new[] { -1, 1 })
        {
            AddLabel("742 107-6", At(0f, 1.50f, end * (HalfFrame + 0.035f)), Ahead(end), 0.16f, White, narrow);
            AddCargoLogo(EndWall(end, HoodEnd) * new Vector3(-0.62f, 3.48f, 0.025f), Ahead(end), 0.22f, left, right);
        }
    }
}
