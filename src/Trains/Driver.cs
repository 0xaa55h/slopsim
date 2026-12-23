using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Signals;
using Slopsim.Tracks;

namespace Slopsim.Trains;

internal enum Progress { Standing, Moving, Arrived }

/// <summary>Moves trains by what the signals, boards and track ahead of them allow.</summary>
internal sealed class Driver(Fleet fleet, Dispatcher dispatcher)
{
    /// <summary>Metres left to a signal at stop, a track end or another train.</summary>
    public const float StopBefore = 5f;

    // In m/s2.
    private const float Braking = 0.7f;
    private const float EmergencyBraking = 1.4f;
    private const float MostAcceleration = 1f;
    private const float KmhPerMs = 3.6f;

    // Coupling: slowly towards the other train, and at a walk for the last metres.
    private const float ShuntingWithin = 200f;
    private const int ShuntingSpeed = 40;
    private const float WalkWithin = 12f;
    private const int WalkSpeed = 8;

    // From how far drivers read the lights of the next signal.
    private const float Sight = 250f;
    // Trains on two tracks that part at a switch are clear of each other this far apart.
    private const float Clearance = 3.5f;
    private const float ClearanceStep = 5f;

    // Limits ahead: metres to where they begin and speed in km/h.
    private readonly List<(float Distance, int Speed)> _limits = [];

    private TrackNetwork Network => fleet.Network;
    private Interlocking Interlocking => fleet.Interlocking;

    public static float BrakingDistance(float speed) => speed * speed / (2f * Braking);

    /// <summary>Lets a train go on for a moment. Adds the segments it comes onto.</summary>
    public Progress Drive(Train train, float seconds, List<int> entered)
    {
        var trip = train.Trip!;
        var (free, isLast) = LookAhead(train, trip);

        float allowed = Mathf.Min(train.AllowedSpeed / KmhPerMs, SpeedToStopIn(free));
        foreach (var (distance, limit) in _limits)
        {
            float speed = limit / KmhPerMs;
            allowed = Mathf.Min(allowed, Mathf.Sqrt(speed * speed + 2f * Braking * Mathf.Max(0f, distance)));
        }
        float before = train.Speed;
        float slowed = before - (trip.IsCancelled ? Braking : EmergencyBraking) * seconds;
        if (trip.IsCancelled)
            allowed = 0f;
        train.Speed = before < allowed
            ? Mathf.Min(allowed, before + AccelerationOf(train) * seconds) : Mathf.Max(allowed, slowed);

        float metres = (before + train.Speed) / 2f * seconds;
        bool stops = metres >= free - 0.01f;
        if (stops)
        {
            // Whatever happens, a train never passes the place where it has to stop.
            metres = Mathf.Max(0f, free);
            train.Speed = 0f;
        }
        if (metres > 0f)
        {
            Move(train, trip, metres, entered);
            train.Driven += metres;
            train.DrivingTime += seconds;
        }
        if (stops && isLast && !trip.IsCancelled)
            return Progress.Arrived;
        if (train.Speed == 0f)
            trip.Problem ??= "Čeká na volnou kolej";
        return metres > 0f ? Progress.Moving : Progress.Standing;
    }

    /// <summary>Changes a standing train's direction.</summary>
    public void Reverse(Train train)
    {
        float tail = fleet.TailOf(train);
        train.Front = fleet.LengthOf(train.Steps[0].Travel) - tail;
        train.Steps = train.Steps.AsEnumerable().Reverse().Select(s => s with { Travel = TrackNetwork.Reverse(s.Travel) }).ToList();
        train.IsReversed = !train.IsReversed;
        Settle(train);
    }

    /// <summary>Finds out the speed allowed where a train stands.</summary>
    public void Settle(Train train)
    {
        train.SectionSpeed = 0;
        train.Switches.Clear();
        train.LineSpeed = Interlocking.LineSpeedOn(train.Steps[^1].Travel);
        train.Steps = train.Steps.Select(s => s with { Limit = LimitOn(train, s.Travel) }).ToList();
    }

    /// <summary>
    /// Metres the train may still go and whether its trip ends there. Collects the speed limits on the way.
    /// </summary>
    private (float Free, bool IsLast) LookAhead(Train train, Trip trip)
    {
        _limits.Clear();
        var path = trip.Path;
        int line = train.LineSpeed;
        float horizon = BrakingDistance(train.Speed) + 50f + (trip.Destination.CoupleTo == null ? 0f : ShuntingWithin);
        float ahead = fleet.LengthOf(path[0]) - train.Front;
        for (int i = 0; ; i++)
        {
            float beyond = i == 0 ? train.Front : 0f;
            float start = ahead - fleet.LengthOf(path[i]);
            bool isLast = i == path.Count - 1;
            if (fleet.FindTrainOn(path[i], beyond, train) is var (other, at))
            {
                if (other.Id == trip.Destination.CoupleTo && isLast)
                {
                    float gap = start + at;
                    _limits.Add((gap - ShuntingWithin, ShuntingSpeed));
                    _limits.Add((gap - WalkWithin, WalkSpeed));
                    return (gap, true);
                }
                if (!isLast || at - StopBefore < trip.Stop)
                    return (start + at - StopBefore, false);
            }
            if (isLast)
                return (start + trip.Stop, true);
            if (!trip.IsStarted)
                return (train.Speed > 0f ? ahead - StopBefore : 0f, false);

            var next = path[i + 1];
            var signal = Network.SignalAtEnd(path[i]);
            if (signal is { IsMain: true } && !dispatcher.IsClear(trip, signal, i + 1))
                return (ahead - StopBefore, false);
            if (!Interlocking.IsConnected(path[i], next)
                || (Interlocking.Occupied.Contains(next.SegmentId) && !train.Segments.Contains(next.SegmentId)))
                return (ahead - StopBefore, false);

            if (signal is { Type: SignalType.SpeedBoard })
                line = signal.Speed;
            int limit = Interlocking.Slower(line, Interlocking.SpeedOn(next));
            if (signal is { IsMain: true })
                limit = Interlocking.Slower(limit, Interlocking.SpeedAt(signal));
            if (limit > 0)
                _limits.Add((ahead, limit));
            if (ahead > horizon)
                return (float.PositiveInfinity, false);
            ahead += fleet.LengthOf(next);
        }
    }

    private void Move(Train train, Trip trip, float metres, List<int> entered)
    {
        train.Front += metres;
        for (int i = train.Switches.Count - 1; i >= 0; i--)
        {
            train.Switches[i] = train.Switches[i] with { End = train.Switches[i].End - metres };
            if (train.Switches[i].End <= -train.Length)
                train.Switches.RemoveAt(i);
        }
        while (trip.Path.Count > 1 && train.Front > fleet.LengthOf(trip.Path[0]))
        {
            train.Front -= fleet.LengthOf(trip.Path[0]);
            var signal = Network.SignalAtEnd(trip.Path[0]);
            trip.Path = trip.Path.Skip(1).ToList();
            if (signal is { Type: SignalType.SpeedBoard })
                train.LineSpeed = signal.Speed;
            else if (signal is { IsMain: true })
                Pass(train, trip, signal);
            train.Steps.Add(new TrainStep(trip.Path[0], LimitOn(train, trip.Path[0])));
            entered.Add(trip.Path[0].SegmentId);
        }
        fleet.TrimTail(train);
        if (train.MaySectionRise && train.SectionSpeed > 0)
            LookForSignal(train, trip);
    }

    /// <summary>
    /// Takes note of the speeds a main signal gives (SŽ D1, articles 102, 113 and 125): the lower
    /// light's for the whole train over the switches behind it, then what the upper one announced if
    /// that is higher. Beyond the last switch of a station only the line's speed holds.
    /// </summary>
    private void Pass(Train train, Trip trip, TrackSignal signal)
    {
        (train.SectionSpeed, train.MaySectionRise) = (0, false);
        int speed = Interlocking.SpeedAt(signal);
        if (speed == 0)
            return;
        // Where the lower light's speed ends, and the end of the station, metres from the signal.
        float? switches = null, border = null;
        TrackSignal? next = null;
        float along = 0f;
        for (int i = 0; i < trip.Path.Count; i++)
        {
            var travel = trip.Path[i];
            along += fleet.LengthOf(travel);
            next = Network.SignalAtEnd(travel) is { IsMain: true } main ? main : null;
            if (next != null || i + 1 == trip.Path.Count)
                break;
            var onward = trip.Path[i + 1];
            if (Network.Continuations(travel).Count() > 1)
                switches = along + ClearOf(travel, onward);
            else if (Network.Continuations(TrackNetwork.Reverse(onward)).Count() > 1)
                switches = along;
            if (Network.SignalAtEnd(TrackNetwork.Reverse(onward)) is { Type: SignalType.Entry })
                border ??= along;
        }

        bool leaves = signal.Type == SignalType.Exit && next is not { Type: SignalType.Exit or SignalType.Route };
        if ((switches ?? (leaves ? border : null)) is not { } end)
        {
            train.SectionSpeed = speed;
            return;
        }
        // The train is a little beyond the signal by now.
        train.Switches.Add(new SwitchLimit(speed, end - train.Front));
        if (!leaves)
            (train.SectionSpeed, train.MaySectionRise) = (Interlocking.SpeedBeyondSwitches(signal), true);
    }

    /// <summary>Metres after a switch to where trains on its two legs no longer touch.</summary>
    private float ClearOf(TrackTravel before, TrackTravel leg)
    {
        var others = Network.Continuations(before).Where(t => t.SegmentId != leg.SegmentId)
            .Select(t => Network.Segments[t.SegmentId].Curve).ToList();
        var curve = Network.Segments[leg.SegmentId].Curve;
        for (float metres = ClearanceStep; metres < curve.Length; metres += ClearanceStep)
        {
            var point = curve.PointAt(leg.Forward ? metres : curve.Length - metres);
            if (others.All(o => o.PointAt(o.ClosestDistance(point)).DistanceTo(point) >= Clearance))
                return metres;
        }
        return curve.Length;
    }

    /// <summary>Lets a train go faster once its driver sees that the next signal allows it.</summary>
    private void LookForSignal(Train train, Trip trip)
    {
        float distance = -train.Front;
        for (int i = 0; i + 1 < trip.Path.Count; i++)
        {
            distance += fleet.LengthOf(trip.Path[i]);
            if (distance > Sight)
                return;
            if (Network.SignalAtEnd(trip.Path[i]) is not { IsMain: true } signal)
                continue;
            if (dispatcher.IsClear(trip, signal, i + 1))
                train.SectionSpeed = Interlocking.Faster(train.SectionSpeed, Interlocking.SpeedAt(signal));
            return;
        }
    }

    private int LimitOn(Train train, TrackTravel travel) =>
        Interlocking.Slower(train.LineSpeed, Interlocking.SpeedOn(travel));

    private static float SpeedToStopIn(float metres) => Mathf.Sqrt(2f * Braking * Mathf.Max(0f, metres));

    /// <summary>What the engines manage: full pull at first, then ever less as power is what limits them.</summary>
    private static float AccelerationOf(Train train)
    {
        float pull = Mathf.Min(train.Pull, train.Power / Mathf.Max(train.Speed, 0.1f));
        return Mathf.Min(MostAcceleration, pull / train.Mass);
    }
}
