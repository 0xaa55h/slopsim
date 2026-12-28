//! The shell of the Traxx, measured on the drawing in the data sheet.

use super::{CAB_SEAM, FRAME_BOTTOM, FRAME_TOP, GLASS_BOTTOM, LIP_BOTTOM, ROOF_TOP, WALL_TOP};
use crate::vehicles::cab_shell::{CabShell, Level, level};
use glam::{Vec2, vec2};

pub static SHELL: CabShell = CabShell { seam: CAB_SEAM, upright_to: 3.36, levels: &SHAPE };

static SHAPE: [Level; 14] = [
    level(FRAME_BOTTOM, 1.465, 8.97, 1.31, 1.10),
    level(FRAME_TOP, 1.47, 9.00, 1.32, 1.10),
    level(1.68, 1.47, 9.01, 1.33, 1.10),
    level(2.04, 1.47, 9.015, 1.33, 1.10),
    level(LIP_BOTTOM, 1.47, 8.98, 1.32, 1.10),
    level(GLASS_BOTTOM, 1.47, 8.86, 1.30, 1.10),
    level(2.64, 1.47, 8.74, 1.28, 1.09),
    level(3.17, 1.47, 8.49, 1.23, 1.06),
    level(WALL_TOP, 1.455, 8.40, 1.20, 1.04),
    level(3.53, 1.34, 8.30, 1.12, 0.99),
    level(3.65, 1.22, 8.22, 1.04, 0.93),
    level(3.74, 1.08, 8.10, 0.95, 0.85),
    level(3.81, 0.92, 7.95, 0.84, 0.74),
    level(ROOF_TOP, 0.74, 7.80, 0.68, 0.60),
];

/// The groove between the side of the cab and its front, as (metres from the middle, height).
pub const GROOVE: [Vec2; 9] = [
    vec2(7.84, 3.35),
    vec2(8.06, 3.23),
    vec2(8.30, 2.98),
    vec2(8.47, 2.72),
    vec2(8.65, 2.46),
    vec2(8.79, 2.17),
    vec2(8.88, 1.86),
    vec2(8.92, 1.56),
    vec2(8.92, FRAME_TOP),
];
