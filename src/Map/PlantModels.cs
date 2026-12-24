using System;
using Godot;

namespace Slopsim.Map;

/// <summary>Plants one metre tall, in few faces, as thousands of them are seen at once.</summary>
public static class PlantModels
{
    private static readonly Color Bark = new(0.34f, 0.25f, 0.18f);
    private static readonly Color BirchBark = new(0.86f, 0.85f, 0.80f);

    /// <summary>The darkest and the lightest green of a kind.</summary>
    public static (Color Dark, Color Light) TonesOf(PlantKind kind) => kind switch
    {
        PlantKind.Spruce => (new(0.15f, 0.27f, 0.16f), new(0.24f, 0.38f, 0.20f)),
        PlantKind.Oak => (new(0.24f, 0.40f, 0.14f), new(0.40f, 0.54f, 0.20f)),
        PlantKind.Birch => (new(0.42f, 0.55f, 0.22f), new(0.56f, 0.66f, 0.28f)),
        PlantKind.Bush => (new(0.22f, 0.37f, 0.14f), new(0.40f, 0.50f, 0.21f)),
        _ => (new(0.27f, 0.42f, 0.14f), new(0.50f, 0.58f, 0.24f)),
    };

    /// <summary>Green parts are white in the mesh and get their colour with each plant.</summary>
    public static Mesh Build(PlantKind kind)
    {
        var parts = new ModelBuilder();
        switch (kind)
        {
            case PlantKind.Spruce:
                Trunk(parts, 0.022f, 0.3f, Bark);
                Cone(parts, 0.10f, 0.52f, 0.21f, 0.82f, 0f);
                Cone(parts, 0.33f, 0.76f, 0.165f, 0.92f, 0.5f);
                Cone(parts, 0.57f, 1f, 0.115f, 1f, 0f);
                break;
            case PlantKind.Oak:
                Trunk(parts, 0.032f, 0.42f, Bark);
                Crown(parts, new Vector3(0f, 0.66f, 0f), new Vector3(0.33f, 0.34f, 0.31f), 1f, 0.2f, 4);
                Crown(parts, new Vector3(0.17f, 0.52f, 0.08f), new Vector3(0.21f, 0.20f, 0.21f), 0.92f, 1.1f);
                Crown(parts, new Vector3(-0.15f, 0.56f, -0.10f), new Vector3(0.22f, 0.22f, 0.20f), 0.95f, 2.3f);
                break;
            case PlantKind.Birch:
                Trunk(parts, 0.018f, 0.5f, BirchBark);
                Crown(parts, new Vector3(0f, 0.68f, 0f), new Vector3(0.19f, 0.32f, 0.19f), 1f, 0.4f, 4);
                Crown(parts, new Vector3(0.06f, 0.48f, 0.04f), new Vector3(0.17f, 0.18f, 0.16f), 0.93f, 1.7f);
                break;
            case PlantKind.Bush:
                Crown(parts, new Vector3(0f, 0.42f, 0f), new Vector3(0.62f, 0.56f, 0.56f), 1f, 0f, 4);
                Crown(parts, new Vector3(0.45f, 0.28f, 0.2f), new Vector3(0.42f, 0.38f, 0.40f), 0.92f, 0.9f);
                break;
            default:
                Tuft(parts);
                break;
        }
        return parts.Build();
    }

    /// <summary>The same in even fewer faces, for when a whole wood is a few pixels wide.</summary>
    public static Mesh BuildSimple(PlantKind kind)
    {
        var parts = new ModelBuilder();
        switch (kind)
        {
            case PlantKind.Spruce:
                Cone(parts, 0.10f, 0.72f, 0.20f, 0.86f, 0f, 4);
                Cone(parts, 0.42f, 1f, 0.14f, 0.96f, 0.5f, 4);
                break;
            case PlantKind.Oak:
                Crown(parts, new Vector3(0f, 0.62f, 0f), new Vector3(0.38f, 0.38f, 0.36f), 0.97f, 0.2f, 3, 4);
                break;
            case PlantKind.Birch:
                Crown(parts, new Vector3(0f, 0.65f, 0f), new Vector3(0.22f, 0.35f, 0.22f), 0.97f, 0.4f, 3, 4);
                break;
            default:
                Crown(parts, new Vector3(0f, 0.40f, 0f), new Vector3(0.70f, 0.56f, 0.64f), 0.97f, 0f, 3, 4);
                break;
        }
        return parts.Build();
    }

    private static Color White(float brightness) => new(brightness, brightness, brightness);

    private static void Trunk(ModelBuilder parts, float radius, float top, Color color)
    {
        for (int i = 0; i < 4; i++)
        {
            Vector3 Rim(int k, float up, float size) => new(Mathf.Cos(k * Mathf.Pi / 2f) * size, up, Mathf.Sin(k * Mathf.Pi / 2f) * size);
            parts.Face(Rim(i, 0f, radius * 1.3f), Rim(i + 1, 0f, radius * 1.3f), Rim(i + 1, top, radius * 0.8f), Rim(i, top, radius * 0.8f), Rim(i, 0f, 1f) + Rim(i + 1, 0f, 1f), color);
        }
    }

    private static void Cone(ModelBuilder parts, float low, float high, float radius, float brightness, float turn, int sides = 6)
    {
        Vector3 Rim(int i) => new(Mathf.Cos((i + turn) * Mathf.Tau / sides) * radius, low, Mathf.Sin((i + turn) * Mathf.Tau / sides) * radius);
        var tip = new Vector3(0f, high, 0f);
        for (int i = 0; i < sides; i++)
            parts.Face(Rim(i), Rim(i + 1), tip, tip, Rim(i) + Rim(i + 1), White(brightness * (i % 2 == 0 ? 1f : 0.94f)));
    }

    /// <summary>A lumpy ball of leaves.</summary>
    private static void Crown(ModelBuilder parts, Vector3 centre, Vector3 size, float brightness, float turn, int rings = 3, int sides = 6)
    {
        Vector3 P(int ring, int i)
        {
            float up = Mathf.Pi * ring / rings, round = (i % sides + (ring % 2) * 0.5f) * Mathf.Tau / sides + turn;
            float lump = 1f + 0.10f * Mathf.Sin(i % sides * 2.4f + ring * 1.7f + turn);
            return centre + new Vector3(Mathf.Sin(up) * Mathf.Cos(round) * size.X * lump, -Mathf.Cos(up) * size.Y, Mathf.Sin(up) * Mathf.Sin(round) * size.Z * lump);
        }
        for (int i = 0; i < sides; i++)
        {
            void Triangle(Vector3 a, Vector3 b, Vector3 c, float shade) =>
                parts.Face(a, b, c, c, (a + b + c) / 3f - centre, White(brightness * shade));
            // Darker below, where little light comes.
            Triangle(P(0, 0), P(1, i), P(1, i + 1), 0.72f);
            for (int ring = 1; ring < rings - 1; ring++)
            {
                float shade = Mathf.Lerp(0.82f, 1f, ring / (rings - 1f));
                // Every other ring is turned by half a side.
                int ahead = ring % 2;
                Triangle(P(ring, i), P(ring, i + 1), P(ring + 1, i + ahead), shade);
                Triangle(P(ring, i + 1 - ahead), P(ring + 1, i), P(ring + 1, i + 1), shade * 1.03f);
            }
            Triangle(P(rings - 1, i), P(rings - 1, i + 1), P(rings, 0), 1f);
        }
    }

    private static void Tuft(ModelBuilder parts)
    {
        const int blades = 5;
        for (int i = 0; i < blades; i++)
        {
            float round = i * Mathf.Tau / blades;
            var way = new Vector3(Mathf.Cos(round), 0f, Mathf.Sin(round));
            var side = way.Cross(Vector3.Up) * 0.075f;
            var root = way * 0.10f;
            var tip = way * (0.38f + 0.12f * (i % 2)) + Vector3.Up * (1f - 0.2f * (i % 3));
            // Lit like the ground, from both sides.
            foreach (int face in new[] { -1, 1 })
                parts.Face(root - side, root + side, tip, tip, (Vector3.Up - way) * face, White(face > 0 ? 1f : 0.85f));
        }
    }
}
