using System;
using System.Linq;
using Godot;
using Slopsim.Tracks;

namespace Slopsim.Signals;

/// <summary>Places signals, sets routes and marks track as occupied, on behalf of the track tool.</summary>
/// <param name="findStoppingProblem">Tells why a signal must not be put to stop now, if there is a reason.</param>
public sealed class SignalTool(
    SignalView view, TrackPanel panel, Node3D ghostParent, Action<TrackCurve, bool> highlight, Func<int, string?> findStoppingProblem)
{
    private const float ArrowLength = 15f;
    // Signals to be hung up go to a mast that stands already, if it is this near.
    private const float MastSnap = 12f;

    public const string InNeutral = "V neutrálním úseku nesmí stát hlavní návěstidlo, vlak by u něj zůstal bez proudu";

    /// <summary>The signal a route is being set from.</summary>
    public TrackSignal? RouteStart { get; private set; }

    private TrackNetwork Network => view.Tracks.Network;
    private Interlocking Interlocking => view.Interlocking;

    private bool _flipped;
    private SignalModel? _ghost;
    private (SignalType Type, int Speed, SignalMount Mount, float? Room) _ghostKind;

    public void Flip() => _flipped = !_flipped;

    /// <summary>Drops a half-made route. False if there was none.</summary>
    public bool Cancel()
    {
        bool had = RouteStart != null;
        RouteStart = null;
        return had;
    }

    public TrackSignal? FindSignal(Vector2 ground, float range) => Network.Signals.Values
        .Where(s => view.FootOf(s).DistanceTo(ground) <= range)
        .MinBy(s => view.FootOf(s).DistanceSquaredTo(ground));

    public void Click(TrackMode mode, Vector2 ground, float range)
    {
        switch (mode)
        {
            case TrackMode.Signal:
                var anchor = SignalAnchor(ground, range);
                if (Network.CanPlaceSignal(anchor) && !IsWrongBlock(anchor, HeadingAt(anchor, ground)) && !IsInNeutral(anchor))
                    Network.PlaceSignal(anchor, HeadingAt(anchor, ground), panel.SignalType, panel.SignalSpeed, panel.IsSignalHung);
                break;
            case TrackMode.Route:
                ClickRoute(ground, range);
                break;
            case TrackMode.Occupy:
                if (Network.Find(ground, range) is { } place)
                {
                    var section = Interlocking.SectionAt(place.SegmentId);
                    Interlocking.MarkOccupied(section, !section.Any(Interlocking.Occupied.Contains));
                }
                break;
        }
    }

    /// <summary>Shows what a click would do and returns the status text.</summary>
    public string Preview(TrackMode mode, Vector2 ground, float range)
    {
        HideGhost();
        // Undo may have taken it away.
        if (RouteStart != null && !Network.Signals.ContainsKey(RouteStart.Id))
            RouteStart = null;
        return mode switch
        {
            TrackMode.Signal => PreviewSignal(ground, range),
            TrackMode.Route => PreviewRoute(ground, range),
            _ => PreviewOccupy(ground, range),
        };
    }

    public void HideGhost()
    {
        if (_ghost != null)
            _ghost.Visible = false;
    }

    // The player has to ask for it, as it leads to taken track.
    private static bool WantsCallOn => Input.IsKeyPressed(Key.Shift);

    private void ClickRoute(Vector2 ground, float range)
    {
        if (RouteStart == null)
        {
            if (FindStart(ground, range) is not { } start)
                return;
            if (Interlocking.RouteFrom(start.Id) is { } route)
            {
                if (findStoppingProblem(start.Id) == null)
                    Interlocking.Cancel(route);
            }
            else
                RouteStart = start;
            return;
        }
        if (FindEnd(ground, range) is { } end && Interlocking.SetRoute(RouteStart.Id, end, WantsCallOn).IsValid)
            RouteStart = null;
    }

    private string PreviewSignal(Vector2 ground, float range)
    {
        var anchor = SignalAnchor(ground, range);
        if (!anchor.IsAttached)
            return "Ukaž na pravou stranu koleje";
        if (!Network.CanPlaceSignal(anchor))
            return "Na výhybku návěstidlo nejde postavit";

        float heading = HeadingAt(anchor, ground);
        var mount = panel.IsSignalHung ? OverheadPlanner.MountAt(Network, anchor, heading) : SignalMount.Ground;
        var kind = (panel.SignalType, panel.SignalSpeed, mount, Room: SignalView.RoomBeside(Network, anchor.Position, heading));
        if (_ghost == null || _ghostKind != kind)
        {
            _ghost?.QueueFree();
            _ghostKind = kind;
            _ghost = new SignalModel(kind.SignalType, kind.SignalSpeed, view.Paint, mount, kind.Room);
            _ghost.Show(SignalAspect.Stop with { Blue = Lamp.On });
            ghostParent.AddChild(_ghost);
        }
        _ghost.Transform = SignalView.PlaceFor(_ghost, anchor.Position, heading, SignalView.GroundBeside(Network, anchor.Position, heading));
        _ghost.Visible = true;
        // Shows which way the trains it is for are going.
        bool isWrong = IsWrongBlock(anchor, heading), isInNeutral = IsInNeutral(anchor);
        highlight(new TrackCurve(anchor.Position, heading, ArrowLength, 0f), !isWrong && !isInNeutral);
        if (isInNeutral)
            return InNeutral;
        if (isWrong)
            return "Je tu výhybka před dalším hlavním návěstidlem. Postav sem vjezdové, nebo ho nejdřív dej před výhybku";
        return panel.IsSignalHung && mount == SignalMount.Ground
            ? "Kolej nemá trolej, návěstidlo bude stát na zemi" : "Klepnutím postavíš, R otočí směr";
    }

    private string PreviewRoute(Vector2 ground, float range)
    {
        if (RouteStart == null)
        {
            if (FindStart(ground, range) is not { } start)
                return "Klepni na návěstidlo, kde cesta začíná";
            string shows = Interlocking.AspectOf(start).Describe();
            return Interlocking.RouteFrom(start.Id) == null ? $"{shows}. Klepnutím začneš cestu"
                : findStoppingProblem(start.Id) is { } problem ? $"{shows}. Cestu teď zrušit nejde: {problem}" : $"{shows}. Klepnutím cestu zrušíš";
        }
        if (FindEnd(ground, range) is not { } end)
            return "Klepni na cílové návěstidlo nebo konec koleje";
        var plan = Interlocking.Plan(RouteStart.Id, end, WantsCallOn);
        foreach (var travel in plan.Path)
            highlight(Network.Segments[travel.SegmentId].Curve, plan.IsValid);
        if (!plan.IsValid)
            return !WantsCallOn && Interlocking.Plan(RouteStart.Id, end, true).IsValid
                ? $"{plan.Problem}. Se Shiftem dovolíš vjezd na přivolávací návěst" : plan.Problem!;
        if (plan.Routes.Any(r => r.IsCallOn))
            return $"Klepnutím dovolíš jízdu na přivolávací návěst: podle rozhledu, nejvýš {Interlocking.SpeedOnSight} km/h";
        int slowest = plan.Routes.Select(Interlocking.SpeedOf).Where(s => s > 0).DefaultIfEmpty(0).Min();
        return slowest == 0 ? "Klepnutím postavíš cestu" : $"Klepnutím postavíš cestu, {slowest} km/h";
    }

    private string PreviewOccupy(Vector2 ground, float range)
    {
        if (Network.Find(ground, range) is not { } place)
            return "Klepni na úsek, který chceš obsadit";
        var section = Interlocking.SectionAt(place.SegmentId);
        bool occupied = section.Any(Interlocking.Occupied.Contains);
        foreach (int id in section)
            highlight(Network.Segments[id].Curve, occupied);
        return occupied ? "Klepnutím úsek uvolníš" : "Klepnutím úsek obsadíš";
    }

    /// <summary>Whether a block signal is about to be placed before a switch, which only entry signals may guard.</summary>
    private bool IsWrongBlock(TrackAnchor anchor, float heading)
    {
        if (panel.SignalType != SignalType.Block)
            return false;
        // Just beyond the signal, in its direction.
        if (Network.Find(anchor.Position + Vector2.FromAngle(heading) * 0.5f, 1f) is not { } place)
            return false;
        bool isForward = Mathf.Cos(Network.Segments[place.SegmentId].Curve.HeadingAt(place.Distance) - heading) > 0f;
        return Interlocking.GuardsSwitch([new TrackTravel(place.SegmentId, isForward)]);
    }

    /// <summary>Whether a train could be made to stand where it has no power.</summary>
    private bool IsInNeutral(TrackAnchor anchor) =>
        new TrackSignal(0, 0, true, panel.SignalType).IsMain && Electrification.IsInsideNeutral(Network, anchor);

    private TrackSignal? FindStart(Vector2 ground, float range) => Network.Signals.Values
        .Where(s => s.CanStartRoute && view.FootOf(s).DistanceTo(ground) <= range)
        .MinBy(s => view.FootOf(s).DistanceSquaredTo(ground));

    /// <summary>The joint of a signal, or an open track end.</summary>
    public int? FindEnd(Vector2 ground, float range)
    {
        var signals = Network.Signals.Values
            .Where(s => s.DividesTrack)
            .Select(s => (s.NodeId, Distance: view.FootOf(s).DistanceTo(ground)));
        var ends = Network.Nodes.Values
            .Where(n => Network.Segments.Values.Count(s => s.StartNode == n.Id || s.EndNode == n.Id) == 1)
            .Select(n => (NodeId: n.Id, Distance: n.Position.DistanceTo(ground)));
        var near = signals.Concat(ends).Where(e => e.Distance <= range).ToList();
        return near.Count == 0 ? null : near.MinBy(e => e.Distance).NodeId;
    }

    private TrackAnchor SignalAnchor(Vector2 ground, float range)
    {
        var anchor = Network.AnchorAt(ground, range);
        if (!panel.IsSignalHung || anchor.SegmentId is not { } id || !view.Tracks.Overheads.TryGetValue(id, out var line))
            return anchor;
        var curve = line.Segment.Curve;
        float along = curve.ClosestDistance(anchor.Position);
        // Not the ones at the very ends, where hardly any track would be left beyond the signal.
        var near = line.Hangs.Select(h => h.Along)
            .Where(a => Mathf.Abs(a - along) <= MastSnap && a > 3f && a < curve.Length - 3f).ToList();
        return near.Count == 0 ? anchor : Network.AnchorAt(curve.PointAt(near.MinBy(a => Mathf.Abs(a - along))), 0.1f);
    }

    /// <summary>The direction for which the mouse is on the right-hand side.</summary>
    private float HeadingAt(TrackAnchor anchor, Vector2 ground)
    {
        float heading = anchor.NodeId is { } id ? Network.Nodes[id].Heading : anchor.Headings[0];
        bool onRight = (ground - anchor.Position).Dot(TrackCurve.RightOf(heading)) >= 0f;
        return onRight != _flipped ? heading : heading + Mathf.Pi;
    }
}
