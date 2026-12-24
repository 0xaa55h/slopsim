using Godot;

namespace Slopsim.Trains;

/// <summary>
/// What a train sounds like, from how its speed changes. The recording begins with setting off
/// and ends with a part that repeats, marked by the loop points in the file.
/// </summary>
public partial class TrainSound : AudioStreamPlayer3D
{
    // Loudness when keeping speed and when braking, next to 1 when speeding up.
    private const float Steady = 0.65f;
    private const float Braking = 0.35f;
    // Metres per second below which a braking train falls silent.
    private const float Slow = 4f;
    // Pitch of the repeating part when crawling and at top speed.
    private const float LowPitch = 0.85f;
    private const float HighPitch = 1.12f;
    // Change per second.
    private const float LoudnessEasing = 0.8f;
    private const float PitchEasing = 0.04f;
    private const float KmhPerMs = 3.6f;

    public Train Train { get; init; } = null!;

    /// <summary>How fast the time passes. Silent in a pause, and quieter when it runs faster, as many trains set off one after another.</summary>
    public int TimeSpeed
    {
        get => _timeSpeed;
        set => (_timeSpeed, StreamPaused) = (value, value == 0);
    }

    /// <summary>The part before the repeating one is being played.</summary>
    public bool IsSettingOff => Playing && _played < _setOffLength;

    private float _setOffLength;
    private float _played;
    private float _lastSpeed;
    private float _loudness;
    private int _timeSpeed = 1;

    /// <summary>The sound of a train's first engine that has one, or null if none does.</summary>
    public static TrainSound? For(Train train)
    {
        foreach (var vehicle in train.Vehicles)
            if (vehicle is { IsPowered: true, Sound: { } path })
                return new TrainSound { Name = $"Sound{train.Id}", Train = train, Stream = GD.Load<AudioStreamWav>(path) };
        return null;
    }

    public override void _Ready()
    {
        var recording = (AudioStreamWav)Stream;
        _setOffLength = recording.LoopBegin / (float)recording.MixRate;
        // Full loudness up to this many metres away, so that it is heard well from the usual height.
        UnitSize = 35f;
        MaxDb = 0f;
        MaxDistance = 1200f;
    }

    public override void _Process(double delta)
    {
        if (TimeSpeed == 0)
            return;
        float speed = Train.Speed, change = speed - _lastSpeed;
        if (_lastSpeed == 0f && speed > 0f)
            SetOff();
        _lastSpeed = speed;
        if (!Playing)
            return;

        float target = change > 0f ? 1f : change < 0f || speed == 0f ? Braking * Mathf.Min(1f, speed / Slow) : Steady;
        _loudness = Mathf.MoveToward(_loudness, target, LoudnessEasing * TimeSpeed * (float)delta);
        if (speed == 0f && _loudness == 0f)
        {
            Stop();
            return;
        }
        VolumeLinear = _loudness / Mathf.Sqrt(TimeSpeed);

        // The hum of the converter while setting off has a pitch of its own, whatever the speed.
        _played += (float)delta * PitchScale;
        float pitch = IsSettingOff ? 1f : Mathf.Lerp(LowPitch, HighPitch, speed * KmhPerMs / Train.TopSpeed);
        PitchScale = Mathf.MoveToward(PitchScale, pitch, PitchEasing * (float)delta);
    }

    private void SetOff()
    {
        _played = 0f;
        PitchScale = 1f;
        _loudness = 1f;
        VolumeLinear = 1f / Mathf.Sqrt(TimeSpeed);
        Play();
    }
}
