using System;
using System.Collections.Generic;
using System.Linq;
using Slopsim.Signals;
using Slopsim.Tracks;

namespace Slopsim.Trains;

/// <summary>Finds ways for trains and sets routes ahead of them.</summary>
internal sealed class Dispatcher(Fleet fleet)
{
    /// <summary>Routes are set this many metres before the train would have to brake for the signal.</summary>
    private const float Foresight = 500f;
    private const float SecondsBetween = 0.5f;
    // How much longer a way around taken track may be: this many times, plus metres.
    private const float DetourFactor = 1.5f;
    private const float DetourMetres = 500f;
    private const int MostDetours = 8;
    // Trains on two tracks that meet pass each other if the tracks are this far apart.
    private const float Clearance = 3.5f;

    private TrackNetwork Network => fleet.Network;
    private Interlocking Interlocking => fleet.Interlocking;

    public TripPlan Plan(Train train, Destination destination)
    {
        TripPlan Refuse(string problem) => new(destination, [], 0f, false, 0f, problem);
        if (train.Power <= 0f)
            return Refuse("Vlak nemá lokomotivu");

        var own = train.Segments.ToHashSet();
        if (destination.CoupleTo is { } target)
            own.UnionWith(fleet.Trains[target].Segments);
        bool reverses = false;
        float passed = train.Front;
        var path = FindWay(train, false, passed, destination, own);
        if (train.Speed == 0f && (path == null || destination.CoupleTo != null || IsShutIn(train, path, passed, destination)))
        {
            float behind = fleet.LengthOf(train.Steps[0].Travel) - fleet.TailOf(train);
            if (FindWay(train, true, behind, destination, own) is { } back
                && (path == null || !IsShutIn(train, back, behind, destination)
                    && (destination.CoupleTo == null || LengthOf(back, behind, destination) < LengthOf(path, passed, destination)
                        || IsShutIn(train, path, passed, destination))))
                (reverses, passed, path) = (true, behind, back);
        }
        if (path == null)
        {
            float behind = fleet.LengthOf(train.Steps[0].Travel) - fleet.TailOf(train);
            bool backs = FindTrack(train, false, train.Front, destination) == null && train.Speed == 0f;
            float from = backs ? behind : train.Front;
            var way = FindTrack(train, backs, from, destination, t => IsDark(train, t)) ?? FindTrack(train, backs, from, destination);
            bool lacksPower = way != null;
            return Refuse(!lacksPower ? "Tam se vlak odsud nedostane"
                : Judge(train, way!.Travels, from, destination, backs) == Supply.StopsInNeutral ? "Vlak by zastavil v neutrálním úseku bez proudu"
                : fleet.HasPower(train) ? $"Cesta tam není celá pod trolejí {train.NeededSupply}"
                : $"Vlak tu nemá proud, potřebuje trolej {train.NeededSupply}") with { LacksPower = lacksPower };
        }
        float stop = StopOn(path[^1], destination)!.Value;
        float length = LengthOf(path, passed, destination);
        if (destination.CoupleTo != null)
            return new TripPlan(destination, path, stop, reverses, Math.Max(0f, length), null);
        string? problem = train.Speed == 0f && path.Count == 1 && length < 0.5f ? "Vlak už tam stojí"
            : length < Driver.BrakingDistance(train.Speed) ? "Tam už vlak nestihne zabrzdit"
            : destination.NodeId == null && IsFouling(path[^1], stop) ? "Moc blízko výhybky, překážel by"
            : null;
        return new TripPlan(destination, path, stop, reverses, length, problem);
    }

    private float LengthOf(IReadOnlyList<TrackTravel> path, float passed, Destination destination) =>
        path.SkipLast(1).Sum(fleet.LengthOf) + StopOn(path[^1], destination)!.Value - passed;

    /// <summary>Whether another train stands in the way on the very track the train is on.</summary>
    private bool IsShutIn(Train train, IReadOnlyList<TrackTravel> path, float passed, Destination destination) =>
        fleet.FindTrainOn(path[0], passed, train) is var (other, at) && other.Trip == null && other.Id != destination.CoupleTo
            && (path.Count > 1 || at < StopOn(path[0], destination));

    /// <summary>Sets the routes a train needs soon.</summary>
    public void Work(Train train, float seconds)
    {
        var trip = train.Trip!;
        trip.UntilDispatch -= seconds;
        if (trip.IsCancelled || trip.UntilDispatch > 0f)
            return;
        trip.UntilDispatch = SecondsBetween;
        trip.Problem = null;
        trip.MayCallOnAt = null;
        if (!trip.IsStarted && !SetOff(train, trip))
            return;

        float reach = Driver.BrakingDistance(train.Speed) + Foresight;
        // It will only enter a neutral section when it can get out of it.
        foreach (var gap in fleet.Power.NeutralAhead(train, trip.Path))
            if (gap.From < reach)
                reach = Math.Max(reach, gap.To + Foresight);
        float distance = fleet.LengthOf(trip.Path[0]) - train.Front;
        for (int i = 0; i + 1 < trip.Path.Count && distance <= reach; i++)
        {
            if (Network.SignalAtEnd(trip.Path[i]) is { IsMain: true } signal && !Clear(train, trip, signal, i))
                return;
            distance += fleet.LengthOf(trip.Path[i + 1]);
        }
    }

    /// <summary>Whether a signal lets a train go on along its path, from this index on.</summary>
    public bool IsClear(Trip trip, TrackSignal signal, int next)
    {
        var leg = LegFrom(trip.Path, next);
        if (signal.IsAutomatic)
            return Interlocking.MayPass(signal) || MayDrawUp(trip, leg);
        return (Interlocking.MayPass(signal) || Interlocking.IsCallingOn(signal)) && Interlocking.RouteFrom(signal.Id) is { } route && Leads(route, leg, IsToCouple(trip, leg));
    }

    /// <summary>Whether this leg ends at the train to couple to. It is set as a shunting route, as those may end on taken track.</summary>
    private static bool IsToCouple(Trip trip, IReadOnlyList<TrackTravel> leg) => trip.Destination.CoupleTo != null && leg[^1] == trip.Path[^1];

    /// <summary>Whether a train may pass an automatic signal at stop because only the train to couple to is beyond it.</summary>
    private bool MayDrawUp(Trip trip, IReadOnlyList<TrackTravel> leg) => IsToCouple(trip, leg)
        && leg.SkipLast(1).All(t => !Interlocking.IsOccupied(t.SegmentId))
        && Enumerable.Range(0, leg.Count - 1).All(i => Interlocking.IsConnected(leg[i], leg[i + 1]));

    /// <summary>Adapts a trip to changed track.</summary>
    public void Repair(Train train)
    {
        if (train.Trip is not { } trip)
            return;
        var path = new List<TrackTravel>();
        bool isWhole = true;
        foreach (var travel in trip.Path)
        {
            var parts = Interlocking.Current(travel);
            isWhole = parts.Count > 0;
            if (!isWhole)
                break;
            path.AddRange(parts.Where(p => !path.Contains(p)));
        }
        // A divided last segment may leave a part beyond the destination.
        if (path.FindIndex(t => IsGoal(t, trip.Destination)) is >= 0 and var goal)
            path.RemoveRange(goal + 1, path.Count - goal - 1);
        var at = train.Steps[^1].Travel;
        path.RemoveRange(0, Math.Max(0, path.IndexOf(at)));
        if (path.Count == 0 || path[0] != at)
            (path, isWhole) = ([at], false);
        SetPath(trip, path);
        // The wire may have been changed along the way.
        bool leads = isWhole && IsGoal(path[^1], trip.Destination);
        if (trip.IsCancelled || leads && HasPower(train, path, trip.Stop))
            return;

        CancelRoutes(trip);
        trip.IsStarted = false;
        trip.UntilDispatch = 0f;
        if (FindWay(train, false, train.Front, trip.Destination, train.Segments.ToHashSet()) is { } other)
        {
            SetPath(trip, other);
            return;
        }
        trip.IsCancelled = true;
        trip.Problem = leads ? $"Cesta dál není pod trolejí {train.NeededSupply}" : "Cesta k cíli už nevede";
    }

    public void End(Train train, string? notice)
    {
        train.Notice = notice;
        if (train.Trip is not { } trip)
            return;
        train.Trip = null;
        CancelRoutes(trip);
    }

    private void CancelRoutes(Trip trip)
    {
        foreach (var route in trip.Routes)
            Interlocking.Cancel(route);
        trip.Routes.Clear();
    }

    /// <summary>Locks the way from where the train stands to the first main signal.</summary>
    private bool SetOff(Train train, Trip trip)
    {
        var own = train.Segments.ToHashSet();
        var leg = LegFrom(trip.Path, 0);
        // On its own piece of track there is nothing to lock, unless it needs the direction of a line.
        if (leg.Count > 1 || trip.Path.Count > 1 && Network.SignalAtEnd(leg[0]) is { IsAutomatic: true })
        {
            var plan = Interlocking.ReplaceWithTrainRoute(ShuntingRoutesAlong(leg), leg, own, IsToCouple(trip, leg));
            if (!plan.IsValid && leg.Count > 1 && Detour(train, trip, 0, null, own))
                plan = Interlocking.SetTrainRoute(null, LegFrom(trip.Path, 0), own, IsToCouple(trip, LegFrom(trip.Path, 0)));
            if (!plan.IsValid)
            {
                trip.Problem = plan.Problem;
                return false;
            }
            trip.Routes.AddRange(plan.Routes);
        }
        trip.IsStarted = true;
        return true;
    }

    /// <summary>
    /// Routes the player has set from shunting signals on this leg, the way the train is to go. No
    /// other train can use them, as trips do not begin at shunting signals.
    /// </summary>
    private List<Route> ShuntingRoutesAlong(IReadOnlyList<TrackTravel> leg)
    {
        var routes = new List<Route>();
        for (int i = 0; i + 1 < leg.Count; i++)
            if (Network.SignalAtEnd(leg[i]) is { Type: SignalType.Shunting } signal && Interlocking.RouteFrom(signal.Id) is { } route
                && route.Path.Zip(leg.Skip(i + 1)).All(pair => pair.First == pair.Second))
                routes.Add(route);
        return routes;
    }

    /// <summary>Gets a main signal at the end of a path's segment to clear, if possible.</summary>
    private bool Clear(Train train, Trip trip, TrackSignal signal, int at)
    {
        var leg = LegFrom(trip.Path, at + 1);
        if (signal.IsAutomatic)
        {
            if (Interlocking.LaySwitches(leg) && Interlocking.MayPass(signal) || MayDrawUp(trip, leg))
                return true;
            trip.Problem = "Oddíl není volný";
            return false;
        }

        var route = Interlocking.RouteFrom(signal.Id);
        if (route != null && !Leads(route, leg, IsToCouple(trip, leg)))
        {
            if (trip.Routes.Remove(route))
            {
                Interlocking.Cancel(route);
                route = null;
            }
            // The player has set it, so it takes precedence.
            else if (!Adopt(train, trip, route, at))
            {
                trip.Problem = "Z návěstidla je postavená jiná cesta";
                return false;
            }
        }
        if (route != null)
        {
            if (!trip.Routes.Contains(route))
                trip.Routes.Add(route);
            return true;
        }

        var plan = Interlocking.SetTrainRoute(signal, leg, [], IsToCouple(trip, leg));
        if (!plan.IsValid && Detour(train, trip, at, signal, train.Segments.ToHashSet()))
            plan = Interlocking.SetTrainRoute(signal, LegFrom(trip.Path, at + 1), [], IsToCouple(trip, LegFrom(trip.Path, at + 1)));
        if (!plan.IsValid && trip.Destination.CoupleTo == null)
        {
            // Never on its own: that is for the player to allow.
            leg = LegFrom(trip.Path, at + 1);
            if (trip.CalledOnAt == signal.Id)
                plan = Interlocking.SetTrainRoute(signal, leg, [], false, true);
            else if (Interlocking.PlanTrainRoute(signal, leg, [], false, true).IsValid)
                trip.MayCallOnAt = signal.Id;
        }
        trip.Problem = plan.Problem;
        trip.Routes.AddRange(plan.Routes);
        return plan.IsValid;
    }

    /// <summary>Goes along with another route, if the destination can be reached from its end.</summary>
    private bool Adopt(Train train, Trip trip, Route route, int at)
    {
        if (route.IsShunting)
            return false;
        IReadOnlyList<TrackTravel> onward = [];
        var along = route.Path.ToList();
        if (along.FindIndex(t => IsGoal(t, trip.Destination)) is >= 0 and var goal)
            along = along[..(goal + 1)];
        else
        {
            var found = PathFinder.Search(Network, Network.Continuations(route.Path[^1]), t => IsGoal(t, trip.Destination), t => IsDark(train, t));
            if (found == null)
                return false;
            onward = found.Travels;
        }
        List<TrackTravel> path = [.. trip.Path.Take(at + 1), .. along, .. onward];
        if (!HasPower(train, path, StopOn(path[^1], trip.Destination)!.Value))
            return false;
        SetPath(trip, path);
        return true;
    }

    /// <summary>Changes the rest of a path so that its next leg avoids taken track. False if there is no reasonable way.</summary>
    private bool Detour(Train train, Trip trip, int at, TrackSignal? signal, IReadOnlySet<int> own)
    {
        var kept = trip.Path.Take(at + 1).ToList();
        float longest = trip.Path.Skip(at + 1).Sum(fleet.LengthOf) * DetourFactor + DetourMetres;
        var avoided = new HashSet<int>();
        var leg = LegFrom(trip.Path, at + 1);
        for (int i = 0; i < MostDetours; i++)
        {
            int before = avoided.Count;
            avoided.UnionWith(leg.Select(t => t.SegmentId).Where(id => IsTaken(id, own)));
            if (avoided.Count == before)
                avoided.Add(leg[^1].SegmentId);
            var found = PathFinder.Search(Network, Network.Continuations(kept[^1]),
                t => IsGoal(t, trip.Destination), t => avoided.Contains(t.SegmentId) || IsDark(train, t));
            if (found == null || found.Length > longest)
                return false;
            leg = LegFrom(found.Travels, 0);
            bool isToCouple = trip.Destination.CoupleTo != null && leg[^1] == found.Travels[^1];
            var plan = signal == null
                ? Interlocking.PlanTrainRoute(null, [.. kept, .. leg], own, isToCouple) : Interlocking.PlanTrainRoute(signal, leg, [], isToCouple);
            if (!plan.IsValid || !HasPower(train, [.. kept, .. found.Travels], StopOn(found.Travels[^1], trip.Destination)!.Value))
                continue;
            SetPath(trip, [.. kept, .. found.Travels]);
            return true;
        }
        return false;
    }

    /// <summary>The shortest way on which the train has power, or a free one if it is not much longer.</summary>
    /// <param name="reverses">The train changes direction first.</param>
    /// <param name="passed">Metres of the first segment that lie behind the leading end.</param>
    private IReadOnlyList<TrackTravel>? FindWay(Train train, bool reverses, float passed, Destination destination, IReadOnlySet<int> own)
    {
        bool Works(TrackPath? way) => way != null && Judge(train, way.Travels, passed, destination, reverses) == Supply.Works;
        var from = LeadingTravel(train, reverses);
        // The leading end itself may be without a wire, if a locomotive pushes from behind.
        bool IsAvoided(TrackTravel travel) => travel != from && IsDark(train, travel);
        var shortest = FindTrack(train, reverses, passed, destination, IsAvoided);
        if (!Works(shortest))
            shortest = FindTrack(train, reverses, passed, destination);
        if (!Works(shortest))
            return null;
        var free = FindTrack(train, reverses, passed, destination, t => IsTaken(t.SegmentId, own) || IsAvoided(t));
        return (Works(free) && free!.Length <= shortest!.Length * DetourFactor + DetourMetres ? free : shortest)!.Travels;
    }

    /// <summary>The shortest way along the track, with or without power.</summary>
    private TrackPath? FindTrack(Train train, bool reverses, float passed, Destination destination, Func<TrackTravel, bool>? isBlocked = null)
    {
        var from = LeadingTravel(train, reverses);
        // A train standing a little too far is there all the same.
        bool IsEnd(TrackTravel travel) => StopOn(travel, destination) is { } stop
            && (travel != from || stop > passed - Driver.StopBefore - 0.5f);
        return PathFinder.Search(Network, [from], IsEnd, isBlocked ?? (_ => false));
    }

    private static TrackTravel LeadingTravel(Train train, bool reverses) =>
        reverses ? TrackNetwork.Reverse(train.Steps[0].Travel) : train.Steps[^1].Travel;

    /// <summary>Whether no locomotive of the train would work there, nor could it coast.</summary>
    private bool IsDark(Train train, TrackTravel travel) => !fleet.Power.MayUse(train, travel.SegmentId);

    private bool HasPower(Train train, IReadOnlyList<TrackTravel> path, float stop) =>
        fleet.Power.Judge(train, path, train.Front, stop, false) == Supply.Works;

    private Supply Judge(Train train, IReadOnlyList<TrackTravel> way, float passed, Destination destination, bool reverses) =>
        fleet.Power.Judge(train, way, passed, StopOn(way[^1], destination)!.Value, reverses);

    private bool IsTaken(int segmentId, IReadOnlySet<int> own) =>
        !own.Contains(segmentId) && (Interlocking.IsLocked(segmentId) || Interlocking.IsOccupied(segmentId));

    private bool IsGoal(TrackTravel travel, Destination destination) => StopOn(travel, destination) != null;

    /// <summary>Metres along a segment to where a train with this destination stops, or null if that is elsewhere.</summary>
    private float? StopOn(TrackTravel travel, Destination destination)
    {
        var curve = Network.Segments[travel.SegmentId].Curve;
        float last = curve.Length - Driver.StopBefore;
        if (destination.NodeId is { } node)
            return Network.NodeAtEnd(travel).Id == node && Interlocking.IsRouteEnd(travel) ? last : null;
        foreach (var stop in destination.Stops)
        {
            if (stop.Travel.Forward != travel.Forward || !Interlocking.Current(stop.Travel).Contains(travel))
                continue;
            float at = curve.ClosestDistance(stop.Point);
            if (curve.PointAt(at).DistanceTo(stop.Point) > 0.1f)
                continue;
            float along = travel.Forward ? at : curve.Length - at;
            if (destination.CoupleTo != null)
                return along;
            bool isEnd = Network.SignalAtEnd(travel) is { IsMain: true } || !Network.Continuations(travel).Any();
            return isEnd ? Math.Min(along, last) : along;
        }
        return null;
    }

    private void SetPath(Trip trip, IReadOnlyList<TrackTravel> path)
    {
        trip.Path = path;
        trip.Stop = StopOn(path[^1], trip.Destination) ?? fleet.LengthOf(path[^1]) - Driver.StopBefore;
    }

    /// <summary>Whether a train standing here would be in the way of trains on a track that joins this one ahead.</summary>
    private bool IsFouling(TrackTravel travel, float stop)
    {
        var curve = Network.Segments[travel.SegmentId].Curve;
        var point = curve.PointAt(travel.Forward ? stop : curve.Length - stop);
        return Network.Continuations(travel).SelectMany(next => Network.Continuations(TrackNetwork.Reverse(next)))
            .Where(other => other.SegmentId != travel.SegmentId)
            .Select(other => Network.Segments[other.SegmentId].Curve)
            .Any(other => other.PointAt(other.ClosestDistance(point)).DistanceTo(point) < Clearance);
    }

    private static bool Leads(Route route, IReadOnlyList<TrackTravel> leg, bool mayShunt) =>
        (mayShunt || !route.IsShunting) && route.Path.Take(leg.Count).SequenceEqual(leg);

    /// <summary>The part of a path up to the next main signal.</summary>
    private List<TrackTravel> LegFrom(IReadOnlyList<TrackTravel> path, int start)
    {
        var leg = new List<TrackTravel>();
        for (int i = start; i < path.Count; i++)
        {
            leg.Add(path[i]);
            if (Network.SignalAtEnd(path[i]) is { IsMain: true })
                break;
        }
        return leg;
    }
}
