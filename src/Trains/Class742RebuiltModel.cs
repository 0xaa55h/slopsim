using Godot;
using static Slopsim.ModelBuilder;

namespace Slopsim.Trains;

/// <summary>
/// Class 742.7 of ČD Cargo: class 742 rebuilt by CZ LOKO with a low hood and a tower cab. Frame, bogies and lengths are
/// those of <see cref="Class742Model"/>; everything above the frame is measured on one photograph of the right side,
/// with the four axles as the scale. The cab is nearer to the front.
/// </summary>
public partial class Class742RebuiltModel : VehicleModel
{
    internal const float CabFront = 4.25f;
    internal const float CabBack = 1.95f;
    /// <summary>The walls of the cab lean inwards above this.</summary>
    internal const float Waist = 3.05f;
    private const float FrameTop = Class742Model.FrameTop;
    private const float CabTop = 3.90f;
    private const float HoodEnd = 5.95f;
    private const float HoodWidth = 1.02f;
    private const float HoodTop = 3.34f;

    private static readonly Color Light = new("#1696d2");
    private static readonly Color Navy = new("#143f74");
    private static readonly Color Frame = new("#54544f");
    private static readonly Color Rail = new("#3c3e40");
    private static readonly Color Dark = new(0.13f, 0.13f, 0.14f);
    private static readonly Color Glass = new(0.15f, 0.20f, 0.24f);
    private static readonly Color Silver = new(0.68f, 0.68f, 0.66f);
    private static readonly Color Yellow = new("#e9b52a");
    private static readonly Color Plate = new("#c42a26");
    private static readonly Color White = new(0.93f, 0.94f, 0.95f);

    private static Mesh? _body, _bogie;

    public Class742RebuiltModel()
    {
        Assemble(_body ??= BuildBody(), _bogie ??= ShunterParts.BuildBogie(2.4f, 0.5f, Frame.Lightened(0.08f)));
        AddText();
    }

    protected override CabShape? Cab => CabShape.Class742Rebuilt;
    protected override CabShape? RearCab => CabShape.Class742RebuiltRear;

    internal static float CabWidth(float height) => 1.49f - Mathf.Max(0f, height - Waist) * 0.36f;

    private static Mesh BuildBody()
    {
        var model = new ModelBuilder();
        AddHood(model);
        AddCab(model);
        foreach (int end in new[] { -1, 1 })
            AddEnd(model, end);
        Class742Model.AddFrame(model, Frame, Rail, Yellow, Frame);
        Class742Model.AddTank(model, Frame.Darkened(0.05f));
        foreach (int side in new[] { -1, 1 })
        {
            // Air tank along the frame.
            model.Cylinder(At(side * 1.42f, 1.36f, -0.95f), At(side * 1.42f, 1.36f, 1.05f), 0.16f, Silver, 16);
            model.Box(At(side * 1.53f, 1.60f, 0f), new Vector3(0.02f, 0.03f, 10.5f), Frame.Darkened(0.2f));
        }
        return model.Build();
    }

    private static void AddHood(ModelBuilder model)
    {
        void Section(float from, float to, float top) =>
            model.Box(At(0f, (FrameTop + top) / 2f, (from + to) / 2f), new Vector3(2f * HoodWidth, top - FrameTop, to - from), Light);
        Section(CabFront, HoodEnd, HoodTop);
        Section(-HoodEnd, CabBack, HoodTop);
        // Higher over the engine, with sloping ends.
        foreach (int side in new[] { -1, 1 })
            model.Slab(SideWall(side, HoodWidth), [new(side * 0.35f, HoodTop - 0.01f), new(side * -0.10f, 3.50f), new(side * -4.00f, 3.50f), new(side * -4.20f, HoodTop - 0.01f)], -HoodWidth, 0.004f, Light.Lightened(0.05f));
        for (int i = 0; i < 2; i++)
        {
            float at = -2.75f - i * 0.95f;
            model.Cylinder(At(0f, 3.48f, at), At(0f, 3.54f, at), 0.42f, Dark, 20);
        }
        // Exhaust close to the cab.
        model.Cylinder(At(0.45f, HoodTop, 1.55f), At(0.45f, 4.22f, 1.55f), 0.13f, Silver, 14, Dark);

        foreach (int side in new[] { -1, 1 })
        {
            var wall = SideWall(side, HoodWidth);
            void Beam(float along, float height, float width, float tall, float proud, Color color) =>
                model.Box(wall * new Transform3D(Basis.Identity, new Vector3(side * along, height, proud / 2f)), new Vector3(width, tall, proud), color);
            foreach (float seam in new[] { 0.35f, -0.75f, -1.55f, -2.55f, -4.02f, -4.85f, 5.10f })
                Beam(seam, 2.48f, 0.016f, 1.60f, 0.012f, Light.Darkened(0.5f));
            Beam(-3.28f, 2.48f, 1.26f, 1.38f, 0.02f, Light.Darkened(0.25f));
            ShunterParts.AddLouvre(model, wall, side * -3.28f, 2.48f, 1.14f, 1.26f, Dark.Lightened(0.06f), 0.02f);
            foreach (var (at, height, width, tall) in new[]
            {
                (-1.95f, 2.98f, 0.40f, 0.46f), (-4.45f, 2.30f, 0.45f, 0.45f), (-5.40f, 2.52f, 0.62f, 1.25f), (1.40f, 2.30f, 0.32f, 0.46f), (0.95f, 2.30f, 0.32f, 0.46f), (4.72f, 1.98f, 0.55f, 0.36f),
                (0.30f, 2.98f, 0.20f, 0.34f),
            })
                ShunterParts.AddLouvre(model, wall, side * at, height, width, tall, Light.Darkened(0.35f));
            // Eyes to lift the covers by.
            foreach (float at in new[] { 1.45f, 0.55f, -0.95f, -1.75f, -4.45f, -5.45f, 5.35f })
                foreach (float height in new[] { 1.86f, 3.20f })
                    Beam(at + 0.25f, height, 0.07f, 0.10f, 0.03f, Silver);
        }
    }

    private static void AddCab(ModelBuilder model)
    {
        foreach (int side in new[] { -1, 1 })
        {
            float wide = CabWidth(Waist), narrow = CabWidth(CabTop);
            var way = At(side, 0f, 0f);
            model.Face(At(side * wide, FrameTop, CabBack), At(side * wide, FrameTop, CabFront), At(side * wide, Waist, CabFront), At(side * wide, Waist, CabBack), way, Navy);
            model.Face(At(side * wide, Waist, CabBack), At(side * wide, Waist, CabFront), At(side * narrow, CabTop, CabFront), At(side * narrow, CabTop, CabBack), way, Navy);
            foreach (var (at, end) in new[] { (CabFront, 1), (CabBack, -1) })
            {
                model.Face(At(0f, FrameTop, at), At(side * wide, FrameTop, at), At(side * wide, Waist, at), At(0f, Waist, at), At(0f, 0f, end), Navy);
                model.Face(At(0f, Waist, at), At(side * wide, Waist, at), At(side * narrow, CabTop, at), At(0f, CabTop, at), At(0f, 0f, end), Navy);
                // Over the hood, and lower down beside it.
                var wall = EndWall(end, end * at);
                model.Slab(wall, Rounded(0.05f, new Vector2(side * 0.595f, 3.62f), new Vector2(1.13f, 0.44f)), 0f, 0.012f, Dark, false);
                model.Slab(wall, Rounded(0.04f, new Vector2(side * 0.595f, 3.62f), new Vector2(1.07f, 0.38f)), 0f, 0.02f, Glass, false);
                model.Slab(wall, Rounded(0.05f, new Vector2(side * 1.25f, 2.90f), new Vector2(0.32f, 0.70f)), 0f, 0.02f, Glass, false);
            }
            // Three panes in the leaning wall, with thin posts between them.
            Vector3 On(float along, float height, float proud) => At(side * (CabWidth(height) + proud), height, along);
            void Pane(float from, float to, float low, float high, float proud, Color color) =>
                model.Face(On(from, low, proud), On(to, low, proud), On(to, high, proud), On(from, high, proud), way, color);
            Pane(2.00f, 4.20f, 3.08f, 3.84f, 0.006f, Dark);
            foreach (float at in new[] { 2.05f, 2.79f, 3.53f })
                Pane(at, at + 0.64f, 3.11f, 3.81f, 0.012f, Glass);
        }
        // The roof stands out like a visor, with the air conditioning on it.
        model.Box(At(0f, CabTop + 0.09f, 3.10f), new Vector3(2.62f, 0.20f, 2.50f), Navy);
        model.Box(At(0f, CabTop + 0.21f, 3.10f), new Vector3(2.3f, 0.06f, 2.3f), Navy.Darkened(0.15f));
        model.Box(At(0f, 4.22f, 3.30f), new Vector3(1.0f, 0.24f, 0.85f), new Color("#d9d4c6"));
        foreach (var (across, at) in new[] { (0.5f, 2.4f), (-0.5f, 2.4f) })
            model.Cylinder(At(across, 4.1f, at), At(across, 4.34f, at), 0.025f, Dark, 8);
        foreach (int way in new[] { -1, 1 })
            model.Cylinder(At(-0.75f, 4.20f, 4.0f), At(-0.75f, 4.20f, 4.0f + way * 0.28f), 0.06f, Dark, 10);
    }

    private static void AddEnd(ModelBuilder model, int end)
    {
        var wall = EndWall(end, HoodEnd);
        void Beam(float x, float y, float width, float height, float proud, Color color) =>
            model.Box(wall * new Transform3D(Basis.Identity, new Vector3(x, y, proud / 2f)), new Vector3(width, height, proud), color);
        Beam(0f, 2.05f, 0.60f, 0.80f, 0.02f, Dark);
        Beam(0f, 2.90f, 0.70f, 0.60f, 0.012f, Light.Darkened(0.12f));
        // The top lamp sits on the edge of the hood.
        model.Box(wall * new Transform3D(Basis.Identity, new Vector3(0f, 3.38f, -0.06f)), new Vector3(0.32f, 0.26f, 0.18f), Dark);
        ShunterParts.AddLamp(model, EndWall(end, HoodEnd + 0.03f), end, 0f, 3.38f, 0.10f, false);
        foreach (int side in new[] { -1, 1 })
        {
            ShunterParts.AddLamp(model, wall, end, side * 0.78f, 2.26f, 0.11f, false);
            ShunterParts.AddLamp(model, wall, end, side * 0.78f, 1.97f, 0.11f, true);
            ShunterParts.AddRail(model, Rail, wall * new Vector3(side * 0.42f, 1.7f, 0.05f), wall * new Vector3(side * 0.42f, 2.7f, 0.05f));
        }
        model.Cylinder(At(0.28f, HoodTop, end * 5.75f), At(0.28f, HoodTop + 0.16f, end * 5.75f), 0.06f, new Color("#e07b1c"), 10);
        ShunterParts.AddEndGear(model, end, Class742Model.HalfFrame, Class742Model.Length / 2f, 1.045f);
        model.Box(At(0f, 1.48f, end * (Class742Model.HalfFrame + 0.015f)), new Vector3(0.80f, 0.19f, 0.03f), Plate);
        foreach (int side in new[] { -1, 1 })
        {
            Vector3 Blade(float right, float up, float forward) => At(side * right, up, end * forward);
            model.Face(Blade(0f, 0.82f, 6.10f), Blade(1.45f, 0.82f, 6.0f), Blade(1.30f, 0.20f, 6.12f), Blade(0f, 0.20f, 6.26f), At(0f, 0f, end), Dark);
            model.Face(Blade(0f, 0.82f, 6.09f), Blade(1.45f, 0.82f, 5.99f), Blade(1.30f, 0.20f, 6.11f), Blade(0f, 0.20f, 6.25f), At(0f, 0f, -end), Dark);
            model.Face(Blade(0f, 0.26f, 6.262f), Blade(1.31f, 0.26f, 6.122f), Blade(1.30f, 0.20f, 6.135f), Blade(0f, 0.20f, 6.275f), At(0f, 0f, end), Yellow);
        }
    }

    private void AddText()
    {
        var narrow = Lettering(new Vector2(0.88f, 0f), 0.6f);
        foreach (int side in new[] { -1, 1 })
        {
            var wall = SideWall(side, CabWidth(Waist));
            float turn = Aside(side), middle = side * (CabFront + CabBack) / 2f;
            AddCargoLogo(wall * new Vector3(middle - 0.58f, 2.62f, 0.012f), turn, 0.56f, White, Light.Lightened(0.15f));
            AddLabel("Cargo", wall * new Vector3(middle - 0.20f, 2.62f, 0.012f), turn, 0.40f, Light.Lightened(0.15f), narrow).HorizontalAlignment = HorizontalAlignment.Left;
            AddLabel("CZ-ČDC 92 54 2 742 791-7", wall * new Vector3(middle, 1.80f, 0.012f), turn, 0.12f, White, narrow);
        }
        foreach (int end in new[] { -1, 1 })
            AddLabel("742 791-7", At(0f, 1.48f, end * (Class742Model.HalfFrame + 0.035f)), Ahead(end), 0.155f, White, narrow);
    }
}
