//! Compare the catalogue backend with the regular Python build for thin walls.
#[cfg(feature = "catalog-direct")]
fn main() {
    use rconcrete_sections::{rolled::Representation::Original, Parametric, Shape, Standard};
    println!("case;parameter;n_target;status;elements;It;ky;kz;it_iterations;y_iterations;z_iterations;residual");
    for (t, n) in [
        (0.2, 5000),
        (0.1, 5000),
        (0.05, 5000),
        (0.01, 5000),
        (0.01, 200),
    ] {
        let ring = Shape::Standard(Standard::Annulus { d: 100., t });
        let square = Shape::Parametric(Parametric::Box {
            b: 100.,
            h: 100.,
            t,
            root: 0.,
        });
        for (case, shape) in [("ring", ring), ("square", square)] {
            match shape.shear(Original, n, 0.3) {
                Ok(data) => {
                    let s = data.result;
                    let tor = s.torsion;
                    let [ky, kz] = s.kappa;
                    let [iy, iz] = s.iterations;
                    let residual = s.residuals.into_iter().fold(tor.residual, f64::max);
                    println!(
                        "{case};{t};{n};ok;{};{};{ky};{kz};{};{iy};{iz};{residual}",
                        tor.elements, tor.it, tor.iterations
                    );
                }
                Err(error) => println!("{case};{t};{n};{error};;;;;;;;"),
            }
        }
    }
}

#[cfg(not(feature = "catalog-direct"))]
fn main() {
    eprintln!("Use --features catalog-direct");
}
