//! Reconcile round-off only at boundaries belonging to different parts.
use crate::{sub, Point, Result};

type Paths = Vec<Vec<Point>>;

pub(super) fn reconcile(parts: &mut [Paths]) -> Result<()> {
    // All coordinates are relative to the common centroid. Never scale the
    // tolerance with a global translation or with the requested mesh size.
    let scale = parts
        .iter()
        .flatten()
        .flatten()
        .flatten()
        .fold(0.0_f64, |s, v| s.max(v.abs()));
    let tol = 64. * f64::EPSILON * scale;
    if !tol.is_finite() || tol == 0. {
        return Err("Проверьте габариты составного сечения".into());
    }
    // A vertex moves to an existing representative, never to an average.
    // Avoid chaining small gaps and never merge vertices of the same ring.
    let mut points: Vec<(usize, Point)> = Vec::new();
    let mut sorted = std::collections::BTreeMap::<i64, Vec<usize>>::new();
    for (part, rings) in parts.iter_mut().enumerate() {
        for ring in rings {
            let last = ring.len() - 1;
            for p in &mut ring[..last] {
                let bin = (p[0] / tol).floor() as i64;
                let anchor = sorted
                    .range((bin - 1)..=(bin + 1))
                    .flat_map(|(_, ids)| ids)
                    .map(|&i| points[i])
                    .find(|(owner, q)| *owner != part && (q[0] - p[0]).hypot(q[1] - p[1]) <= tol);
                if let Some((_, q)) = anchor {
                    *p = q;
                }
                sorted
                    .entry((p[0] / tol).floor() as i64)
                    .or_default()
                    .push(points.len());
                points.push((part, *p));
            }
            ring[last] = ring[0];
        }
    }

    // A partial seam can end in the middle of the other edge. Split it at
    // that same vertex so the triangulator sees identical endpoints even
    // after a rotation. Leave all well-separated edges alone.
    points.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
    let mut count = 0;
    for (part, rings) in parts.iter_mut().enumerate() {
        for ring in rings {
            let mut out = Vec::new();
            for w in ring.windows(2) {
                let (a, b) = (w[0], w[1]);
                out.push(a);
                let [x, y] = sub(b, a);
                let len = x.hypot(y);
                if len <= tol {
                    return Err("Слишком короткое ребро составного сечения".into());
                }
                let from = points.partition_point(|(_, p)| p[0] < a[0].min(b[0]) - tol);
                let mut splits = Vec::new();
                for &(owner, p) in &points[from..] {
                    if p[0] > a[0].max(b[0]) + tol {
                        break;
                    }
                    if part == owner || p == a || p == b {
                        continue;
                    }
                    let [u, v] = sub(p, a);
                    let d = (u * x + v * y) / len;
                    if d > tol && d < len - tol && (u * y - v * x).abs() <= tol * len {
                        splits.push((d, p));
                    }
                }
                splits.sort_by(|a, b| a.0.total_cmp(&b.0));
                splits.dedup_by_key(|s| s.1);
                out.extend(splits.into_iter().map(|(_, p)| p));
                if count + out.len() > 2 * super::fem::MAX_VERTICES {
                    return Err("Слишком много точек границы".into());
                }
            }
            count += out.len();
            out.push(out[0]);
            *ring = out;
        }
    }
    Ok(())
}
