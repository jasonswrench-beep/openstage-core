//! The Shapiro-Wilk test of normality (Shapiro and Wilk, 1965), with the weights and the p-value that Royston (1995) gives
//! as published formulas (Applied Statistics 44, algorithm AS R94). Good for samples of 3 to 5,000 values.
//!
//! The code is written from those formulas. It uses none from R or from any other package, and is compared with R's
//! `shapiro.test` by output only.

use crate::dist::{norm_quantile, norm_sf};

/// The result of the Shapiro-Wilk test.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct ShapiroWilk {
    pub n: usize,
    /// W, between 0 and 1; values near 1 are what a normal sample gives.
    pub w: f64,
    /// The p-value of the hypothesis that the sample comes from a normal distribution.
    pub p: f64,
}

/// c[0] + c[1] x + c[2] x² + ...
fn polynomial(c: &[f64], x: f64) -> f64 {
    c.iter().rev().fold(0.0, |sum, c| sum * x + c)
}

/// The weights of the upper half of the sorted sample, from its largest value inwards. The lower half has the same ones,
/// negative. Those of the whole sample square to a total of 1.
fn weights(n: usize) -> Vec<f64> {
    if n == 3 {
        return vec![std::f64::consts::FRAC_1_SQRT_2];
    }
    let nf = n as f64;
    // Blom's approximation of where the sorted values of a normal sample are expected.
    let expected: Vec<f64> = (0..n / 2).map(|i| -norm_quantile((i as f64 + 1.0 - 0.375) / (nf + 0.25))).collect();
    let squares = 2.0 * expected.iter().map(|m| m * m).sum::<f64>();
    // The outermost weight, and from six values on the next one too, is corrected by a polynomial in 1/√n.
    let u = 1.0 / nf.sqrt();
    let mut out = vec![expected[0] / squares.sqrt() + polynomial(&[0.0, 0.221_157, -0.147_981, -2.071_190, 4.434_685, -2.706_056], u)];
    if n > 5 {
        out.push(expected[1] / squares.sqrt() + polynomial(&[0.0, 0.042_981, -0.293_762, -1.752_461, 5.682_633, -3.582_633], u));
    }
    // The rest stay in proportion to the expected values and share what is left of the total.
    let corrected = out.len();
    let left = 1.0 - 2.0 * out.iter().map(|a| a * a).sum::<f64>();
    let theirs = squares - 2.0 * expected[..corrected].iter().map(|m| m * m).sum::<f64>();
    out.extend(expected[corrected..].iter().map(|m| m * (left / theirs).sqrt()));
    out
}

/// The p-value of W, given 1 - W, which keeps the digits of a W near 1. The transformed statistic is taken as normal, with
/// a mean and a spread that Royston fitted for each sample size.
fn p_value(n: usize, one_minus_w: f64) -> f64 {
    let nf = n as f64;
    if n == 3 {
        // Exact: W can't be under 3/4.
        let angle = (1.0 - one_minus_w).sqrt().asin() - 0.75f64.sqrt().asin();
        return (6.0 / std::f64::consts::PI * angle).clamp(0.0, 1.0);
    }
    let (value, mean, ln_spread) = if n <= 11 {
        let room = 0.459 * nf - 2.273 - one_minus_w.ln();
        if room <= 0.0 {
            return 1e-99; // a W too small for the formula
        }
        (-room.ln(), polynomial(&[0.5440, -0.399_78, 0.025_054, -0.000_671_4], nf), polynomial(&[1.3822, -0.778_57, 0.062_767, -0.002_032_2], nf))
    } else {
        let l = nf.ln();
        (one_minus_w.ln(), polynomial(&[-1.5861, -0.310_82, -0.083_751, 0.003_891_5], l), polynomial(&[-0.4803, -0.082_676, 0.003_030_2], l))
    };
    norm_sf((value - mean) / ln_spread.exp())
}

/// The Shapiro-Wilk test of the finite values of `x`. None under 3 values, over 5,000, or when every value is the same.
pub fn shapiro_wilk(x: &[f64]) -> Option<ShapiroWilk> {
    let mut x: Vec<f64> = x.iter().copied().filter(|v| v.is_finite()).collect();
    x.sort_by(f64::total_cmp);
    let n = x.len();
    if !(3..=5000).contains(&n) {
        return None;
    }
    let range = x[n - 1] - x[0];
    if range < 1e-19 {
        return None;
    }
    // W is the squared correlation of the sorted values with their weights. With both scaled to length 1, 1 - W is the
    // squared length of what the weights leave unexplained, which is found without subtracting from 1.
    let a = weights(n);
    let mean = x.iter().map(|v| v / range).sum::<f64>() / n as f64;
    let centered: Vec<f64> = x.iter().map(|v| v / range - mean).collect();
    let length = centered.iter().map(|v| v * v).sum::<f64>().sqrt();
    let weight = |i: usize| {
        let outward = i.min(n - 1 - i);
        if outward >= a.len() { 0.0 } else if i < n / 2 { -a[outward] } else { a[outward] }
    };
    let size = (0..n).map(|i| weight(i) * weight(i)).sum::<f64>().sqrt();
    let correlation = centered.iter().enumerate().map(|(i, v)| v / length * weight(i) / size).sum::<f64>();
    let one_minus_w = centered.iter().enumerate().map(|(i, v)| (v / length - correlation * weight(i) / size).powi(2)).sum::<f64>();
    Some(ShapiroWilk { n, w: 1.0 - one_minus_w, p: p_value(n, one_minus_w) })
}
