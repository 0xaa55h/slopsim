using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using Slopsim.Signals;
using Slopsim.Stations;
using Slopsim.Tracks;

namespace Slopsim.Trains;

/// <summary>All trains and where they are, to be kept in a file.</summary>
public sealed record SavedFleet(IReadOnlyList<SavedTrain> Trains, int NextId, int NextCar);

public sealed record SavedCar(int Id, string Type, bool IsTurned);

/// <param name="Limits">Speeds that hold until the train has passed a place, which is metres ahead of its leading end.</param>
public sealed record SavedTrain(
    int Id, IReadOnlyList<SavedCar> Cars, IReadOnlyList<TrainStep> Steps, float Front, bool IsReversed, float Speed, float Driven, float DrivingTime,
    string? Notice, int LineSpeed, int SectionSpeed, bool IsOnSight, bool MaySectionRise, IReadOnlyList<SavedLimit> Limits, SavedTrip? Trip);

public sealed record SavedLimit(int Speed, float End);

/// <param name="Routes">Their numbers in the list of all routes.</param>
public sealed record SavedTrip(
    Destination Destination, IReadOnlyList<TrackTravel> Path, float Stop, string? Problem, bool IsStarted, bool IsCancelled,
    int? MayCallOnAt, int? CalledOnAt, IReadOnlyList<int> Routes, float UntilDispatch);

/// <summary>All trains. Puts them on the track, keeps them there when it is edited and reports what they occupy.</summary>
public sealed class Fleet
{
    public const int MostVehicles = 16;

    // A little air between buffers, and less than the least distance between tracks.
    private const float LeastGap = 0.05f;
    private const float SideClearance = 3f;
    private const float LongestTick = 0.1f;

    /// <summary>Trains were added, taken away or put elsewhere, other than by driving.</summary>
    public event Action? Changed;
    /// <summary>Trains were joined or divided.</summary>
    public event Action? Recoupled;

    public IReadOnlyDictionary<int, Train> Trains => _trains;
    public Interlocking Interlocking { get; }
    public TrackNetwork Network => Interlocking.Network;
    internal PowerSupply Power { get; }

    private readonly Dictionary<int, Train> _trains = new();
    // Tells where a leading end was when its segment is replaced.
    private readonly Dictionary<int, Vector2> _fronts = new();
    private readonly Dispatcher _dispatcher;
    private readonly Driver _driver;
    private int _nextId = 1;
    private int _nextCar = 1;

    public Fleet(Interlocking interlocking)
    {
        Interlocking = interlocking;
        Power = new PowerSupply(this);
        _dispatcher = new Dispatcher(this);
        _driver = new Driver(this, _dispatcher);
        Network.Changed += OnNetworkChanged;
    }

    public SavedFleet Save()
    {
        var routes = Interlocking.Routes.ToList();
        return new SavedFleet(_trains.Values.Select(t => new SavedTrain(
            t.Id, t.Cars.Select(c => new SavedCar(c.Id, c.Type.Icon, c.IsTurned)).ToList(), t.Steps, t.Front, t.IsReversed, t.Speed, t.Driven, t.DrivingTime,
            t.Notice, t.LineSpeed, t.SectionSpeed, t.IsOnSight, t.MaySectionRise, t.Switches.Select(s => new SavedLimit(s.Speed, s.End)).ToList(),
            t.Trip is not { } trip ? null : new SavedTrip(
                trip.Destination, trip.Path, trip.Stop, trip.Problem, trip.IsStarted, trip.IsCancelled, trip.MayCallOnAt, trip.CalledOnAt,
                trip.Routes.Select(r => routes.IndexOf(r)).Where(i => i >= 0).ToList(), trip.UntilDispatch))).ToList(), _nextId, _nextCar);
    }

    /// <summary>Takes all trains off, before the network is replaced.</summary>
    internal void Clear()
    {
        _trains.Clear();
        _fronts.Clear();
        Report();
    }

    /// <summary>Puts trains back where they were. The network and the interlocking have to be loaded already.</summary>
    internal void Load(SavedFleet saved)
    {
        Clear();
        foreach (var known in saved.Trains)
        {
            var train = new Train(known.Id, known.Cars.Select(c => new Car(c.Id, VehicleType.Every.First(v => v.Icon == c.Type), c.IsTurned)).ToList())
            {
                Steps = [.. known.Steps], Front = known.Front, IsReversed = known.IsReversed, Speed = known.Speed, Driven = known.Driven,
                DrivingTime = known.DrivingTime, Notice = known.Notice, LineSpeed = known.LineSpeed, SectionSpeed = known.SectionSpeed,
                IsOnSight = known.IsOnSight, MaySectionRise = known.MaySectionRise,
            };
            train.Switches.AddRange(known.Limits.Select(l => new SwitchLimit(l.Speed, l.End)));
            if (known.Trip is { } trip)
            {
                train.Trip = new Trip(new TripPlan(trip.Destination, trip.Path, trip.Stop, false, 0f, null))
                {
                    Problem = trip.Problem, IsStarted = trip.IsStarted, IsCancelled = trip.IsCancelled, MayCallOnAt = trip.MayCallOnAt,
                    CalledOnAt = trip.CalledOnAt, UntilDispatch = trip.UntilDispatch,
                };
                train.Trip.Routes.AddRange(trip.Routes.Select(i => Interlocking.Routes[i]));
            }
            _trains.Add(train.Id, train);
        }
        (_nextId, _nextCar) = (saved.NextId, saved.NextCar);
        Report();
    }

    /// <summary>Why this train cannot be put here, with its middle at the position, or null if it can.</summary>
    public string? FindProblem(TrackPosition position, IReadOnlyList<VehicleType> vehicles)
    {
        if (vehicles.Count == 0)
            return "Vlak nemá žádná vozidla";
        if (Assemble(0, position, true, vehicles) is not { } train)
            return "Sem se vlak nevejde";
        for (int i = 0; i + 1 < train.Steps.Count; i++)
            if (Network.Continuations(train.Steps[i].Travel).Count() != 1
                || Network.Continuations(TrackNetwork.Reverse(train.Steps[i + 1].Travel)).Count() != 1)
                return "Na výhybku vlak postavit nejde";
        var stances = StancesOf(train);
        foreach (var (stance, type) in new[] { (stances[0], vehicles[0]), (stances[^1], vehicles[^1]) })
            if (Network.DeadEnds().Any(e => e.Node.Position.DistanceTo(stance.Middle) < type.Length / 2f + BufferStop.Reach))
                return "Moc blízko zarážedla";
        var others = _trains.Values.SelectMany(t => StancesOf(t).Zip(t.Vehicles, (stance, type) => (stance.Middle, type.Length))).ToList();
        foreach (var (stance, type) in stances.Zip(vehicles))
        {
            var ahead = (stance.Front - stance.Rear).Normalized();
            foreach (var (middle, length) in others)
            {
                var offset = middle - stance.Middle;
                if (Mathf.Abs(offset.Dot(ahead)) < (length + type.Length) / 2f + LeastGap && Mathf.Abs(offset.Cross(ahead)) < SideClearance)
                    return "Tady už vlak stojí";
            }
        }
        return null;
    }

    /// <summary>Puts a train on the track with its middle at the position, facing along the segment if forward.</summary>
    public Train Place(TrackPosition position, bool forward, IReadOnlyList<VehicleType> vehicles)
    {
        if (FindProblem(position, vehicles) is { } problem)
            throw new ArgumentException(problem, nameof(position));
        var train = Assemble(_nextId++, position, forward, vehicles)!;
        train.SetCars(vehicles.Select(v => new Car(_nextCar++, v)).ToList());
        _driver.Settle(train);
        _trains.Add(train.Id, train);
        Report();
        return train;
    }

    public void Remove(int id)
    {
        if (!_trains.Remove(id, out var train))
            return;
        _fronts.Remove(id);
        _dispatcher.End(train, null);
        Abandon(train);
        Report();
    }

    /// <summary>Why a train cannot be divided now, or null if it can.</summary>
    public static string? FindUncouplingProblem(Train train) =>
        train.Cars.Count < 2 ? "Vlak má jen jeden vůz" : train.Speed > 0f || train.Trip != null ? "Vlak musí stát bez naplánované cesty" : null;

    /// <summary>
    /// Divides a standing train before the vehicle with this index. The part with a locomotive
    /// stays the train it was; if both or neither have one, the first part does. Returns the other one.
    /// </summary>
    public Train Uncouple(Train train, int before)
    {
        if (FindUncouplingProblem(train) is { } problem)
            throw new InvalidOperationException(problem);
        if (before <= 0 || before >= train.Cars.Count)
            throw new ArgumentOutOfRangeException(nameof(before));
        if (train.Cars[before - 1].IsJoinedTo(train.Cars[before]))
            throw new InvalidOperationException("Jednotku rozpojit nejde");
        Abandon(train);
        IReadOnlyList<Car> first = train.Cars.Take(before).ToList(), second = train.Cars.Skip(before).ToList();
        bool keepsFirst = first.Any(c => c.Type.IsPowered) || !second.Any(c => c.Type.IsPowered);
        var other = new Train(_nextId++, keepsFirst ? second : first)
        {
            Steps = [.. train.Steps], Front = train.Front, IsReversed = train.IsReversed,
        };
        train.SetCars(keepsFirst ? first : second);
        // The part at the leading end stays where it is; the other one ends where that begins.
        var (leading, trailing) = keepsFirst != train.IsReversed ? (train, other) : (other, train);
        trailing.Front -= leading.Length;
        while (trailing.Front <= 0f && trailing.Steps.Count > 1)
        {
            trailing.Steps.RemoveAt(trailing.Steps.Count - 1);
            trailing.Front += LengthOf(trailing.Steps[^1].Travel);
        }
        TrimTail(leading);
        foreach (var part in new[] { train, other })
        {
            _driver.Settle(part);
            part.Notice = null;
        }
        _trains.Add(other.Id, other);
        Report();
        Recoupled?.Invoke();
        return other;
    }

    /// <summary>A trip to the nearer end of a standing train, or why the two cannot be joined.</summary>
    public TripPlan PlanCoupling(Train train, Train other)
    {
        var last = other.Steps[^1].Travel;
        var first = Network.Segments[other.Steps[0].Travel.SegmentId].Curve;
        float tail = TailOf(other);
        var destination = new Destination(null,
        [
            new(TrackNetwork.Reverse(last), LeadingEndOf(other)),
            new(other.Steps[0].Travel, first.PointAt(other.Steps[0].Travel.Forward ? tail : first.Length - tail)),
        ]) { CoupleTo = other.Id };
        string? problem = train == other ? "Vlak nejde zapřáhnout sám za sebe"
            : other.Speed > 0f || other.Trip != null ? $"{other.Name} musí stát bez naplánované cesty"
            : train.Cars.Count + other.Cars.Count > MostVehicles ? $"Vlak smí mít nejvýš {MostVehicles} vozů" : null;
        return problem == null ? PlanTrip(train, destination) : new TripPlan(destination, [], 0f, false, 0f, problem);
    }

    /// <summary>Joins a train to the one whose end it has reached. The one that came keeps its number.</summary>
    private void Couple(Train train, Train other)
    {
        // Both from the leading end back, with whether each vehicle faces the way the train goes.
        static IEnumerable<(Car Car, bool FacesAhead)> FromFront(Train train, bool isAlong)
        {
            var cars = train.Cars.Select(c => (c, (c.IsTurned == train.IsReversed) == isAlong));
            return train.IsReversed == isAlong ? cars.Reverse() : cars;
        }
        var contact = train.Steps[^1].Travel;
        bool isAlong = other.Steps[0].Travel == contact || Network.Continuations(contact).Contains(other.Steps[0].Travel);
        var steps = isAlong ? other.Steps
            : other.Steps.AsEnumerable().Reverse().Select(s => s with { Travel = TrackNetwork.Reverse(s.Travel) }).ToList();
        float front = isAlong ? other.Front : LengthOf(other.Steps[0].Travel) - TailOf(other);
        var cars = FromFront(other, isAlong).Concat(FromFront(train, true)).ToList();
        if (train.IsReversed)
            cars.Reverse();

        train.Steps = [.. train.Steps, .. steps.Where(s => train.Steps.All(own => own.Travel != s.Travel))];
        train.Front = front;
        train.SetCars(cars.Select(c => c.Car with { IsTurned = c.FacesAhead == train.IsReversed }).ToList());
        _trains.Remove(other.Id);
        _fronts.Remove(other.Id);
        TrimTail(train);
        _driver.Settle(train);
        Abandon(other);
        Report();
        Recoupled?.Invoke();
    }

    /// <summary>Ends the trips of trains that were to be coupled to this one.</summary>
    private void Abandon(Train target)
    {
        foreach (var train in _trains.Values)
            if (train.Trip is { IsCancelled: false } trip && trip.Destination.CoupleTo == target.Id)
            {
                Stop(train);
                trip.Problem = "Vozy už tam nestojí";
            }
    }

    /// <summary>Where each vehicle would stand, in the order of the train, or null if the track is too short.</summary>
    public IReadOnlyList<Stance>? StancesAt(TrackPosition position, bool forward, IReadOnlyList<VehicleType> vehicles) =>
        Assemble(0, position, forward, vehicles) is { } train ? StancesOf(train) : null;

    /// <summary>Where each vehicle stands, in the order of the train.</summary>
    public IReadOnlyList<Stance> StancesOf(Train train)
    {
        var stances = new List<Stance>();
        float before = 0f;
        foreach (var vehicle in train.Vehicles)
        {
            float middle = before + vehicle.Length / 2f, pivot = vehicle.PivotSpacing / 2f;
            before += vehicle.Length;
            var front = PlaceAt(train, middle - pivot);
            var rear = PlaceAt(train, middle + pivot);
            stances.Add(new Stance(front.Point, front.Heading, rear.Point, rear.Heading, PlaceAt(train, middle).SegmentId));
        }
        return stances;
    }

    /// <summary>Whether there is any train on these segments.</summary>
    public bool IsAnyOn(IEnumerable<int> segmentIds)
    {
        var ids = segmentIds.ToHashSet();
        return _trains.Values.Any(t => t.Segments.Any(ids.Contains));
    }

    /// <summary>The train whose outline is at a point, give or take a margin.</summary>
    public Train? Find(Vector2 point, float margin = 0.5f) => _trains.Values.FirstOrDefault(train =>
        StancesOf(train).Zip(train.Vehicles).Any(v =>
        {
            var ahead = (v.First.Front - v.First.Rear).Normalized();
            var offset = point - v.First.Middle;
            return Mathf.Abs(offset.Dot(ahead)) < v.Second.Length / 2f + margin && Mathf.Abs(offset.Cross(ahead)) < 1.5f + margin;
        }));

    /// <summary>The way a train would take, without sending it there.</summary>
    public TripPlan PlanTrip(Train train, Destination destination) => _dispatcher.Plan(train, destination);

    public TripPlan Send(Train train, Destination destination)
    {
        var plan = PlanTrip(train, destination);
        if (!plan.IsValid)
            return plan;
        _dispatcher.End(train, null);
        Abandon(train);
        if (plan.Reverses)
            _driver.Reverse(train);
        train.Trip = new Trip(plan);
        return plan;
    }

    /// <summary>
    /// Whether a train waits only because the track beyond the signal is taken, so that the signal
    /// could call it on.
    /// </summary>
    public bool MayCallOn(Train train) => train.Trip is { IsCancelled: false, MayCallOnAt: not null };

    /// <summary>Lets a train go on sight onto the taken track behind the signal before it.</summary>
    public void CallOn(Train train)
    {
        if (!MayCallOn(train))
            return;
        var trip = train.Trip!;
        (trip.CalledOnAt, trip.MayCallOnAt, trip.UntilDispatch) = (trip.MayCallOnAt, null, 0f);
    }

    /// <summary>Makes a train brake and forget its destination.</summary>
    public void Stop(Train train)
    {
        if (train.Trip is not { } trip)
            return;
        trip.IsCancelled = true;
        if (train.Speed == 0f)
            _dispatcher.End(train, null);
    }

    /// <summary>
    /// Why a signal must not be put to stop now, or null if it may: a train is coming that could
    /// not brake before it any more (SŽ D1, article 82).
    /// </summary>
    public string? FindStoppingProblem(int signalId)
    {
        foreach (var train in _trains.Values)
        {
            if (train.Trip is not { } trip || train.Speed == 0f)
                continue;
            float distance = -train.Front;
            foreach (var travel in trip.Path.SkipLast(1))
            {
                distance += LengthOf(travel);
                if (Network.SignalAtEnd(travel)?.Id == signalId && distance - Driver.StopBefore < Driver.BrakingDistance(train.Speed))
                    return $"{train.Name} už by před ním nestihl zastavit";
            }
        }
        return null;
    }

    /// <summary>Whether a locomotive of the train has a wire it can use, or needs none.</summary>
    public bool HasPower(Train train) => Power.Available(train).Power > 0f;

    /// <summary>The wire these vehicles would need to go from a place where they have none, or null if they can.</summary>
    public string? FindMissingSupply(TrackPosition place, IReadOnlyList<VehicleType> vehicles) =>
        vehicles.Any(v => v.WorksUnder(Network.Segments[place.SegmentId].Equipment.Catenary)) ? null : PowerSupply.NeedOf(vehicles);

    /// <summary>Metres left to the destination.</summary>
    public float DistanceLeft(Train train) => train.Trip is not { } trip ? 0f
        : Mathf.Max(0f, trip.Path.SkipLast(1).Sum(LengthOf) + trip.Stop - train.Front);

    /// <summary>The main signal the train comes to next and the metres to it, or null if there is none.</summary>
    public (TrackSignal Signal, float Distance)? NextSignal(Train train)
    {
        var path = train.Trip?.Path ?? [train.Steps[^1].Travel];
        var travel = path[0];
        var seen = new HashSet<TrackTravel>();
        float distance = -train.Front;
        for (int i = 1; seen.Add(travel); i++)
        {
            distance += LengthOf(travel);
            if (Network.SignalAtEnd(travel) is { IsMain: true } signal)
                return (signal, distance);
            if ((i < path.Count ? path[i] : Interlocking.NextOn(travel)) is not { } next)
                return null;
            travel = next;
        }
        return null;
    }

    /// <summary>A place on the train's way, metres before its leading end, or where its way ends.</summary>
    public (Vector2 Point, float Heading) PlaceAhead(Train train, float metres)
    {
        var path = train.Trip?.Path ?? [train.Steps[^1].Travel];
        float along = train.Front + metres;
        int i = 0;
        while (i + 1 < path.Count && along > LengthOf(path[i]))
            along -= LengthOf(path[i++]);
        var curve = Network.Segments[path[i].SegmentId].Curve;
        along = Mathf.Min(along, curve.Length);
        float at = path[i].Forward ? along : curve.Length - along;
        return (curve.PointAt(at), curve.HeadingAt(at) + (path[i].Forward ? 0f : Mathf.Pi));
    }

    /// <summary>Lets time pass. Returns the trains that have moved.</summary>
    public IReadOnlyCollection<Train> Advance(float seconds)
    {
        var moved = new HashSet<Train>();
        while (seconds > 0f)
        {
            float tick = Mathf.Min(seconds, LongestTick);
            seconds -= tick;
            // Some may be joined on the way.
            foreach (var train in _trains.Values.ToList())
            {
                if (train.Trip == null)
                    continue;
                _dispatcher.Work(train, tick);
                if (train.Trip == null)
                    continue;
                var entered = new List<int>();
                int before = train.Steps.Count;
                var progress = _driver.Drive(train, tick, entered);
                if (progress != Progress.Standing)
                    moved.Add(train);
                if (entered.Count > 0 || train.Steps.Count != before)
                    Interlocking.MoveTrain(entered, _trains.Values.SelectMany(t => t.Segments));
                if (progress == Progress.Arrived && train.Trip.Destination.CoupleTo is { } target)
                {
                    _dispatcher.End(train, "Zapřaženo");
                    Couple(train, _trains[target]);
                }
                else if (progress == Progress.Arrived && DistanceLeft(train) > 1f)
                    _dispatcher.End(train, "Dojel ke stojícím vozům");
                else if (progress == Progress.Arrived)
                    _dispatcher.End(train, train.Trip.Destination.PlatformNumber is { } number ? $"Stojí u nástupiště {number}{(Network.Stations.GetValueOrDefault(train.Trip.Destination.StationId ?? 0) is { } station ? $", {station.Name}" : "")}" : "V cíli");
                else if (train.Trip.IsCancelled && train.Speed == 0f)
                    _dispatcher.End(train, train.Trip.Problem);
            }
        }
        foreach (var train in moved)
            _fronts[train.Id] = LeadingEndOf(train);
        return moved;
    }

    internal float LengthOf(TrackTravel travel) => Network.Segments[travel.SegmentId].Curve.Length;

    /// <summary>
    /// The nearest other train beyond a point on a segment, and metres to it from where the segment begins in the
    /// direction of travel. Null if there is none.
    /// </summary>
    internal (Train Train, float At)? FindTrainOn(TrackTravel travel, float beyond, Train except)
    {
        (Train Train, float At)? nearest = null;
        foreach (var train in _trains.Values)
        {
            if (train == except)
                continue;
            float tail = TailOf(train);
            for (int i = 0; i < train.Steps.Count; i++)
            {
                var on = train.Steps[i].Travel;
                if (on.SegmentId != travel.SegmentId)
                    continue;
                float length = LengthOf(on);
                float from = i == 0 ? tail : 0f, to = i == train.Steps.Count - 1 ? train.Front : length;
                if (on.Forward != travel.Forward)
                    (from, to) = (length - to, length - from);
                if (to > beyond && !(from >= nearest?.At))
                    nearest = (train, Mathf.Max(from, beyond));
            }
        }
        return nearest;
    }

    /// <summary>Metres from the start of the first step to the train's end.</summary>
    internal float TailOf(Train train) =>
        train.Front + train.Steps.SkipLast(1).Sum(s => LengthOf(s.Travel)) - train.Length;

    private Vector2 LeadingEndOf(Train train)
    {
        var travel = train.Steps[^1].Travel;
        var curve = Network.Segments[travel.SegmentId].Curve;
        return curve.PointAt(travel.Forward ? train.Front : curve.Length - train.Front);
    }

    /// <summary>Forgets track the train has left.</summary>
    internal void TrimTail(Train train)
    {
        while (train.Steps.Count > 1 && TailOf(train) >= LengthOf(train.Steps[0].Travel))
            train.Steps.RemoveAt(0);
    }

    /// <summary>A place under the train, metres behind the first vehicle's outer end, and the way that vehicle faces.</summary>
    internal (Vector2 Point, float Heading, int SegmentId) PlaceAt(Train train, float metres)
    {
        float along = train.Front - (train.IsReversed ? train.Length - metres : metres);
        int step = train.Steps.Count - 1;
        while (along < 0f && step > 0)
            along += LengthOf(train.Steps[--step].Travel);
        var travel = train.Steps[step].Travel;
        var curve = Network.Segments[travel.SegmentId].Curve;
        float at = travel.Forward ? along : curve.Length - along;
        return (curve.PointAt(at), curve.HeadingAt(at) + (travel.Forward != train.IsReversed ? 0f : Mathf.Pi), travel.SegmentId);
    }

    /// <summary>Lays a train out along the track as the switches lie. Null if the track ends under it.</summary>
    private Train? Assemble(int id, TrackPosition middle, bool forward, IReadOnlyList<VehicleType> vehicles)
    {
        var train = new Train(id, vehicles.Select(v => new Car(0, v)).ToList());
        float length = Network.Segments[middle.SegmentId].Curve.Length;
        var travel = new TrackTravel(middle.SegmentId, forward);
        train.Steps.Add(new TrainStep(travel));

        float along = forward ? middle.Distance : length - middle.Distance;
        float behind = along - train.Length / 2f;
        train.Front = along + train.Length / 2f;
        while (train.Front > LengthOf(train.Steps[^1].Travel))
        {
            if (Interlocking.NextOn(train.Steps[^1].Travel) is not { } next || train.Segments.Contains(next.SegmentId))
                return null;
            train.Front -= LengthOf(train.Steps[^1].Travel);
            train.Steps.Add(new TrainStep(next));
        }
        while (behind < 0f)
        {
            if (Interlocking.NextOn(TrackNetwork.Reverse(train.Steps[0].Travel)) is not { } previous
                || train.Segments.Contains(previous.SegmentId))
                return null;
            train.Steps.Insert(0, new TrainStep(TrackNetwork.Reverse(previous)));
            behind += LengthOf(previous);
        }
        return train;
    }

    private void OnNetworkChanged()
    {
        if (_trains.Count == 0)
            return;
        foreach (var train in _trains.Values.ToList())
        {
            if (Relocate(train))
            {
                _dispatcher.Repair(train);
                continue;
            }
            _trains.Remove(train.Id);
            _fronts.Remove(train.Id);
            _dispatcher.End(train, null);
        }
        Report();
    }

    /// <summary>Moves a train onto the segments its track now consists of. False if there is none.</summary>
    private bool Relocate(Train train)
    {
        if (train.Segments.All(Network.Segments.ContainsKey))
            return true;
        var steps = new List<TrainStep>();
        foreach (var step in train.Steps)
        {
            var parts = Interlocking.Current(step.Travel);
            if (parts.Count == 0)
                return false;
            foreach (var part in parts)
                if (steps.All(s => s.Travel != part))
                    steps.Add(step with { Travel = part });
        }
        var front = _fronts[train.Id];
        // From the leading end back, as a long train may bend round to where it began.
        int first = Mathf.Max(0, steps.Count - Interlocking.Current(train.Steps[^1].Travel).Count);
        for (int i = first; i < steps.Count; i++)
        {
            var travel = steps[i].Travel;
            var curve = Network.Segments[travel.SegmentId].Curve;
            float at = curve.ClosestDistance(front);
            if (curve.PointAt(at).DistanceTo(front) > 0.1f)
                continue;
            train.Steps = steps[..(i + 1)];
            train.Front = travel.Forward ? at : curve.Length - at;
            TrimTail(train);
            return TailOf(train) > -0.1f;
        }
        return false;
    }

    private void Report()
    {
        foreach (var train in _trains.Values)
            _fronts[train.Id] = LeadingEndOf(train);
        Interlocking.SetStanding(_trains.Values.SelectMany(t => t.Segments));
        Changed?.Invoke();
    }
}
