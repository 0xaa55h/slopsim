using Godot;
using static Slopsim.ModelBuilder;

namespace Slopsim.Trains;

/// <summary>
/// What freight wagons have in common: the bogie Y25 with axles 1.8 m apart and wheels of 0.92 m, the gear on
/// their ends, hooks and the wheel of the hand brake. Heights are above the rail top.
/// </summary>
public static class FreightParts
{
    public const float PivotSpacing = 9f;
    private const float AxleSpacing = 1.8f;
    private const float WheelRadius = 0.46f;
    private const float WheelCentre = 0.75f;
    private const float BufferHeight = 1.05f;

    private static readonly Color Dark = new(0.13f, 0.13f, 0.135f);
    private static readonly Color Black = new(0.09f, 0.09f, 0.10f);
    private static readonly Color Cast = new(0.22f, 0.21f, 0.205f);
    private static readonly Color Steel = new(0.40f, 0.39f, 0.38f);
    private static readonly Color Yellow = new(0.93f, 0.69f, 0.09f);
    private static readonly Color Red = new(0.76f, 0.15f, 0.14f);

    private static Mesh? _bogie;

    public static Mesh Bogie => _bogie ??= BuildBogie();

    private static Mesh BuildBogie()
    {
        var model = new ModelBuilder();
        foreach (int side in new[] { -1, 1 })
        {
            var wall = SideWall(side, 1.02f);
            // The side frame hangs down between the axles.
            model.Box(At(side * 1.02f, 0.83f, 0f), new Vector3(0.14f, 0.10f, 2.55f), Dark);
            model.Slab(wall, [new(-0.62f, 0.82f), new(0.62f, 0.82f), new(0.58f, 0.68f), new(0.30f, 0.46f), new(-0.30f, 0.46f), new(-0.58f, 0.68f)], -0.05f, 0.05f, Dark);
            foreach (int half in new[] { -1, 1 })
                model.Slab(wall, Rounded(0.03f, new Vector2(half * 0.20f, 0.66f), new Vector2(0.30f, 0.16f)), 0f, 0.055f, Black);
            model.Bar(wall * new Vector3(-0.30f, 0.46f, 0.05f), wall * new Vector3(0.30f, 0.46f, 0.05f), 0.05f, Cast);
            foreach (int end in new[] { -1, 1 })
            {
                model.Bar(wall * new Vector3(end * 0.30f, 0.46f, 0.05f), wall * new Vector3(end * 0.60f, 0.72f, 0.05f), 0.05f, Cast);
                float at = end * AxleSpacing / 2f;
                model.Cylinder(At(side * (WheelCentre - 0.065f), WheelRadius, at), At(side * (WheelCentre + 0.065f), WheelRadius, at), WheelRadius, Steel, 24);
                model.Cylinder(At(side * WheelCentre, WheelRadius, at), At(side * (WheelCentre + 0.07f), WheelRadius, at), WheelRadius - 0.07f, Dark, 24);
                // Axle box on a cradle between two pairs of springs, one inside the other.
                model.Box(At(side * 1.03f, 0.50f, at), new Vector3(0.22f, 0.30f, 0.30f), Cast);
                model.Cylinder(At(side * 1.03f, WheelRadius, at), At(side * 1.17f, WheelRadius, at), 0.115f, Cast, 14, Steel);
                model.Box(At(side * 1.03f, 0.31f, at), new Vector3(0.20f, 0.05f, 0.80f), Cast);
                model.Bar(At(side * 1.05f, 0.62f, at), At(side * 1.05f, 0.86f, at), 0.07f, Cast);
                foreach (float spring in new[] { -0.28f, 0.28f })
                {
                    model.Cylinder(At(side * 1.03f, 0.33f, at + spring), At(side * 1.03f, 0.78f, at + spring), 0.055f, Black, 8);
                    for (int coil = 0; coil < 5; coil++)
                        model.Cylinder(At(side * 1.03f, 0.35f + coil * 0.082f, at + spring), At(side * 1.03f, 0.39f + coil * 0.082f, at + spring), 0.105f, Steel, 10);
                }
                // Brake blocks on both sides of the wheel.
                foreach (int block in new[] { -1, 1 })
                    model.Box(At(side * WheelCentre, 0.50f, at + block * 0.49f), new Vector3(0.09f, 0.28f, 0.06f), Cast);
            }
        }
        foreach (int end in new[] { -1, 1 })
        {
            float at = end * AxleSpacing / 2f;
            model.Cylinder(At(-WheelCentre, WheelRadius, at), At(WheelCentre, WheelRadius, at), 0.08f, Steel);
            model.Box(At(0f, 0.82f, end * 1.24f), new Vector3(2.0f, 0.10f, 0.08f), Dark);
        }
        model.Box(At(0f, 0.72f, 0f), new Vector3(2.0f, 0.26f, 0.36f), Dark);
        return model.Build();
    }

    /// <summary>Headstock with buffers, coupling, brake pipe and the steps of the shunter. The end is where the headstock stands.</summary>
    public static void AddEndGear(ModelBuilder model, int end, float halfEnd, float halfLength, Color headstock)
    {
        Vector3 Place(float right, float up, float out_) => At(right, up, end * (halfEnd + out_));
        model.Box(Place(0f, 1.06f, -0.06f), new Vector3(2.7f, 0.34f, 0.12f), headstock);
        float reach = halfLength - halfEnd;
        foreach (int side in new[] { -1, 1 })
        {
            const float across = 0.875f;
            model.Box(Place(side * across, BufferHeight, 0.02f), new Vector3(0.38f, 0.32f, 0.04f), Dark);
            model.Cylinder(Place(side * across, BufferHeight, 0f), Place(side * across, BufferHeight, reach * 0.62f), 0.13f, Dark);
            model.Cylinder(Place(side * across, BufferHeight, reach * 0.62f), Place(side * across, BufferHeight, reach - 0.05f), 0.10f, Steel);
            model.Cylinder(Place(side * across, BufferHeight, reach - 0.05f), Place(side * across, BufferHeight, reach), 0.225f, Dark, 18);
            // Step and handle under the corner.
            foreach (float at in new[] { 1.08f, 1.36f })
                model.Bar(Place(side * at, 0.90f, -0.12f), Place(side * at, 0.50f, -0.12f), 0.035f, Dark);
            model.Box(Place(side * 1.22f, 0.50f, -0.12f), new Vector3(0.32f, 0.03f, 0.22f), Steel);
            model.Bar(Place(side * 0.45f, 0.86f, 0.12f), Place(side * 1.05f, 0.86f, 0.12f), 0.03f, Dark);
            // Brake hoses.
            model.Bar(Place(side * 0.32f, 0.96f, 0f), Place(side * 0.34f, 0.88f, 0.20f), 0.06f, Red);
            model.Bar(Place(side * 0.34f, 0.88f, 0.20f), Place(side * 0.36f, 0.52f, 0.24f), 0.045f, Black);
            model.Bar(Place(side * 0.36f, 0.52f, 0.24f), Place(side * 0.20f, 0.60f, 0.24f), 0.045f, Black);
        }
        // Hook with the screw coupling hanging down.
        model.Box(Place(0f, 1.02f, 0.14f), new Vector3(0.07f, 0.16f, 0.30f), Steel);
        model.Bar(Place(0f, 0.97f, 0.22f), Place(0f, 0.52f, 0.14f), 0.06f, Cast);
    }

    /// <summary>The wheel of the hand brake, standing out from a wall.</summary>
    public static void AddHandWheel(ModelBuilder model, Transform3D wall, float along, float height, float proud)
    {
        const float radius = 0.23f;
        const int pieces = 16;
        Vector3 Rim(float turn, float size) => wall * new Vector3(along + Mathf.Cos(turn) * size, height + Mathf.Sin(turn) * size, proud);
        for (int i = 0; i < pieces; i++)
            model.Bar(Rim(Mathf.Tau * i / pieces, radius), Rim(Mathf.Tau * (i + 1) / pieces, radius), 0.035f, Red);
        for (int i = 0; i < 3; i++)
            model.Bar(Rim(Mathf.Pi / 2f + Mathf.Tau * i / 3f, 0f), Rim(Mathf.Pi / 2f + Mathf.Tau * i / 3f, radius), 0.035f, Red);
        model.Cylinder(wall * new Vector3(along, height, proud - 0.35f), wall * new Vector3(along, height, proud + 0.03f), 0.04f, Red, 8);
    }

    /// <summary>A yellow hook for a rope or a crane.</summary>
    public static void AddHook(ModelBuilder model, Transform3D wall, float along, float height)
    {
        void Patch(float x, float y, float width, float tall) =>
            model.Slab(wall, Rounded(0.015f, new Vector2(along + x, height + y), new Vector2(width, tall)), 0f, 0.07f, Yellow);
        Patch(0f, 0.05f, 0.09f, 0.18f);
        Patch(0f, -0.05f, 0.26f, 0.05f);
        foreach (int way in new[] { -1, 1 })
            Patch(way * 0.115f, -0.015f, 0.04f, 0.09f);
    }

    /// <summary>Brake gear under the floor, between the bogies.</summary>
    public static void AddBrakeGear(ModelBuilder model)
    {
        model.Cylinder(At(-0.55f, 0.72f, 0.5f), At(-0.55f, 0.72f, 1.5f), 0.20f, Cast, 14);
        model.Cylinder(At(0.45f, 0.74f, -0.9f), At(0.45f, 0.74f, -0.35f), 0.17f, Dark.Lightened(0.05f), 14);
        model.Bar(At(0.45f, 0.72f, -0.35f), At(0.10f, 0.66f, 0.3f), 0.05f, Steel);
        foreach (int end in new[] { -1, 1 })
            model.Bar(At(0.10f, 0.66f, end * 0.3f), At(0.05f, 0.60f, end * 3.4f), 0.045f, Steel);
        model.Bar(At(-0.9f, 0.66f, 0.1f), At(0.9f, 0.66f, 0.1f), 0.06f, Dark);
    }
}
