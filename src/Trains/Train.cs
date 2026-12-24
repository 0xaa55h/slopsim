using System.Collections.Generic;
using System.Linq;
using Slopsim.Signals;
using Slopsim.Tracks;

namespace Slopsim.Trains;

/// <summary>Track under a train, and the speed in km/h allowed there when it came; 0 means no restriction.</summary>
public readonly record struct TrainStep(TrackTravel Travel, int Limit = 0);

/// <summary>A speed in km/h that holds until the whole train has passed a place, metres ahead of its leading end.</summary>
internal readonly record struct SwitchLimit(int Speed, float End);

/// <summary>A way for a train to a destination, or why it cannot go there.</summary>
/// <param name="Path">Starts with the segment under the leading end. Empty if there is no way.</param>
/// <param name="Stop">Metres along the last segment to where the leading end stops.</param>
/// <param name="Reverses">The train has to change direction first.</param>
/// <param name="Length">Metres to go.</param>
public sealed record TripPlan(
    Destination Destination, IReadOnlyList<TrackTravel> Path, float Stop, bool Reverses, float Length, string? Problem)
{
    public bool IsValid => Problem == null;
    /// <summary>There would be a way if only the train had power all along it.</summary>
    public bool LacksPower { get; init; }
}

/// <summary>One vehicle on the map. Keeps its number whichever train it is in.</summary>
/// <param name="IsTurned">It faces the end of the train instead of its first vehicle.</param>
public sealed record Car(int Id, VehicleType Type, bool IsTurned = false)
{
    /// <summary>Whether it and the one behind it are cars of one unit, which cannot be parted.</summary>
    public bool IsJoinedTo(Car next) =>
        (IsTurned ? Type.IsJoinedAhead : Type.IsJoinedBehind) && (next.IsTurned ? next.Type.IsJoinedBehind : next.Type.IsJoinedAhead);
}

/// <summary>A train's journey to a destination.</summary>
public sealed class Trip(TripPlan plan)
{
    public Destination Destination { get; } = plan.Destination;

    /// <summary>What is left of it, from the segment under the leading end.</summary>
    public IReadOnlyList<TrackTravel> Path { get; internal set; } = plan.Path;

    /// <summary>Metres along the last segment of the path to where the leading end stops.</summary>
    public float Stop { get; internal set; } = plan.Stop;

    /// <summary>What the train is waiting for, if anything.</summary>
    public string? Problem { get; internal set; }

    /// <summary>The way to the first signal is locked, so the train may set off.</summary>
    public bool IsStarted { get; internal set; }

    /// <summary>The train is braking, and the trip ends when it stands.</summary>
    public bool IsCancelled { get; internal set; }

    /// <summary>The signal before taken track that could call the train on, if the player wishes.</summary>
    internal int? MayCallOnAt { get; set; }
    /// <summary>The signal at which the player has allowed that.</summary>
    internal int? CalledOnAt { get; set; }

    internal List<Route> Routes { get; } = [];
    internal float UntilDispatch { get; set; }
}

/// <summary>Vehicles in a row. Only <see cref="Fleet"/> and its helpers move them.</summary>
public sealed class Train
{
    public int Id { get; }
    public string Name => IsPowered ? $"Vlak {Id}" : $"Vozy {Id}";

    /// <summary>In the order they were put together, whichever way the train is going. Replaced when it is coupled or uncoupled.</summary>
    public IReadOnlyList<Car> Cars { get; private set; } = [];
    public IReadOnlyList<VehicleType> Vehicles { get; private set; } = [];
    public float Length { get; private set; }
    /// <summary>In km/h.</summary>
    public int TopSpeed { get; private set; }
    public float Mass { get; private set; }
    /// <summary>Of all locomotives, whether or not they have a wire they can use.</summary>
    public float Power { get; private set; }
    public float Pull { get; private set; }
    /// <summary>Without a locomotive it only stands where it was left.</summary>
    public bool IsPowered => Power > 0f;
    /// <summary>The voltages its locomotives work with, or null if it can go without a wire.</summary>
    public string? NeededSupply => PowerSupply.NeedOf(Vehicles);

    /// <summary>In metres per second.</summary>
    public float Speed { get; internal set; }
    public Trip? Trip { get; internal set; }

    /// <summary>Metres driven and seconds spent on the move since it was placed.</summary>
    public float Driven { get; internal set; }
    public float DrivingTime { get; internal set; }

    /// <summary>In km/h, for the track under the whole train.</summary>
    public int AllowedSpeed => Interlocking.Slower(SectionSpeed, Switches.Aggregate(
        Steps.Aggregate(TopSpeed, (speed, step) => Interlocking.Slower(speed, step.Limit)), (speed, limit) => Interlocking.Slower(speed, limit.Speed)));

    /// <summary>What became of the last trip.</summary>
    public string? Notice { get; internal set; }

    /// <summary>The last vehicle leads.</summary>
    public bool IsReversed { get; internal set; }

    /// <summary>Segments under the train from its end to its leading end, in the direction of travel.</summary>
    public IReadOnlyList<TrainStep> Way => Steps;

    /// <summary>Metres from the start of the last step to the leading end.</summary>
    public float Front { get; internal set; }

    internal List<TrainStep> Steps { get; set; } = [];
    /// <summary>Speed given by the last speed board, in km/h; 0 if by none.</summary>
    internal int LineSpeed { get; set; }
    /// <summary>Speed the last main signal gives up to the next one; 0 if none.</summary>
    internal int SectionSpeed { get; set; }
    /// <summary>The last main signal called it on: something may stand on the track ahead.</summary>
    internal bool IsOnSight { get; set; }
    /// <summary>The next main signal may raise it once the driver sees it.</summary>
    internal bool MaySectionRise { get; set; }
    /// <summary>What main signals give for the switches just behind them.</summary>
    internal List<SwitchLimit> Switches { get; } = [];

    internal Train(int id, IReadOnlyList<Car> cars)
    {
        Id = id;
        SetCars(cars);
    }

    internal void SetCars(IReadOnlyList<Car> cars)
    {
        var vehicles = cars.Select(c => c.Type).ToList();
        (Cars, Vehicles) = (cars, vehicles);
        Length = vehicles.Sum(v => v.Length);
        TopSpeed = vehicles.Min(v => v.TopSpeed);
        Mass = vehicles.Sum(v => v.Mass);
        Power = vehicles.Sum(v => v.Power);
        Pull = vehicles.Sum(v => v.Pull);
    }

    public IEnumerable<int> Segments => Steps.Select(s => s.Travel.SegmentId);
}
