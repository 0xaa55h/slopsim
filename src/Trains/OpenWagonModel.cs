using Godot;
using static Slopsim.ModelBuilder;

namespace Slopsim.Trains;

/// <summary>
/// Open wagon Eas-u of ČD Cargo with high walls and two doors on each side, empty. Heights are above the rail top.
/// 14.04 m over buffers and pivots 9 m apart (lettering and data sheet); the rest is measured on a photograph of
/// 31 54 5958 691-5, with the four axles as the scale.
/// </summary>
public partial class OpenWagonModel : VehicleModel
{
    public const float Length = 14.04f;
    private const float HalfLength = 6.40f;
    private const float HalfWidth = 1.42f;
    // Ribs stand out from the wall, one after each twelfth of the length.
    private const float RibDepth = 0.08f;
    private const float Pitch = HalfLength * 2f / 12f;
    private const float SillBottom = 1.00f;
    private const float Floor = 1.26f;
    private const float Top = 3.30f;

    private static readonly Color Brown = new("#70443f");
    private static readonly Color Rib = new("#613a36");
    private static readonly Color Gap = new("#38211f");
    private static readonly Color Inside = new("#5b3d35");
    private static readonly Color Rust = new("#6b4a38");
    private static readonly Color Metal = new(0.30f, 0.24f, 0.23f);
    private static readonly Color Underframe = new(0.14f, 0.13f, 0.13f);
    private static readonly Color Cream = new("#eadfb4");

    private static Mesh? _bodyMesh;

    public OpenWagonModel()
    {
        Assemble(_bodyMesh ??= BuildBody(), FreightParts.Bogie);
        AddText();
    }

    private static Mesh BuildBody()
    {
        const float wall = 0.05f;
        var model = new ModelBuilder();
        foreach (int side in new[] { -1, 1 })
        {
            model.Box(At(side * (HalfWidth - wall / 2f), (Floor + Top) / 2f, 0f), new Vector3(wall, Top - Floor, 2f * HalfLength), Brown);
            // What is seen from above, darker than outside.
            float inner = HalfWidth - wall - 0.004f;
            model.Face(At(side * inner, Floor, -HalfLength), At(side * inner, Floor, HalfLength), At(side * inner, Top, HalfLength), At(side * inner, Top, -HalfLength), At(-side, 0f, 0f), Inside);
            AddSide(model, side);
        }
        foreach (int end in new[] { -1, 1 })
        {
            model.Box(At(0f, (Floor + Top) / 2f, end * (HalfLength - wall / 2f)), new Vector3(2f * HalfWidth, Top - Floor, wall), Brown);
            float inner = HalfLength - wall - 0.004f;
            model.Face(At(-HalfWidth, Floor, end * inner), At(HalfWidth, Floor, end * inner), At(HalfWidth, Top, end * inner), At(-HalfWidth, Top, end * inner), At(0f, 0f, -end), Inside);
            AddEnd(model, end);
        }
        // Floor of steel plates.
        for (int i = 0; i < 12; i++)
            model.Box(At(0f, Floor - 0.02f, (i - 5.5f) * (Pitch - 0.002f)), new Vector3(2f * HalfWidth, 0.06f, Pitch - 0.002f), i % 2 == 0 ? Rust : Rust.Darkened(0.08f));
        model.Box(At(0f, 1.04f, 0f), new Vector3(0.7f, 0.36f, 2f * HalfLength - 0.3f), Underframe);
        for (int i = -4; i <= 4; i++)
            model.Box(At(0f, 1.11f, i * 1.2f), new Vector3(2.7f, 0.18f, 0.10f), Underframe);
        FreightParts.AddBrakeGear(model);
        return model.Build();
    }

    private static void AddSide(ModelBuilder model, int side)
    {
        var wall = SideWall(side, HalfWidth);
        void Beam(float x, float y, float width, float height, float proud, Color color) =>
            model.Box(wall * new Transform3D(Basis.Identity, new Vector3(x, y, proud / 2f)), new Vector3(width, height, proud), color);

        Beam(0f, (SillBottom + Floor) / 2f, 2f * HalfLength, Floor - SillBottom, 0.05f, Brown.Darkened(0.04f));
        Beam(0f, Top - 0.05f, 2f * HalfLength + 0.04f, 0.12f, RibDepth + 0.03f, Rib.Lightened(0.05f));
        for (int i = -6; i <= 6; i++)
        {
            // The middle of a door has none.
            if (Mathf.Abs(i) == 3)
                continue;
            float at = Mathf.Clamp(i * Pitch, -HalfLength + 0.05f, HalfLength - 0.05f);
            Beam(at, (1.04f + Top) / 2f, 0.09f, Top - 1.04f, RibDepth, Rib);
        }
        foreach (int end in new[] { -1, 1 })
        {
            // Gusset in the upper corner.
            float corner = end * (HalfLength - 0.09f);
            model.Slab(wall, [new(corner, 3.24f), new(corner - end * 0.26f, 3.24f), new(corner - end * 0.13f, 3.06f), new(corner, 2.88f)], 0f, RibDepth - 0.01f, Rib);
            AddDoor(model, wall, end * 3f * Pitch, Beam);
            FreightParts.AddHook(model, SideWall(side, HalfWidth + 0.03f), end * 5f, 1.00f);
            // Rings for ropes on the sill.
            foreach (float ring in new[] { 0.55f, 1.6f, 4.6f, 5.9f })
                Beam(end * ring, 1.13f, 0.035f, 0.10f, 0.08f, Metal);
            model.Bar(wall * new Vector3(end * 6.22f, 1.55f, 0.13f), wall * new Vector3(end * 6.22f, 2.35f, 0.13f), 0.028f, Rib.Lightened(0.08f));
            foreach (float height in new[] { 1.55f, 2.35f })
                model.Bar(wall * new Vector3(end * 6.22f, height, 0f), wall * new Vector3(end * 6.22f, height, 0.14f), 0.028f, Rib);
        }
        FreightParts.AddHandWheel(model, wall, -1.35f, 1.0f, 0.10f);
        // Frame for the label with the destination.
        Beam(-5.57f, 1.52f, 0.30f, 0.30f, 0.02f, Metal);
        Beam(-5.55f, 1.53f, 0.15f, 0.24f, 0.026f, new Color(0.86f, 0.87f, 0.88f));
    }

    /// <summary>Two leaves held by an upright bar where they meet.</summary>
    private static void AddDoor(ModelBuilder model, Transform3D wall, float middle, System.Action<float, float, float, float, float, Color> beam)
    {
        const float bottom = 1.40f, top = 3.08f, width = 0.90f, centre = (bottom + top) / 2f, tall = top - bottom;
        beam(middle, centre, 2f * width + 0.10f, tall + 0.06f, 0.012f, Gap);
        foreach (int leaf in new[] { -1, 1 })
        {
            float at = middle + leaf * (width / 2f + 0.02f);
            beam(at, centre, width, tall, 0.03f, Brown);
            foreach (int edge in new[] { -1, 1 })
            {
                beam(at + edge * (width / 2f - 0.04f), centre, 0.08f, tall, 0.055f, Rib);
                beam(at, centre + edge * (tall / 2f - 0.04f), width, 0.08f, 0.055f, Rib);
                // Hinges on the outer edge.
                beam(middle + leaf * (width + 0.03f), centre + edge * 0.58f, 0.16f, 0.09f, 0.075f, Rib.Darkened(0.15f));
            }
            // Handles.
            beam(middle + leaf * 0.10f, 2.08f, 0.05f, 0.42f, 0.13f, Metal);
        }
        model.Bar(wall * new Vector3(middle, 1.26f, 0.09f), wall * new Vector3(middle, 3.18f, 0.09f), 0.05f, Metal);
        foreach (float height in new[] { 1.30f, 1.62f, 2.86f, 3.14f })
            beam(middle, height, 0.12f, 0.07f, 0.12f, Metal);
        // The sill is deeper under a door.
        model.Slab(wall, [new(middle - 1.45f, SillBottom + 0.01f), new(middle + 1.45f, SillBottom + 0.01f), new(middle + 1.05f, 0.90f), new(middle - 1.05f, 0.90f)], 0f, 0.054f, Rib);
    }

    private static void AddEnd(ModelBuilder model, int end)
    {
        Vector3 Place(float right, float up, float proud) => At(right, up, end * (HalfLength + proud));
        void Beam(float right, float up, float width, float height, float proud, Color color) =>
            model.Box(Place(right, up, proud / 2f), new Vector3(width, height, proud), color);

        Beam(0f, Top - 0.05f, 2f * HalfWidth + 0.2f, 0.12f, 0.11f, Rib.Lightened(0.05f));
        foreach (float post in new[] { -HalfWidth + 0.05f, -0.48f, 0.48f, HalfWidth - 0.05f })
            Beam(post, (Floor + Top) / 2f, 0.09f, Top - Floor, 0.09f, Rib);
        Beam(0f, 2.12f, 2f * HalfWidth, 0.08f, 0.10f, Rib);
        Beam(0f, 2.98f, 2f * HalfWidth, 0.05f, 0.13f, Rib);
        Beam(0f, 1.30f, 2f * HalfWidth, 0.10f, 0.14f, Rib);
        foreach (int side in new[] { -1, 1 })
        {
            // Hinges of the flap and rungs to climb.
            Beam(side * 1.32f, 3.02f, 0.12f, 0.20f, 0.17f, Metal);
            foreach (float height in new[] { 1.65f, 2.40f, 2.72f })
                model.Bar(Place(side * 0.62f, height, 0.12f), Place(side * 1.20f, height, 0.12f), 0.028f, Rib.Lightened(0.1f));
        }
        model.Slab(new Transform3D(new Basis(At(-end, 0f, 0f), Vector3.Up, At(0f, 0f, end)), Place(0f, 0f, 0f)),
            [new(-0.09f, 2.52f), new(0.09f, 2.52f), new(0.045f, 2.60f), new(0f, 2.68f)], 0f, 0.02f, new Color(0.93f, 0.69f, 0.09f));
        FreightParts.AddEndGear(model, end, HalfLength, Length / 2f, Rib);
    }

    private void AddText()
    {
        var narrow = Lettering(new Vector2(0.86f, 0f), 0.5f);
        foreach (int side in new[] { -1, 1 })
        {
            var wall = SideWall(side, HalfWidth);
            void Write(string text, float x, float y, float height, float proud = 0.012f) =>
                AddLabel(text, wall * new Vector3(x, y, proud), Aside(side), height, Cream, narrow).HorizontalAlignment = HorizontalAlignment.Left;
            foreach (var (text, height) in new[] { ("31  RIV", 2.13f), ("54  CZ-ČDC", 1.95f), ("5958 691-5", 1.76f), ("Eas-u", 1.57f) })
                Write(text, -5.23f, height, 0.155f);
            foreach (var (text, y, height) in new[]
            {
                ("        A     B     C", 2.60f, 0.08f), ("S    42,0  50,0  57,0", 2.51f, 0.08f), ("120        0,0 t", 2.42f, 0.08f), ("35,5 m²  72,0 m³", 2.16f, 0.08f),
                ("21 960 kg", 1.86f, 0.08f), ("23,0 t", 1.77f, 0.08f), ("14,04 m", 1.57f, 0.08f),
            })
                Write(text, -6.15f, y, height);
            Write("31 54 5958 691-5", -5.95f, 1.18f, 0.08f, 0.055f);
            Write("|← 9,00 m →|", -0.45f, 1.18f, 0.08f, 0.055f);
            Write("UIC", 5.75f, 1.78f, 0.13f);
        }
    }
}
