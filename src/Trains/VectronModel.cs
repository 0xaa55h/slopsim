using System;
using System.Linq;
using Godot;
using Slopsim.Tracks;
using static Slopsim.ModelBuilder;

namespace Slopsim.Trains;

public enum VectronLivery
{
    /// <summary>White with blue stripes and a big logo, as on 384 004.</summary>
    CeskeDrahy,
    /// <summary>Dark blue, white and light blue with the skylines of four cities, as on 193 294.</summary>
    Cities,
    /// <summary>All red, as on 5 170 021 of DB Schenker Rail Polska.</summary>
    DbSchenker,
}

/// <summary>
/// Siemens Vectron MS for 230 km/h, class 384 of České dráhy. Heights are above the rail top. From the
/// maker's data sheet: 18.98 m over buffers, 3.012 m wide over the handrails, 4.248 m high with pantographs
/// down, pivots 9.5 m and bogie axles 3 m apart, wheels of 1.25 m. The rest is measured on photographs: the
/// side on 384 022, the end on 384 023, with the pivots and the buffers as the scale.
/// </summary>
public partial class VectronModel : VehicleModel
{
    public const float Length = 18.98f;
    public const float PivotSpacing = 9.5f;
    private const float AxleSpacing = 3f;
    private const float WheelRadius = 0.625f;
    private const float WheelCentre = 0.75f;

    private const float FrameBottom = 0.99f;
    private const float FrameTop = 1.41f;
    internal const float WallTop = 3.30f;
    private const float RoofTop = 3.80f;
    private const float DeckTop = 3.70f;
    // Between the cabs, where the roof is grey and lower.
    private const float RoomEnd = 6.05f;
    // From here on the cab gets narrower.
    private const float CabSeam = 8.12f;
    private const float CornerDepth = 0.22f;
    private const float Bow = 0.04f;

    // The blue mask on the end reaches up to here, the windscreen begins above it.
    private const float MaskTop = 2.33f;
    private const float GlassBottom = 2.50f;
    private const float GlassTop = 3.42f;
    private const float LampSide = 1.02f;

    // White lines run between the blue stripes: the lower edge of the topmost, their spacing and height.
    private const float FirstLine = 2.955f;
    private const float LinePitch = 0.1415f;
    private const float LineHeight = 0.047f;

    // Where the blue stripes begin, from the middle to the right of someone looking at the side, from the
    // topmost down. Each begins further left at its lower edge.
    private static readonly float[] StripeTips = [0.93f, 1.21f, -0.32f, 1.40f, -0.08f, 0.48f, -1.68f, -0.04f, -0.76f, 0.18f, -1.23f, -0.29f];
    // Where the white lines end on the cab.
    private static readonly float[] LineEnds = [8.35f, 8.45f, 8.54f, 8.61f, 8.68f, 8.77f, 8.87f, 8.86f, 8.84f, 8.82f, 8.80f];

    // The edge between blue and the white around the windscreen, as (metres from the middle, height).
    private static readonly Vector2[] BlueTop =
    [
        new(CabSeam, 3.36f), new(8.30f, 3.33f), new(8.45f, 3.25f), new(8.55f, 3.14f), new(8.65f, 3.00f), new(8.75f, 2.84f),
        new(8.85f, 2.69f), new(8.95f, 2.53f), new(9.04f, 2.39f), new(9.08f, MaskTop),
    ];
    // Under the blue band on the white end.
    private static readonly Vector2[] BlueBottom =
    [
        new(CabSeam, 3.04f), new(8.20f, 3.03f), new(8.30f, 2.97f), new(8.40f, 2.87f), new(8.50f, 2.73f), new(8.60f, 2.55f),
        new(8.70f, 2.36f), new(8.80f, 2.22f), new(8.90f, 2.10f), new(8.94f, 2.06f),
    ];

    /// <summary>The outline of the body at a height: half width of the wall, half length, half width
    /// where the corner begins, and half width of the flat of the end.</summary>
    private readonly record struct Level(float Height, float Width, float Length, float Corner, float Flat);

    private static readonly Level[] Shape =
    [
        new(FrameBottom, 1.465f, 8.96f, 1.27f, 1.06f), new(FrameTop, 1.47f, 8.96f, 1.28f, 1.06f), new(1.55f, 1.47f, 8.99f, 1.29f, 1.06f),
        new(1.81f, 1.47f, 9.04f, 1.31f, 1.06f), new(2.11f, 1.47f, 9.08f, 1.32f, 1.07f), new(2.36f, 1.47f, 9.08f, 1.32f, 1.07f),
        new(GlassBottom, 1.47f, 9.03f, 1.31f, 1.07f), new(2.71f, 1.47f, 8.96f, 1.29f, 1.07f), new(2.86f, 1.47f, 8.90f, 1.28f, 1.07f),
        new(3.16f, 1.47f, 8.78f, 1.25f, 1.07f), new(WallTop, 1.455f, 8.70f, 1.22f, 1.07f), new(GlassTop, 1.42f, 8.63f, 1.18f, 1.06f),
        new(3.55f, 1.31f, 8.54f, 1.11f, 0.98f), new(3.65f, 1.20f, 8.44f, 1.03f, 0.92f), new(3.75f, 1.05f, 8.28f, 0.92f, 0.81f),
        new(RoofTop, 0.88f, 8.10f, 0.80f, 0.70f),
    ];

    // The same edges on 193 294, whose bands come down to the lamp: the top of the white one and of the light blue one.
    private static readonly Vector2[] CityWhiteTop =
    [
        new(7.35f, 3.125f), new(7.62f, 3.115f), new(7.82f, 3.085f), new(7.98f, 3.00f), new(CabSeam, 2.86f), new(8.21f, 2.73f), new(8.32f, 2.56f),
        new(8.44f, 2.41f), new(8.555f, 2.29f), new(8.67f, 2.19f), new(8.76f, 2.13f), new(8.90f, 2.08f),
    ];
    private static readonly Vector2[] CityBlueTop =
    [
        new(7.30f, 2.43f), new(7.52f, 2.42f), new(7.69f, 2.39f), new(7.95f, 2.315f), new(CabSeam, 2.18f), new(8.21f, 2.085f), new(8.32f, 1.925f),
        new(8.44f, 1.78f), new(8.555f, 1.685f), new(8.67f, 1.605f), new(8.82f, 1.55f),
    ];
    // On the cab their paint also covers the top of the frame.
    private const float CabBottom = 1.28f;

    private static readonly Color White = new("#e4e6e9");
    private static readonly Color Blue = new("#2a3f7d");
    private static readonly Color Black = new(0.09f, 0.09f, 0.10f);
    private static readonly Color Frame = new(0.27f, 0.27f, 0.27f);
    private static readonly Color Underframe = new(0.20f, 0.20f, 0.20f);
    private static readonly Color Roof = new(0.25f, 0.27f, 0.30f);
    private static readonly Color Steel = new(0.46f, 0.46f, 0.46f);
    private static readonly Color Bright = new(0.66f, 0.68f, 0.70f);
    private static readonly Color Rail = new(0.78f, 0.79f, 0.81f);
    private static readonly Color Glass = new(0.20f, 0.28f, 0.32f);
    private static readonly Color Yellow = new(0.95f, 0.68f, 0.10f);
    private static readonly Color Red = new(0.80f, 0.08f, 0.09f);
    private static readonly Color Copper = new(0.60f, 0.38f, 0.27f);
    private static readonly Color Insulator = new(0.36f, 0.36f, 0.37f);
    private static readonly Color Lit = new(1f, 0.97f, 0.85f);
    private static readonly Color TailLit = new(0.95f, 0.10f, 0.08f);
    private static readonly Color Unlit = new(0.55f, 0.57f, 0.58f);
    private static readonly Color TailUnlit = new(0.38f, 0.16f, 0.15f);

    private static readonly Color CityDark = new("#2b3a66");
    private static readonly Color CityLight = new("#3f86c8");
    private static readonly Color CityWhite = new("#dbe1e2");
    private static readonly Color CitySign = new("#1a9ae3");
    private static readonly Color DbRed = new("#d0260d");

    /// <summary>
    /// The colours of a livery. Where two are given, the first is for the half of the side with the stripes.
    /// Bands are painted over the shell for a side of the locomotive.
    /// </summary>
    private sealed record Paint(Color Shell, Color Mask, (Color, Color) Gap, (Color, Color) RoomEdge, (Color, Color) DoorRail, Color WindscreenRail,
        Action<ModelBuilder, int> AddBands, Action<VectronModel> AddLettering)
    {
        /// <summary>What the bottom of the cab has over the frame, if anything.</summary>
        public Color? Skirt { get; init; }
    }

    // In the order of the liveries.
    private static readonly Paint[] Paints =
    [
        new(White, Blue, (Blue.Darkened(0.5f), White.Darkened(0.35f)), (White, White.Darkened(0.2f)), (Steel.Darkened(0.35f), Steel), White.Darkened(0.05f),
            AddStripes, m => m.AddStripedLettering()),
        new(CityDark, CityDark, (CityDark.Darkened(0.3f), CityDark.Darkened(0.3f)), (CityWhite.Darkened(0.2f), CityWhite.Darkened(0.2f)), (Rail, Rail),
            CityDark.Lightened(0.08f), AddCityBands, m => m.AddCityLettering()) { Skirt = CityLight },
        new(DbRed, DbRed, (DbRed.Darkened(0.5f), DbRed.Darkened(0.5f)), (DbRed.Darkened(0.12f), DbRed.Darkened(0.12f)), (Rail, Rail), Rail,
            (_, _) => { }, m => m.AddDbLettering()) { Skirt = DbRed },
    ];

    private static readonly Mesh?[] BodyMeshes = new Mesh?[Paints.Length];
    private static Mesh? _bogieMesh, _loweredMesh, _raisedMesh;

    private readonly MeshInstance3D _rearPantograph = new() { Name = "RearPantograph" };

    public VectronModel(VectronLivery livery)
    {
        var paint = Paints[(int)livery];
        Assemble(BodyMeshes[(int)livery] ??= BuildBody(paint), _bogieMesh ??= BuildBogie());
        Body.AddChild(_rearPantograph);
        paint.AddLettering(this);
    }

    // Godot needs one without parameters.
    public VectronModel() : this(VectronLivery.CeskeDrahy)
    {
    }

    protected override CabShape? Cab => CabShape.Vectron;

    public override void Stand(Stance stance, bool underWire)
    {
        base.Stand(stance, underWire);
        _rearPantograph.Mesh = underWire ? _raisedMesh ??= BuildRearPantograph(true) : _loweredMesh ??= BuildRearPantograph(false);
    }

    private static Mesh BuildRearPantograph(bool raised)
    {
        var model = new ModelBuilder();
        AddPantograph(model, -OuterHinge, -1, raised);
        return model.Build();
    }

    private static Level LevelAt(float height)
    {
        for (int i = 0; i + 1 < Shape.Length; i++)
        {
            var (low, high) = (Shape[i], Shape[i + 1]);
            if (height > high.Height)
                continue;
            float t = Mathf.Max(0f, (height - low.Height) / (high.Height - low.Height));
            return new(height, Mathf.Lerp(low.Width, high.Width, t), Mathf.Lerp(low.Length, high.Length, t),
                Mathf.Lerp(low.Corner, high.Corner, t), Mathf.Lerp(low.Flat, high.Flat, t));
        }
        return Shape[^1];
    }

    /// <summary>For the inside of the cab.</summary>
    internal static (float Width, float Length) ShapeAt(float height)
    {
        var level = LevelAt(height);
        return (level.Width, level.Length);
    }

    // A place around a quarter of the body is one number: metres along the wall up to the seam of the cab,
    // then one unit each for the narrowing wall, for the corner, and for the end up to its middle.
    private const float Narrowing = CabSeam, Corner = CabSeam + 1f, Flat = CabSeam + 2f, Middle = CabSeam + 3f;
    private static readonly float[] Knots =
        [0f, Narrowing, Narrowing + 0.33f, Narrowing + 0.67f, Corner, Corner + 0.25f, Corner + 0.5f, Corner + 0.75f, Flat, Flat + 0.33f, Flat + 0.67f, Middle];

    /// <summary>Where the wall begins to narrow; the seam of the cab leans back near the roof.</summary>
    private static float SeamAt(float height) => CabSeam - 0.28f * Mathf.Max(0f, height - 3.36f);

    private static float DepthAt(Level level) => Mathf.Min(CornerDepth, (level.Length - SeamAt(level.Height)) / 2f);

    private static Vector3 Shell(int side, int end, float height, float around, float proud = 0f)
    {
        var level = LevelAt(height);
        float seam = SeamAt(height), depth = DepthAt(level);
        if (around <= Narrowing)
            return At(side * (level.Width + proud), height, end * around * seam / Narrowing);
        if (around <= Corner)
        {
            float t = around - Narrowing;
            return At(side * (level.Width - (level.Width - level.Corner) * Mathf.Pow(t, 1.6f) + proud), height, end * Mathf.Lerp(seam, level.Length - depth, t));
        }
        if (around <= Flat)
        {
            var (sin, cos) = Mathf.SinCos((around - Corner) * Mathf.Pi / 2f);
            return At(side * (level.Flat + (level.Corner - level.Flat + proud) * cos), height, end * (level.Length - depth + (depth - Bow + proud) * sin));
        }
        float across = Middle - around;
        return At(side * level.Flat * across, height, end * (level.Length - Bow * across * across + proud));
    }

    /// <summary>The place at a distance from the middle of the locomotive.</summary>
    private static float Along(float height, float along)
    {
        var level = LevelAt(height);
        float seam = SeamAt(height), depth = DepthAt(level), corner = level.Length - depth;
        return along <= seam ? along * Narrowing / seam
            : along <= corner ? Narrowing + (along - seam) / (corner - seam)
            : Corner + Mathf.Asin(Mathf.Min(1f, (along - corner) / (depth - Bow))) * 2f / Mathf.Pi;
    }

    /// <summary>The place at a distance from the middle of the end.</summary>
    private static float Across(float height, float across)
    {
        var level = LevelAt(height);
        return across <= level.Flat ? Middle - across / level.Flat
            : Corner + Mathf.Acos(Mathf.Min(1f, (across - level.Flat) / (level.Corner - level.Flat))) * 2f / Mathf.Pi;
    }

    /// <summary>
    /// Paints a quarter of the body between two heights, at each from one place around it to another. The step is
    /// how high its rows are: a slanted edge that crosses a bend needs low ones, or it cuts below the surface.
    /// </summary>
    private static void Fill(ModelBuilder model, int side, int end, float bottom, float top, Func<float, (float From, float To)> range, Color color,
        float proud, float step = 0.02f)
    {
        var heights = Shape.Select(l => l.Height).Where(h => h > bottom && h < top).ToList();
        int pieces = Mathf.Max(1, Mathf.CeilToInt((top - bottom) / step));
        for (int i = 0; i <= pieces; i++)
            heights.Add(Mathf.Lerp(bottom, top, (float)i / pieces));
        heights.Sort();
        for (int i = 0; i + 1 < heights.Count; i++)
        {
            var (low, high) = (heights[i], heights[i + 1]);
            if (high - low < 0.00001f)
                continue;
            var (lowRange, highRange) = (range(low), range(high));
            for (int k = 0; k + 1 < Knots.Length; k++)
            {
                float a = Mathf.Clamp(Knots[k], lowRange.From, Mathf.Max(lowRange.From, lowRange.To)), b = Mathf.Clamp(Knots[k + 1], lowRange.From, Mathf.Max(lowRange.From, lowRange.To));
                float c = Mathf.Clamp(Knots[k + 1], highRange.From, Mathf.Max(highRange.From, highRange.To)), d = Mathf.Clamp(Knots[k], highRange.From, Mathf.Max(highRange.From, highRange.To));
                if (b - a < 0.0005f && c - d < 0.0005f)
                    continue;
                float middle = (a + b + c + d) / 4f, level = (low + high) / 2f;
                model.Face(Shell(side, end, low, a, proud), Shell(side, end, low, b, proud), Shell(side, end, high, c, proud), Shell(side, end, high, d, proud),
                    Shell(side, end, level, middle, 1f) - Shell(side, end, level, middle), color);
            }
        }
    }

    private static Vector3 OnEnd(int end, float right, float height, float proud = 0f) =>
        Shell(right < 0f ? -1 : 1, end, height, Across(height, Mathf.Abs(right)), proud);

    /// <summary>A patch on an end between four corners (metres right, height), in order around its edge from the lower left one.</summary>
    private static void PatchEnd(ModelBuilder model, int end, Vector2 a, Vector2 b, Vector2 c, Vector2 d, Color color, float proud, int pieces = 4)
    {
        // Upright strips, as the end is bowed; cut where it bends, as it leans back.
        for (int i = 0; i < pieces; i++)
        {
            var (low, nextLow) = (a.Lerp(b, (float)i / pieces), a.Lerp(b, (i + 1f) / pieces));
            var (high, nextHigh) = (d.Lerp(c, (float)i / pieces), d.Lerp(c, (i + 1f) / pieces));
            int rows = Mathf.Max(1, Mathf.CeilToInt((high.Y - low.Y) / 0.12f));
            for (int j = 0; j < rows; j++)
            {
                float from = (float)j / rows, to = (j + 1f) / rows;
                Vector3 Point(Vector2 p) => OnEnd(end, p.X, p.Y, proud);
                model.Face(Point(low.Lerp(high, from)), Point(nextLow.Lerp(nextHigh, from)), Point(nextLow.Lerp(nextHigh, to)), Point(low.Lerp(high, to)),
                    At(0f, 0.3f, end), color);
            }
        }
    }

    private static void PanelOnEnd(ModelBuilder model, int end, float left, float right, float bottom, float top, Color color, float proud) =>
        PatchEnd(model, end, new(left, bottom), new(right, bottom), new(right, top), new(left, top), color, proud);

    /// <summary>The side as someone standing beside it sees it: X to their right, Y up and Z towards them.</summary>
    private static Transform3D Wall(int side) =>
        new(new Basis(At(0f, 0f, side), Vector3.Up, At(side, 0f, 0f)), At(side * LevelAt(2f).Width, 0f, 0f));

    private static Mesh BuildBody(Paint paint)
    {
        var model = new ModelBuilder();
        foreach (int side in new[] { -1, 1 })
            foreach (int end in new[] { -1, 1 })
            {
                Fill(model, side, end, FrameBottom, FrameTop, _ => (0f, Middle), Frame, 0f, 1f);
                Fill(model, side, end, FrameTop, WallTop, _ => (0f, Middle), paint.Shell, 0f, 1f);
                Fill(model, side, end, WallTop, RoofTop, _ => (RoomEnd, Middle), paint.Shell, 0f, 1f);
                if (paint.Skirt is { } skirt)
                    Fill(model, side, end, CabBottom, FrameTop, _ => (Narrowing, Middle), skirt, 0.004f, 1f);
                // The top of the roof over the cab, and its back wall above the lower roof behind it.
                for (int k = 0; k + 1 < Knots.Length; k++)
                {
                    Vector3 near = Shell(side, end, RoofTop, Mathf.Max(RoomEnd, Knots[k])), far = Shell(side, end, RoofTop, Knots[k + 1]);
                    model.Face(near with { X = 0f }, near, far, far with { X = 0f }, Vector3.Up, paint.Shell);
                }
                foreach (var (low, high) in Shape.Zip(Shape.Skip(1)).Where(p => p.First.Height >= WallTop))
                    model.Face(At(0f, low.Height, end * RoomEnd), At(side * low.Width, low.Height, end * RoomEnd),
                        At(side * high.Width, high.Height, end * RoomEnd), At(0f, high.Height, end * RoomEnd), At(0f, 0f, -end), Black);
            }
        foreach (int side in new[] { -1, 1 })
            AddSide(model, side, paint);
        foreach (int end in new[] { -1, 1 })
            AddEnd(model, end, paint);
        AddRoof(model);
        AddUnderframe(model);
        return model.Build();
    }

    /// <summary>Reads an edge given as points (metres from the middle, height) at a height.</summary>
    private static float EdgeAt(Vector2[] edge, float height)
    {
        for (int i = 0; i + 1 < edge.Length; i++)
            if (height >= edge[i + 1].Y)
                return Mathf.Lerp(edge[i].X, edge[i + 1].X, Mathf.Clamp((edge[i].Y - height) / (edge[i].Y - edge[i + 1].Y), 0f, 1f));
        return edge[^1].X;
    }

    private static void AddStripes(ModelBuilder model, int side)
    {
        const float paint = 0.004f;
        // Seen from beside it the stripes always run to the right: to the front on the right side, to the rear on the left one.
        int striped = side, white = -side;

        // Blue over the whole length under the roof, sweeping down to the mask on both ends.
        Fill(model, side, striped, FirstLine, WallTop, h => (0f, Along(h, EdgeAt(BlueTop, h))), Blue, paint);
        Fill(model, side, white, 3.04f, WallTop, h => (0f, Along(h, EdgeAt(BlueTop, h))), Blue, paint);
        foreach (int end in new[] { striped, white })
            Fill(model, side, end, WallTop, BlueTop[0].Y, h => (RoomEnd, Along(h, EdgeAt(BlueTop, h))), Blue, paint);
        Fill(model, side, white, MaskTop, 3.04f, h => (Along(h, EdgeAt(BlueBottom, h)), Along(h, EdgeAt(BlueTop, h))), Blue, paint);
        Fill(model, side, white, 2.06f, MaskTop, h => (Along(h, EdgeAt(BlueBottom, h)), Across(h, LampSide)), Blue, paint);

        // The space the topmost stripe leaves white under the band.
        Fill(model, side, striped, FirstLine, 3.04f, h => (0f, StripeTips[0] + (h - FirstLine) * 1.6f), White, 2f * paint);
        float EndOfBlue(float height) => height >= MaskTop ? Along(height, EdgeAt(BlueTop, height)) : Across(height, LampSide);
        void Stripe(float bottom, float top, float tip)
        {
            float From(float height) => tip + (height - bottom) * 1.6f;
            // Finer where the slanted tip lies across the middle, which is painted from both sides.
            float step = Mathf.Abs(tip) < 0.16f ? 0.006f : 0.02f;
            Fill(model, side, striped, bottom, top, h => (Mathf.Max(0f, From(h)), EndOfBlue(h)), Blue, paint, step);
            if (tip < 0f)
                Fill(model, side, white, bottom, top, h => (0f, Mathf.Max(0f, -From(h))), Blue, paint, step);
        }
        for (int i = 0; i < LineEnds.Length; i++)
        {
            float line = FirstLine - i * LinePitch, end = LineEnds[i];
            // Beyond the end of the line the cab is all blue; a little higher than the line, to leave no crack.
            Fill(model, side, striped, line - LineHeight - 0.003f, line + 0.003f, h => (Along(h, end - (h - line) * (i < 6 ? 0.8f : 0f)), EndOfBlue(h)), Blue, paint, 0.006f);
            float bottom = line - LinePitch;
            Stripe(Mathf.Max(bottom, FrameTop + 0.03f), line - LineHeight, StripeTips[i + 1]);
        }
    }

    private static void AddCityBands(ModelBuilder model, int side)
    {
        const float paint = 0.004f, step = 0.01f;
        float whiteTop = CityWhiteTop[0].Y, whiteEnd = CityWhiteTop[^1].Y, blueTop = CityBlueTop[0].Y, blueEnd = CityBlueTop[^1].Y;
        float Edge(Vector2[] edge, float height) => Along(height, EdgeAt(edge, height));
        foreach (int end in new[] { -1, 1 })
        {
            Fill(model, side, end, blueTop, whiteTop, h => (0f, Edge(CityWhiteTop, h)), CityWhite, paint, step);
            Fill(model, side, end, whiteEnd, blueTop, h => (Edge(CityBlueTop, h), Edge(CityWhiteTop, h)), CityWhite, paint, step);
            // Behind the lamp.
            Fill(model, side, end, blueEnd, whiteEnd, h => (Edge(CityBlueTop, h), Across(h, LampSide)), CityWhite, paint, step);
            Fill(model, side, end, blueEnd, blueTop, h => (0f, Edge(CityBlueTop, h)), CityLight, paint, step);
            Fill(model, side, end, FrameTop, blueEnd, _ => (0f, Middle), CityLight, paint, 1f);
        }
    }

    private static void AddSide(ModelBuilder model, int side, Paint paint)
    {
        paint.AddBands(model, side);
        foreach (int end in new[] { side, -side })
        {
            bool isStriped = end == side;
            // Seams of the cab, and where the wall of the machine room begins.
            Fill(model, side, end, FrameTop - 0.05f, RoofTop, _ => (Narrowing - 0.015f, Narrowing + 0.015f), Black, 0.007f, 1f);
            Fill(model, side, end, FrameTop, WallTop, _ => (RoomEnd - 0.012f, RoomEnd + 0.012f), isStriped ? paint.RoomEdge.Item1 : paint.RoomEdge.Item2, 0.007f, 1f);
            AddDoor(model, side, end, isStriped, paint);
        }
    }

    private static void AddDoor(ModelBuilder model, int side, int end, bool isStriped, Paint paint)
    {
        var wall = Wall(side);
        // To the right of someone looking at the side.
        int way = side * end;
        void Patch(float along, float height, float width, float tall, float radius, float proud, Color color) =>
            model.Slab(wall, Rounded(radius, new Vector2(way * along, height), new Vector2(width, tall)), 0f, proud, color, hasBack: false);

        const float door = 6.93f, half = 0.33f, bottom = 1.57f, top = 3.24f;
        var gap = isStriped ? paint.Gap.Item1 : paint.Gap.Item2;
        foreach (int edge in new[] { -1, 1 })
            Patch(door + edge * half, (bottom + top) / 2f, 0.016f, top - bottom, 0.004f, 0.009f, gap);
        foreach (float height in new[] { bottom, top })
            Patch(door, height, 2f * half, 0.016f, 0.004f, 0.009f, gap);
        Patch(door, 2.825f, 0.46f, 0.66f, 0.06f, 0.012f, Black);
        Patch(door, 2.825f, 0.40f, 0.60f, 0.04f, 0.016f, Glass);
        // Handle with the bow below it.
        Patch(door - 0.20f, 1.78f, 0.20f, 0.03f, 0.01f, 0.04f, Steel);
        Patch(door + 0.02f, 1.64f, 0.32f, 0.025f, 0.01f, 0.04f, Steel);
        Patch(door + 0.20f, 1.74f, 0.025f, 0.20f, 0.01f, 0.04f, Steel);
        foreach (int edge in new[] { -1, 1 })
        {
            float rail = way * (door + edge * 0.385f);
            model.Bar(wall * new Vector3(rail, 1.12f, 0.025f), wall * new Vector3(rail, 2.90f, 0.025f), 0.034f, isStriped ? paint.DoorRail.Item1 : paint.DoorRail.Item2);
        }
        // The camera that replaces a mirror.
        model.Cylinder(wall * new Vector3(way * 6.28f, 3.08f, -0.02f), wall * new Vector3(way * 6.28f, 3.08f, 0.07f), 0.075f, White.Darkened(0.06f), 14, White);
        Patch(6.28f, 2.97f, 0.10f, 0.12f, 0.01f, 0.03f, White.Darkened(0.06f));

        // Step in the frame, ladder below it.
        Patch(door, 1.23f, 0.34f, 0.19f, 0.03f, 0.008f, Black);
        Patch(door, 1.14f, 0.32f, 0.03f, 0.005f, 0.02f, Bright);
        foreach (float step in new[] { 0.56f, 0.86f })
            model.Box(wall * new Transform3D(Basis.Identity, new Vector3(way * door, step, -0.09f)), new Vector3(0.34f, 0.035f, 0.20f), Steel);
        foreach (int edge in new[] { -1, 1 })
            model.Bar(wall * new Vector3(way * (door + edge * 0.18f), 0.52f, -0.02f), wall * new Vector3(way * (door + edge * 0.18f), 1.08f, -0.02f), 0.035f, Frame);
        // Sockets of the body in the frame.
        foreach (float at in new[] { 2.05f, 7.62f })
        {
            Patch(at, 1.26f, 0.26f, 0.13f, 0.06f, 0.006f, Black);
            model.Cylinder(wall * new Vector3(way * at, 1.26f, 0f), wall * new Vector3(way * at, 1.26f, 0.02f), 0.055f, Bright, 12);
        }

        // The rail on the corner of the end, white, beside the lamp.
        Vector3 Rail(float along, float height) => Shell(side, end, height, Along(height, along), 0.05f);
        model.Bar(Rail(8.75f, 1.50f), Rail(8.86f, 2.32f), 0.035f, White);
        foreach (var (along, height) in new[] { (8.75f, 1.50f), (8.86f, 2.32f) })
            model.Bar(Rail(along, height), Shell(side, end, height, Along(height, along), -0.02f), 0.03f, White);
    }

    private static void AddEnd(ModelBuilder model, int end, Paint paint)
    {
        // The blue mask, a V between the white slats of the grilles, in one lid with a dark joint around it.
        PatchEnd(model, end, new(-LampSide, FrameTop), new(LampSide, FrameTop), new(1.055f, MaskTop), new(-1.055f, MaskTop), paint.Mask, 0.005f, 8);
        PanelOnEnd(model, end, -1.04f, 1.04f, 2.265f, 2.28f, Black, 0.009f);
        foreach (int side in new[] { -1, 1 })
        {
            // Points are given for the right half and mirrored for the left one.
            void Patch(Vector2 a, Vector2 b, Vector2 c, Vector2 d, Color color, float proud)
            {
                if (side > 0)
                    PatchEnd(model, end, a, b, c, d, color, proud);
                else
                    PatchEnd(model, end, new(-b.X, b.Y), new(-a.X, a.Y), new(-d.X, d.Y), new(-c.X, c.Y), color, proud);
            }

            Vector2 innerLow = new(0.14f, FrameTop - 0.03f), outerLow = new(0.955f, FrameTop - 0.03f), innerHigh = new(0.285f, 1.915f), outerHigh = new(1.005f, 1.975f);
            Patch(innerLow, outerLow, outerHigh, innerHigh, Black, 0.009f);
            Patch(new(0.965f, FrameTop - 0.03f), new(0.98f, FrameTop - 0.03f), new(1.045f, 2.28f), new(1.03f, 2.28f), Black, 0.009f);
            foreach (var (from, to) in new[] { (0f, 0.185f), (0.25f, 0.46f), (0.535f, 0.74f), (0.81f, 0.95f) })
                Patch(innerLow.Lerp(innerHigh, from), outerLow.Lerp(outerHigh, from), outerLow.Lerp(outerHigh, to), innerLow.Lerp(innerHigh, to), White, 0.022f);
            foreach (float at in new[] { 0.32f, 0.96f })
                Patch(new(at - 0.022f, 2.19f), new(at + 0.022f, 2.19f), new(at + 0.022f, 2.255f), new(at - 0.022f, 2.255f), White, 0.012f);

            // The lamp wraps around the corner: headlight above, tail light below.
            Fill(model, side, end, 1.49f, 2.10f, h => (Along(h, LevelAt(h).Length - 0.17f), Across(h, h < 2.01f ? LampSide - 0.015f : 1.10f)), Black, 0.012f, 0.09f);
            Fill(model, side, end, 1.54f, 2.04f, h => (Along(h, LevelAt(h).Length - 0.13f), Across(h, h < 1.97f ? LampSide + 0.02f : 1.12f)), Bright, 0.018f, 0.09f);
            foreach (var (height, radius, isTail) in new[] { (1.85f, 0.085f, false), (1.665f, 0.09f, true) })
            {
                bool isLit = isTail == end < 0;
                var colour = isTail ? isLit ? TailLit : TailUnlit : isLit ? Lit : Unlit;
                var centre = OnEnd(end, side * 1.13f, height);
                var outward = At(side * 0.35f, 0f, end).Normalized();
                model.Cylinder(centre - outward * 0.05f, centre + outward * 0.04f, radius, Black, 16, colour, isLit);
            }

            // Two panes in one dark frame.
            PanelOnEnd(model, end, side > 0 ? 0f : -1.055f, side > 0 ? 1.055f : 0f, GlassBottom, GlassTop, Black, 0.006f);
            PanelOnEnd(model, end, side > 0 ? 0.04f : -1.0f, side > 0 ? 1.0f : -0.04f, 2.55f, 3.37f, Glass, 0.012f);
            // Wiper: two arms and an upright blade by the middle.
            foreach (float apart in new[] { 0f, 0.06f })
                model.Bar(OnEnd(end, side * (0.49f + apart), 2.37f, 0.06f), OnEnd(end, side * (0.06f + apart), 2.96f, 0.05f), 0.02f, Black);
            model.Bar(OnEnd(end, side * 0.065f, 2.60f, 0.035f), OnEnd(end, side * 0.065f, 3.28f, 0.035f), 0.022f, Black);
            model.Box(OnEnd(end, side * 0.33f, 2.41f, 0.03f), new Vector3(0.075f, 0.13f, 0.09f), Black);
            // Handrails under the windscreen.
            foreach (var (from, to) in new[] { (0.02f, 0.22f), (0.62f, 1.02f) })
                model.Bar(OnEnd(end, side * from, 2.42f, 0.05f), OnEnd(end, side * to, 2.42f, 0.05f), 0.028f, paint.WindscreenRail);

            // Buffers with wide plates, under steps.
            const float across = 0.875f, height2 = 1.05f;
            model.Box(At(side * across, height2 - 0.02f, end * 9.02f), new Vector3(0.62f, 0.56f, 0.28f), Frame);
            model.Box(At(side * 0.96f, 1.33f, end * 9.12f), new Vector3(0.66f, 0.11f, 0.38f), Frame);
            model.Cylinder(At(side * across, height2, end * 9.10f), At(side * across, height2, end * 9.30f), 0.14f, Underframe);
            model.Cylinder(At(side * across, height2, end * 9.30f), At(side * across, height2, end * 9.45f), 0.10f, Steel);
            model.Slab(new Transform3D(new Basis(At(-end, 0f, 0f), Vector3.Up, At(0f, 0f, end)), At(0f, 0f, 0f)),
                Rounded(0.06f, new Vector2(side * across, height2), new Vector2(0.55f, 0.36f)), 9.43f, 9.49f, Black);

            // Frame beside the coupling, reaching low.
            model.Box(At(side * 1.32f, 0.80f, end * 8.58f), new Vector3(0.10f, 0.42f, 0.86f), Frame);
            model.Box(At(side * 1.24f, 0.72f, end * 7.80f), new Vector3(0.16f, 0.22f, 0.92f), Underframe);
            model.Face(At(side * 1.462f, FrameBottom, end * 7.25f), At(side * 1.462f, FrameBottom, end * 8.15f), At(side * 1.44f, 0.80f, end * 8.15f),
                At(side * 1.44f, 0.80f, end * 7.62f), At(side, 0f, 0f), Frame);
            model.Box(At(side * 1.295f, 0.70f, end * 8.62f), new Vector3(0.14f, 0.18f, 0.60f), Underframe);

            // Snow plough: yellow blades on a grey plate, the outer ones swept back.
            Vector3 Blade(float right, float up) => At(side * right, up, end * (8.78f - Mathf.Max(0f, right - 0.45f) * 0.55f + (0.5f - up) * 0.25f));
            void Plate(float from, float to, float low, float high, float proud, Color color)
            {
                Vector3 shift = At(0f, 0f, end * proud);
                model.Face(Blade(from, low) + shift, Blade(to, low) + shift, Blade(to, high) + shift, Blade(from, high) + shift, At(0f, 0f, end), color);
                model.Face(Blade(from, low), Blade(to, low), Blade(to, high), Blade(from, high), At(0f, 0f, -end), Underframe);
            }
            Plate(0f, 0.45f, 0.30f, 0.56f, 0f, Underframe);
            Plate(0.45f, 1.15f, 0.30f, 0.60f, 0f, Underframe);
            Plate(0f, 0.13f, 0.25f, 0.45f, 0.02f, Yellow);
            Plate(0.50f, 0.93f, 0.24f, 0.50f, 0.02f, Yellow);

            // Brake hoses with their taps.
            foreach (var (at, tap) in new[] { (0.42f, Red), (0.58f, Yellow) })
            {
                model.Bar(At(side * at, 1.08f, 8.90f * end), At(side * at, 1.02f, 9.08f * end), 0.08f, tap);
                model.Bar(At(side * at, 1.02f, 9.06f * end), At(side * (at + 0.02f), 0.62f, 9.12f * end), 0.045f, Black);
                model.Bar(At(side * (at + 0.02f), 0.64f, 9.12f * end), At(side * (at + 0.03f), 0.56f, 9.10f * end), 0.06f, tap);
            }
        }

        // Headlight over the windscreen, behind glass.
        PatchEnd(model, end, new(-0.25f, GlassTop - 0.01f), new(0.25f, GlassTop - 0.01f), new(0.285f, 3.68f), new(-0.285f, 3.68f), Black, 0.007f);
        PatchEnd(model, end, new(-0.225f, 3.45f), new(0.225f, 3.45f), new(0.25f, 3.655f), new(-0.25f, 3.655f), Glass.Darkened(0.25f), 0.011f);
        var lamp = OnEnd(end, 0f, 3.545f);
        var leaning = At(0f, 0.72f, 0.70f * end);
        model.Cylinder(lamp - leaning * 0.03f, lamp + leaning * 0.02f, 0.075f, Black, 16, end > 0 ? Lit : Unlit, end > 0);

        // Coupling.
        model.Box(At(0f, 1.03f, 8.98f * end), new Vector3(1.1f, 0.34f, 0.10f), Underframe);
        model.Box(At(0f, 1.02f, 9.13f * end), new Vector3(0.07f, 0.16f, 0.30f), Underframe.Lightened(0.08f));
        model.Bar(At(0f, 0.97f, 9.20f * end), At(0f, 0.50f, 9.12f * end), 0.06f, Underframe.Lightened(0.08f));
        model.Box(At(0f, 0.72f, 8.75f * end), new Vector3(2.1f, 0.5f, 0.2f), Underframe);
    }

    private static void AddRoof(ModelBuilder model)
    {
        const float eaveWidth = 1.47f, deckWidth = 1.15f, high = 3.78f, highEnd = 1.92f;
        model.Face(At(-deckWidth, DeckTop, -RoomEnd), At(deckWidth, DeckTop, -RoomEnd), At(deckWidth, DeckTop, RoomEnd), At(-deckWidth, DeckTop, RoomEnd), Vector3.Up, Roof);
        // The middle hatch is higher.
        model.Box(At(0f, (DeckTop + high) / 2f, 0f), new Vector3(2f * 1.09f, high - DeckTop, 2f * highEnd), Roof);
        foreach (int side in new[] { -1, 1 })
        {
            var lift = At(side * (DeckTop - WallTop), eaveWidth - deckWidth, 0f).Normalized();
            void Patch(float from, float to, float low, float top, Color color, float proud)
            {
                Vector3 Point(float up, float along) =>
                    At(side * Mathf.Lerp(eaveWidth, deckWidth, up), Mathf.Lerp(WallTop, DeckTop, up), along) + lift * proud;
                model.Face(Point(low, from), Point(low, to), Point(top, to), Point(top, from), lift, color);
            }
            Patch(-RoomEnd, RoomEnd, 0f, 1f, Roof, 0f);
            Patch(-highEnd, highEnd, 0.02f, 1.17f, Roof, 0.03f);
            // Hinges in a dark gutter, joints between the hatches.
            Patch(-RoomEnd, RoomEnd, -0.02f, 0.20f, Black, 0.035f);
            for (int i = -12; i <= 12; i++)
                Patch(i * 0.49f - 0.02f, i * 0.49f + 0.02f, 0.04f, 0.17f, Bright, 0.045f);
            foreach (int end in new[] { -1, 1 })
            {
                Patch(end * highEnd - 0.012f, end * highEnd + 0.012f, 0.02f, 1.10f, Black, 0.04f);
                // Louvres beside the cab.
                foreach (float at in new[] { 3.95f, 5.28f })
                {
                    Patch(end * at - 0.65f, end * at + 0.65f, 0.22f, 0.97f, Roof.Darkened(0.25f), 0.012f);
                    Patch(end * at - 0.60f, end * at + 0.60f, 0.38f, 0.90f, Black, 0.018f);
                    for (int slat = 1; slat < 8; slat++)
                        Patch(end * at - 0.60f, end * at + 0.60f, 0.38f + slat * 0.065f - 0.012f, 0.38f + slat * 0.065f + 0.012f, Roof, 0.024f);
                }
            }
        }

        foreach (int end in new[] { -1, 1 })
        {
            AddPantograph(model, end * InnerHinge, -end, false);
            // The outer one at the rear is a mesh of its own, as it can be raised.
            if (end > 0)
                AddPantograph(model, OuterHinge, 1, false);
            // Aerials on the cab.
            model.Cylinder(At(0f, RoofTop, end * 7.55f), At(0f, RoofTop + 0.09f, end * 7.55f), 0.11f, end > 0 ? Roof : Bright, 14);
            model.Cylinder(At(0.35f, RoofTop, end * 6.40f), At(0.35f, RoofTop + 0.16f, end * 6.40f), 0.035f, Bright, 8);
        }
        // The copper bar that joins them, on insulators.
        model.Bar(At(0.45f, 4.02f, -3.2f), At(0.45f, 4.02f, 3.2f), 0.05f, Copper);
        foreach (float at in new[] { -3.0f, -1.95f, -0.75f, 0.65f, 1.55f, 3.0f })
        {
            float foot = Mathf.Abs(at) < highEnd ? high : DeckTop;
            model.Cylinder(At(0.45f, foot, at), At(0.45f, 4.0f, at), 0.05f, Insulator, 8);
            for (float rib = foot + 0.05f; rib < 3.97f; rib += 0.055f)
                model.Cylinder(At(0.45f, rib, at), At(0.45f, rib + 0.02f, at), 0.08f, Insulator, 8);
        }
        // Main switches and the surge arrester.
        foreach (var (across, at, radius, color) in new[] { (-0.4f, -1.45f, 0.10f, Red), (-0.4f, -1.1f, 0.09f, Insulator), (-0.4f, -0.7f, 0.10f, Insulator) })
        {
            model.Cylinder(At(across, high, at), At(across, 4.08f, at), radius, color, 10);
            model.Box(At(across, 4.10f, at), new Vector3(0.16f, 0.06f, 0.16f), Bright);
        }
        model.Bar(At(-0.4f, 4.10f, -1.45f), At(-0.4f, 4.10f, -0.7f), 0.04f, Copper);
    }

    private const float OuterHinge = 5.15f;
    private const float InnerHinge = 3.70f;

    /// <summary>A pantograph whose knee points forward (1) or back (-1).</summary>
    private static void AddPantograph(ModelBuilder model, float hinge, int way, bool raised)
    {
        // Folded it stays within the locomotive's 4.248 m, raised it touches the wire.
        float headHeight = raised ? TrackView.WireHeight - TrackView.RailTop - 0.03f : 4.21f;
        const float baseHeight = 3.94f, lowerArm = 1.68f, upperArm = 1.95f;
        var foot = At(0f, baseHeight, hinge);
        var knee = At(0f, 4.09f, hinge + way * 1.66f);
        var head = At(0f, headHeight, hinge - way * 0.22f);
        if (raised)
        {
            float rise = headHeight - baseHeight;
            float along = (lowerArm * lowerArm - upperArm * upperArm + rise * rise) / (2f * rise);
            float aside = Mathf.Sqrt(Mathf.Max(0f, lowerArm * lowerArm - along * along));
            knee = At(0f, baseHeight + along, hinge + way * aside);
            head = At(0f, headHeight, hinge);
        }

        float middle = hinge + way * 0.20f;
        foreach (int side in new[] { -1, 1 })
        {
            foreach (float at in new[] { -0.42f, 0.42f })
                model.Cylinder(At(side * 0.52f, DeckTop, middle + at), At(side * 0.52f, 3.88f, middle + at), 0.06f, Insulator, 8);
            model.Bar(At(side * 0.52f, 3.92f, middle - 0.52f), At(side * 0.52f, 3.92f, middle + 0.52f), 0.09f, Red);
            model.Bar(knee + new Vector3(side * 0.06f, 0f, 0f), head + new Vector3(side * 0.34f, -0.05f, 0f), 0.035f, Bright);
        }
        foreach (float at in new[] { -0.42f, -0.2f, 0.42f })
            model.Bar(At(-0.52f, 3.92f, middle + at), At(0.52f, 3.92f, middle + at), 0.07f, Red);
        model.Bar(foot, knee, 0.10f, Red);
        // The rod that keeps the upper arm at its angle.
        model.Bar(foot + At(0f, -0.04f, way * 0.35f), knee + At(0f, -0.10f, way * 0.10f), 0.03f, Bright);
        foreach (float at in new[] { -0.15f, 0.15f })
        {
            var strip = head + At(0f, 0f, at);
            model.Bar(strip + new Vector3(-0.52f, 0f, 0f), strip + new Vector3(0.52f, 0f, 0f), 0.045f, Black);
            foreach (int side in new[] { -1, 1 })
            {
                model.Bar(strip + new Vector3(side * 0.52f, 0f, 0f), strip + new Vector3(side * 0.74f, -0.07f, 0f), 0.03f, Steel);
                model.Bar(strip + new Vector3(side * 0.74f, -0.07f, 0f), strip + new Vector3(side * 0.87f, -0.24f, 0f), 0.03f, Steel);
            }
        }
    }

    private static void AddUnderframe(ModelBuilder model)
    {
        // Closes the body from below.
        model.Box(At(0f, FrameBottom + 0.02f, 0f), new Vector3(2.88f, 0.06f, 2f * CabSeam), Underframe);
        model.Box(At(0f, FrameBottom + 0.02f, 0f), new Vector3(2.4f, 0.06f, 17.8f), Underframe);
        // Transformer, with cabinets, pumps and tanks beside it.
        model.Box(At(0f, 0.64f, 0.05f), new Vector3(2.2f, 0.66f, 1.8f), Underframe);
        foreach (int side in new[] { -1, 1 })
        {
            foreach (int end in new[] { -1, 1 })
            {
                model.Box(At(side * 1.12f, 0.74f, end * 1.50f), new Vector3(0.50f, 0.46f, 0.70f), Frame);
                model.Box(At(side * 1.375f, 0.74f, end * 1.50f), new Vector3(0.02f, 0.38f, 0.60f), Frame.Lightened(0.06f));
                foreach (float at in new[] { -0.17f, 0.17f })
                    model.Box(At(side * 1.39f, 0.72f, end * 1.50f + at), new Vector3(0.01f, 0.08f, 0.08f), Yellow);
                model.Box(At(side * 1.14f, 0.76f, end * 1.02f), new Vector3(0.44f, 0.38f, 0.16f), Underframe.Lightened(0.05f));
                model.Box(At(side * 1.10f, 0.80f, end * 2.15f), new Vector3(0.44f, 0.30f, 0.30f), Frame);
            }
            model.Cylinder(At(side * 1.28f, 0.72f, 0.05f), At(side * 1.28f, 0.72f, 0.55f), 0.17f, Frame, 14);
            model.Bar(At(side * 1.28f, 0.72f, 0.55f), At(side * 1.28f, 0.76f, 0.74f), 0.08f, Bright);
            model.Box(At(side * 1.24f, 0.82f, -0.45f), new Vector3(0.24f, 0.26f, 0.30f), Frame);
            model.Box(At(side * 1.365f, 0.62f, -0.45f), new Vector3(0.02f, 0.14f, 0.18f), White);
        }
    }

    private static Mesh BuildBogie()
    {
        var model = new ModelBuilder();
        foreach (int side in new[] { -1, 1 })
        {
            // The frame dips between the wheels.
            foreach (int end in new[] { -1, 1 })
            {
                model.Box(At(side * 1.06f, 0.88f, end * 1.45f), new Vector3(0.18f, 0.14f, 1.5f), Underframe);
                model.Face(At(side * 1.16f, 0.94f, end * 0.72f), At(side * 1.16f, 0.36f, end * 0.42f), At(side * 1.16f, 0.36f, 0f), At(side * 1.16f, 0.94f, 0f),
                    At(side, 0f, 0f), Frame);
                model.Face(At(side * 0.98f, 0.94f, end * 0.72f), At(side * 0.98f, 0.36f, end * 0.42f), At(side * 1.16f, 0.36f, end * 0.42f), At(side * 1.16f, 0.94f, end * 0.72f),
                    At(0f, 0f, end), Underframe);
            }
            model.Box(At(side * 1.07f, 0.36f, 0f), new Vector3(0.18f, 0.03f, 0.84f), Underframe);
            // Springs carrying the body, and the dampers.
            foreach (float at in new[] { -0.22f, 0.22f })
                for (int coil = 0; coil < 3; coil++)
                    model.Cylinder(At(side * 1.06f, 0.80f + coil * 0.065f, at), At(side * 1.06f, 0.84f + coil * 0.065f, at), 0.17f, Steel, 12);
            model.Cylinder(At(side * 1.26f, 0.40f, -0.50f), At(side * 1.26f, 0.78f, -0.50f), 0.05f, Underframe.Lightened(0.08f), 10);
            model.Cylinder(At(side * 1.26f, 0.78f, -0.50f), At(side * 1.26f, 0.95f, -0.50f), 0.03f, Steel, 8);
            model.Cylinder(At(side * 1.27f, 0.66f, -0.20f), At(side * 1.27f, 0.74f, 0.42f), 0.055f, Underframe.Lightened(0.08f), 10);
            model.Cylinder(At(side * 1.27f, 0.74f, 0.42f), At(side * 1.27f, 0.77f, 0.68f), 0.03f, Bright, 8);
            model.Box(At(side * 1.20f, 0.84f, 0.75f), new Vector3(0.24f, 0.26f, 0.12f), Frame);

            foreach (int axle in new[] { -1, 1 })
            {
                float at = axle * AxleSpacing / 2f;
                model.Cylinder(At(side * (WheelCentre - 0.07f), WheelRadius, at), At(side * (WheelCentre + 0.07f), WheelRadius, at),
                    WheelRadius, Steel, 28);
                // Brake discs on the wheels.
                model.Cylinder(At(side * WheelCentre, WheelRadius, at), At(side * (WheelCentre + 0.085f), WheelRadius, at),
                    WheelRadius - 0.10f, Underframe.Lightened(0.06f), 28);
                model.Cylinder(At(side * (WheelCentre + 0.07f), WheelRadius, at), At(side * 1.05f, WheelRadius, at), 0.14f, Steel);
                // Axle box between two springs.
                model.Box(At(side * 1.08f, 0.60f, at), new Vector3(0.22f, 0.22f, 0.86f), Underframe);
                model.Cylinder(At(side * 1.05f, WheelRadius, at), At(side * 1.25f, WheelRadius, at), 0.16f, Frame, 14, Frame.Lightened(0.06f));
                foreach (float spring in new[] { -0.33f, 0.33f })
                    for (int coil = 0; coil < 3; coil++)
                        model.Cylinder(At(side * 1.10f, 0.71f + coil * 0.05f, at + spring), At(side * 1.10f, 0.74f + coil * 0.05f, at + spring), 0.12f, Steel, 10);
            }
        }
        foreach (int axle in new[] { -1, 1 })
        {
            float at = axle * AxleSpacing / 2f;
            model.Cylinder(At(-WheelCentre, WheelRadius, at), At(WheelCentre, WheelRadius, at), 0.10f, Steel);
            model.Box(At(0f, 0.64f, at - axle * 0.55f), new Vector3(1.2f, 0.58f, 0.75f), Underframe);
        }
        model.Box(At(0f, 0.76f, 0f), new Vector3(2.0f, 0.26f, 0.7f), Underframe);
        return model.Build();
    }

    private void AddStripedLettering()
    {
        // The striped logo is 2.56 m by 1.64 m, drawn with the stripes it crosses by tools/draw_vectron_logo.py.
        var striped = GD.Load<Texture2D>("res://icons/cd_logo_striped.png");
        var narrow = Lettering(new Vector2(0.92f, 0f), 0.6f);
        foreach (int side in new[] { -1, 1 })
        {
            var wall = Wall(side);
            float turn = Aside(side);
            Body.AddChild(new Sprite3D
            {
                Texture = striped, Position = wall * new Vector3(3.91f, 2.25f, 0.012f), Rotation = new Vector3(0f, turn, 0f), PixelSize = 2.56f / striped.GetWidth(),
                // In the same light as the paint around it.
                Shaded = true, DoubleSided = false, TextureFilter = BaseMaterial3D.TextureFilterEnum.LinearWithMipmapsAnisotropic,
            });
            void Write(string text, float x, float y, float height, Color color, Font? font) =>
                AddLabel(text, wall * new Vector3(x, y, 0.015f), turn, height, color, font).HorizontalAlignment = HorizontalAlignment.Left;
            AddCeskeDrahyLogo(wall * new Vector3(-5.50f, 1.87f, 0.015f), turn, 0.93f, Blue);
            Write("České dráhy", -5.08f, 1.84f, 0.36f, Blue, narrow);
            Write("SIEMENS", -1.52f, 1.24f, 0.13f, White, Lettering(Vector2.Right, 1f));
            Write("91 54 7384 004-8 CZ-ČD", -0.70f, 1.24f, 0.15f, White, narrow);
            Write("Vectron", 1.05f, 1.24f, 0.13f, White, null);
        }
        foreach (int end in new[] { -1, 1 })
        {
            // Beside the logo, on the right of someone looking at the end.
            AddCeskeDrahyLogo(At(0f, 2.10f, end * (LevelAt(2.10f).Length + 0.02f)), Ahead(end), 0.44f, White);
            AddLabel("384 004-8", At(-end * 0.63f, 2.14f, end * (LevelAt(2.14f).Length + 0.02f)), Ahead(end), 0.125f, White, narrow);
        }
    }

    /// <summary>Adds a picture in one colour, drawn in white, lit like the paint around it.</summary>
    private void AddPicture(string name, Vector3 position, float turn, float width, Color color)
    {
        var picture = GD.Load<Texture2D>($"res://icons/{name}.svg");
        Body.AddChild(new Sprite3D
        {
            Texture = picture, Position = position, Rotation = new Vector3(0f, turn, 0f), PixelSize = width / picture.GetWidth(), Modulate = color, Shaded = true,
            DoubleSided = false, TextureFilter = BaseMaterial3D.TextureFilterEnum.LinearWithMipmapsAnisotropic,
        });
    }

    private void AddCityLettering()
    {
        var narrow = Lettering(new Vector2(0.92f, 0f), 0.6f);
        foreach (int side in new[] { -1, 1 })
        {
            var wall = Wall(side);
            float turn = Aside(side);
            void Write(string text, float x, float y, float height, Color color, Font? font) =>
                AddLabel(text, wall * new Vector3(x, y, 0.015f), turn, height, color, font).HorizontalAlignment = HorizontalAlignment.Left;
            AddCeskeDrahyLogo(wall * new Vector3(-5.26f, 2.76f, 0.015f), turn, 0.53f, CityDark);
            Write("České dráhy", -4.92f, 2.77f, 0.26f, CitySign, narrow);
            Write("Národní dopravce", -4.92f, 2.55f, 0.10f, CityDark, narrow);
            // Both pictures are traced from the straightened side of 193 294, so they are placed by its measures.
            AddPicture("vectron_slogan", wall * new Vector3(1.55f, 2.775f, 0.012f), turn, 5.5f, CityDark);
            AddPicture("vectron_cities", wall * new Vector3(0.15f, 1.915f, 0.012f), turn, 13.2f, CityDark);
            foreach (var (text, height) in new[] { ("EUROPEAN", 2.075f), ("LOCOMOTIVE", 1.925f), ("LEASING", 1.775f) })
                Write(text, 5.42f, height, 0.115f, CityDark, narrow);
            AddFrameLettering(wall, turn, "91 80 6193 294-6 D-ELOC");
        }
        foreach (int end in new[] { -1, 1 })
        {
            AddCeskeDrahyLogo(At(0f, 2.08f, end * (LevelAt(2.08f).Length + 0.02f)), Ahead(end), 0.36f, White);
            AddLabel("193 294", At(-end * 0.60f, 2.165f, end * (LevelAt(2.165f).Length + 0.02f)), Ahead(end), 0.135f, White, narrow);
        }
    }

    private void AddDbLettering()
    {
        var narrow = Lettering(new Vector2(0.88f, 0f), 0.8f);
        foreach (int side in new[] { -1, 1 })
        {
            var wall = Wall(side);
            float turn = Aside(side);
            void Write(string text, float x, float y, float height) => AddLabel(text, wall * new Vector3(x, y, 0.015f), turn, height, White, narrow);
            AddPicture("db_logo", wall * new Vector3(0f, 2.33f, 0.012f), turn, 0.67f, White);
            Write("91 51", -0.74f, 1.775f, 0.13f);
            Write("5 170 021-7", 0.10f, 1.81f, 0.22f);
            Write("PL-DBSRP", 0f, 1.64f, 0.13f);
            Write("3100", 0f, 1.51f, 0.13f);
            // The number of the cab, beside its door.
            foreach (int end in new[] { -1, 1 })
                Write(end > 0 ? "1" : "2", side * end * 7.55f, 1.70f, 0.13f);
            AddFrameLettering(wall, turn, "91 51 5170 021-7 PL-DBSRP");
        }
        foreach (int end in new[] { -1, 1 })
        {
            void Write(string text, float height) =>
                AddLabel(text, At(0f, height, end * (LevelAt(height).Length + 0.02f)), Ahead(end), 0.13f, White, narrow);
            Write("5 170 021-7", 2.14f);
            Write("3100", 2.00f);
            AddPicture("db_logo", At(0f, 1.74f, end * (LevelAt(1.74f).Length + 0.02f)), Ahead(end), 0.28f, White);
        }
    }

    private void AddFrameLettering(Transform3D wall, float turn, string number)
    {
        void Write(string text, float x, float height, Font? font) =>
            AddLabel(text, wall * new Vector3(x, 1.24f, 0.015f), turn, height, White, font).HorizontalAlignment = HorizontalAlignment.Left;
        Write("SIEMENS", -1.52f, 0.13f, Lettering(Vector2.Right, 1f));
        Write(number, -0.70f, 0.15f, Lettering(new Vector2(0.92f, 0f), 0.6f));
        Write("Vectron", 1.45f, 0.13f, null);
    }
}
