//! Разложение Холецкого с переменной шириной профиля для серии правых частей.
use std::collections::VecDeque;

pub(super) struct Factor {
    order: Vec<usize>,
    first: Vec<usize>,
    lower: Vec<Vec<f64>>,
}

// Обратная нумерация Катхилла — Макки. Нулевая степень свободы изолирована.
fn ordering(rows: &[Vec<(usize, f64)>]) -> Vec<usize> {
    let n = rows.len();
    let mut order = Vec::with_capacity(n);
    let mut seen = vec![false; n];
    let mut queue = VecDeque::new();
    let mut next = Vec::new();
    let mut seeds: Vec<_> = (0..n).collect();
    seeds.sort_by_key(|&i| rows[i].len());
    for start in seeds {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        queue.push_back(start);
        while let Some(i) = queue.pop_front() {
            order.push(i);
            next.clear();
            for &(j, _) in &rows[i] {
                if !seen[j] {
                    next.push(j);
                    seen[j] = true;
                }
            }
            next.sort_unstable_by_key(|&j| rows[j].len());
            queue.extend(next.iter().copied());
        }
    }
    order.reverse();
    order
}

impl Factor {
    pub(super) fn new(rows: &[Vec<(usize, f64)>]) -> Option<Self> {
        let order = ordering(rows);
        let mut rank = vec![0; rows.len()];
        for (i, &id) in order.iter().enumerate() {
            rank[id] = i;
        }
        let first: Vec<_> = order
            .iter()
            .map(|&id| rows[id].iter().map(|&(j, _)| rank[j]).min().unwrap())
            .collect();
        // При слишком широком профиле оставляем итерационный метод.
        if first
            .iter()
            .enumerate()
            .map(|(i, &a)| i - a + 1)
            .sum::<usize>()
            > 4_000_000
        {
            return None;
        }
        let mut lower: Vec<Vec<f64>> = Vec::with_capacity(rows.len());
        for (i, &id) in order.iter().enumerate() {
            let a = first[i];
            let mut r = vec![0.; i - a + 1];
            for &(j, v) in &rows[id] {
                if rank[j] <= i {
                    r[rank[j] - a] = v;
                }
            }
            for j in a..i {
                let b = first[j];
                let start = a.max(b);
                let x = &r[start - a..j - a];
                let y = &lower[j][start - b..j - b];
                let dot = x.iter().zip(y).map(|(v, w)| v * w).sum::<f64>();
                r[j - a] = (r[j - a] - dot) / lower[j][j - b];
            }
            let diag = r[i - a] - r[..i - a].iter().map(|x| x * x).sum::<f64>();
            if diag <= 0. || !diag.is_finite() {
                return None;
            }
            r[i - a] = diag.sqrt();
            lower.push(r);
        }
        Some(Self {
            order,
            first,
            lower,
        })
    }

    pub(super) fn solve(&self, rhs: &[f64]) -> Vec<f64> {
        let mut y = Vec::with_capacity(rhs.len());
        for (i, row) in self.lower.iter().enumerate() {
            let (&diag, l) = row.split_last().unwrap();
            let dot = l
                .iter()
                .zip(&y[self.first[i]..])
                .map(|(v, w)| v * w)
                .sum::<f64>();
            y.push((rhs[self.order[i]] - dot) / diag);
        }
        let mut x = vec![0.; rhs.len()];
        for (i, row) in self.lower.iter().enumerate().rev() {
            let (&diag, l) = row.split_last().unwrap();
            let v = y[i] / diag;
            x[self.order[i]] = v;
            for (dst, &coef) in y[self.first[i]..i].iter_mut().zip(l) {
                *dst -= coef * v;
            }
        }
        x
    }
}
