using System;
using System.IO;
using System.Linq;
using System.Text.Json;
using System.Text.Json.Serialization;
using Godot;
using Slopsim.Map;
using Slopsim.Signals;
using Slopsim.Stations;
using Slopsim.Tracks;
using Slopsim.Trains;

namespace Slopsim.Saves;

/// <param name="Focus">What the camera looks at.</param>
/// <param name="Size">Metres of its view height.</param>
public sealed record SavedView(Vector2 Focus, float Size);

/// <summary>A whole game as it is written to a file.</summary>
/// <param name="Seed">Of the map it belongs to.</param>
public sealed record SavedGame(int Version, int Seed, SavedView? View, SavedNetwork Network, SavedControl Control, SavedFleet Fleet)
{
    /// <summary>Goes up when files of older games can no longer be read as they are.</summary>
    public const int CurrentVersion = 1;

    private static readonly JsonSerializerOptions Options = new()
    {
        // The rest follows from these.
        IgnoreReadOnlyProperties = true,
        RespectRequiredConstructorParameters = true, RespectNullableAnnotations = true,
        Converters = { new PointConverter(), new CurveConverter(), new JsonStringEnumConverter() },
    };

    public static SavedGame Of(int seed, SavedView? view, Fleet fleet) =>
        new(CurrentVersion, seed, view, fleet.Network.Save(), fleet.Interlocking.Save(), fleet.Save());

    public string Write() => JsonSerializer.Serialize(this, Options);

    /// <summary>Reads a game and makes sure that it holds together, so that loading it cannot fail halfway.</summary>
    /// <exception cref="InvalidDataException">It cannot be played.</exception>
    public static SavedGame Read(string text)
    {
        SavedGame game;
        try
        {
            using (var document = JsonDocument.Parse(text))
                if (document.RootElement.ValueKind == JsonValueKind.Object && document.RootElement.TryGetProperty(nameof(Version), out var version)
                    && version.TryGetInt32(out int number) && number > CurrentVersion)
                    throw new InvalidDataException("Hru uložila novější verze");
            game = JsonSerializer.Deserialize<SavedGame>(text, Options) ?? throw new InvalidDataException("Soubor je poškozený");
        }
        catch (Exception e) when (e is JsonException or NotSupportedException or ArgumentException)
        {
            throw new InvalidDataException("Soubor je poškozený", e);
        }
        if (!game.IsWhole())
            throw new InvalidDataException("Soubor je poškozený");
        return game;
    }

    /// <summary>Puts this game in the place of the one being played.</summary>
    public void Play(Fleet fleet)
    {
        fleet.Clear();
        fleet.Interlocking.Clear();
        fleet.Network.Load(Network);
        fleet.Interlocking.Load(Control);
        fleet.Load(Fleet);
    }

    /// <summary>Whether everything it refers to is in it.</summary>
    private bool IsWhole()
    {
        var numbers = new[]
        {
            Network.Nodes.Select(n => n.Id), Network.Segments.Select(s => s.Id), Network.Signals.Select(s => s.Id), Network.Platforms.Select(p => p.Id),
            Network.Crosswalks.Select(c => c.Id), Network.Buildings.Select(b => b.Id), Network.Stations.Select(s => s.Id), Fleet.Trains.Select(t => t.Id),
            Fleet.Trains.SelectMany(t => t.Cars).Select(c => c.Id),
        };
        if (numbers.Any(ids => ids.Distinct().Count() != ids.Count()))
            return false;
        var nodes = Network.Nodes.Select(n => n.Id).ToHashSet();
        var segments = Network.Segments.Select(s => s.Id).ToHashSet();
        var stations = Network.Stations.Select(s => s.Id).ToHashSet();
        var signals = Network.Signals.Select(s => s.Id).ToHashSet();
        var trains = Fleet.Trains.Select(t => t.Id).ToHashSet();
        bool AreThere(System.Collections.Generic.IEnumerable<TrackTravel> way) => way.All(t => segments.Contains(t.SegmentId));
        return Network.Segments.All(s => nodes.Contains(s.StartNode) && nodes.Contains(s.EndNode) && s.Curve.Length > 0f)
            && Network.Signals.All(s => nodes.Contains(s.NodeId))
            && Network.Platforms.All(p => p.Path.Count > 0 && stations.Contains(p.StationId) && p.Widths is null or { Count: > 1 })
            && Network.Buildings.All(b => stations.Contains(b.StationId))
            && Network.Planted?.All(p => p.Kind != PlantKind.Grass && p.Size is > 0f and < 50f) != false
            && Control.Routes.All(r => r.Path.Count > 0 && r.Locked.Count > 0 && AreThere(r.Path) && AreThere(r.Line) && r.Locked.All(segments.Contains)
                && (r.StartSignal is not { } start || signals.Contains(start)))
            && Control.Occupied.All(segments.Contains) && Control.Halves.Values.All(h => h.Count == 2)
            && Control.Switches.All(s => nodes.Contains(s.Key) && segments.Contains(s.Value)) && Control.Directions.Keys.All(segments.Contains)
            && Fleet.Trains.All(t => t.Cars.Count > 0 && t.Cars.All(c => VehicleType.Every.Any(v => v.Icon == c.Type))
                && t.Steps.Count > 0 && AreThere(t.Steps.Select(s => s.Travel))
                && (t.Trip is not { } trip || trip.Path.Count > 0 && AreThere(trip.Path) && trip.Path[0] == t.Steps[^1].Travel
                    && trip.Routes.All(i => i >= 0 && i < Control.Routes.Count)
                    && (trip.IsCancelled || trip.Destination.CoupleTo is not { } other || trains.Contains(other))));
    }

    private static float[] ReadNumbers(ref Utf8JsonReader reader, int count)
    {
        var numbers = new float[count];
        if (reader.TokenType != JsonTokenType.StartArray)
            throw new JsonException();
        for (int i = 0; i < count; i++)
            numbers[i] = reader.Read() && reader.TokenType == JsonTokenType.Number && reader.GetSingle() is var number && float.IsFinite(number)
                ? number : throw new JsonException();
        if (!reader.Read() || reader.TokenType != JsonTokenType.EndArray)
            throw new JsonException();
        return numbers;
    }

    private static void WriteNumbers(Utf8JsonWriter writer, params ReadOnlySpan<float> numbers)
    {
        writer.WriteStartArray();
        foreach (float number in numbers)
            writer.WriteNumberValue(number);
        writer.WriteEndArray();
    }

    private sealed class PointConverter : JsonConverter<Vector2>
    {
        public override Vector2 Read(ref Utf8JsonReader reader, Type type, JsonSerializerOptions options) =>
            ReadNumbers(ref reader, 2) is var n ? new Vector2(n[0], n[1]) : default;

        public override void Write(Utf8JsonWriter writer, Vector2 value, JsonSerializerOptions options) => WriteNumbers(writer, value.X, value.Y);
    }

    private sealed class CurveConverter : JsonConverter<TrackCurve>
    {
        public override TrackCurve Read(ref Utf8JsonReader reader, Type type, JsonSerializerOptions options) =>
            ReadNumbers(ref reader, 5) is var n ? new TrackCurve(new Vector2(n[0], n[1]), n[2], n[3], n[4]) : default;

        public override void Write(Utf8JsonWriter writer, TrackCurve value, JsonSerializerOptions options) =>
            WriteNumbers(writer, value.Start.X, value.Start.Y, value.Heading, value.Length, value.Curvature);
    }
}
