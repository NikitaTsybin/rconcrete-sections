//! One compatibility contract for build.rs, Rust and the live catalogue.
//! Increment only the affected revision when a numerical method changes.
pub const CATALOG_ELEMENTS: usize = 5000;
pub const CATALOG_NU: [f64; 6] = [0., 0.1, 0.2, 0.3, 0.4, 0.5];
pub const ARC_STEP: f64 = 2.5;
pub const COARSE_ARC_STEP: f64 = 5.0;
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CalculationRecipe {
    pub algorithm: String,
    pub versions: Versions,
    pub elements_target: usize,
    pub coarse_target: usize,
    pub arc_step_deg: f64,
    pub coarse_arc_step_deg: f64,
    pub nu: [f64; 6],
}
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Versions {
    pub format: u32,
    pub geometry: u32,
    pub mesh: u32,
    pub torsion: u32,
    pub shear: u32,
}
impl CalculationRecipe {
    pub fn current() -> Self {
        Self {
            algorithm: "rconcrete-sections/p2-trefftz-v1".into(),
            versions: Versions {
                format: 1,
                geometry: 1,
                mesh: 1,
                torsion: 1,
                shear: 1,
            },
            elements_target: CATALOG_ELEMENTS,
            coarse_target: CATALOG_ELEMENTS / 4,
            arc_step_deg: ARC_STEP,
            coarse_arc_step_deg: COARSE_ARC_STEP,
            nu: CATALOG_NU,
        }
    }
}
