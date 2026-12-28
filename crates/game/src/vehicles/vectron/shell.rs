//! What is particular about the shell of the Vectron.

use super::{CAB_SEAM, FRAME_BOTTOM, FRAME_TOP, GLASS_BOTTOM, GLASS_TOP, ROOF_TOP, WALL_TOP};
use crate::vehicles::cab_shell::{CabShell, Level, level};

pub static SHELL: CabShell = CabShell { seam: CAB_SEAM, upright_to: 3.36, levels: &SHAPE };

pub static SHAPE: [Level; 16] = [
    level(FRAME_BOTTOM, 1.465, 8.96, 1.27, 1.06),
    level(FRAME_TOP, 1.47, 8.96, 1.28, 1.06),
    level(1.55, 1.47, 8.99, 1.29, 1.06),
    level(1.81, 1.47, 9.04, 1.31, 1.06),
    level(2.11, 1.47, 9.08, 1.32, 1.07),
    level(2.36, 1.47, 9.08, 1.32, 1.07),
    level(GLASS_BOTTOM, 1.47, 9.03, 1.31, 1.07),
    level(2.71, 1.47, 8.96, 1.29, 1.07),
    level(2.86, 1.47, 8.90, 1.28, 1.07),
    level(3.16, 1.47, 8.78, 1.25, 1.07),
    level(WALL_TOP, 1.455, 8.70, 1.22, 1.07),
    level(GLASS_TOP, 1.42, 8.63, 1.18, 1.06),
    level(3.55, 1.31, 8.54, 1.11, 0.98),
    level(3.65, 1.20, 8.44, 1.03, 0.92),
    level(3.75, 1.05, 8.28, 0.92, 0.81),
    level(ROOF_TOP, 0.88, 8.10, 0.80, 0.70),
];
