using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Tracks;

namespace Slopsim.Stations;

/// <summary>What platforms and buildings near each other belong to. It is there as long as any of them.</summary>
public sealed record NamedStation(int Id, string Name)
{
    public const int LongestName = 24;

    // Metres from what the station has already to what still belongs to it.
    private const float Reach = 250f;
    private const float SampleStep = 25f;

    private static readonly string[] Names =
    [
        "Lipová", "Březinka", "Nové Dvory", "Kamenice", "Podlesí", "Bystřice", "Vrbová", "Horní Lhota", "Javorník", "Doubrava", "Zámostí", "Olšany",
        "Skalka", "Dolní Ves", "Hradiště", "Rybníček", "Borová", "Lhotka", "Studenec", "Mlýnice", "Kopaniny", "Habrová", "Střítež", "Zálesí",
        "Újezd", "Hluboká", "Slatina", "Jasenná", "Polanka", "Hájek", "Červený Dvůr", "Stará Voda",
    ];

    /// <summary>The first name that is still free.</summary>
    public static string NextName(IEnumerable<NamedStation> stations)
    {
        var taken = stations.Select(s => s.Name).ToHashSet();
        for (int round = 1;; round++)
            foreach (string name in Names)
                if (!taken.Contains(round == 1 ? name : $"{name} {round}"))
                    return round == 1 ? name : $"{name} {round}";
    }

    /// <summary>The station that something built at these points belongs to, or null if it begins a new one.</summary>
    public static NamedStation? Near(TrackNetwork network, IReadOnlyCollection<Vector2> points)
    {
        int? nearest = null;
        float reach = Reach;
        void Consider(int station, Vector2 place)
        {
            float distance = points.Min(p => p.DistanceTo(place));
            if (distance < reach)
                (nearest, reach) = (station, distance);
        }
        foreach (var platform in network.Platforms.Values)
            foreach (var place in PointsOf(platform))
                Consider(platform.StationId, place);
        foreach (var building in network.Buildings.Values)
            Consider(building.StationId, building.Place);
        return nearest is { } id ? network.Stations.GetValueOrDefault(id) : null;
    }

    public static IReadOnlyList<Vector2> PointsOf(Platform platform)
    {
        int steps = Mathf.Max(1, Mathf.CeilToInt(platform.Length / SampleStep));
        return Enumerable.Range(0, steps + 1).Select(i => platform.PointAt(platform.Length * i / steps, 0f)).ToList();
    }
}
