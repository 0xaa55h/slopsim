using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using static Slopsim.ModelBuilder;

namespace Slopsim.Trains;

public enum Livery754
{
    /// <summary>České dráhy corporate livery: light blue between white stripes, dark blue frame, as on 754 045.</summary>
    CeskeDrahy,
    /// <summary>White cabs and a blue engine room with slanted dark blue ends, as on 754 046.</summary>
    WhiteCabs,
}

/// <summary>
/// ČKD T 478.4, class 754 "Brejlovec": diesel, named after its windscreens like spectacles. Heights
/// are above the rail top, lengths from the middle. Sizes are from the maker's drawing: 16.54 m over
/// buffers, frame 15.26 m, pivots 9 m and axles 2.4 m apart, 2.95 m wide, 4.3 m high. The rest is
/// measured on that drawing. The front is the end with the radiators.
/// </summary>
public partial class Class754Model : VehicleModel
{
    public const float Length = 16.54f;
    public const float PivotSpacing = 9f;
    private const float AxleSpacing = 2.4f;
    private const float WheelRadius = 0.5f;
    private const float WheelCentre = 0.75f;

    private const float FrameEnd = 7.63f;
    private const float FrameBottom = 1.17f;
    private const float FrameTop = 1.58f;
    private const float WhiteTop = 1.90f;
    // Here the cab steps out to the box around the windows.
    private const float Ledge = 2.64f;
    private const float BlueTop = 3.22f;
    private const float Eave = 3.42f;
    private const float HalfWidth = 1.44f;
    private const float CabStart = 5.74f;
    private const float LouvresFrom = 3.06f;
    private const float LouvresTo = 5.36f;
    private const float PlateAt = 0.4f;
    private const float HoodFrom = -2.67f;
    private const float HoodTo = 2.98f;

    // Half of the roof from the eave to the middle, as (half width, height), and of the hood over the engine.
    private static readonly Vector2[] Roof =
        [new(HalfWidth, Eave), new(1.42f, 3.54f), new(1.34f, 3.70f), new(1.17f, 3.85f), new(0.86f, 3.99f), new(0.46f, 4.10f), new(0f, 4.15f)];
    private static readonly Vector2[] Hood =
        [new(HalfWidth, Eave), new(1.36f, 3.80f), new(1.05f, 4.10f), new(0.50f, 4.30f), new(0f, 4.33f)];

    private static readonly Color Black = new(0.09f, 0.09f, 0.10f);
    private static readonly Color Underframe = new(0.22f, 0.21f, 0.20f);
    private static readonly Color Steel = new(0.46f, 0.45f, 0.44f);
    private static readonly Color Glass = new(0.17f, 0.22f, 0.24f);
    private static readonly Color Yellow = new(0.95f, 0.70f, 0.10f);
    private static readonly Color Red = new(0.80f, 0.12f, 0.10f);
    private static readonly Color White = new(0.88f, 0.90f, 0.92f);
    private static readonly Color Lit = new(1f, 0.97f, 0.85f);
    private static readonly Color Unlit = new(0.32f, 0.32f, 0.33f);
    private static readonly Color TailLit = new(0.95f, 0.10f, 0.08f);
    private static readonly Color TailUnlit = new(0.30f, 0.09f, 0.08f);

    /// <param name="Cab">From the bottom up: the stripe above the frame, the wall, the stripe below the roof.</param>
    /// <param name="Slant">The ends of the engine room, if they have a colour of their own.</param>
    private sealed record Paint(string Number, Color[] Cab, Color[] Room, Color Roof, Color Frame, Color WindowFrame, Color Handrail)
    {
        public Color? Slant { get; init; }
        public Color Ring { get; init; } = Black;
        /// <summary>The number is on red plates.</summary>
        public bool HasPlate { get; init; }
        public Color EndLogo { get; init; } = White;
        public bool HasName { get; init; }
    }

    private static readonly Color DarkBlue = new("#232a58");
    private static readonly Color LightBlue = new("#0085fc");

    private static readonly Paint[] Paints =
    [
        new("754 045-3", [White, LightBlue, White], [White, LightBlue, White], new(0.21f, 0.23f, 0.36f), DarkBlue, White, new(0.70f, 0.78f, 0.88f))
            { HasName = true },
        new("754 046-1", [White, White, White], [new("#2a86d8"), new("#2a86d8"), new("#2a86d8")], new(0.33f, 0.33f, 0.31f), new(0.27f, 0.27f, 0.26f),
            new("#4c9be0"), White) { Slant = new("#1a2350"), Ring = new(0.70f, 0.72f, 0.74f), HasPlate = true, EndLogo = DarkBlue },
    ];

    private static readonly Dictionary<Livery754, Mesh> Bodies = new();
    private static Mesh? _bogie;

    public Class754Model(Livery754 livery)
    {
        var paint = Paints[(int)livery];
        if (!Bodies.TryGetValue(livery, out var body))
            Bodies[livery] = body = BuildBody(paint);
        Assemble(body, _bogie ??= BuildBogie());
        AddText(paint);
    }

    // Godot needs one without parameters.
    public Class754Model() : this(Livery754.CeskeDrahy)
    {
    }

    protected override CabShape? Cab => CabShape.Class754;

    /// <summary>Half width of the cab, and half length to its slanting windscreens.</summary>
    internal static (float Width, float Length) CabAt(float height) => (HalfWidth, 7.70f + (height - Ledge) * 0.11f);

    /// <summary>The ends below the windows, which lean the same way.</summary>
    private static float LowerLength(float height) => 7.49f + (height - FrameTop) * 0.11f;

    /// <summary>
    /// A wall as someone standing beside it sees it: X to their right, Y up and Z towards them, from
    /// the middle of the locomotive.
    /// </summary>
    private static Transform3D Wall(int side) =>
        new(new Basis(At(0f, 0f, side), Vector3.Up, At(side, 0f, 0f)), At(side * HalfWidth, 0f, 0f));

    /// <summary>The same for the plane of the windscreens, with Y along its slope from a height.</summary>
    private static Transform3D Windscreen(int end, float height)
    {
        var right = At(-end, 0f, 0f);
        var up = At(0f, 1f, 0.11f * end).Normalized();
        return new(new Basis(right, up, right.Cross(up)), At(0f, height, CabAt(height).Length * end));
    }

    private static Transform3D EndPlace(int end, float forward) =>
        new(new Basis(At(-end, 0f, 0f), Vector3.Up, At(0f, 0f, end)), At(0f, 0f, forward * end));

    /// <summary>A flat patch on a wall, just above what is below it.</summary>
    private static void OnWall(ModelBuilder model, int side, float from, float to, float bottom, float top, Color color, float proud = 0.01f) =>
        model.Face(At(side * (HalfWidth + proud), bottom, from), At(side * (HalfWidth + proud), bottom, to),
            At(side * (HalfWidth + proud), top, to), At(side * (HalfWidth + proud), top, from), At(side, 0f, 0f), color);

    private static Mesh BuildBody(Paint paint)
    {
        var model = new ModelBuilder();
        foreach (int side in new[] { -1, 1 })
        {
            AddRoom(model, side, paint);
            foreach (int end in new[] { -1, 1 })
                AddCab(model, side, end, paint);
        }
        AddRoof(model, paint);
        foreach (int end in new[] { -1, 1 })
            AddEnd(model, end, paint);
        AddFrame(model, paint);
        return model.Build();
    }

    /// <summary>The wall of the engine room: louvres, portholes and ribs.</summary>
    private static void AddRoom(ModelBuilder model, int side, Paint paint)
    {
        foreach (var (bottom, top, color) in new[] { (FrameTop, WhiteTop, paint.Room[0]), (WhiteTop, BlueTop, paint.Room[1]), (BlueTop, Eave, paint.Room[2]) })
            OnWall(model, side, -CabStart, CabStart, bottom, top, color, 0f);

        // The boundary leans towards the cab.
        float SlantAt(float height) => Mathf.Lerp(3.95f, 4.40f, (height - FrameTop) / (Eave - FrameTop));
        Color ColorAt(float along, float height) => paint.Slant is { } slant && Mathf.Abs(along) > SlantAt(height) ? slant
            : paint.Room[height < WhiteTop ? 0 : height < BlueTop ? 1 : 2];
        if (paint.Slant is { } dark)
            foreach (int end in new[] { -1, 1 })
            {
                float wall = side * (HalfWidth + 0.004f);
                model.Face(At(wall, FrameTop, SlantAt(FrameTop) * end), At(wall, FrameTop, CabStart * end), At(wall, Eave, CabStart * end),
                    At(wall, Eave, SlantAt(Eave) * end), At(side, 0f, 0f), dark);
            }

        void Rib(float from, float to, float height)
        {
            // In two parts where the colour changes on the way.
            float change = Mathf.Clamp(-SlantAt(height), from, to);
            if (paint.Slant != null && change > from && change < to)
            {
                Rib(from, change - 0.001f, height);
                Rib(change + 0.001f, to, height);
                return;
            }
            var color = ColorAt((from + to) / 2f, height);
            OnWall(model, side, from, to, height, height + 0.03f, color.Darkened(0.30f), 0.012f);
            OnWall(model, side, from, to, height + 0.03f, height + 0.055f, color.Lightened(0.18f), 0.012f);
        }
        for (float height = 1.68f; height < 2.62f; height += 0.135f)
        {
            Rib(-5.60f, -2.78f, height);
            Rib(-2.04f, LouvresFrom - 0.10f, height);
            if (height < 1.90f)
                Rib(LouvresFrom - 0.05f, 5.60f, height);
        }

        // Radiator louvres in two frames.
        const float low = 1.97f, high = 3.25f, middle = (LouvresFrom + LouvresTo) / 2f;
        foreach (var (from, to) in new[] { (LouvresFrom, middle - 0.03f), (middle + 0.03f, LouvresTo) })
        {
            var color = ColorAt((from + to) / 2f, 2.6f);
            OnWall(model, side, from - 0.03f, to + 0.03f, low - 0.03f, high + 0.03f, color.Darkened(0.15f), 0.014f);
            OnWall(model, side, from, to, low, high, color.Darkened(0.60f), 0.018f);
            const int slats = 12;
            for (int i = 0; i < slats; i++)
            {
                float height = low + (high - low) * (i + 0.5f) / slats;
                float inner = side * (HalfWidth + 0.02f), outer = side * (HalfWidth + 0.06f);
                model.Face(At(inner, height + 0.045f, from), At(inner, height + 0.045f, to), At(outer, height - 0.02f, to), At(outer, height - 0.02f, from),
                    At(side, 1f, 0f), color.Lightened(0.06f));
            }
        }

        foreach (float at in new[] { 2.27f, 0.83f, -0.61f, -2.06f, -3.49f, -4.93f })
        {
            const float height = 2.97f;
            model.Cylinder(At(side * (HalfWidth - 0.05f), height, at), At(side * (HalfWidth + 0.03f), height, at), 0.21f, paint.Ring, 20);
            model.Cylinder(At(side * HalfWidth, height, at), At(side * (HalfWidth + 0.04f), height, at), 0.18f, paint.Ring, 20, Glass);
        }
        if (paint.HasPlate)
            model.Box(At(side * (HalfWidth + 0.02f), 2.36f, PlateAt), new Vector3(0.03f, 0.17f, 0.80f), Red);
        // A smooth panel with a grille at its foot.
        foreach (var (at, wide) in new[] { (-2.72f, 0.02f), (-2.10f, 0.02f) })
            OnWall(model, side, at - wide / 2f, at + wide / 2f, 1.64f, 2.62f, paint.Room[1].Darkened(0.35f));
        for (int i = 0; i < 6; i++)
            OnWall(model, side, -2.62f, -2.20f, 1.68f + i * 0.07f, 1.71f + i * 0.07f, Black);
    }

    /// <summary>One side of a cab as seen from above: along the wall, round the corner, to the middle of the end.</summary>
    private static Vector3[] Outline(int side, int end, float height, float length, float radius, float bow)
    {
        const int pieces = 5;
        const float across = 0.7f;
        var corner = Enumerable.Range(0, pieces + 1).Select(i =>
        {
            float angle = Mathf.Pi / 2f * i / pieces;
            float wide = radius * across;
            return At(side * (HalfWidth - wide + wide * Mathf.Cos(angle)), height, end * (length - radius + radius * Mathf.Sin(angle)));
        });
        return [At(side * HalfWidth, height, end * CabStart), .. corner, At(0f, height, end * (length + bow))];
    }

    private static void AddCab(ModelBuilder model, int side, int end, Paint paint)
    {
        static Vector3[] Lower(int side, int end, float height) => Outline(side, end, height, LowerLength(height), 0.50f, 0.05f);
        static Vector3[] Upper(int side, int end, float height) => Outline(side, end, height, CabAt(height).Length, 0.12f, 0f);
        void Band(Vector3[] low, Vector3[] high, Color color, Vector3 lean)
        {
            for (int i = 0; i + 1 < low.Length; i++)
            {
                var outward = (low[i] + low[i + 1]) / 2f;
                outward = At(side * 0.2f, 0f, 0f) + (i == 0 ? At(side, 0f, 0f) : (outward with { Y = 0f } - At(0f, 0f, end * 6.6f)).Normalized());
                model.Face(low[i], low[i + 1], high[i + 1], high[i], outward + lean, color);
            }
        }
        Band(Lower(side, end, FrameTop), Lower(side, end, WhiteTop), paint.Cab[0], Vector3.Zero);
        Band(Lower(side, end, WhiteTop), Lower(side, end, Ledge), paint.Cab[1], Vector3.Zero);
        Band(Lower(side, end, Ledge), Upper(side, end, Ledge), paint.Cab[1].Darkened(0.35f), Vector3.Down * 9f);
        Band(Upper(side, end, Ledge), Upper(side, end, BlueTop), paint.Cab[1], Vector3.Zero);
        Band(Upper(side, end, BlueTop), Upper(side, end, Eave), paint.Cab[2], Vector3.Zero);

        // Windows, seen from beside the locomotive.
        var wall = Wall(side);
        void Window(float from, float to, Color frame)
        {
            var middle = new Vector2(side * end * (from + to) / 2f, 3.08f);
            model.Slab(wall, Rounded(0.10f, middle, new Vector2(to - from + 0.08f, 0.68f)), 0f, 0.014f, frame, false);
            model.Slab(wall, Rounded(0.07f, middle, new Vector2(to - from, 0.60f)), 0f, 0.022f, Glass, false);
        }
        void Patch(float from, float to, float bottom, float top, Color color, float proud = 0.01f) =>
            OnWall(model, side, Mathf.Min(from * end, to * end), Mathf.Max(from * end, to * end), bottom, top, color, proud);

        const float doorFrom = 5.80f, doorTo = 6.44f;
        if (paint.Slant is { } slant)
        {
            // The dark end of the engine room goes on over the back of the door.
            Patch(CabStart, doorFrom, FrameTop, Eave, slant, 0.004f);
            float at = side * (HalfWidth + 0.004f);
            model.Face(At(at, 1.70f, doorFrom * end), At(at, 1.70f, 5.88f * end), At(at, 2.60f, 6.20f * end), At(at, 2.60f, doorFrom * end), At(side, 0f, 0f), slant);
        }
        Window(5.90f, 6.32f, Black);
        Window(6.58f, 7.46f, Black);
        Patch(7.10f, 7.14f, 2.79f, 3.37f, Black, 0.028f);
        var gap = paint.Cab[1].Darkened(0.55f);
        foreach (float at in new[] { doorFrom, doorTo })
            Patch(at - 0.015f, at + 0.015f, 1.64f, 3.46f, gap);
        Patch(doorFrom, doorTo, 3.40f, 3.42f, gap);
        Patch(doorFrom, doorTo, 1.64f, 1.67f, gap);
        Patch(doorTo - 0.22f, doorTo - 0.06f, 2.20f, 2.24f, Black, 0.02f);
        foreach (float at in new[] { doorFrom - 0.10f, doorTo + 0.09f })
        {
            float rail = side * (HalfWidth + 0.09f);
            model.Bar(At(rail, 1.64f, at * end), At(rail, 2.85f, at * end), 0.035f, paint.Handrail);
            foreach (float height in new[] { 1.66f, 2.83f })
                model.Bar(At(rail, height, at * end), At(side * HalfWidth, height, at * end), 0.03f, paint.Handrail);
        }
        // The maker's red badge on the door.
        float badge = side * HalfWidth;
        model.Cylinder(At(badge, 2.36f, 6.10f * end), At(badge + side * 0.015f, 2.36f, 6.10f * end), 0.115f, Red, 20);
        model.Cylinder(At(badge, 2.36f, 6.10f * end), At(badge + side * 0.02f, 2.36f, 6.10f * end), 0.085f, White, 20);
        model.Cylinder(At(badge, 2.36f, 6.10f * end), At(badge + side * 0.025f, 2.36f, 6.10f * end), 0.05f, Red, 16);
    }

    private static void AddRoof(ModelBuilder model, Paint paint)
    {
        void Sweep(Vector2[] from, float at1, Vector2[] to, float at2, Func<int, Color> color)
        {
            foreach (int side in new[] { -1, 1 })
                for (int i = 0; i + 1 < from.Length; i++)
                    model.Face(At(side * from[i].X, from[i].Y, at1), At(side * from[i + 1].X, from[i + 1].Y, at1),
                        At(side * to[i + 1].X, to[i + 1].Y, at2), At(side * to[i].X, to[i].Y, at2), At(side * 0.3f, 1f, 0f), color(i));
        }
        void Close(Vector2[] outline, float at, int way, Color color)
        {
            foreach (int side in new[] { -1, 1 })
                for (int i = 0; i + 1 < outline.Length; i++)
                    model.Face(At(side * outline[i].X, Eave, at), At(side * outline[i].X, outline[i].Y, at), At(side * outline[i + 1].X, outline[i + 1].Y, at),
                        At(side * outline[i + 1].X, Eave, at), At(0f, 0f, way), color);
        }

        Sweep(Roof, HoodTo, Roof, CabStart, _ => paint.Roof);
        Sweep(Roof, -CabStart, Roof, HoodFrom, _ => paint.Roof);
        // The engine's hood, with a dark gap full of slats along its foot.
        Sweep(Hood, HoodFrom, Hood, HoodTo, i => i == 0 ? Black : paint.Roof.Lightened(0.10f));
        foreach (int side in new[] { -1, 1 })
            for (int i = 0; i < 4; i++)
            {
                float up = (i + 0.5f) / 4f;
                var on = Hood[0].Lerp(Hood[1], up);
                model.Box(At(side * (on.X + 0.01f), on.Y, (HoodFrom + HoodTo) / 2f), new Vector3(0.05f, 0.03f, HoodTo - HoodFrom - 0.06f), paint.Roof.Darkened(0.1f));
            }
        Close(Hood, HoodTo, 1, paint.Roof);
        Close(Hood, HoodFrom, -1, paint.Roof);

        foreach (int end in new[] { -1, 1 })
        {
            // Over the cab the roof comes down to the windscreens, ever more steeply.
            const int pieces = 6;
            float front = CabAt(3.55f).Length + 0.03f;
            Vector2[] ProfileAt(float t)
            {
                float height = 1f - 0.62f * Mathf.Pow(t, 1.8f);
                return Roof.Select(p => new Vector2(p.X * (1f - 0.03f * t * t), Eave + (p.Y - Eave) * height)).ToArray();
            }
            for (int i = 0; i < pieces; i++)
            {
                float a = i / (float)pieces, b = (i + 1) / (float)pieces;
                Sweep(ProfileAt(a), Mathf.Lerp(CabStart, front, a) * end, ProfileAt(b), Mathf.Lerp(CabStart, front, b) * end, _ => paint.Roof);
            }
            Close(ProfileAt(1f), front * end, end, paint.WindowFrame);
            // The seam between cab and engine room.
            foreach (int side in new[] { -1, 1 })
                for (int i = 0; i + 1 < Roof.Length; i++)
                    model.Bar(At(side * Roof[i].X, Roof[i].Y, CabStart * end), At(side * Roof[i + 1].X, Roof[i + 1].Y, CabStart * end), 0.05f, paint.Roof.Darkened(0.3f));

            // The big headlight sits at the end of a ridge, with a horn on either side.
            const float lamp = 3.86f;
            model.Cylinder(At(0f, lamp + 0.06f, 6.3f * end), At(0f, lamp, (front + 0.02f) * end), 0.21f, paint.Roof, 18);
            model.Cylinder(At(0f, lamp, front * end), At(0f, lamp, (front + 0.08f) * end), 0.225f, paint.WindowFrame, 20);
            model.Cylinder(At(0f, lamp, front * end), At(0f, lamp, (front + 0.09f) * end), 0.185f, Black, 20, end > 0 ? Lit : Unlit, end > 0);
            foreach (int side in new[] { -1, 1 })
            {
                model.Cylinder(At(side * 0.42f, 3.93f, 7.15f * end), At(side * 0.42f, 3.93f, 7.55f * end), 0.045f, Black, 10);
                model.Cylinder(At(side * 0.42f, 3.93f, 7.50f * end), At(side * 0.42f, 3.93f, 7.60f * end), 0.09f, Black, 12);
                model.Bar(At(side * 0.42f, 3.70f, 7.25f * end), At(side * 0.42f, 3.93f, 7.25f * end), 0.05f, Black);
            }
        }

        // Four fans above the radiators, with a rail beside them.
        foreach (float at in new[] { 3.66f, 4.78f })
            foreach (int side in new[] { -1, 1 })
            {
                var middle = At(side * 0.52f, 0f, at);
                model.Cylinder(middle + Vector3.Up * 3.85f, middle + Vector3.Up * 4.16f, 0.42f, paint.Roof.Lightened(0.08f), 20);
                model.Cylinder(middle + Vector3.Up * 3.90f, middle + Vector3.Up * 4.165f, 0.36f, Black, 20);
                for (int i = 0; i < 4; i++)
                {
                    var way = Vector3.Right.Rotated(Vector3.Up, Mathf.Pi * i / 4f) * 0.35f;
                    model.Bar(middle + Vector3.Up * 4.17f - way, middle + Vector3.Up * 4.17f + way, 0.02f, Steel);
                }
            }
        void Rail(float right, float from, float to)
        {
            model.Bar(At(right, 4.27f, from), At(right, 4.27f, to), 0.035f, Black);
            foreach (float at in new[] { from, (from + to) / 2f, to })
                model.Bar(At(right, 3.95f, at), At(right, 4.27f, at), 0.03f, Black);
        }
        Rail(0f, 3.15f, 5.35f);
        // The exhaust and the steam heater's hatch at the other end.
        Rail(0.75f, -4.7f, -3.3f);
        model.Cylinder(At(0f, 4.0f, -3.9f), At(0f, 4.36f, -3.9f), 0.17f, Underframe, 14, Black);
        model.Box(At(0f, 4.10f, -4.9f), new Vector3(0.9f, 0.16f, 0.7f), paint.Roof.Darkened(0.15f));
        foreach (var (at, right) in new[] { (1.6f, 0.95f), (-1.3f, 0.95f), (1.6f, -0.95f), (-1.3f, -0.95f) })
            model.Bar(At(right, 4.14f, at - 0.09f), At(right * 0.93f, 4.24f, at + 0.09f), 0.04f, Black);
    }

    private static void AddEnd(ModelBuilder model, int end, Paint paint)
    {
        // The spectacles. Without backs, so that one can look out from inside.
        const float centre = 3.09f;
        var place = Windscreen(end, centre);
        model.Slab(place, Rounded(0.14f, Vector2.Zero, new Vector2(2.80f, 0.94f)), 0f, 0.05f, paint.WindowFrame, false);
        model.Slab(place, Rounded(0.09f, Vector2.Zero, new Vector2(2.58f, 0.74f)), 0f, 0.06f, Black, false);
        foreach (int side in new[] { -1, 1 })
        {
            model.Slab(place, Rounded(0.06f, new Vector2(side * 0.635f, 0f), new Vector2(1.16f, 0.64f)), 0f, 0.066f, Glass, false);
            model.Bar(place * new Vector3(side * 0.62f, -0.36f, 0.10f), place * new Vector3(side * 0.18f, -0.08f, 0.09f), 0.025f, Black);
        }
        // Below them a rail, two hooks and the socket of the heating cable.
        float Front(float height) => LowerLength(height) + 0.05f;
        model.Bar(At(-0.95f, 2.52f, (Front(2.52f) + 0.03f) * end), At(0.95f, 2.52f, (Front(2.52f) + 0.03f) * end), 0.03f, paint.Handrail);
        foreach (int side in new[] { -1, 1 })
            model.Box(At(side * 0.17f, 2.34f, (Front(2.34f) + 0.03f) * end), new Vector3(0.07f, 0.09f, 0.07f), Steel);
        model.Box(At(0f, 1.80f, Front(1.80f) * end), new Vector3(0.34f, 0.26f, 0.03f), paint.Cab[0].Darkened(0.18f));
        for (int i = -1; i <= 1; i++)
            model.Box(At(i * 0.08f, 1.80f, (Front(1.80f) + 0.02f) * end), new Vector3(0.015f, 0.17f, 0.01f), Black);

        // Lamps and the plate between them.
        foreach (int side in new[] { -1, 1 })
            foreach (var (at, isTail) in new[] { (0.61f, true), (0.86f, false) })
            {
                bool isLit = isTail == end < 0;
                var colour = isTail ? isLit ? TailLit : TailUnlit : isLit ? Lit : Unlit;
                model.Cylinder(At(side * at, 1.37f, FrameEnd * end), At(side * at, 1.37f, (FrameEnd + 0.05f) * end), 0.11f, Black, 16);
                model.Cylinder(At(side * at, 1.37f, FrameEnd * end), At(side * at, 1.37f, (FrameEnd + 0.06f) * end), 0.085f, Black, 16, colour, isLit);
            }
        if (paint.HasPlate)
            model.Box(At(0f, 1.40f, (FrameEnd + 0.015f) * end), new Vector3(0.86f, 0.20f, 0.03f), Red);

        // The apron narrows towards the rails.
        var apron = EndPlace(end, FrameEnd);
        model.Slab(apron, [new(-1.12f, 0.28f), new(1.12f, 0.28f), new(1.47f, 0.74f), new(1.47f, FrameBottom + 0.01f), new(-1.47f, FrameBottom + 0.01f), new(-1.47f, 0.74f)],
            -0.12f, 0f, paint.Frame);
        model.Box(At(0f, 0.30f, (FrameEnd + 0.02f) * end), new Vector3(2.16f, 0.17f, 0.05f), Yellow);
        foreach (int side in new[] { -1, 1 })
        {
            float wall = side * 1.44f;
            var way = At(side, 0f, 0f);
            model.Face(At(wall, FrameBottom, FrameEnd * end), At(wall, 0.74f, FrameEnd * end), At(wall, 0.74f, 7.15f * end), At(wall, FrameBottom, 6.80f * end), way, paint.Frame);
            model.Face(At(wall, 0.74f, FrameEnd * end), At(side * 1.12f, 0.28f, FrameEnd * end), At(side * 1.12f, 0.28f, 7.45f * end), At(wall, 0.74f, 7.15f * end),
                way + Vector3.Down, paint.Frame);

            const float buffer = 0.875f, height = 1.045f;
            model.Cylinder(At(side * buffer, height, FrameEnd * end), At(side * buffer, height, 7.98f * end), 0.13f, Black);
            model.Cylinder(At(side * buffer, height, 7.98f * end), At(side * buffer, height, 8.20f * end), 0.09f, Steel);
            model.Box(At(side * buffer, height, 8.24f * end), new Vector3(0.60f, 0.38f, 0.06f), Black);
            foreach (var (at, tap) in new[] { (0.34f, Red), (0.50f, Yellow) })
            {
                model.Bar(At(side * at, 1.12f, FrameEnd * end), At(side * at, 1.08f, 7.80f * end), 0.06f, tap);
                model.Bar(At(side * at, 1.08f, 7.78f * end), At(side * (at + 0.05f), 0.66f, 7.90f * end), 0.045f, Black);
            }
            // A small red tail lamp to hang up by hand.
            model.Cylinder(At(side * 1.02f - 0.10f, 0.68f, (FrameEnd + 0.06f) * end), At(side * 1.02f + 0.10f, 0.68f, (FrameEnd + 0.06f) * end), 0.06f, Red, 10);

            // Steps up to the door, the highest one in the frame.
            const float door = 6.12f;
            float step = side * 1.40f;
            foreach (float at in new[] { door - 0.24f, door + 0.24f })
                model.Bar(At(step, 0.42f, at * end), At(step, FrameBottom, at * end), 0.05f, Underframe);
            foreach (float tread in new[] { 0.46f, 0.82f })
            {
                model.Box(At(step, tread, door * end), new Vector3(0.24f, 0.04f, 0.46f), Underframe);
                model.Box(At(step + side * 0.125f, tread, door * end), new Vector3(0.015f, 0.045f, 0.46f), Yellow);
            }
            float frame = side * 1.476f;
            foreach (var (bottom, top, color, proud) in new[] { (1.26f, 1.48f, Black, 0.004f), (1.25f, 1.285f, Yellow, 0.01f) })
                model.Face(At(frame + side * proud, bottom, (door - 0.21f) * end), At(frame + side * proud, bottom, (door + 0.21f) * end),
                    At(frame + side * proud, top, (door + 0.21f) * end), At(frame + side * proud, top, (door - 0.21f) * end), way, color);
        }
        // Coupling hook.
        model.Box(At(0f, 1.02f, (FrameEnd + 0.03f) * end), new Vector3(0.42f, 0.34f, 0.06f), Black);
        model.Box(At(0f, 1.02f, 7.90f * end), new Vector3(0.09f, 0.2f, 0.45f), Underframe);
        model.Bar(At(0f, 0.96f, 7.90f * end), At(0f, 0.48f, 7.86f * end), 0.07f, Underframe);
    }

    private static void AddFrame(ModelBuilder model, Paint paint)
    {
        model.Box(At(0f, (FrameBottom + FrameTop) / 2f, 0f), new Vector3(2.95f, FrameTop - FrameBottom, 2f * FrameEnd), paint.Frame);
        foreach (int side in new[] { -1, 1 })
        {
            // Jacking points above the bogies.
            foreach (int end in new[] { -1, 1 })
                model.Cylinder(At(side * 1.47f, 1.37f, PivotSpacing / 2f * end), At(side * 1.55f, 1.37f, PivotSpacing / 2f * end), 0.09f, paint.Frame.Darkened(0.2f), 14);
            // Battery boxes with warning signs.
            for (int i = 0; i < 3; i++)
            {
                float at = 1.0f - i * 1.12f;
                model.Box(At(side * 1.22f, 0.70f, at), new Vector3(0.10f, 0.72f, 1.04f), Underframe.Lightened(0.05f));
                model.Box(At(side * 1.275f, 0.92f, at), new Vector3(0.015f, 0.05f, 0.34f), Black);
                if (i < 2)
                    model.Box(At(side * 1.275f, 0.66f, at), new Vector3(0.015f, 0.14f, 0.12f), Yellow);
            }
        }
        model.Box(At(0f, 0.68f, -0.12f), new Vector3(2.36f, 0.86f, 3.4f), Underframe);
        foreach (float at in new[] { 2.16f, -2.18f })
            model.Cylinder(At(-1.25f, 0.84f, at), At(1.25f, 0.84f, at), 0.29f, Underframe.Lightened(0.08f), 16);
    }

    private static Mesh BuildBogie()
    {
        var model = new ModelBuilder();
        foreach (int side in new[] { -1, 1 })
        {
            // The frame hangs lower between the axles.
            model.Box(At(side * 1.06f, 0.62f, 0f), new Vector3(0.14f, 0.26f, 1.35f), Underframe);
            foreach (int axle in new[] { -1, 1 })
            {
                float at = axle * AxleSpacing / 2f;
                model.Bar(At(side * 1.06f, 0.62f, axle * 0.60f), At(side * 1.06f, 0.84f, axle * 1.0f), 0.18f, Underframe);
                model.Box(At(side * 1.06f, 0.86f, axle * 1.42f), new Vector3(0.14f, 0.20f, 0.96f), Underframe);
                model.Cylinder(At(side * (WheelCentre - 0.07f), WheelRadius, at), At(side * (WheelCentre + 0.07f), WheelRadius, at), WheelRadius, Steel, 24);
                model.Cylinder(At(side * WheelCentre, WheelRadius, at), At(side * (WheelCentre + 0.075f), WheelRadius, at), WheelRadius - 0.08f, Underframe, 24);
                model.Cylinder(At(side * (WheelCentre + 0.07f), WheelRadius, at), At(side * 1.05f, WheelRadius, at), 0.13f, Steel);
                model.Box(At(side * 1.10f, WheelRadius, at), new Vector3(0.18f, 0.32f, 0.36f), Black);
                model.Cylinder(At(side * 1.10f, 0.64f, at), At(side * 1.10f, 0.80f, at), 0.10f, Steel, 10);
                // Springs carrying the body.
                model.Cylinder(At(side * 1.10f, 0.72f, axle * 0.42f), At(side * 1.10f, 1.14f, axle * 0.42f), 0.15f, Steel, 12);
            }
        }
        foreach (int axle in new[] { -1, 1 })
        {
            float at = axle * AxleSpacing / 2f;
            model.Cylinder(At(-WheelCentre, WheelRadius, at), At(WheelCentre, WheelRadius, at), 0.09f, Steel);
            model.Box(At(0f, 0.55f, at - axle * 0.5f), new Vector3(1.1f, 0.5f, 0.65f), Underframe);
        }
        model.Box(At(0f, 0.72f, 0f), new Vector3(2.1f, 0.24f, 0.5f), Underframe);
        return model.Build();
    }

    private void AddText(Paint paint)
    {
        var narrow = Lettering(new Vector2(0.8f, 0f), 0.7f);
        foreach (int way in new[] { -1, 1 })
        {
            AddLabel(paint.Number, At(0f, 1.39f, (FrameEnd + 0.04f) * way), Ahead(way), paint.HasPlate ? 0.16f : 0.21f, White, narrow);
            AddCeskeDrahyLogo(At(0f, 2.10f, (LowerLength(2.10f) + 0.09f) * way), Ahead(way), 0.34f, paint.EndLogo);
            AddLabel($"CZ-ČD 92 54 2 {paint.Number}", At(way * 1.485f, 1.37f, -0.9f), Aside(way), 0.16f, White, narrow);

            // Always at the rear end, whichever side one stands on.
            float wall = way * (HalfWidth + 0.03f);
            if (paint.HasName)
            {
                AddCeskeDrahyLogo(At(wall, 2.20f, way > 0 ? -5.30f : -3.75f), Aside(way), 0.46f, White);
                float text = way > 0 ? -5.02f : -4.03f;
                AddLabel("České dráhy", At(wall, 2.24f, text), Aside(way), 0.25f, White, narrow).HorizontalAlignment = HorizontalAlignment.Left;
                AddLabel("Národní dopravce", At(wall, 2.05f, text), Aside(way), 0.10f, White, narrow).HorizontalAlignment = HorizontalAlignment.Left;
            }
            else
            {
                AddCeskeDrahyLogo(At(wall, 2.12f, -3.45f), Aside(way), 0.62f, White);
                AddLabel(paint.Number, At(way * (HalfWidth + 0.045f), 2.36f, PlateAt), Aside(way), 0.14f, White, narrow);
            }
        }
    }
}
