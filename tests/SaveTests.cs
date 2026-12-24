using System;
using System.IO;
using System.Linq;
using Godot;
using Slopsim.Saves;
using Slopsim.Signals;
using Slopsim.Stations;
using Slopsim.Tracks;
using Slopsim.Trains;
using Station = Slopsim.Tests.SignalTests.Station;
using static Slopsim.Tests.TripTests;

namespace Slopsim.Tests;

/// <summary>Saved games: that they are whole, that they go on as if nothing had happened, and that broken ones do no harm.</summary>
public static class SaveTests
{
    private static readonly VehicleType Eso = VehicleType.EsoOriginal, Wagon = VehicleType.Bpee;

    public static void Run(Action<bool, string> check)
    {
        Journeys(check);
        Everything(check);
        Broken(check);
        Folder(check);
    }

    private static Fleet Reload(Fleet fleet)
    {
        var other = new Fleet(new Interlocking(new TrackNetwork()));
        SavedGame.Read(SavedGame.Of(1, null, fleet).Write()).Play(other);
        return other;
    }

    private static void Journeys(Action<bool, string> check)
    {
        // Saved every few seconds of a trip, each copy has to finish just like the original.
        void Compare(string what, float every, Func<Fleet, Fleet> set)
        {
            var fleet = set(null!);
            int copies = 0, wrong = 0;
            string first = "";
            for (float time = 0f; time < 300f && fleet.Trains.Values.Any(t => t.Trip != null); time += every)
            {
                var copy = Reload(fleet);
                copies++;
                // Not all the way each time, which would take long.
                for (int i = 0; i < 150; i++)
                {
                    fleet.Advance(0.1f);
                    copy.Advance(0.1f);
                    time += 0.1f;
                }
                if (Describe(copy) == Describe(fleet))
                    continue;
                wrong++;
                first = $"\n{Describe(fleet)}\n{Describe(copy)}";
            }
            check(copies >= 3 && wrong == 0, $"{what} goes on after loading as it would have ({copies} times){first}");
        }

        Compare("a trip through a station", 3f, _ =>
        {
            var s = new Station();
            s.Network.SetEquipment(s.Network.Segments.Keys.ToList(), new TrackEquipment(Catenary.Dc3kV));
            var fleet = new Fleet(s.Control);
            var train = Place(s, fleet, -900, true, Eso, Wagon);
            fleet.Send(train, Destination.Joint(s.ExitMain.NodeId));
            return fleet;
        });
        Compare("a train on its way to fetch wagons", 2f, _ =>
        {
            var s = new Station();
            s.Network.SetEquipment(s.Network.Segments.Keys.ToList(), new TrackEquipment(Catenary.Dc3kV));
            var fleet = new Fleet(s.Control);
            var train = Place(s, fleet, -900, true, Eso);
            var wagons = Place(s, fleet, 200, true, Wagon, Wagon);
            fleet.Send(train, fleet.PlanCoupling(train, wagons).Destination);
            return fleet;
        });
    }

    /// <summary>All that must be the same in two games.</summary>
    private static string Describe(Fleet fleet) => string.Join("; ", fleet.Trains.Values.OrderBy(t => t.Id).Select(t =>
            $"{t.Name} {string.Join("+", t.Cars.Select(c => $"{c.Id}{c.IsTurned}"))} {Nose(fleet, t).X:0.00} {t.Speed:0.000} {t.AllowedSpeed} {t.Notice} {t.Trip?.Problem} {t.Driven:0.0}"))
        + $" | {fleet.Interlocking.Routes.Count} | " + string.Join(",", fleet.Network.Signals.Values.OrderBy(s => s.Id).Select(s => fleet.Interlocking.AspectOf(s).Describe()));

    private static void Everything(Action<bool, string> check)
    {
        var s = new Station();
        var platform = s.Network.Add(PlatformPlanner.Plan(s.Network, new(-100, 0), new(0, -3), new(100, -3), new(StationStyle.Old, false, null)).Platform!);
        s.Network.Add(BuildingPlanner.Plan(s.Network, new(0, -20), BuildingKind.Town, 0).Building);
        s.Network.Add(CrosswalkPlanner.Plan(s.Network, new(50, -4), 0f, new(50, 4), StationStyle.Modern).Crosswalk);
        s.Network.RenameStation(platform.StationId, "Žďár \"nad\" Sázavou");
        s.Network.RemoveMast(new Vector2(3, 4.5f));
        var fleet = new Fleet(s.Control);
        Place(s, fleet, -860, true, [Eso, .. VehicleType.Every.TakeLast(Fleet.MostVehicles - 1)]);
        s.Control.MarkOccupied([s.Network.Segments.Keys.First()], true);
        s.Network.ChangePlants([new(Map.PlantKind.Oak, new(3.1f, -77.7f), 8.3f, 1.1f, 0.3f)], [new(Map.PlantKind.Birch, new(-300, 200), 8f, 0f, 0f)]);
        string text = SavedGame.Of(7, new SavedView(new(12.5f, -3), 88f), fleet).Write();
        var copy = Reload(fleet);
        check(SavedGame.Of(7, new SavedView(new(12.5f, -3), 88f), copy).Write() == text, $"a game saved again is the same ({text.Length / 1024} kB)");
        check(SavedGame.Read(text) is { Seed: 7, View: { Size: 88f, Focus: { X: 12.5f } } }, "with the map and the view it was saved with");
        check(copy.Network.Stations.Values.Single().Name == "Žďár \"nad\" Sázavou" && copy.Network.Platforms.Values.Single().Style == StationStyle.Old
            && copy.Network.Buildings.Count == 1 && copy.Network.Crosswalks.Count == 1, "stations are in it with their names");
        check(!copy.Network.Undo(), "loading cannot be undone");
        check(copy.Network.Planted.SetEquals(s.Network.Planted) && copy.Network.Felled.SetEquals(s.Network.Felled) && copy.Network.Felled.Count == 1, "planted and felled trees too");
        var old = System.Text.Json.Nodes.JsonNode.Parse(text)!;
        foreach (string part in new[] { "Planted", "Felled" })
            old["Network"]!.AsObject().Remove(part);
        check(SavedGame.Read(old.ToJsonString()).Network is { Planted: null, Segments.Count: > 0 }, "games from before there were any can be read");
        int next = copy.Network.Add(BuildingPlanner.Plan(copy.Network, new(500, 300), BuildingKind.Country, 0).Building).Id;
        check(!copy.Network.Segments.ContainsKey(next) && !copy.Network.Nodes.ContainsKey(next) && !s.Network.Buildings.ContainsKey(next), "new things get new numbers");

        // Into a game that is already being played.
        var other = new Station();
        var busy = new Fleet(other.Control);
        var going = Place(other, busy, -900, true, Eso);
        busy.Send(going, Destination.Joint(other.ExitMain.NodeId));
        for (int i = 0; i < 200; i++)
            busy.Advance(0.1f);
        SavedGame.Read(text).Play(busy);
        check(SavedGame.Of(7, new SavedView(new(12.5f, -3), 88f), busy).Write() == text, "nothing is left of the game before");
    }

    private static void Broken(Action<bool, string> check)
    {
        var s = new Station();
        var fleet = new Fleet(s.Control);
        fleet.Send(Place(s, fleet, -900, true, Eso), Destination.Joint(s.ExitMain.NodeId));
        for (int i = 0; i < 100; i++)
            fleet.Advance(0.1f);
        string text = SavedGame.Of(1, null, fleet).Write();
        string? Refusal(string broken)
        {
            try
            {
                SavedGame.Read(broken);
                return null;
            }
            catch (InvalidDataException e)
            {
                return e.Message;
            }
        }
        check(Refusal(text) == null, "a good file is read");
        var broken = new[] { "", "{}", "null", "[]", "hello", text[..(text.Length / 2)], text.Replace("\"Nodes\"", "\"Knots\"") };
        check(broken.All(t => Refusal(t) == "Soubor je poškozený"), $"a broken one is refused ({string.Join(", ", broken.Select(Refusal))})");
        check(Refusal(text.Replace("\"Version\":1", "\"Version\":99")) == "Hru uložila novější verze", "so is one from a later version");
        check(Refusal(text.Replace($"\"{Eso.Icon}\"", "\"363\"")) != null, "and one with an unknown vehicle");
        int segment = fleet.Trains.Values.Single().Way[^1].Travel.SegmentId;
        check(Refusal(text.Replace($"\"SegmentId\":{segment},", "\"SegmentId\":99999,")) != null, "or with a train on track that is not there");
    }

    private static void Folder(Action<bool, string> check)
    {
        string place = Path.Combine(Path.GetTempPath(), $"slopsim-test-{Guid.NewGuid():N}");
        var folder = new SaveFolder(place);
        try
        {
            check(folder.List().Count == 0, "there are no saved games at first");
            folder.Write("Hlavní trať", "a");
            folder.Write("Hlavní trať", "b");
            folder.Write("../jinam: *?", "c");
            check(folder.List().Count == 2 && folder.Read("Hlavní trať") == "b", "a game of the same name is replaced");
            check(Directory.GetFiles(Path.GetTempPath(), "jinam*").Length == 0 && folder.Has("jinam"), "names cannot lead out of the folder");
            check(SaveFolder.Clean(" .. ") == "" && SaveFolder.Clean(new string('x', 99)).Length == SaveFolder.LongestName, "they are made fit for a file");
            folder.Delete("Hlavní trať");
            check(folder.List() is [("jinam", _)], "and deleted");
        }
        finally
        {
            if (Directory.Exists(place))
                Directory.Delete(place, true);
        }
    }
}
