//! 추세선 of a chart's points: the curve by least squares, its equation and R², and 이동 평균.
use crate::chart_spec::TrendKind;

/// A curve fitted to points.
pub(crate) struct Fit {
    kind: TrendKind,
    /// From the constant up.
    parts: Vec<f64>,
    pub(crate) square: f64,
}

/// A polynomial of `order` through `points` by least squares, from the constant up.
fn polynomial(points: &[(f64, f64)], order: usize) -> Option<Vec<f64>> {
    let size = order + 1;
    if points.len() < size {
        return None;
    }
    // Powers of large numbers lose their digits: the fit is made over 0 to 1.
    let scale = points.iter().map(|(x, _)| x.abs()).fold(0.0, f64::max);
    if scale <= 0.0 {
        return None;
    }
    let mut rows = vec![vec![0.0; size + 1]; size];
    for (x, y) in points {
        let x = x / scale;
        for (row, line) in rows.iter_mut().enumerate() {
            for (column, cell) in line.iter_mut().enumerate() {
                *cell += if column < size { x.powi((row + column) as i32) } else { y * x.powi(row as i32) };
            }
        }
    }
    for at in 0..size {
        let best = (at..size).max_by(|a, b| rows[*a][at].abs().total_cmp(&rows[*b][at].abs()))?;
        rows.swap(at, best);
        if rows[at][at].abs() < 1e-12 {
            return None;
        }
        let head = rows[at].clone();
        for (row, line) in rows.iter_mut().enumerate() {
            if row != at {
                let times = line[at] / head[at];
                for (cell, above) in line.iter_mut().zip(&head) {
                    *cell -= times * above;
                }
            }
        }
    }
    let parts: Vec<f64> = (0..size).map(|at| rows[at][size] / rows[at][at] / scale.powi(at as i32)).collect();
    parts.iter().all(|part| part.is_finite()).then_some(parts)
}

fn polynomial_at(parts: &[f64], x: f64) -> f64 {
    parts.iter().rev().fold(0.0, |sum, part| sum * x + part)
}

/// The curve of `kind` for `points`; none when they are too few, or have a 0 or less where the
/// kind cannot take it.
pub(crate) fn fit(kind: TrendKind, points: &[(f64, f64)]) -> Option<Fit> {
    let (log_x, log_y, order) = match kind {
        TrendKind::Linear => (false, false, 1),
        TrendKind::Exponential => (false, true, 1),
        TrendKind::Logarithmic => (true, false, 1),
        TrendKind::Power => (true, true, 1),
        TrendKind::Polynomial(order) => (false, false, usize::from(order.clamp(2, 6))),
        TrendKind::Moving(_) => return None,
    };
    if points.iter().any(|(x, y)| (log_x && *x <= 0.0) || (log_y && *y <= 0.0)) {
        return None;
    }
    let made: Vec<(f64, f64)> = points.iter().map(|(x, y)| (if log_x { x.ln() } else { *x }, if log_y { y.ln() } else { *y })).collect();
    let parts = polynomial(&made, order)?;
    let mean = made.iter().map(|(_, y)| y).sum::<f64>() / made.len() as f64;
    let whole: f64 = made.iter().map(|(_, y)| (y - mean).powi(2)).sum();
    let left: f64 = made.iter().map(|(x, y)| (y - polynomial_at(&parts, *x)).powi(2)).sum();
    Some(Fit { kind, parts, square: if whole > 0.0 { 1.0 - left / whole } else { 1.0 } })
}

impl Fit {
    pub(crate) fn at(&self, x: f64) -> Option<f64> {
        let value = match self.kind {
            TrendKind::Exponential => polynomial_at(&self.parts, x).exp(),
            TrendKind::Logarithmic => polynomial_at(&self.parts, x.ln()),
            TrendKind::Power => polynomial_at(&self.parts, x.ln()).exp(),
            _ => polynomial_at(&self.parts, x),
        };
        value.is_finite().then_some(value)
    }

    pub(crate) fn equation(&self) -> String {
        const POWERS: [&str; 7] = ["", "x", "x²", "x³", "x⁴", "x⁵", "x⁶"];
        let (constant, slope) = (self.parts[0], self.parts[1]);
        match self.kind {
            TrendKind::Exponential => format!("y = {}e^({}x)", short(constant.exp()), short(slope)),
            TrendKind::Power => format!("y = {}x^({})", short(constant.exp()), short(slope)),
            TrendKind::Logarithmic => format!("y = {}ln(x){}", short(slope), added(constant, "")),
            _ => {
                let top = self.parts.len() - 1;
                let mut text = format!("y = {}{}", short(self.parts[top]), POWERS[top.min(6)]);
                for at in (0..top).rev() {
                    text.push_str(&added(self.parts[at], POWERS[at.min(6)]));
                }
                text
            }
        }
    }
}

fn added(value: f64, after: &str) -> String {
    format!(" {} {}{after}", if value < 0.0 { '-' } else { '+' }, short(value.abs()))
}

/// Four digits after the point, or four that say something of a small number.
fn short(value: f64) -> String {
    let places = if value != 0.0 && value.abs() < 0.01 { (4 - value.abs().log10().floor() as i32).clamp(4, 12) as usize } else { 4 };
    let text = format!("{value:.places$}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0".to_owned() } else { text.to_owned() }
}

/// 이동 평균: each point is the mean of the last `period` values.
pub(crate) fn moving(points: &[(f64, f64)], period: usize) -> Vec<(f64, f64)> {
    let period = period.max(2);
    points.windows(period).map(|last| (last[period - 1].0, last.iter().map(|(_, y)| y).sum::<f64>() / period as f64)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points(curve: impl Fn(f64) -> f64) -> Vec<(f64, f64)> {
        (1..=8).map(|x| (f64::from(x), curve(f64::from(x)))).collect()
    }

    #[test]
    fn a_curve_finds_the_one_its_points_lie_on() {
        let curves: [(TrendKind, fn(f64) -> f64); 5] = [
            (TrendKind::Linear, |x| 2.0 * x - 3.0),
            (TrendKind::Polynomial(3), |x| 0.5 * x * x * x - x + 4.0),
            (TrendKind::Exponential, |x| 2.0 * (0.3 * x).exp()),
            (TrendKind::Logarithmic, |x| 3.0 * x.ln() + 1.0),
            (TrendKind::Power, |x| 1.5 * x.powf(0.5)),
        ];
        for (kind, curve) in curves {
            let fit = fit(kind, &points(curve)).unwrap();
            assert!((fit.at(9.5).unwrap() - curve(9.5)).abs() < 1e-5, "{kind:?}");
            assert!((fit.square - 1.0).abs() < 1e-9, "{kind:?}");
        }
        assert_eq!(fit(TrendKind::Linear, &points(|x| 2.0 * x - 3.0)).unwrap().equation(), "y = 2x - 3");
    }

    #[test]
    fn a_curve_that_cannot_be_is_left_out() {
        assert!(fit(TrendKind::Exponential, &[(1.0, 2.0), (2.0, 0.0), (3.0, 1.0)]).is_none());
        assert!(fit(TrendKind::Polynomial(4), &points(|x| x)[..3]).is_none());
        assert!(fit(TrendKind::Linear, &[(2.0, 2.0), (2.0, 3.0)]).is_none());
        assert_eq!(moving(&points(|x| x), 3).first(), Some(&(3.0, 2.0)));
        assert!(moving(&points(|x| x)[..1], 2).is_empty());
    }
}
