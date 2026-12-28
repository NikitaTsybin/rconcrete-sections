use crate::{add, mul, sketch::dist, sub, Curve, Result};
// Скругление на касательных к двум смежным рёбрам, включая входящие углы.
// Порядок обхода определяет сторону дуги, радиус всегда положителен.
pub(super) fn rounded(vertices: &[(f64, f64, f64)]) -> Result<Vec<Curve>> {
    let n = vertices.len();
    let at = |i: usize| [vertices[i % n].0, vertices[i % n].1];
    let mut corners = Vec::with_capacity(n);
    let mut cuts = Vec::with_capacity(n);
    for (i, &(_, _, radius)) in vertices.iter().enumerate() {
        let p = at(i);
        if radius == 0. {
            corners.push([p; 3]);
            cuts.push(0.);
            continue;
        }
        let unit = |q| mul(sub(q, p), 1. / dist(q, p));
        let u = unit(at(i + n - 1));
        let v = unit(at(i + 1));
        let dot = u[0] * v[0] + u[1] * v[1];
        let d = radius * ((1. + dot) / (1. - dot)).sqrt();
        let mid = add(
            p,
            mul(add(u, v), d / (1. + dot) - radius / (2. + 2. * dot).sqrt()),
        );
        corners.push([add(p, mul(u, d)), mid, add(p, mul(v, d))]);
        cuts.push(d);
    }
    let mut curves = Vec::with_capacity(2 * n);
    for i in 0..n {
        let j = (i + 1) % n;
        let gap = dist(at(i), at(j)) - cuts[i] - cuts[j];
        if !gap.is_finite() || gap < -1e-8 {
            return Err("Радиус не помещается на грани профиля".into());
        }
        if gap.abs() < 1e-8 {
            let contact = corners[i][2];
            if cuts[j] > 0. {
                corners[j][0] = contact;
            } else {
                corners[i][2] = corners[j][0];
            }
        }
    }
    for i in 0..n {
        let a = corners[i];
        let b = corners[(i + 1) % n][0];
        if cuts[i] > 0. {
            curves.push(Curve::Arc(a));
        }
        if a[2] != b {
            curves.push(Curve::Line([a[2], b]));
        }
    }
    Ok(curves)
}
