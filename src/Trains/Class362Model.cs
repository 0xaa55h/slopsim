using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Tracks;
using static Slopsim.ModelBuilder;

namespace Slopsim.Trains;

public enum Livery
{
    /// <summary>Blue with a yellow band, as delivered and on 362 078.</summary>
    Original,
    /// <summary>České dráhy corporate livery: light blue between white stripes, dark blue roof and frame, as on 362 057.</summary>
    CeskeDrahy,
    /// <summary>RegioJet yellow with dark grey, as on 362 219.</summary>
    RegioJet,
    /// <summary>Class 163 in green with a cream band, as on 163 048.</summary>
    PershingGreen,
    /// <summary>Class 163 in the corporate livery with red number plates, as on 163 029.</summary>
    PershingCeskeDrahy,
}

/// <summary>
/// Škoda 69E, class 362 "Eso", and class 163 "Peršing", which has the same body. Heights are above the rail top. Published sizes: 16.8 m over
/// buffers, 2.94 m wide, 4.625 m high with pantographs down, bogie pivots 8.3 m and bogie axles
/// 3.2 m apart. The rest is measured on photographs, of which the closest to a side view shows
/// 162 114, whose body is the same.
/// </summary>
public partial class Class362Model : VehicleModel
{
    public const float Length = 16.8f;
    public const float PivotSpacing = 8.3f;
    private const float AxleSpacing = 3.2f;
    private const float WheelRadius = 0.625f;
    private const float WheelCentre = 0.75f;
    private const float RoofTop = 3.80f;
    private const float BodyBottom = 1.20f;
    private const float LampBandTop = 1.58f;
    internal const float Waist = 2.22f;
    internal const float WallTop = 3.38f;
    private const float EndTop = 3.58f;
    // Between the cabs, where the wall is ribbed.
    private const float RoomEnd = 5.53f;
    private const float HatchEnd = 1.92f;

    // Half width and half length of the body by height, measured on a side view with the 8.3 m
    // between the bogie marks as the scale. It is widest at the waist, the ends lean back above
    // and below it, and the roof slopes down over the cabs.
    private static readonly (float Height, float Width, float Length)[] Shape =
    [
        (BodyBottom, 1.43f, 7.65f), (Waist, 1.47f, 7.78f), (WallTop, 1.39f, 7.57f), (EndTop, 1.19f, 7.42f), (RoofTop, 0.97f, 5.80f),
    ];

    private static readonly Color Black = new(0.09f, 0.09f, 0.10f);
    private static readonly Color Underframe = new(0.20f, 0.19f, 0.18f);
    private static readonly Color Steel = new(0.46f, 0.45f, 0.44f);
    private static readonly Color Bright = new(0.66f, 0.68f, 0.70f);
    private static readonly Color Glass = new(0.20f, 0.30f, 0.34f);
    private static readonly Color Yellow = new(0.95f, 0.68f, 0.10f);
    private static readonly Color Plate = new(0.72f, 0.08f, 0.10f);
    private static readonly Color Insulator = new(0.45f, 0.17f, 0.11f);
    private static readonly Color Lit = new(1f, 0.97f, 0.85f);
    private static readonly Color TailLit = new(0.95f, 0.10f, 0.08f);
    private static readonly Color Unlit = new(0.32f, 0.32f, 0.33f);
    private static readonly Color TailUnlit = new(0.30f, 0.09f, 0.08f);

    /// <summary>Stripes of colour from the bottom up, each reaching to its top.</summary>
    private sealed record Bands(params (float Top, Color Color)[] Stripes)
    {
        /// <summary>By the lamps, below the waist, above it, and the bevel of the roof.</summary>
        public Bands(Color lamps, Color low, Color high, Color bevel)
            : this((LampBandTop, lamps), (Waist, low), (WallTop, high), (RoofTop, bevel))
        {
        }

        public Color At(float height)
        {
            foreach (var (top, color) in Stripes)
                if (height < top)
                    return color;
            return Stripes[^1].Color;
        }
    }

    private sealed record Paint(string Number, Bands End, Bands Cab, Bands Room, Color Roof, Color Frame, Color Panel)
    {
        /// <summary>Around the windscreen, and behind the lamps.</summary>
        public Color? Mask { get; init; }
        public Color? LampBand { get; init; }
        /// <summary>A painted frame around each windscreen instead of bare rubber.</summary>
        public Color? WindowFrame { get; init; }
        /// <summary>The number is painted on the ends in this colour, instead of a red plate.</summary>
        public Color? EndNumber { get; init; }
        public Color? Handrail { get; init; }
        /// <summary>Around the louvres on the roof.</summary>
        public Color Hatch { get; init; } = Bright;
        public Action<Class362Model>? AddLettering { get; init; }
    }

    private static readonly Paint[] Paints = [Original(), CeskeDrahy(), RegioJet(), PershingGreen(), CeskeDrahy() with { Number = "163 029-2", EndNumber = null }];

    private static Paint Original()
    {
        Color blue = new(0.10f, 0.49f, 0.80f), yellow = new(0.97f, 0.70f, 0.13f), roof = new(0.70f, 0.72f, 0.73f);
        var side = new Bands(blue, yellow, blue, roof);
        return new Paint("362 078-8", new Bands(blue, yellow, blue, blue), side, side, roof, blue, new(0.19f, 0.14f, 0.12f));
    }

    private static Paint CeskeDrahy()
    {
        // Heights of the stripes measured on a photograph of 362 057.
        const float lowerWhite = 1.72f, endBand = 2.13f, blueTop = 3.28f;
        Color dark = new("#232a58"), light = new("#0085fc"), middle = new("#0062d6"), white = new(0.88f, 0.90f, 0.92f);
        var side = new Bands((lowerWhite, white), (blueTop, light), (WallTop, white), (RoofTop, dark));
        var end = new Bands((lowerWhite, white), (endBand, middle), (WallTop, light), (RoofTop, dark));
        return new Paint("362 057-2", end, side, side, dark, dark, new(0.17f, 0.13f, 0.11f))
        {
            WindowFrame = white, EndNumber = dark, Handrail = white, Hatch = dark.Lightened(0.2f),
            AddLettering = m => m.AddCeskeDrahyLettering(),
        };
    }

    private static Paint RegioJet()
    {
        Color yellow = new(1f, 0.72f, 0.02f), grey = new(0.23f, 0.27f, 0.31f);
        var end = new Bands(yellow, yellow, yellow, yellow);
        return new Paint("362 219-8", end, end, new Bands(yellow, yellow, grey, grey), grey, new(0.20f, 0.23f, 0.26f),
            new(0.30f, 0.35f, 0.39f))
        {
            Mask = grey, LampBand = new(0.55f, 0.57f, 0.58f), AddLettering = m => m.AddRegioJetLettering(),
        };
    }

    private static Paint PershingGreen()
    {
        Color green = new(0.02f, 0.40f, 0.29f), cream = new(0.93f, 0.87f, 0.68f), roof = new(0.68f, 0.69f, 0.67f);
        var side = new Bands(green, cream, green, roof);
        return new Paint("163 048-2", new Bands(green, cream, green, green), side, side, roof, green, new(0.19f, 0.14f, 0.12f))
        {
            WindowFrame = cream, AddLettering = m => m.AddPershingLettering(),
        };
    }

    private static readonly Dictionary<Livery, Mesh> Bodies = new();
    private static readonly Dictionary<(bool Raised, bool Rear), Mesh> Pantographs = new();
    private static Mesh? _bogie;

    private readonly MeshInstance3D _rearPantograph = new() { Name = "RearPantograph" };

    public Class362Model(Livery livery)
    {
        if (!Bodies.TryGetValue(livery, out var body))
            Bodies[livery] = body = BuildBody(Paints[(int)livery]);
        Assemble(body, _bogie ??= BuildBogie());
        Body.AddChild(new MeshInstance3D { Mesh = PantographMesh(false, false) });
        Body.AddChild(_rearPantograph);
        AddText(Paints[(int)livery]);
    }

    // Godot needs one without parameters.
    public Class362Model() : this(Livery.Original)
    {
    }

    protected override CabShape? Cab => CabShape.Class362;

    public override void Stand(Stance stance, bool underWire)
    {
        base.Stand(stance, underWire);
        _rearPantograph.Mesh = PantographMesh(underWire, true);
    }

    private static Mesh PantographMesh(bool raised, bool rear)
    {
        if (!Pantographs.TryGetValue((raised, rear), out var mesh))
            Pantographs[(raised, rear)] = mesh = BuildPantograph(raised, rear ? -1 : 1);
        return mesh;
    }

    internal static (float Width, float Length) ShapeAt(float height)
    {
        for (int i = 0; i + 1 < Shape.Length; i++)
        {
            var (low, high) = (Shape[i], Shape[i + 1]);
            if (height <= high.Height)
            {
                float t = (height - low.Height) / (high.Height - low.Height);
                return (Mathf.Lerp(low.Width, high.Width, t), Mathf.Lerp(low.Length, high.Length, t));
            }
        }
        return (Shape[^1].Width, Shape[^1].Length);
    }

    /// <summary>A patch on the front (end 1) or rear (end -1), following its slope.</summary>
    private static void OnEnd(ModelBuilder model, int end, float left, float right, float bottom, float top, Color color, float proud = 0.01f)
    {
        float low = ShapeAt(bottom).Length + proud, high = ShapeAt(top).Length + proud;
        model.Face(At(left * end, bottom, low * end), At(right * end, bottom, low * end), At(right * end, top, high * end),
            At(left * end, top, high * end), At(0f, 0f, end), color);
    }

    /// <summary>A patch on the right (side 1) or left (side -1), following its slope.</summary>
    private static void OnSide(ModelBuilder model, int side, float from, float to, float bottom, float top, Color color, float proud = 0.01f)
    {
        float low = ShapeAt(bottom).Width + proud, high = ShapeAt(top).Width + proud;
        model.Face(At(low * side, bottom, from), At(low * side, bottom, to), At(high * side, top, to),
            At(high * side, top, from), At(side, 0f, 0f), color);
    }

    private static Mesh BuildBody(Paint paint)
    {
        var model = new ModelBuilder();

        // Shell, split where the shape bends or the colour changes.
        float[] heights = Shape.Select(s => s.Height)
            .Concat(new[] { paint.End, paint.Cab, paint.Room }.SelectMany(b => b.Stripes).Select(s => s.Top)).Distinct().Order().ToArray();
        for (int i = 0; i + 1 < heights.Length; i++)
        {
            var (bottom, top) = (heights[i], heights[i + 1]);
            var (low, lowLength) = ShapeAt(bottom);
            var (high, highLength) = ShapeAt(top);
            foreach (int way in new[] { -1, 1 })
            {
                var outward = At(0f, 0.2f, way);
                model.Face(At(-low, bottom, lowLength * way), At(low, bottom, lowLength * way),
                    At(high, top, highLength * way), At(-high, top, highLength * way), outward,
                    bottom >= EndTop ? paint.Roof : paint.End.At(bottom));
                OnSide(model, way, -RoomEnd, RoomEnd, bottom, top, paint.Room.At(bottom), 0f);
                foreach (int end in new[] { -1, 1 })
                    model.Face(At(low * way, bottom, RoomEnd * end), At(low * way, bottom, lowLength * end),
                        At(high * way, top, highLength * end), At(high * way, top, RoomEnd * end), At(way, 0.2f, 0f), paint.Cab.At(bottom));
            }
        }
        var (roofWidth, roofLength) = ShapeAt(RoofTop);
        model.Face(At(-roofWidth, RoofTop, -roofLength), At(roofWidth, RoofTop, -roofLength),
            At(roofWidth, RoofTop, roofLength), At(-roofWidth, RoofTop, roofLength), Vector3.Up, paint.Roof);

        foreach (int end in new[] { -1, 1 })
            AddEnd(model, end, paint);
        foreach (int side in new[] { -1, 1 })
            AddSide(model, side, paint);
        AddRoof(model, paint);

        // Main frame, a deep band below the body, and the boxes between the bogies.
        model.Box(At(0f, 1.02f, 0f), new Vector3(2.82f, 0.36f, 15.14f), paint.Frame);
        model.Box(At(0f, 0.64f, 0f), new Vector3(2.5f, 0.42f, 2.7f), Underframe);
        model.Box(At(0f, 0.45f, 0f), new Vector3(2.3f, 0.14f, 2.4f), Underframe);
        foreach (int side in new[] { -1, 1 })
            for (int i = 0; i < 9; i++)
                model.Box(At(side * 1.26f, 0.64f, -1.2f + i * 0.3f), new Vector3(0.04f, 0.38f, 0.05f), Black);
        return model.Build();
    }

    private static void AddEnd(ModelBuilder model, int end, Paint paint)
    {
        if (paint.Mask is { } mask)
        {
            OnEnd(model, end, -1.31f, 1.31f, Waist, WallTop, mask, 0.006f);
            OnEnd(model, end, -1.20f, 1.20f, WallTop, 3.50f, mask, 0.006f);
        }
        if (paint.LampBand is { } lampBand)
            OnEnd(model, end, -1.30f, 1.30f, 1.24f, LampBandTop, lampBand, 0.006f);
        // Step along the bottom edge.
        model.Box(At(0f, 1.21f, (ShapeAt(1.21f).Length + 0.05f) * end), new Vector3(2.7f, 0.04f, 0.16f), paint.End.At(BodyBottom));

        foreach (int side in new[] { -1, 1 })
        {
            float Left(float inner, float outer) => side > 0 ? inner : -outer;
            float Right(float inner, float outer) => side > 0 ? outer : -inner;

            // Windscreen in its rubber, with a wiper and a rail below.
            if (paint.WindowFrame is { } frame)
                OnEnd(model, end, Left(0.03f, 1.32f), Right(0.03f, 1.32f), 2.60f, WallTop, frame, 0.012f);
            else
                OnEnd(model, end, Left(0.07f, 1.27f), Right(0.07f, 1.27f), 2.64f, 3.37f, Black, 0.012f);
            OnEnd(model, end, Left(0.11f, 1.23f), Right(0.11f, 1.23f), 2.68f, 3.33f, Glass, 0.02f);
            float glass = ShapeAt(2.68f).Length + 0.05f;
            model.Bar(At(side * 0.72f * end, 2.55f, (glass + 0.03f) * end), At(side * 0.16f * end, 2.80f, (glass - 0.01f) * end), 0.025f, Black);
            model.Bar(At(side * 0.75f * end, 2.56f, (glass + 0.06f) * end), At(side * 1.28f * end, 2.56f, (glass + 0.06f) * end), 0.03f, Black);

            // Inner lamps are headlights, outer ones tail lights.
            float face = ShapeAt(1.41f).Length;
            foreach (var (at, isTail) in new[] { (1.13f, true), (0.84f, false) })
            {
                bool isLit = isTail == end < 0;
                var colour = isTail ? isLit ? TailLit : TailUnlit : isLit ? Lit : Unlit;
                model.Cylinder(At(side * at, 1.41f, (face - 0.05f) * end), At(side * at, 1.41f, (face + 0.05f) * end), 0.135f, Black);
                model.Cylinder(At(side * at, 1.41f, face * end), At(side * at, 1.41f, (face + 0.06f) * end), 0.105f, Black, 12, colour, isLit);
            }
            // Handrail at the corner.
            model.Bar(At(side * 1.38f, 1.42f, (face + 0.10f) * end), At(side * 1.40f, 2.12f, (ShapeAt(2.12f).Length + 0.08f) * end), 0.03f,
                paint.Handrail ?? paint.End.At(LampBandTop));

            // Buffers.
            const float bufferAt = 0.875f;
            model.Cylinder(At(side * bufferAt, 1.06f, 7.55f * end), At(side * bufferAt, 1.06f, 8.1f * end), 0.13f, Underframe);
            model.Cylinder(At(side * bufferAt, 1.06f, 8.1f * end), At(side * bufferAt, 1.06f, 8.34f * end), 0.09f, Steel);
            model.Box(At(side * bufferAt, 1.06f, 8.37f * end), new Vector3(0.64f, 0.40f, 0.06f), Black);

            // Snow plough: a blade with a cut corner on either side of the coupling.
            float blade = 7.74f * end;
            model.Box(At(side * 0.72f, 0.45f, blade), new Vector3(0.94f, 0.44f, 0.06f), Yellow);
            foreach (int face2 in new[] { -1, 1 })
                model.Face(At(side * 1.19f, 0.23f, blade), At(side * 1.19f, 0.67f, blade), At(side * 1.40f, 0.67f, blade), At(side * 1.33f, 0.45f, blade),
                    At(0f, 0f, face2), Yellow);
            model.Bar(At(side * 0.74f, 0.60f, 7.70f * end), At(side * 0.74f, 0.95f, 7.45f * end), 0.14f, Underframe);
            // Brake hoses, red and yellow at the tap.
            foreach (var (at, tap) in new[] { (0.36f, Plate), (0.50f, Yellow) })
            {
                model.Bar(At(side * at, 1.02f, 7.62f * end), At(side * at, 1.0f, 7.78f * end), 0.06f, tap);
                model.Bar(At(side * at, 1.0f, 7.76f * end), At(side * (at + 0.03f), 0.62f, 7.88f * end), 0.045f, Black);
            }
            // Air tank and the steps to the door.
            model.Cylinder(At(side * 0.75f, 0.54f, 6.92f * end), At(side * 1.32f, 0.54f, 6.92f * end), 0.25f, Underframe, 14);
            foreach (float step in new[] { 0.44f, 0.72f })
                model.Box(At(side * 1.30f, step, 6.44f * end), new Vector3(0.24f, 0.035f, 0.40f), Yellow);
            foreach (float at in new[] { 6.24f, 6.64f })
                model.Bar(At(side * 1.32f, 0.40f, at * end), At(side * 1.32f, 0.86f, at * end), 0.03f, Underframe);
        }
        // Coupling hook.
        model.Cylinder(At(0f, 1.04f, 7.5f * end), At(0f, 1.04f, 7.72f * end), 0.19f, Black);
        model.Box(At(0f, 1.0f, 7.93f * end), new Vector3(0.09f, 0.2f, 0.45f), Underframe);
        model.Bar(At(0f, 0.95f, 7.9f * end), At(0f, 0.45f, 7.86f * end), 0.07f, Underframe);

        // Top light with its two lamps, and the number plate.
        OnEnd(model, end, -0.25f, 0.25f, 2.32f, 2.54f, Black, 0.02f);
        foreach (int side in new[] { -1, 1 })
            model.Cylinder(At(side * 0.115f, 2.43f, ShapeAt(2.43f).Length * end), At(side * 0.115f, 2.43f, (ShapeAt(2.43f).Length + 0.04f) * end),
                0.09f, Black, 12, end > 0 ? Lit : Unlit, end > 0);
        if (paint.EndNumber == null)
            OnEnd(model, end, -0.50f, 0.50f, 1.29f, 1.51f, Plate, 0.02f);
    }

    /// <summary>The left side has one long panel, the right one ribs all the way up and four portholes.</summary>
    private static void AddSide(ModelBuilder model, int side, Paint paint)
    {
        bool hasPanel = side < 0;
        void Rib(float from, float to, float height, Bands bands) =>
            OnSide(model, side, from, to, height, height + 0.025f, bands.At(height).Darkened(0.28f), 0.012f);

        for (float height = 1.30f; height < (hasPanel ? 2.36f : 3.32f); height += 0.115f)
            Rib(-RoomEnd + 0.03f, RoomEnd - 0.03f, height, paint.Room);
        if (hasPanel)
        {
            OnSide(model, side, -5.50f, 5.50f, 2.38f, 3.20f, paint.Panel.Darkened(0.45f), 0.014f);
            OnSide(model, side, -5.44f, 5.44f, 2.43f, 3.15f, paint.Panel, 0.022f);
            for (int i = 1; i < 12; i++)
                OnSide(model, side, -5.44f + i * 0.907f - 0.008f, -5.44f + i * 0.907f + 0.008f, 2.43f, 3.15f, paint.Panel.Darkened(0.35f), 0.026f);
        }
        else
        {
            const float porthole = 2.88f;
            float wall = ShapeAt(porthole).Width;
            foreach (float at in new[] { -4.73f, -3.36f, 3.36f, 4.73f })
            {
                model.Cylinder(At(side * (wall - 0.05f), porthole, at), At(side * (wall + 0.035f), porthole, at), 0.31f, Black, 20);
                model.Cylinder(At(side * wall, porthole, at), At(side * (wall + 0.045f), porthole, at), 0.27f, Black, 20, Glass);
            }
        }
        // Access hatch in the lower wall.
        OnSide(model, side, -0.82f, 0.82f, 1.23f, 1.66f, paint.Room.At(LampBandTop).Darkened(0.35f), 0.016f);
        OnSide(model, side, -0.80f, 0.80f, 1.25f, LampBandTop, paint.Room.At(BodyBottom), 0.022f);
        OnSide(model, side, -0.80f, 0.80f, LampBandTop, 1.64f, paint.Room.At(LampBandTop), 0.022f);

        // Windows in the bevel of the roof.
        if (hasPanel)
            foreach (float at in new[] { -4.72f, -3.27f, 3.27f, 4.72f })
            {
                OnSide(model, side, at - 0.49f, at + 0.49f, 3.42f, 3.56f, paint.Roof.Darkened(0.35f));
                OnSide(model, side, at - 0.45f, at + 0.45f, 3.44f, 3.56f, paint.Roof.Lightened(0.12f), 0.016f);
            }

        foreach (int end in new[] { -1, 1 })
        {
            void Patch(float from, float to, float bottom, float top, Color color, float proud = 0.01f) =>
                OnSide(model, side, Mathf.Min(from * end, to * end), Mathf.Max(from * end, to * end), bottom, top, color, proud);

            for (float height = 1.36f; height < 2.42f; height += 0.115f)
            {
                float length = ShapeAt(height).Length - 0.1f;
                Rib(Mathf.Min(6.88f * end, length * end), Mathf.Max(6.88f * end, length * end), height, paint.Cab);
            }
            // The door is drawn by the gap around it. The wall bends in the middle of it.
            var gap = paint.Cab.At(Waist).Darkened(0.55f);
            Patch(6.05f, 6.09f, 1.34f, Waist, gap);
            Patch(6.05f, 6.09f, Waist, 3.33f, gap);
            Patch(6.76f, 6.80f, 1.34f, Waist, gap);
            Patch(6.76f, 6.80f, Waist, 3.33f, gap);
            Patch(6.05f, 6.80f, 3.30f, 3.33f, gap);
            Patch(6.05f, 6.80f, 1.34f, 1.37f, gap);
            Patch(6.20f, 6.68f, 2.60f, 3.25f, Black, 0.018f);
            Patch(6.23f, 6.65f, 2.63f, 3.22f, Glass, 0.024f);
            Patch(6.24f, 6.60f, 1.40f, 1.50f, Black, 0.018f);
            foreach (float at in new[] { 6.01f, 6.84f })
            {
                float low = ShapeAt(1.40f).Width + 0.06f, middle = ShapeAt(Waist).Width + 0.06f, high = ShapeAt(3.3f).Width + 0.06f;
                model.Bar(At(side * low, 1.40f, at * end), At(side * middle, Waist, at * end), 0.03f, Bright);
                model.Bar(At(side * middle, Waist, at * end), At(side * high, 3.3f, at * end), 0.03f, Bright);
            }
            // Driver's side window.
            Patch(7.00f, 7.46f, 2.55f, 3.25f, Black);
            Patch(7.04f, 7.42f, 2.59f, 3.21f, Glass, 0.018f);
        }
    }

    private static void AddRoof(ModelBuilder model, Paint paint)
    {
        // The raised hatch with the cooling louvres.
        const float eaveWidth = 1.385f, eave = 3.40f, ridgeWidth = 0.84f, ridge = 4.01f;
        model.Face(At(-ridgeWidth, ridge, -HatchEnd), At(ridgeWidth, ridge, -HatchEnd), At(ridgeWidth, ridge, HatchEnd),
            At(-ridgeWidth, ridge, HatchEnd), Vector3.Up, paint.Roof);
        foreach (int way in new[] { -1, 1 })
        {
            model.Face(At(-eaveWidth, eave, HatchEnd * way), At(eaveWidth, eave, HatchEnd * way), At(ridgeWidth, ridge, HatchEnd * way),
                At(-ridgeWidth, ridge, HatchEnd * way), At(0f, 0f, way), paint.Roof);
            var lift = At(way * 0.747f, 0.665f, 0f);
            void OnHatch(float from, float to, float low, float high, Color color, float proud)
            {
                Vector3 Point(float up, float along) =>
                    At(way * Mathf.Lerp(eaveWidth, ridgeWidth, up), Mathf.Lerp(eave, ridge, up), along) + lift * proud;
                model.Face(Point(low, from), Point(low, to), Point(high, to), Point(high, from), lift, color);
            }
            OnHatch(-HatchEnd, HatchEnd, 0f, 1f, paint.Hatch, 0.02f);
            foreach (float at in new[] { -1.38f, -0.53f, 0.53f, 1.38f })
            {
                OnHatch(at - 0.39f, at + 0.39f, 0.12f, 0.92f, Black, 0.03f);
                for (int slat = 1; slat < 7; slat++)
                    OnHatch(at - 0.39f, at + 0.39f, 0.12f + slat * 0.114f - 0.014f, 0.12f + slat * 0.114f + 0.014f, Steel, 0.04f);
            }
        }

        foreach (int end in new[] { -1, 1 })
        {
            // Resistor box on the slope over the cab, with the horns behind it.
            model.Box(At(0f, 3.79f, 6.35f * end), new Vector3(1.25f, 0.36f, 1.2f), paint.Roof.Darkened(0.3f));
            model.Box(At(0f, 3.82f, 6.96f * end), new Vector3(1.17f, 0.24f, 0.03f), Black);
            for (int i = 0; i < 4; i++)
                model.Box(At(0f, 3.73f + i * 0.06f, 6.98f * end), new Vector3(1.17f, 0.018f, 0.03f), Steel);
            foreach (float at in new[] { 0.40f, 0.62f })
                model.Cylinder(At(-at * end, 4.02f, 5.45f * end), At(-at * end, 4.02f, 5.75f * end), 0.085f, Steel, 12, Black);
            // Insulators carry the conductor between the pantographs.
            foreach (float at in new[] { 2.2f, 3.1f })
            {
                model.Cylinder(At(0.35f, RoofTop, at * end), At(0.35f, 4.16f, at * end), 0.075f, Insulator, 8);
                model.Cylinder(At(-0.45f, RoofTop, at * end), At(-0.45f, 4.08f, at * end), 0.09f, Insulator, 8);
            }
            model.Bar(At(0.35f, 4.18f, 0f), At(0.35f, 4.18f, 3.8f * end), 0.04f, Steel);
        }
        // Main switch.
        model.Box(At(-0.45f, 4.14f, 2.65f), new Vector3(0.24f, 0.16f, 1.1f), Steel);
        model.Cylinder(At(-0.1f, 4.0f, -2.6f), At(-0.1f, 4.0f, -2.25f), 0.12f, Plate);
    }

    private static Mesh BuildPantograph(bool raised, int end)
    {
        var model = new ModelBuilder();
        var metal = new Color(0.36f, 0.33f, 0.31f);
        // Folded it stays within the locomotive's 4.625 m, raised it touches the wire.
        float headHeight = raised ? TrackView.WireHeight - TrackView.RailTop - 0.03f : 4.60f;
        const float baseHeight = 4.12f;
        const float lowerArm = 1.70f, upperArm = 1.90f;
        const float hinge = 4.0f, foundation = 4.25f;
        // The knee points to the end of the locomotive, over the cab.
        var foot = At(0f, baseHeight, hinge * end);
        var knee = At(0f, 4.36f, (hinge + 1.65f) * end);
        var head = At(0f, headHeight, (hinge - 0.2f) * end);
        if (raised)
        {
            float rise = headHeight - baseHeight;
            float along = (lowerArm * lowerArm - upperArm * upperArm + rise * rise) / (2f * rise);
            float aside = Mathf.Sqrt(Mathf.Max(0f, lowerArm * lowerArm - along * along));
            knee = At(0f, baseHeight + along, (hinge + aside) * end);
            head = At(0f, headHeight, hinge * end);
        }

        foreach (int side in new[] { -1, 1 })
        {
            foreach (float at in new[] { -0.47f, 0.47f })
                model.Cylinder(At(side * 0.5f, RoofTop, foundation * end + at), At(side * 0.5f, 4.08f, foundation * end + at), 0.07f, Insulator, 8);
            model.Bar(At(side * 0.5f, 4.10f, foundation * end - 0.65f), At(side * 0.5f, 4.10f, foundation * end + 0.65f), 0.06f, metal);
            // The upper arm is a narrow fork.
            model.Bar(knee + new Vector3(side * 0.08f, 0f, 0f), head + new Vector3(side * 0.32f, -0.05f, 0f), 0.04f, metal);
        }
        foreach (float at in new[] { -0.55f, 0f, 0.55f })
            model.Bar(At(-0.5f, 4.10f, foundation * end + at), At(0.5f, 4.10f, foundation * end + at), 0.06f, metal);
        model.Bar(foot, knee, 0.11f, metal);
        foreach (float at in new[] { -0.14f, 0.14f })
        {
            var strip = head + At(0f, 0f, at);
            model.Bar(strip + new Vector3(-0.55f, 0f, 0f), strip + new Vector3(0.55f, 0f, 0f), 0.045f, Black);
            foreach (int side in new[] { -1, 1 })
                model.Bar(strip + new Vector3(side * 0.55f, 0f, 0f), strip + new Vector3(side * 0.88f, -0.24f, 0f), 0.035f, metal);
        }
        return model.Build();
    }

    private static Mesh BuildBogie()
    {
        var model = new ModelBuilder();
        foreach (int side in new[] { -1, 1 })
        {
            model.Box(At(side * 1.08f, 0.80f, 0f), new Vector3(0.16f, 0.24f, 4.5f), Underframe);
            model.Box(At(side * 1.10f, 0.60f, 0f), new Vector3(0.18f, 0.24f, 1.3f), Underframe);
            // Springs carrying the body.
            foreach (float at in new[] { -0.4f, 0.4f })
                model.Cylinder(At(side * 1.12f, 0.70f, at), At(side * 1.12f, 1.0f, at), 0.14f, Steel, 10);
            foreach (int axle in new[] { -1, 1 })
            {
                float at = axle * AxleSpacing / 2f;
                model.Cylinder(At(side * (WheelCentre - 0.07f), WheelRadius, at), At(side * (WheelCentre + 0.07f), WheelRadius, at),
                    WheelRadius, Steel, 24);
                model.Cylinder(At(side * WheelCentre, WheelRadius, at), At(side * (WheelCentre + 0.075f), WheelRadius, at),
                    WheelRadius - 0.09f, Underframe, 24);
                model.Cylinder(At(side * (WheelCentre + 0.07f), WheelRadius, at), At(side * 1.02f, WheelRadius, at), 0.14f, Steel);
                model.Box(At(side * 1.12f, WheelRadius, at), new Vector3(0.2f, 0.36f, 0.42f), Black);
                foreach (float spring in new[] { -0.33f, 0.33f })
                    model.Cylinder(At(side * 1.10f, 0.52f, at + spring), At(side * 1.10f, 0.72f, at + spring), 0.09f, Steel, 8);
            }
        }
        foreach (int axle in new[] { -1, 1 })
        {
            float at = axle * AxleSpacing / 2f;
            model.Cylinder(At(-WheelCentre, WheelRadius, at), At(WheelCentre, WheelRadius, at), 0.09f, Steel);
            model.Box(At(0f, 0.62f, at - axle * 0.55f), new Vector3(1.2f, 0.6f, 0.75f), Underframe);
        }
        model.Box(At(0f, 0.75f, 0f), new Vector3(2.1f, 0.25f, 0.6f), Underframe);
        return model.Build();
    }

    private void AddText(Paint paint)
    {
        foreach (int way in new[] { -1, 1 })
        {
            AddLabel(paint.Number, At(0f, 1.40f, (ShapeAt(1.40f).Length + 0.045f) * way), Ahead(way), 0.21f, paint.EndNumber ?? Colors.White);
            AddLabel(paint.Number, At(way * 1.43f, 1.02f, -way * 1.4f), Aside(way), 0.17f, Colors.White);
        }
        paint.AddLettering?.Invoke(this);
    }

    private void AddRegioJetLettering()
    {
        Color red = new(0.80f, 0.13f, 0.15f), blue = new(0.13f, 0.20f, 0.52f);
        var slanted = Lettering(new Vector2(1f, 0.2f), 1.1f);
        // Read from left to right, whichever side one stands on.
        void Add(Vector3 joint, float turn, float height)
        {
            AddLabel("|| REGIO", joint, turn, height, red, slanted).HorizontalAlignment = HorizontalAlignment.Right;
            AddLabel("JET", joint, turn, height, blue, slanted).HorizontalAlignment = HorizontalAlignment.Left;
        }
        foreach (int way in new[] { -1, 1 })
        {
            Add(At(way * (ShapeAt(1.85f).Width + 0.05f), 1.80f, -way * 2.1f), Aside(way), 0.73f);
            Add(At(-0.12f * way, 1.90f, (ShapeAt(1.90f).Length + 0.05f) * way), Ahead(way), 0.24f);
        }
    }

    /// <summary>A black logo on the cream band of the ends and sides.</summary>
    private void AddPershingLettering()
    {
        foreach (int way in new[] { -1, 1 })
        {
            AddCeskeDrahyLogo(At(0f, 1.90f, (ShapeAt(1.90f).Length + 0.05f) * way), Ahead(way), 0.50f, Black);
            AddCeskeDrahyLogo(At(way * (ShapeAt(1.90f).Width + 0.05f), 1.90f, -way * 3.2f), Aside(way), 0.50f, Black);
        }
    }

    /// <summary>The logo on the ends, and with the name on the sides, where 362 057 has them.</summary>
    private void AddCeskeDrahyLettering()
    {
        var narrow = Lettering(new Vector2(0.8f, 0f), 0.7f);
        foreach (int way in new[] { -1, 1 })
        {
            AddCeskeDrahyLogo(At(0f, 1.92f, (ShapeAt(1.92f).Length + 0.05f) * way), Ahead(way), 0.56f, Colors.White);
            float wall = ShapeAt(2f).Width + 0.05f;
            AddCeskeDrahyLogo(At(way * wall, 2.02f, -way * 4.35f), Aside(way), 0.62f, Colors.White);
            AddLabel("České dráhy", At(way * wall, 2.03f, -way * 4.02f), Aside(way), 0.32f, Colors.White, narrow).HorizontalAlignment =
                HorizontalAlignment.Left;
            AddLabel("Národní dopravce", At(way * wall, 1.82f, -way * 4.0f), Aside(way), 0.12f, Colors.White, narrow).HorizontalAlignment =
                HorizontalAlignment.Left;
        }
    }
}
