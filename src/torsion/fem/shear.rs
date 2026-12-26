//! Энергетические площади и центр сдвига. Координаты y вправо, z вверх.
use super::{add, dot, mesh, mul, sub, torsion, Element, Point, Polygon, Result, System, MID};
use crate::torsion::{ShearPart, ShearSolution};

fn quadrature(e: &Element, mut visit: impl FnMut(f64, [f64; 3], Point, [Point; 6])) {
    for (a, weight) in [
        (0.445948490915965, 0.223381589678011),
        (0.091576213509771, 0.109951743655322),
    ] {
        for i in 0..3 {
            let mut l = [a; 3];
            l[i] = 1. - 2. * a;
            visit(e.area * weight, l, e.at(l), e.gradients(l));
        }
    }
}

struct Moments {
    area: f64,
    iy: f64,
    iz: f64,
    iyz: f64,
    det: f64,
}

impl Moments {
    // Используем моменты самой сетки для совместности правых частей задачи Неймана.
    fn central(elements: &mut [Element]) -> Result<(Self, Point)> {
        let mut area = 0.;
        let mut center = [0.; 2];
        for e in elements.iter() {
            area += e.area;
            center = add(center, mul(e.at([1. / 3.; 3]), e.area));
        }
        center = mul(center, 1. / area);
        let (mut iy, mut iz, mut iyz) = (0., 0., 0.);
        for e in elements {
            for p in &mut e.p {
                *p = sub(*p, center);
            }
            for l in MID {
                let [y, z] = e.at(l);
                iy += e.area / 3. * z * z;
                iz += e.area / 3. * y * y;
                iyz += e.area / 3. * y * z;
            }
        }
        let det = iy * iz - iyz * iyz;
        if !det.is_finite() || det <= 0. {
            return Err("Вырожденная матрица моментов сечения".into());
        }
        Ok((
            Self {
                area,
                iy,
                iz,
                iyz,
                det,
            },
            center,
        ))
    }

    // Два единичных нагружения. Возвращаем объёмные источники и
    // поправки Пуассона к градиентам для напряжений при Qy=1 и Qz=1.
    fn fields(&self, [y, z]: Point, nu: f64) -> (Point, [Point; 2]) {
        let (a, b, c) = (self.iy / self.det, self.iz / self.det, self.iyz / self.det);
        let u = nu / (4. * (1. + nu));
        let r = u * (y * y - z * z);
        let q = u * 2. * y * z;
        (
            [a * y - c * z, b * z - c * y],
            [
                [a * r - c * q, c * r + a * q],
                [b * q - c * r, -b * r - c * q],
            ],
        )
    }
}

pub(in crate::torsion) fn combined(
    rings: &[Vec<Point>],
    polygons: &[Polygon<f64>],
    area: f64,
    origin: Point,
    target: usize,
    values: &[f64],
    open: bool,
) -> Result<Vec<ShearSolution>> {
    let (mut elements, n) = mesh(rings, target, area, polygons)?;
    let (moments, shift) = Moments::central(&mut elements)?;
    let centroid = add(origin, shift);
    let system = System::assemble(&elements, n);
    let torsion = torsion(&elements, &system, area, open)?;
    values
        .iter()
        .map(|&nu| {
            let mut loads = [vec![0.; n], vec![0.; n]];
            for e in &elements {
                quadrature(e, |weight, l, p, g| {
                    let (f, correction) = moments.fields(p, nu);
                    for i in 0..6 {
                        let shape = if i < 3 {
                            l[i] * (2. * l[i] - 1.)
                        } else {
                            4. * l[i - 3] * l[(i - 2) % 3]
                        };
                        for j in 0..2 {
                            loads[j][e.nodes[i]] +=
                                weight * (shape * f[j] + dot(g[i], correction[j]));
                        }
                    }
                });
            }
            for rhs in &mut loads {
                rhs[0] = 0.;
            }
            let (uy, iy, ry) = system.solve(&loads[0])?;
            let (uz, iz, rz) = system.solve(&loads[1])?;
            let mut parts = vec![ShearPart::default(); polygons.len()];
            let mut force = [[0.; 2]; 2];
            let mut torque = [0.; 2];
            for e in &elements {
                let part = &mut parts[e.part];
                part.area += e.area;
                part.elements += 1;
                quadrature(e, |weight, _, p, g| {
                    let (_, correction) = moments.fields(p, nu);
                    let mut stress = correction.map(|v| mul(v, -1.));
                    for (grad, k) in g.into_iter().zip(e.nodes) {
                        stress[0] = add(stress[0], mul(grad, uy[k]));
                        stress[1] = add(stress[1], mul(grad, uz[k]));
                    }
                    for j in 0..2 {
                        let t = stress[j];
                        part.compliance[j] += weight * dot(t, t);
                        force[j] = add(force[j], mul(t, weight));
                        torque[j] += weight * (p[0] * t[1] - p[1] * t[0]);
                    }
                    part.compliance[2] += weight * dot(stress[0], stress[1]);
                });
            }
            for (i, t) in force.iter().enumerate() {
                for (j, &v) in t.iter().enumerate() {
                    let expected = if i == j { 1. } else { 0. };
                    if !v.is_finite() || (v - expected).abs() > 1e-6 {
                        return Err("Нарушено равновесие при сдвиге".into());
                    }
                }
            }
            let compliance =
                std::array::from_fn(|i| parts.iter().map(|p| p.compliance[i]).sum::<f64>());
            let [yy, zz, yz] = compliance;
            if !compliance.iter().chain(&torque).all(|x| x.is_finite())
                || yy <= 0.
                || zz <= 0.
                || yy * zz <= yz * yz
            {
                return Err("Вырожденная матрица податливости сдвига".into());
            }
            let shear_areas = [1. / yy, 1. / zz];
            Ok(ShearSolution {
                torsion,
                area: moments.area,
                kappa: mul(shear_areas, 1. / moments.area),
                shear_areas,
                compliance,
                center: add(centroid, [torque[1], -torque[0]]),
                centroid,
                iterations: [iy, iz],
                residuals: [ry, rz],
                parts,
            })
        })
        .collect()
}
