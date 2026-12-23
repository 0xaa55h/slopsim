using Godot;
using Slopsim.Tracks;
using static Slopsim.ModelBuilder;

namespace Slopsim.Stations;

/// <summary>What stands at the end of every track that leads nowhere. Its middle is the very end of the track.</summary>
public static class BufferStop
{
	/// <summary>How much of the track it takes, up to the faces of its buffers.</summary>
	public const float Reach = 3f;

	private const float RailCentre = 0.75f;
	private const float BufferSpread = 0.875f;
	private const float BufferHeight = TrackView.RailTop + 1.06f;

	private static readonly Color Red = new(0.78f, 0.10f, 0.09f);
	private static readonly Color White = new(0.92f, 0.92f, 0.90f);
	private static readonly Color Frame = new(0.25f, 0.26f, 0.28f);
	private static readonly Color Rust = new(0.38f, 0.23f, 0.16f);
	private static readonly Color Timber = new(0.36f, 0.26f, 0.18f);
	private static readonly Color Steel = new(0.46f, 0.46f, 0.47f);
	private static readonly Color Black = new(0.09f, 0.09f, 0.10f);

	private static Mesh? _modern;
	private static Mesh? _old;

	/// <summary>Forward in the model is the way trains arrive.</summary>
	public static Mesh Model(bool isOld) => isOld ? _old ??= Build(true) : _modern ??= Build(false);

	private static Mesh Build(bool isOld)
	{
		var model = new ModelBuilder();
		var frame = isOld ? Rust : Frame;
		const float beam = -2.35f, top = BufferHeight + 0.12f;
		foreach (int side in new[] { -1, 1 })
		{
			// An upright on each rail, held from behind and from the front.
			float x = side * RailCentre;
			model.Bar(At(x, TrackView.RailTop, beam + 0.22f), At(x, top, beam + 0.22f), 0.16f, frame);
			model.Bar(At(x, top - 0.12f, beam + 0.25f), At(x, TrackView.RailTop + 0.06f, -0.35f), 0.13f, frame);
			model.Bar(At(x, BufferHeight - 0.25f, beam + 0.15f), At(x, TrackView.RailTop + 0.05f, beam - 0.45f), 0.10f, frame);
			model.Box(At(x, TrackView.RailTop + 0.04f, -1.35f), new Vector3(0.18f, 0.08f, 2.3f), frame);
			if (isOld)
			{
				model.Box(At(side * BufferSpread, BufferHeight, beam - 0.38f), new Vector3(0.36f, 0.36f, 0.46f), Timber.Darkened(0.2f));
				model.Box(At(side * BufferSpread, BufferHeight, -Reach + 0.02f), new Vector3(0.42f, 0.42f, 0.04f), Rust);
				continue;
			}
			model.Cylinder(At(side * BufferSpread, BufferHeight, beam - 0.1f), At(side * BufferSpread, BufferHeight, -Reach + 0.25f), 0.13f, Frame);
			model.Cylinder(At(side * BufferSpread, BufferHeight, -Reach + 0.25f), At(side * BufferSpread, BufferHeight, -Reach + 0.05f), 0.09f, Steel);
			model.Cylinder(At(side * BufferSpread, BufferHeight, -Reach + 0.06f), At(side * BufferSpread, BufferHeight, -Reach), 0.23f, Black, 16);
		}
		model.Bar(At(-RailCentre, TrackView.RailTop + 0.3f, -0.9f), At(RailCentre, TrackView.RailTop + 0.3f, -0.9f), 0.10f, frame);

		// The beam trains run up against, striped so that it can be seen from afar.
		const int stripes = 9;
		const float width = 2.7f, piece = width / stripes;
		for (int i = 0; i < stripes; i++)
			model.Box(At(-width / 2f + (i + 0.5f) * piece, BufferHeight, beam), new Vector3(piece, 0.38f, 0.24f),
				isOld ? i % 2 == 0 ? Timber : Timber.Lightened(0.08f) : i % 2 == 0 ? Red : White);
		if (!isOld)
			return model.Build();
		// The old one has a painted board on top instead.
		model.Bar(At(0f, BufferHeight, beam), At(0f, BufferHeight + 0.95f, beam), 0.07f, Rust);
		model.Box(At(0f, BufferHeight + 0.80f, beam), new Vector3(0.95f, 0.40f, 0.04f), White);
		foreach (int side in new[] { -1, 1 })
			model.Box(At(side * 0.33f, BufferHeight + 0.80f, beam), new Vector3(0.24f, 0.40f, 0.05f), Red);
		return model.Build();
	}
}
