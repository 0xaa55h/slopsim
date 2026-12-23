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
        var path = FindWay(train.Steps[^1].Travel, passed, destination, own);
        if (train.Speed == 0f && (path == null || destination.CoupleTo != null || IsShutIn(train, path, passed, destination)))
        {
            float behind = fleet.LengthOf(train.Steps[0].Travel) - fleet.TailOf(train);
            if (FindWay(TrackNetwork.Reverse(train.Steps[0].Travel), behind, destination, own) is { } back
                && (path == null || !IsShutIn(train, back, behind, destination)
                    && (destination.CoupleTo == null || LengthOf(back, behind, destination) < LengthOf(path, passed, destination)
                        || IsShutIn(train, path, passed, destination))))
                (reverses, passed, path) = (true, behind, back);
        }
        if (path == null)
            return Refuse("Tam se vlak odsud nedostane");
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
        if (!trip.IsStarted && !SetOff(train, trip))
            return;

        float reach = Driver.BrakingDistance(train.Speed) + Foresight;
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
        return Interlocking.MayPass(signal) && Interlocking.RouteFrom(signal.Id) is { } route && Leads(route, leg, IsToCouple(trip, leg));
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
        if (trip.IsCancelled || (isWhole && IsGoal(path[^1], trip.Destination)))
            return;

        CancelRoutes(trip);
        trip.IsStarted = false;
        trip.UntilDispatch = 0f;
        if (FindWay(at, train.Front, trip.Destination, train.Segments.ToHashSet()) is { } other)
        {
            SetPath(trip, other);
            return;
        }
        trip.IsCancelled = true;
        trip.Problem = "Cesta k cíli už nevede";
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
            var plan = Interlocking.SetTrainRoute(null, leg, own, IsToCouple(trip, leg));
            if (!plan.IsValid && leg.Count > 1 && Detour(trip, 0, null, own))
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
            else if (!Adopt(trip, route, at))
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
        if (!plan.IsValid && Detour(trip, at, signal, train.Segments.ToHashSet()))
            plan = Interlocking.SetTrainRoute(signal, LegFrom(trip.Path, at + 1), [], IsToCouple(trip, LegFrom(trip.Path, at + 1)));
        trip.Problem = plan.Problem;
        trip.Routes.AddRange(plan.Routes);
        return plan.IsValid;
    }

    /// <summary>Goes along with another route, if the destination can be reached from its end.</summary>
    private bool Adopt(Trip trip, Route route, int at)
    {
        if (route.IsShunting)
            return false;
        IReadOnlyList<TrackTravel> onward = [];
        var along = route.Path.ToList();
        if (along.FindIndex(t => IsGoal(t, trip.Destination)) is >= 0 and var goal)
            along = along[..(goal + 1)];
        else
        {
            var found = PathFinder.Search(Network, Network.Continuations(route.Path[^1]), t => IsGoal(t, trip.Destination), _ => false);
            if (found == null)
                return false;
            onward = found.Travels;
        }
        SetPath(trip, [.. trip.Path.Take(at + 1), .. along, .. onward]);
        return true;
    }

    /// <summary>Changes the rest of a path so that its next leg avoids taken track. False if there is no reasonable way.</summary>
    private bool Detour(Trip trip, int at, TrackSignal? signal, IReadOnlySet<int> own)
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
                t => IsGoal(t, trip.Destination), t => avoided.Contains(t.SegmentId));
            if (found == null || found.Length > longest)
                return false;
            leg = LegFrom(found.Travels, 0);
            bool isToCouple = trip.Destination.CoupleTo != null && leg[^1] == found.Travels[^1];
            var plan = signal == null
                ? Interlocking.PlanTrainRoute(null, [.. kept, .. leg], own, isToCouple) : Interlocking.PlanTrainRoute(signal, leg, [], isToCouple);
            if (!plan.IsValid)
                continue;
            SetPath(trip, [.. kept, .. found.Travels]);
            return true;
        }
        return false;
    }

    /// <summary>The shortest way, or a free one if it is not much longer.</summary>
    /// <param name="passed">Metres of the first segment that lie behind the leading end.</param>
    private IReadOnlyList<TrackTravel>? FindWay(TrackTravel from, float passed, Destination destination, IReadOnlySet<int> own)
    {
        // A train standing a little too far is there all the same.
        bool IsEnd(TrackTravel travel) => StopOn(travel, destination) is { } stop
            && (travel != from || stop > passed - Driver.StopBefore - 0.5f);
        var shortest = PathFinder.Search(Network, [from], IsEnd, _ => false);
        if (shortest == null)
            return null;
        var free = PathFinder.Search(Network, [from], IsEnd, t => IsTaken(t.SegmentId, own));
        return (free != null && free.Length <= shortest.Length * DetourFactor + DetourMetres ? free : shortest).Travels;
    }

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
