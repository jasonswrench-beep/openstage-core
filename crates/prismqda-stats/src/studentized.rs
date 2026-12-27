//! The distribution of the studentized range, which Tukey's test and the Games-Howell test use, computed from its definition.
//!
//! The range of k independent standard normal values has the distribution (Hartley, 1942)
//!
//! ```text
//! W(r) = k ∫ φ(z) [Φ(z) − Φ(z − r)]^(k−1) dz
//! ```
//!
//! (the largest value is z, and the others lie within r below it). The studentized range is that range divided by an
//! independent S = √(χ²_df / df), so P(Q <= q) is the mean of W(qS). The first integral is a sum over evenly spaced points, the
//! second Gauss-Legendre quadrature.
//! The code uses none from R or from any other package, and is compared with R's `ptukey` and `qtukey` by output only.

use std::sync::OnceLock;

use crate::dist::{norm_cdf, norm_pdf};
use crate::noncentral::over_scale;

/// Where z is taken, with its weight times φ(z), and Φ(z). Evenly spaced points are enough: for a smooth curve that fades to
/// nothing at both ends, their error falls off faster than any power of the spacing. φ is under 1e-16 past 8.6.
fn z_points() -> &'static [(f64, f64, f64)] {
    static POINTS: OnceLock<Vec<(f64, f64, f64)>> = OnceLock::new();
    POINTS.get_or_init(|| {
        const SPACING: f64 = 0.2;
        (-43..=43).map(|i| SPACING * f64::from(i)).map(|z| (z, SPACING * norm_pdf(z), norm_cdf(z))).collect()
    })
}

/// W(r): the probability that the range of `k` standard normal values is at most `r`.
fn range_cdf(r: f64, k: f64) -> f64 {
    // The range is over 17 less than once in 10^30 times for any number of groups a study could have.
    if r > 17.0 + k.ln() {
        return 1.0;
    }
    let total: f64 = z_points().iter().map(|(z, weight, below)| weight * (below - norm_cdf(z - r)).powf(k - 1.0)).sum();
    (k * total).clamp(0.0, 1.0)
}

/// P(Q <= q) for the studentized range of `k` means with `df` degrees of freedom.
pub fn ptukey(q: f64, k: f64, df: f64) -> f64 {
    if q.is_nan() || df.is_nan() || k.is_nan() || df < 2.0 || k < 2.0 {
        return f64::NAN;
    }
    if q <= 0.0 {
        return 0.0;
    }
    if q.is_infinite() {
        return 1.0;
    }
    // With this many degrees of freedom S is 1 to a part in a million.
    if df > 1e12 {
        return range_cdf(q, k);
    }
    // W(qs) climbs from 0 to 1 while qs goes from about 0 to 10, which for a large q is a short stretch of s.
    let cuts = [1.0, 2.5, 4.5, 7.0, 11.0].map(|r| r / q);
    over_scale(df, 8, &cuts, |s| range_cdf(q * s, k)).clamp(0.0, 1.0)
}

/// P(Q > q): the p-value of a Tukey or Games-Howell comparison whose studentized range is q.
pub fn ptukey_upper(q: f64, k: f64, df: f64) -> f64 {
    (1.0 - ptukey(q, k, df)).max(0.0)
}

/// The p quantile of the studentized range of `k` means with `df` degrees of freedom, solved to full accuracy.
pub fn qtukey(p: f64, k: f64, df: f64) -> f64 {
    if p.is_nan() || k.is_nan() || df.is_nan() || df < 2.0 || k < 2.0 || !(0.0..=1.0).contains(&p) {
        return f64::NAN;
    }
    if p == 0.0 {
        return 0.0;
    }
    if p == 1.0 {
        return f64::INFINITY;
    }
    // ptukey rises with q, so double q until the root is bracketed, then close in on it.
    let short = |q: f64| ptukey(q, k, df) - p;
    let (mut lo, mut f_lo) = (0.0, -p);
    let (mut hi, mut f_hi) = (4.0, short(4.0));
    while f_hi < 0.0 && hi < 1e12 {
        (lo, f_lo) = (hi, f_hi);
        hi *= 2.0;
        f_hi = short(hi);
    }
    // False position, halving the weight of an end that stays put twice (the Illinois rule), with a bisection whenever a
    // step leaves the bracket.
    let mut stayed = 0;
    for _ in 0..200 {
        if hi - lo <= 1e-12 * hi {
            break;
        }
        let mut q = (lo * f_hi - hi * f_lo) / (f_hi - f_lo);
        if !(q > lo && q < hi) {
            q = 0.5 * (lo + hi);
        }
        let f = short(q);
        if f == 0.0 {
            return q;
        }
        if (f < 0.0) == (f_lo < 0.0) {
            if stayed == 1 {
                f_hi *= 0.5;
            }
            if q - lo <= 1e-12 * q {
                return q;
            }
            (lo, f_lo, stayed) = (q, f, 1);
        } else {
            if stayed == -1 {
                f_lo *= 0.5;
            }
            if hi - q <= 1e-12 * q {
                return q;
            }
            (hi, f_hi, stayed) = (q, f, -1);
        }
    }
    0.5 * (lo + hi)
}
