//! Keep true curves for adaptive warping tests. A user polygon is piecewise linear.
#[cfg(feature = "torsion")]
fn main() {
    use rconcrete_sections::{rolled::Representation::Original, Shape, Standard};
    println!("delta;n_target;elements;It;Iomega;Iomega_ref;area_difference");
    for delta in [0., 0.0001, 0.001, 0.01] {
        let (a, b) = (50.0_f64, 50. * (1. - delta));
        let shape = Shape::Standard(Standard::Ellipse {
            b: 2. * a,
            h: 2. * b,
        })
        .outline([0.; 2], 0., Original)
        .unwrap();
        let iw = std::f64::consts::PI * (a * b).powi(3) / 24.
            * ((a * a - b * b) / (a * a + b * b)).powi(2);
        for n in [1250, 5000, 10000] {
            let r = shape.torsion_fem(true, n).unwrap().result;
            println!(
                "{delta};{n};{};{};{};{iw};{}",
                r.elements,
                r.it,
                r.i_omega.unwrap(),
                r.area_difference
            );
        }
    }
}

#[cfg(not(feature = "torsion"))]
fn main() {
    eprintln!("Use --features torsion");
}
