using Godot;
using static Slopsim.ModelBuilder;

namespace Slopsim.Trains;

/// <summary>
/// Flat wagon Rmms of ELZEL with stanchions that fold down along the side, empty. Heights are above the rail top.
/// 14.60 m over buffers, pivots 9 m apart and 12.6 m to load are its lettering; the rest is measured on a photograph
/// of 33 54 3959 009-2, with the four axles as the scale.
/// </summary>
public partial class FlatWagonModel : VehicleModel
{
    public const float Length = 14.60f;
    private const float HalfFrame = 6.68f;
    private const float HalfDeck = 6.30f;
    private const float HalfWidth = 1.40f;
    private const float DeckTop = 1.27f;
    private const float FrameBottom = 0.88f;
    private const float StanchionLength = 1.60f;
    // Stanchions turn around a bolt this high.
    private const float BoltHeight = 1.09f;
    private static readonly float[] Bolts = [0.35f, 2.55f, 4.75f];

    private static readonly Color Black = new(0.115f, 0.115f, 0.125f);
    private static readonly Color Lid = new(0.17f, 0.17f, 0.18f);
    private static readonly Color Blue = new("#2f7cba");
    private static readonly Color Wood = new("#83725c");
    private static readonly Color Yellow = new(0.93f, 0.69f, 0.09f);
    private static readonly Color White = new(0.90f, 0.91f, 0.92f);

    private static Mesh? _bodyMesh;

    public FlatWagonModel()
    {
        Assemble(_bodyMesh ??= BuildBody(), FreightParts.Bogie);
        AddText();
    }

    private static Mesh BuildBody()
    {
        var model = new ModelBuilder();
        // Planks across, no two neighbours alike.
        const int planks = 42;
        for (int i = 0; i < planks; i++)
            model.Box(At(0f, DeckTop - 0.03f, (i + 0.5f) * 2f * HalfDeck / planks - HalfDeck), new Vector3(2f * HalfWidth - 0.10f, 0.06f, 2f * HalfDeck / planks - 0.015f),
                Wood.Darkened(i * 7 % 5 * 0.045f));
        model.Box(At(0f, 1.16f, 0f), new Vector3(2f * HalfWidth - 0.12f, 0.10f, 2f * HalfDeck), Black);
        model.Box(At(0f, 1.00f, 0f), new Vector3(0.7f, 0.34f, 2f * HalfFrame - 0.2f), Black);
        for (int i = -4; i <= 4; i++)
            model.Box(At(0f, 1.05f, i * 1.35f), new Vector3(2.7f, 0.18f, 0.10f), Black);
        foreach (int side in new[] { -1, 1 })
            AddSide(model, side);
        foreach (int end in new[] { -1, 1 })
        {
            // The flap of the end lies flat and carries the load over the buffers.
            model.Box(new Transform3D(new Basis(Vector3.Right, end * 0.06f), At(0f, DeckTop - 0.005f, end * 6.52f)), new Vector3(2.62f, 0.05f, 0.44f), Blue);
            foreach (float at in new[] { -1.05f, -0.35f, 0.35f, 1.05f })
                model.Box(At(at, DeckTop - 0.09f, end * 6.50f), new Vector3(0.08f, 0.14f, 0.38f), Blue.Darkened(0.15f));
            FreightParts.AddEndGear(model, end, HalfFrame, Length / 2f, Black);
        }
        FreightParts.AddBrakeGear(model);
        return model.Build();
    }

    private static void AddSide(ModelBuilder model, int side)
    {
        var wall = SideWall(side, HalfWidth);
        void Beam(float x, float y, float width, float height, float back, float front, Color color) =>
            model.Box(wall * new Transform3D(Basis.Identity, new Vector3(x, y, (back + front) / 2f)), new Vector3(width, height, front - back), color);

        // Sole bar: a channel, open outwards.
        Beam(0f, (FrameBottom + DeckTop) / 2f, 2f * HalfFrame, DeckTop - FrameBottom - 0.02f, -0.10f, -0.04f, Black);
        Beam(0f, DeckTop - 0.03f, 2f * HalfFrame, 0.06f, -0.05f, 0.02f, Lid);
        Beam(0f, FrameBottom + 0.02f, 2f * HalfFrame, 0.04f, -0.10f, 0.02f, Lid);

        foreach (int end in new[] { -1, 1 })
        {
            foreach (float at in Bolts)
            {
                // Two are up on the left, as on the photograph; the others lie towards the ends.
                bool isUp = end < 0 && at > 1f;
                AddStanchion(model, wall, end * at, isUp ? 0f : -end * Mathf.Pi / 2f);
                Beam(end * at, BoltHeight, 0.24f, 0.30f, -0.04f, 0.025f, Lid);
            }
            // Levers that lock them.
            foreach (float at in new[] { 1.15f, 3.35f, 5.55f })
                model.Slab(wall, Rounded(0.035f, new Vector2(end * at, 0.93f), new Vector2(0.075f, 0.20f)), 0f, 0.05f, Yellow);
            FreightParts.AddHook(model, wall, end * 4.5f, 0.80f);
        }
        // The board with the number and the small ones beside it hang from the frame.
        Beam(0.95f, 0.64f, 1.24f, 0.46f, -0.06f, -0.03f, Black);
        foreach (float at in new[] { 0.45f, 1.45f })
            Beam(at, 0.87f, 0.05f, 0.10f, -0.08f, -0.05f, Lid);
        Beam(-1.75f, 0.66f, 0.42f, 0.42f, -0.06f, -0.03f, Black);
        Beam(-2.75f, 0.70f, 0.75f, 0.20f, -0.06f, -0.03f, White);
        foreach (var (at, color) in new[] { (-3.02f, new Color(0.78f, 0.12f, 0.12f)), (-2.75f, Yellow), (-2.48f, new Color(0.78f, 0.12f, 0.12f)) })
            model.Bar(wall * new Vector3(at, 0.76f, 0f), wall * new Vector3(at + 0.08f, 0.62f, 0f), 0.05f, color);
        Beam(0.55f, 0.95f, 0.30f, 0.09f, -0.05f, -0.03f, White);
        FreightParts.AddHandWheel(model, wall, 2.05f, 0.62f, 0.02f);
    }

    /// <summary>A tapered post with an eye at its tip, turned around its bolt.</summary>
    private static void AddStanchion(ModelBuilder model, Transform3D wall, float along, float turn)
    {
        var place = wall * new Transform3D(new Basis(Vector3.Back, turn), new Vector3(along, BoltHeight, 0f));
        model.Slab(place, [new(-0.075f, -0.13f), new(0.075f, -0.13f), new(0.075f, 0.35f), new(0.035f, StanchionLength), new(-0.035f, StanchionLength), new(-0.075f, 0.35f)],
            0.03f, 0.10f, Blue);
        model.Cylinder(place * new Vector3(0f, 0f, 0.02f), place * new Vector3(0f, 0f, 0.125f), 0.045f, Blue.Darkened(0.25f), 10);
        model.Bar(place * new Vector3(0f, StanchionLength, 0.065f), place * new Vector3(0f, StanchionLength + 0.07f, 0.065f), 0.03f, Blue);
    }

    private void AddText()
    {
        var narrow = Lettering(new Vector2(0.88f, 0f), 0.5f);
        foreach (int side in new[] { -1, 1 })
        {
            var wall = SideWall(side, HalfWidth);
            void Write(string text, float x, float y, float height, float proud = -0.032f) =>
                AddLabel(text, wall * new Vector3(x, y, proud), Aside(side), height, White, narrow).HorizontalAlignment = HorizontalAlignment.Left;
            Write("33  54  3959 009-2", 0.38f, 0.73f, 0.125f, -0.022f);
            Write("RIV  CZ-ELZEL  Rmms", 0.38f, 0.55f, 0.125f, -0.022f);
            foreach (var (text, x, y, height) in new[]
            {
                ("R 150 m", -6.45f, 1.10f, 0.09f), ("33 54 3959 009-2", -5.95f, 1.10f, 0.08f), ("|← 14,60 m →|", -4.20f, 1.12f, 0.08f), ("12,6 m", -3.40f, 1.12f, 0.08f),
                ("A  B  C\n120  0,0 t", -1.98f, 0.66f, 0.08f), ("20 260 kg\n24,0 t", 2.00f, 1.08f, 0.07f), ("|← 9,00 m →|", 3.55f, 0.97f, 0.08f),
            })
                Write(text, x, y, height, y < 0.8f ? -0.022f : -0.032f);
        }
    }
}
