using Godot;
using Slopsim.Tracks;
using static Slopsim.ModelBuilder;

namespace Slopsim.Trains;

/// <summary>What shunting locomotives have in common: bogies, gear on the ends, louvres, railings, lamps. Heights are above the rail top.</summary>
public static class ShunterParts
{
    private const float WheelCentre = 0.75f;

    private static readonly Color Black = new(0.09f, 0.09f, 0.10f);
    private static readonly Color Dark = new(0.17f, 0.17f, 0.17f);
    private static readonly Color Steel = new(0.44f, 0.43f, 0.42f);
    private static readonly Color Red = new(0.78f, 0.13f, 0.12f);
    private static readonly Color Yellow = new(0.93f, 0.70f, 0.10f);
    private static readonly Color Insulator = new(0.36f, 0.24f, 0.20f);
    private static readonly Color Lit = new(1f, 0.97f, 0.85f);
    private static readonly Color Unlit = new(0.62f, 0.64f, 0.64f);
    private static readonly Color TailLit = new(0.95f, 0.10f, 0.08f);
    private static readonly Color TailUnlit = new(0.42f, 0.10f, 0.09f);

    /// <summary>Two axles in a frame of heavy plates, lower in the middle.</summary>
    public static Mesh BuildBogie(float axleSpacing, float radius, Color frame)
    {
        var model = new ModelBuilder();
        float half = axleSpacing / 2f, reach = half + 0.52f;
        foreach (int side in new[] { -1, 1 })
        {
            var wall = SideWall(side, 1.10f);
            model.Slab(wall, [new(-reach, 0.90f), new(reach, 0.90f), new(reach, 0.76f), new(half * 0.45f, 0.40f), new(-half * 0.45f, 0.40f), new(-reach, 0.76f)], -0.06f, 0.06f, frame);
            model.Box(At(side * 1.10f, 0.91f, 0f), new Vector3(0.22f, 0.04f, 2f * reach), frame.Darkened(0.15f));
            foreach (int end in new[] { -1, 1 })
            {
                float at = end * half;
                model.Cylinder(At(side * (WheelCentre - 0.07f), radius, at), At(side * (WheelCentre + 0.07f), radius, at), radius, Steel, 24);
                model.Cylinder(At(side * WheelCentre, radius, at), At(side * (WheelCentre + 0.075f), radius, at), radius - 0.08f, Dark, 24);
                model.Cylinder(At(side * (WheelCentre + 0.07f), radius, at), At(side * 1.23f, radius, at), 0.17f, Dark, 14, Steel.Darkened(0.2f));
                model.Box(At(side * 1.12f, radius - 0.02f, at), new Vector3(0.18f, 0.30f, 0.42f), Dark);
                foreach (float spring in new[] { -0.31f, 0.31f })
                    for (int coil = 0; coil < 4; coil++)
                        model.Cylinder(At(side * 1.13f, radius - 0.12f + coil * 0.08f, at + spring), At(side * 1.13f, radius - 0.075f + coil * 0.08f, at + spring), 0.09f, Steel, 10);
                // Springs under the body, and the bolts of the brake.
                foreach (float spring in new[] { 0.28f, 0.62f })
                    model.Cylinder(At(side * 1.10f, 0.90f, end * spring), At(side * 1.10f, 1.20f, end * spring), 0.13f, Dark, 12);
                model.Cylinder(wall * new Vector3(end * 0.42f, 0.56f, 0.05f), wall * new Vector3(end * 0.42f, 0.56f, 0.09f), 0.07f, frame.Darkened(0.35f), 12);
            }
        }
        foreach (int end in new[] { -1, 1 })
        {
            model.Cylinder(At(-WheelCentre, radius, end * half), At(WheelCentre, radius, end * half), 0.09f, Steel);
            model.Box(At(0f, 0.55f, end * (half - 0.45f)), new Vector3(1.1f, 0.5f, 0.65f), Dark);
        }
        model.Box(At(0f, 0.74f, 0f), new Vector3(2.1f, 0.26f, 0.6f), Dark);
        return model.Build();
    }

    /// <summary>Buffers, coupling and hoses on the outside of a headstock.</summary>
    public static void AddEndGear(ModelBuilder model, int end, float halfFrame, float halfLength, float height, Color? edge = null)
    {
        Vector3 Place(float right, float up, float along) => At(right, up, end * along);
        foreach (int side in new[] { -1, 1 })
        {
            const float across = 0.875f;
            model.Box(Place(side * across, height, halfFrame + 0.02f), new Vector3(0.40f, 0.36f, 0.04f), Black);
            model.Cylinder(Place(side * across, height, halfFrame), Place(side * across, height, halfLength - 0.26f), 0.13f, Dark);
            model.Cylinder(Place(side * across, height, halfLength - 0.26f), Place(side * across, height, halfLength - 0.06f), 0.09f, Steel);
            if (edge is { } white)
                model.Box(Place(side * across, height, halfLength - 0.045f), new Vector3(0.62f, 0.40f, 0.05f), white);
            model.Box(Place(side * across, height, halfLength - 0.03f), edge == null ? new Vector3(0.60f, 0.38f, 0.06f) : new Vector3(0.52f, 0.30f, 0.06f), Black);
            foreach (var (at, tap) in new[] { (0.30f, Red), (0.46f, Yellow) })
            {
                model.Bar(Place(side * at, height + 0.10f, halfFrame), Place(side * at, height + 0.05f, halfFrame + 0.17f), 0.06f, tap);
                model.Bar(Place(side * at, height + 0.05f, halfFrame + 0.16f), Place(side * (at + 0.05f), height - 0.38f, halfFrame + 0.24f), 0.045f, Black);
                model.Bar(Place(side * (at + 0.05f), height - 0.38f, halfFrame + 0.24f), Place(side * (at + 0.12f), height - 0.30f, halfFrame + 0.05f), 0.045f, Black);
            }
        }
        model.Box(Place(0f, height - 0.02f, halfFrame + 0.03f), new Vector3(0.40f, 0.32f, 0.06f), Black);
        model.Box(Place(0f, height - 0.02f, halfFrame + 0.22f), new Vector3(0.09f, 0.18f, 0.40f), Steel);
        model.Bar(Place(0f, height - 0.06f, halfFrame + 0.24f), Place(0f, height - 0.52f, halfFrame + 0.18f), 0.07f, Dark);
    }

    /// <summary>A panel of slats on a wall, around a point.</summary>
    public static void AddLouvre(ModelBuilder model, Transform3D wall, float x, float y, float width, float height, Color color, float proud = 0f)
    {
        void Beam(float up, float wide, float tall, float back, float front, Color paint) =>
            model.Box(wall * new Transform3D(Basis.Identity, new Vector3(x, up, proud + (back + front) / 2f)), new Vector3(wide, tall, front - back), paint);
        Beam(y, width, height, 0f, 0.012f, color.Darkened(0.55f));
        int slats = Mathf.Max(2, Mathf.RoundToInt(height / 0.085f));
        for (int i = 0; i < slats; i++)
            Beam(y - height / 2f + height * (i + 0.5f) / slats, width, height / slats * 0.55f, 0f, 0.035f, color);
    }

    /// <summary>A rail through these points.</summary>
    public static void AddRail(ModelBuilder model, Color color, params Vector3[] points)
    {
        for (int i = 0; i + 1 < points.Length; i++)
            model.Bar(points[i], points[i + 1], 0.036f, color);
    }

    /// <summary>A lamp on a wall: white ones shine at the front and red ones at the rear.</summary>
    public static void AddLamp(ModelBuilder model, Transform3D wall, int end, float x, float y, float radius, bool isTail)
    {
        bool isLit = isTail == end < 0;
        var colour = isTail ? isLit ? TailLit : TailUnlit : isLit ? Lit : Unlit;
        model.Cylinder(wall * new Vector3(x, y, -0.03f), wall * new Vector3(x, y, 0.05f), radius, Black, 16);
        model.Cylinder(wall * new Vector3(x, y, 0f), wall * new Vector3(x, y, 0.06f), radius * 0.76f, Black, 16, colour, isLit);
    }

    /// <summary>Steps between two sides, seen from beside the locomotive.</summary>
    public static void AddSteps(ModelBuilder model, int side, float along, float width, float[] treads, Color frame, Color edge, float halfWidth = 1.42f)
    {
        foreach (float at in new[] { along - width / 2f, along + width / 2f })
            model.Box(At(side * (halfWidth - 0.10f), (treads[0] + 1.2f) / 2f, at), new Vector3(0.24f, 1.24f - treads[0], 0.03f), frame);
        foreach (float tread in treads)
        {
            model.Box(At(side * (halfWidth - 0.10f), tread, along), new Vector3(0.24f, 0.035f, width), Steel);
            model.Box(At(side * (halfWidth + 0.025f), tread, along), new Vector3(0.015f, 0.045f, width), edge);
        }
    }

    /// <summary>A pantograph on insulators with its hinge at a place, folded over the roof the other way or raised to the wire.</summary>
    public static Mesh BuildPantograph(bool raised, float roof, float hinge, Color color)
    {
        var model = new ModelBuilder();
        const float lowerArm = 1.55f, upperArm = 1.70f;
        float baseHeight = roof + 0.24f, headHeight = raised ? TrackView.WireHeight - TrackView.RailTop - 0.03f : baseHeight + 0.30f;
        var foot = At(0f, baseHeight, hinge);
        var knee = At(0f, baseHeight + 0.16f, hinge - 1.54f);
        var head = At(0f, headHeight, hinge + 0.12f);
        if (raised)
        {
            float rise = headHeight - baseHeight;
            float along = (lowerArm * lowerArm - upperArm * upperArm + rise * rise) / (2f * rise);
            knee = At(0f, baseHeight + along, hinge - Mathf.Sqrt(Mathf.Max(0f, lowerArm * lowerArm - along * along)));
            head = At(0f, headHeight, hinge);
        }
        foreach (int side in new[] { -1, 1 })
        {
            foreach (float at in new[] { 0.10f, -1.0f })
                AddInsulator(model, side * 0.5f, roof, roof + 0.20f, hinge + at);
            model.Bar(At(side * 0.5f, baseHeight, hinge + 0.2f), At(side * 0.5f, baseHeight, hinge - 1.1f), 0.07f, color);
            model.Bar(knee + new Vector3(side * 0.08f, 0f, 0f), head + new Vector3(side * 0.32f, -0.05f, 0f), 0.04f, color);
        }
        foreach (float at in new[] { 0f, -1.0f })
            model.Bar(At(-0.5f, baseHeight, hinge + at), At(0.5f, baseHeight, hinge + at), 0.07f, color);
        model.Bar(foot, knee, 0.10f, color);
        foreach (float at in new[] { -0.14f, 0.14f })
        {
            var strip = head + At(0f, 0f, at);
            model.Bar(strip + new Vector3(-0.55f, 0f, 0f), strip + new Vector3(0.55f, 0f, 0f), 0.045f, Black);
            foreach (int side in new[] { -1, 1 })
                model.Bar(strip + new Vector3(side * 0.55f, 0f, 0f), strip + new Vector3(side * 0.88f, -0.24f, 0f), 0.035f, color);
        }
        return model.Build();
    }

    public static void AddInsulator(ModelBuilder model, float across, float bottom, float top, float along)
    {
        model.Cylinder(At(across, bottom, along), At(across, top, along), 0.05f, Insulator, 8);
        for (float rib = bottom + 0.04f; rib < top - 0.02f; rib += 0.055f)
            model.Cylinder(At(across, rib, along), At(across, rib + 0.02f, along), 0.085f, Insulator, 10);
    }
}
