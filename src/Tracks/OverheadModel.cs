using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using static Slopsim.Tracks.TrackMesher;

namespace Slopsim.Tracks;

/// <summary>Builds the wires, arms, lattice masts and gantries of segments that are near each other.</summary>
public sealed class OverheadModel
{
    /// <summary>The underside of a beam, where signals hang.</summary>
    public const float BeamBottom = 8.1f;
    public const float BeamDepth = 0.5f;

    /// <summary>The upper wire, which carries the one that trains touch.</summary>
    public const float CarrierHeight = 7.4f;
    public const float BeamTop = 8.65f;
    public const float PoleHeight = 8.2f;
    private const float PoleWidth = 0.38f;
    private const float TowerHeight = 9.3f;
    private const float TowerWidth = 0.56f;
    private const float BeamModule = 1.2f;
    // Beside a mast that keeps wires taut, along the track.
    private const float WheelOffset = 0.55f;
    private const float AnchorSpan = 20f;
    private const float AnchorContact = 6.5f;

    private static readonly Color MastDc = new(0.36f, 0.45f, 0.40f);
    private static readonly Color MastAc = new(0.62f, 0.66f, 0.69f);
    private static readonly Color Concrete = new(0.68f, 0.67f, 0.63f);
    private static readonly Color Steel = new(0.45f, 0.47f, 0.49f);
    private static readonly Color Insulator = new(0.45f, 0.20f, 0.13f);
    private static readonly Color WarningYellow = new(0.95f, 0.78f, 0.08f);
    private static readonly Color WarningBlack = new(0.08f, 0.08f, 0.08f);

    // A neutral section's insulators, from its end.
    private const float CutFrom = 1.5f;
    private const float CutLength = 1.4f;

    private static readonly StandardMaterial3D Wire = new() { AlbedoColor = new Color(0.16f, 0.17f, 0.18f), Roughness = 1f };

    // Metres from which plain bars stand for all the lattice in a film.
    private const float LatticeSeen = 260f;

    /// <summary>What something looks like, and what stands for it far away.</summary>
    private sealed record Part(Mesh Near, Mesh Far);

    /// <summary>The parts of one power system. Every mast of a kind shares a mesh.</summary>
    private sealed record Parts(Part Pole, Part Tower, Part TautTower, Part Beam, Part PoleArm, Part BeamArm);

    private readonly Parts _dc = CreateParts(MastDc, 0.35f);
    // Higher voltage needs longer insulators.
    private readonly Parts _ac = CreateParts(MastAc, 0.75f);

    private readonly Mesh _cut = Make(b =>
    {
        foreach (float height in new[] { TrackView.WireHeight + 0.025f, CarrierHeight + 0.025f })
        {
            b.Cylinder(ModelBuilder.At(0f, height, 0f), ModelBuilder.At(0f, height, CutLength), 0.06f, Insulator, 6);
            for (float at = 0.1f; at < CutLength; at += 0.2f)
                b.Cylinder(ModelBuilder.At(0f, height, at), ModelBuilder.At(0f, height, at + 0.08f), 0.14f, Insulator, 8);
        }
    });

    public Node3D Build(IReadOnlyList<OverheadLine> lines)
    {
        var model = new Node3D { Name = "Overhead" };
        foreach (var system in lines.GroupBy(l => l.Segment.Equipment.Catenary == Catenary.Dc3kV))
            Add(model, system.ToList(), system.Key);

        var cuts = lines.Where(l => l.IsCutAtStart).Select(l => Place(l.Segment.Curve, CutFrom))
            .Concat(lines.Where(l => l.IsCutAtEnd).Select(l => Place(l.Segment.Curve, l.Segment.Curve.Length - CutFrom - CutLength))).ToList();
        if (cuts.Count > 0)
            model.AddChild(Repeat(_cut, cuts));
        return model;
    }

    /// <summary>All that belongs to one power system.</summary>
    private void Add(Node3D model, IReadOnlyList<OverheadLine> lines, bool dc)
    {
        var parts = dc ? _dc : _ac;
        var wires = lines.Where(l => l.WireTo - l.WireFrom > 0.1f).Select(l => l.Segment.Curve.Slice(l.WireFrom, l.WireTo)).ToList();
        if (wires.Count > 0)
            model.AddChild(Detail.Shadowless(new MeshInstance3D { Mesh = Sweep(wires, Wire, WiresOf(dc)) }));

        void Add(Part part, Func<OverheadLine, IEnumerable<(float Along, Transform3D Place)>> places)
        {
            foreach (var row in Detail.Rows(lines.Select(l => (l.Segment.Curve, places(l))).ToList()))
            {
                model.AddChild(Detail.Within(Repeat(part.Near, row), LatticeSeen));
                model.AddChild(Detail.Shadowless(Detail.Beyond(Repeat(part.Far, row), LatticeSeen)));
            }
        }
        // Meshes have their holder on the right.
        Func<OverheadLine, IEnumerable<(float, Transform3D)>> Arms(bool fromBeam) => line => line.Hangs.Where(h => h.IsFromBeam == fromBeam)
            .Select(h => (h.Along, Turned(Place(line.Segment.Curve, h.Along), h.Holder < 0f)));
        Add(parts.PoleArm, Arms(false));
        Add(parts.BeamArm, Arms(true));

        Func<OverheadLine, IEnumerable<(float, Transform3D)>> Feet(Func<WireSupport, bool> which) => line => line.Supports.Where(which)
            .SelectMany(s => s.Feet.Select(offset => (s.Along, Turned(Place(line.Segment.Curve, s.Along, offset), s.Tension < 0))));
        Add(parts.Pole, Feet(s => s is { HasBeam: false, Tension: 0 }));
        Add(parts.Tower, Feet(s => s is { HasBeam: true, Tension: 0 }));
        Add(parts.TautTower, Feet(s => s.Tension != 0));
        Add(parts.Beam, line => line.Supports.Where(s => s.HasBeam).SelectMany(s => BeamPlaces(line.Segment.Curve, s).Select(p => (s.Along, p))));

        var anchors = lines.SelectMany(l => l.Supports.Where(s => s is { HasBeam: false } && s.Tension != 0).SelectMany(s => AnchorWires(l, s))).ToList();
        if (anchors.Count > 0)
            model.AddChild(Detail.Shadowless(Repeat(Vector3.One, Wire, anchors)));
    }

    private static Vector2[][] WiresOf(bool dc)
    {
        const float wire = TrackView.WireHeight;
        // 3 kV carries far more current, hence the twin contact wire.
        return dc
            ? [Box(-0.12f, 0.05f, wire, wire + 0.05f), Box(0.12f, 0.05f, wire, wire + 0.05f), Box(0f, 0.07f, CarrierHeight, CarrierHeight + 0.07f)]
            : [Box(0f, 0.05f, wire, wire + 0.05f), Box(0f, 0.05f, CarrierHeight, CarrierHeight + 0.05f)];
    }

    private static Transform3D Turned(Transform3D place, bool turned) => turned ? place.RotatedLocal(Vector3.Up, Mathf.Pi) : place;

    private static IEnumerable<Transform3D> BeamPlaces(TrackCurve curve, WireSupport support)
    {
        float length = support.BeamTo - support.BeamFrom;
        int count = Math.Max(1, Mathf.RoundToInt(length / BeamModule));
        for (int i = 0; i < count; i++)
            yield return Place(curve, support.Along, support.BeamFrom + length * (i + 0.5f) / count)
                .ScaledLocal(new Vector3(length / count / BeamModule, 1f, 1f));
    }

    /// <summary>The ends of the wires, which leave the track for the wheels on the last mast.</summary>
    private static IEnumerable<Transform3D> AnchorWires(OverheadLine line, WireSupport support)
    {
        var curve = line.Segment.Curve;
        float span = Mathf.Min(AnchorSpan, (line.WireTo - line.WireFrom) * 0.8f);
        foreach (var (onMast, onWire) in new[] { (CarrierHeight, CarrierHeight), (AnchorContact, TrackView.WireHeight + 0.05f) })
        {
            var mast = Place(curve, support.Along - support.Tension * WheelOffset, support.Feet[0], onMast).Origin;
            var wire = Place(curve, support.Along - support.Tension * span, 0f, onWire).Origin;
            var ahead = (wire - mast).Normalized();
            var side = ahead.Cross(Vector3.Up).Normalized();
            yield return new Transform3D(new Basis(side * 0.05f, side.Cross(ahead) * 0.05f, -ahead * mast.DistanceTo(wire)), (mast + wire) / 2f);
        }
    }

    private static Mesh Make(Action<ModelBuilder> build)
    {
        var builder = new ModelBuilder();
        build(builder);
        return builder.Build();
    }

    private static Parts CreateParts(Color mast, float insulator)
    {
        void Post(ModelBuilder b, float height, float width) => b.Box(new Vector3(0f, height / 2f, 0f), new Vector3(width, height, width), mast);
        void Tubes(ModelBuilder b, float holder)
        {
            b.Bar(new Vector3(holder, 6.25f, 0f), new Vector3(0f, CarrierHeight, 0f), 0.09f, mast);
            b.Bar(new Vector3(holder, 7.9f, 0f), new Vector3(0f, CarrierHeight, 0f), 0.06f, mast);
        }
        const float poleHolder = OverheadPlanner.PoleOffset - PoleWidth / 2f, hanger = OverheadPlanner.HangerOffset;
        return new Parts(
            new(Make(b =>
            {
                Foundation(b, 0.8f);
                Lattice(b, PoleHeight, PoleWidth, 0.1f, 0.055f, 0.75f, mast);
            }), Make(b => Post(b, PoleHeight, 0.26f))),
            new(Make(b => Tower(b, mast)), Make(b => Post(b, TowerHeight, 0.38f))),
            new(Make(b =>
            {
                Tower(b, mast);
                Weights(b, mast);
            }), Make(b =>
            {
                Post(b, TowerHeight, 0.38f);
                foreach (int side in new[] { -1, 1 })
                    b.Box(new Vector3(0f, 2.4f, side * (WheelOffset + 0.12f)), new Vector3(0.5f, 2.6f, 0.5f), Concrete);
            })),
            new(Make(b => Beam(b, mast)), Make(b => b.Box(new Vector3(0f, (BeamBottom + BeamTop) / 2f, 0f), new Vector3(BeamModule, 0.32f, 0.32f), mast))),
            new(Make(b => Arm(b, poleHolder, insulator, mast)), Make(b => Tubes(b, poleHolder))),
            new(Make(b =>
            {
                b.Bar(new Vector3(hanger, 6.15f, 0f), new Vector3(hanger, BeamBottom + 0.1f, 0f), 0.12f, mast);
                Arm(b, hanger, insulator * 0.6f, mast);
            }), Make(b => Tubes(b, hanger))));
    }

    private static void Foundation(ModelBuilder b, float size) => b.Box(new Vector3(0f, 0.1f, 0f), new Vector3(size, 0.4f, size), Concrete);

    /// <summary>Four posts with braces going to and fro between them.</summary>
    private static void Lattice(ModelBuilder b, float height, float width, float post, float brace, float panel, Color color)
    {
        float half = (width - post) / 2f;
        foreach (int x in new[] { -1, 1 })
            foreach (int z in new[] { -1, 1 })
                b.Box(new Vector3(x * half, height / 2f, z * half), new Vector3(post, height, post), color);
        int panels = Mathf.RoundToInt((height - 0.5f) / panel);
        for (int i = 0; i < panels; i++)
        {
            float from = 0.4f + (height - 0.5f) * i / panels, to = 0.4f + (height - 0.5f) * (i + 1) / panels;
            int way = i % 2 == 0 ? 1 : -1;
            foreach (int side in new[] { -1, 1 })
            {
                b.Bar(new Vector3(-way * half, from, side * half), new Vector3(way * half, to, side * half), brace, color);
                b.Bar(new Vector3(side * half, from, -way * half), new Vector3(side * half, to, way * half), brace, color);
            }
        }
        b.Box(new Vector3(0f, height, 0f), new Vector3(width, 0.06f, width), color);
    }

    private static void Tower(ModelBuilder b, Color mast)
    {
        Foundation(b, 1f);
        Lattice(b, TowerHeight, TowerWidth, 0.12f, 0.065f, 0.85f, mast);
        // Warning stripes on the posts.
        const float stripe = 0.3f, half = (TowerWidth - 0.12f) / 2f;
        for (int i = 0; i < 5; i++)
            foreach (int x in new[] { -1, 1 })
                foreach (int z in new[] { -1, 1 })
                    b.Box(new Vector3(x * half, 0.45f + i * stripe, z * half), new Vector3(0.15f, stripe, 0.15f), i % 2 == 0 ? WarningBlack : WarningYellow);
    }

    /// <summary>Concrete discs on both sides pull at the wires over wheels. The wires come from +Z.</summary>
    private static void Weights(ModelBuilder b, Color mast)
    {
        foreach (int side in new[] { -1, 1 })
        {
            float z = side * (WheelOffset + 0.12f);
            b.Bar(new Vector3(0f, 1f, z), new Vector3(0f, side > 0 ? CarrierHeight : AnchorContact, z), 0.05f, Steel);
            for (int i = 0; i < 9; i++)
            {
                float bottom = 1.1f + i * 0.3f;
                b.Cylinder(new Vector3(0f, bottom, z), new Vector3(0f, bottom + 0.26f, z), 0.29f, Concrete, 10);
            }
        }
        foreach (float height in new[] { CarrierHeight, AnchorContact })
        {
            b.Bar(new Vector3(0f, height, 0f), new Vector3(0f, height, WheelOffset), 0.1f, mast);
            var hub = new Vector3(0f, height, WheelOffset);
            b.Cylinder(hub + Vector3.Left * 0.05f, hub + Vector3.Right * 0.05f, 0.27f, Steel, 14);
            b.Cylinder(hub + Vector3.Left * 0.1f, hub + Vector3.Right * 0.1f, 0.09f, mast, 8);
        }
    }

    /// <summary>A piece of beam along X. Pieces are repeated and stretched a little to fit.</summary>
    private static void Beam(ModelBuilder b, Color mast)
    {
        const float chord = 0.1f, half = BeamModule / 2f, deep = (BeamDepth - chord) / 2f;
        const float low = BeamBottom + chord / 2f, high = BeamTop - chord / 2f;
        foreach (int z in new[] { -1, 1 })
        {
            foreach (float y in new[] { low, high })
                b.Box(new Vector3(0f, y, z * deep), new Vector3(BeamModule, chord, chord), mast);
            b.Bar(new Vector3(-half, low, z * deep), new Vector3(0f, high, z * deep), 0.06f, mast);
            b.Bar(new Vector3(0f, high, z * deep), new Vector3(half, low, z * deep), 0.06f, mast);
        }
        foreach (float y in new[] { low, high })
        {
            b.Bar(new Vector3(-half, y, -deep), new Vector3(0f, y, deep), 0.05f, mast);
            b.Bar(new Vector3(0f, y, deep), new Vector3(half, y, -deep), 0.05f, mast);
        }
    }

    /// <summary>A slanting tube holds the carrier, a tie keeps it up, and a second tube pulls the contact wire into place.</summary>
    private static void Arm(ModelBuilder b, float holder, float insulator, Color mast)
    {
        var tip = new Vector3(0f, CarrierHeight, 0f);
        var foot = new Vector3(holder, 6.25f, 0f);
        void Tube(Vector3 from, Vector3 to, float radius)
        {
            var ahead = (to - from).Normalized();
            var live = from + ahead * (insulator + 0.1f);
            b.Cylinder(from, live, 0.06f, Insulator, 6);
            for (float at = 0.1f; at < insulator + 0.05f; at += 0.13f)
                b.Cylinder(from + ahead * at, from + ahead * (at + 0.06f), 0.13f, Insulator, 8);
            b.Cylinder(live, to, radius, mast, 6);
        }
        Tube(foot, tip, 0.05f);
        Tube(new Vector3(holder, 7.9f, 0f), tip + Vector3.Up * 0.08f, 0.035f);
        float reach = Mathf.Min(0.6f, holder * 0.35f);
        var bend = foot.Lerp(tip, 0.45f);
        var end = new Vector3(-reach, 6.55f, 0f);
        b.Cylinder(bend, end, 0.035f, mast, 6);
        b.Bar(end, new Vector3(0f, TrackView.WireHeight + 0.06f, 0f), 0.04f, mast);
    }
}
