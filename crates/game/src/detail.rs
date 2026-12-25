//! Leaves out what is too small to be made out. The camera from above is equally far from
//! everything, so there it depends on the zoom.

use crate::camera_rig::CameraRig;
use crate::model::Seen;
use bevy::prelude::*;
use sim::math::ceil_to_int;
use sim::tracks::TrackCurve;

/// From above, things look as small as from this many times less than the height of the view.
const FROM_ABOVE: f32 = 1.2;
/// Longer rows are divided, so that their far end can be left out while the near one is seen.
const LONGEST_ROW: f32 = 150.0;

/// Shows an entity only from so far away.
#[derive(Component, Clone, Copy, Debug)]
pub struct Detail(pub Seen);

impl Seen {
    /// Whether the view from above, so many metres high, shows it.
    pub fn from_above(self, height: f32) -> bool {
        match self {
            Seen::Always => true,
            Seen::Within(metres) => height <= metres * FROM_ABOVE,
            Seen::Beyond(metres) => height > metres * FROM_ABOVE,
        }
    }

    pub fn visibility(self, height: f32) -> Visibility {
        if self.from_above(height) { Visibility::Inherited } else { Visibility::Hidden }
    }
}

/// Goes through everything only when the zoom passes a limit. What is built later is born right.
pub fn show_details(
    rig: Single<&CameraRig>,
    mut details: Query<(&Detail, &mut Visibility)>,
    mut shown_at: Local<Option<f32>>,
) {
    let height = rig.size();
    if *shown_at == Some(height) {
        return;
    }
    *shown_at = Some(height);
    for (detail, mut visibility) in &mut details {
        visibility.set_if_neq(detail.0.visibility(height));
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
    use glam::Vec2;

    #[test]
    fn one_look_is_replaced_by_the_other() {
        for height in [20.0, 335.9, 336.1, 1000.0] {
            assert_ne!(Seen::Within(280.0).from_above(height), Seen::Beyond(280.0).from_above(height));
            assert!(Seen::Always.from_above(height));
        }
        assert!(Seen::Within(280.0).from_above(336.0));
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
