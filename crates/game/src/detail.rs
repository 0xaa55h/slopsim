//! Leaves out what is too small to be made out. A film sees as far as the horizon, so there it
//! depends on where each thing is. The camera from above is equally far from everything, there it
//! depends on the zoom.

use crate::camera_rig::CameraRig;
use crate::film::{Film, Seat};
use crate::model::Seen;
use bevy::camera::primitives::Aabb;
use bevy::prelude::*;
use glam::Vec3A;
use sim::math::ceil_to_int;
use sim::tracks::TrackCurve;

/// From above, things look as small as in a film from this many times less than the height of the view.
const FROM_ABOVE: f32 = 1.2;
/// Longer rows are divided, so that their far end can be left out while the near one is seen.
const LONGEST_ROW: f32 = 150.0;

/// Shows an entity only from so far away.
#[derive(Component, Clone, Copy, Debug)]
pub struct Detail {
    seen: Seen,
    in_film: Option<Seen>,
    /// The room it takes up, next to its own place.
    bounds: Aabb,
}

impl Detail {
    pub fn new(seen: Seen, in_film: Option<Seen>, bounds: Aabb) -> Self {
        Self { seen, in_film, bounds }
    }

    /// For something that only the view from above shows.
    pub fn from_above() -> Self {
        Self::new(Seen::FromAbove, None, Aabb::default())
    }

    fn is_seen_from(&self, seat: &Seat, place: &GlobalTransform) -> bool {
        let seen = self.in_film.unwrap_or(self.seen);
        if matches!(seen, Seen::Always | Seen::FromAbove) {
            return seen == Seen::Always;
        }
        let eye = Vec3A::from(seat.place);
        let nearest = if self.in_film.is_some() {
            // Only things that are built where they belong ask for this.
            Vec3A::from(place.translation()) + eye.clamp(self.bounds.min(), self.bounds.max())
        } else {
            place.affine().transform_point3a(self.bounds.center)
        };
        seen.is_within(eye.distance(nearest) / seat.closeness)
    }
}

impl Seen {
    fn is_within(self, away: f32) -> bool {
        match self {
            Seen::Always | Seen::FromAbove => true,
            Seen::Within(metres) => away <= metres,
            Seen::Beyond(metres) => away > metres,
            Seen::Between(from, to) => away > from && away <= to,
        }
    }

    /// Whether the view from above, so many metres high, shows it.
    pub fn from_above(self, height: f32) -> bool {
        self.is_within(height / FROM_ABOVE)
    }

    pub fn visibility(self, height: f32) -> Visibility {
        visibility(self.from_above(height))
    }
}

fn visibility(is_seen: bool) -> Visibility {
    if is_seen { Visibility::Inherited } else { Visibility::Hidden }
}

/// Where everything was seen from last.
#[derive(Clone, Copy, PartialEq)]
pub enum View {
    Above(f32),
    Film(Seat),
}

/// Goes through everything only when the view changes. What is built later is born right for the
/// one from above.
pub fn show_details(
    rig: Single<&CameraRig>,
    film: Res<Film>,
    mut details: Query<(&Detail, &GlobalTransform, &mut Visibility)>,
    mut shown_from: Local<Option<View>>,
) {
    let view = film.seat().map_or(View::Above(rig.size()), View::Film);
    // While a film runs, things may come and go too.
    if *shown_from == Some(view) && matches!(view, View::Above(_)) {
        return;
    }
    *shown_from = Some(view);
    for (detail, place, mut visible) in &mut details {
        visible.set_if_neq(visibility(match &view {
            View::Above(height) => detail.seen.from_above(*height),
            View::Film(seat) => detail.is_seen_from(seat, place),
        }));
    }
}

/// Divides places along tracks that are near each other into rows short enough to be shown or
/// left out as one.
pub fn rows<T>(tracks: &[(TrackCurve, Vec<(f32, T)>)]) -> Vec<Vec<T>>
where
    T: Copy,
{
    let count = tracks.iter().map(|(curve, _)| ceil_to_int(curve.length / LONGEST_ROW)).max().unwrap_or(1).max(1);
    let mut rows = vec![Vec::new(); count as usize];
    for (curve, places) in tracks {
        for (along, place) in places {
            let row = (along / curve.length * count as f32) as i32;
            rows[row.clamp(0, count - 1) as usize].push(*place);
        }
    }
    rows.retain(|row| !row.is_empty());
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Vec2, Vec3};

    #[test]
    fn one_look_is_replaced_by_the_other() {
        for height in [20.0, 335.9, 336.1, 1000.0] {
            assert_ne!(Seen::Within(280.0).from_above(height), Seen::Beyond(280.0).from_above(height));
            assert!(Seen::Always.from_above(height));
        }
        assert!(Seen::Within(280.0).from_above(335.9));
    }

    #[test]
    fn films_leave_out_what_is_far_away() {
        let around = Aabb::from_min_max(Vec3::new(90.0, 0.0, -10.0), Vec3::new(110.0, 5.0, 10.0));
        let here = GlobalTransform::IDENTITY;
        let seat = |x: f32, closeness: f32| Seat { place: Vec3::new(x, 2.5, 0.0), right: Vec3::X, closeness };
        let row = Detail::new(Seen::Within(50.0), None, around);
        assert!(row.is_seen_from(&seat(51.0, 1.0), &here));
        assert!(!row.is_seen_from(&seat(49.0, 1.0), &here));
        // A long lens brings it nearer.
        assert!(row.is_seen_from(&seat(-49.0, 3.0), &here));
        let wood = Detail::new(Seen::Within(50.0), Some(Seen::Between(20.0, 80.0)), around);
        for (x, is_seen) in [(100.0, false), (71.0, false), (69.0, true), (11.0, true), (9.0, false)] {
            assert_eq!(wood.is_seen_from(&seat(x, 1.0), &here), is_seen, "from {x}");
        }
        assert!(!Detail::from_above().is_seen_from(&seat(0.0, 1.0), &here));
    }

    #[test]
    fn long_rows_are_divided() {
        let curve = TrackCurve::new(Vec2::ZERO, 0.0, 400.0, 0.0);
        let places = (0..=400).map(|i| (i as f32, i)).collect();
        let rows = rows(&[(curve, places)]);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows.iter().map(Vec::len).sum::<usize>(), 401);
        assert!(rows.iter().all(|row| row.len() <= 135));
    }
}
