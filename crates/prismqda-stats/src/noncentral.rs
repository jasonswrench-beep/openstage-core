//! The noncentral t distribution, computed from its definition, and from it the exact interval of Cohen's d (Steiger and
//! Fouladi, 1997).
//!
//! T = (Z + δ) / S, where Z is standard normal and S = √(χ²_df / df) is independent of it (Johnson and Welch, 1940). Given
//! S = s, T <= t exactly when Z <= ts − δ, so
//!
//! ```text
//! P(T <= t) = ∫₀^∞ Φ(ts − δ) f(s) ds,    f(s) = 2 (df/2)^(df/2) / Γ(df/2) · s^(df−1) · exp(−df s²/2)
//! ```
//!
//! The integral is taken by 16-point Gauss-Legendre quadrature on panels that cover the mass of f and close in on
//! s = δ/t, where Φ turns from 0 to 1. It was written for Prism Power from the definition above: it uses no code from R or
//! from any other package, and is compared with R by output only.

use std::f64::consts::PI;
use std::sync::OnceLock;

use crate::dist::{ln_gamma, norm_cdf, t_cdf};

/// P(T <= t) for the noncentral t distribution with `df` degrees of freedom and noncentrality `ncp`. It is meant for one
/// degree of freedom or more, which every t test has; below that it loses digits.
pub fn t_cdf_noncentral(t: f64, df: f64, ncp: f64) -> f64 {
    if t.is_nan() || !ncp.is_finite() || !df.is_finite() || df <= 0.0 {
        return f64::NAN;
    }
    if t.is_infinite() {
        return if t > 0.0 { 1.0 } else { 0.0 };
    }
    if ncp == 0.0 {
        return t_cdf(t, df);
    }
    // With this many degrees of freedom S is 1 to a part in a million, and rounding would cost the density more than that.
    if df > 1e12 {
        return norm_cdf((t - ncp) / (1.0 + t * t / (2.0 * df)).sqrt());
    }
    // Panels close in on s = ncp/t, where Φ turns.
    let mut turns = Vec::new();
    if t != 0.0 {
        for k in [0.0, 1.0, 2.0, 4.0, 8.0, 16.0] {
            turns.extend([(ncp - k) / t, (ncp + k) / t]);
        }
    }
    over_scale(df, 24, &turns, |s| norm_cdf(t * s - ncp)).clamp(0.0, 1.0)
}

/// The mean of g(S), where S = √(χ²_df / df): the integral of g times the density of S, over `panels` equal panels that
/// cover the density's mass, cut again at the values of s in `cuts`.
pub(crate) fn over_scale(df: f64, panels: usize, cuts: &[f64], g: impl Fn(f64) -> f64) -> f64 {
    // Work in u = s − 1, which keeps the digits of a narrow density when df is large.
    let spread = 1.0 / (2.0 * df).sqrt();
    let lo = (-14.0 * spread).max(-1.0);
    let hi = 14.0 * spread;
    let width = (hi - lo) / panels as f64;
    let mut edges: Vec<f64> = (0..=panels).map(|i| lo + width * i as f64).collect();
    edges.extend(cuts.iter().map(|s| s - 1.0).filter(|u| *u > lo && *u < hi));
    // Welch's degrees of freedom are rarely whole, and s^(df−1) then has no smooth start at s = 0 when df is small. Panels
    // that shrink towards 0 keep its digits.
    if lo == -1.0 && df < 12.0 && df.fract() != 0.0 {
        edges.extend((1..=16).map(|k| width * 0.25f64.powi(k) - 1.0));
    }
    edges.sort_by(f64::total_cmp);
    let ln_scale = ln_density_at_one(df);
    let mut total = 0.0;
    for pair in edges.windows(2) {
        let (mid, half) = ((pair[0] + pair[1]) / 2.0, (pair[1] - pair[0]) / 2.0);
        if half <= 0.0 {
            continue;
        }
        for (x, w) in nodes() {
            let u = mid + half * x;
            // A panel can be so thin that rounding puts a node on s = 0, where the density has no logarithm.
            if u <= -1.0 {
                continue;
            }
            let ln_s = u.ln_1p();
            let density = (ln_scale + df * (ln_s - u - u * u / 2.0) - ln_s).exp();
            // What lies this far out adds nothing, so g needn't be worked out there.
            if density * spread > 1e-20 {
                total += w * half * density * g(1.0 + u);
            }
        }
    }
    total
}

/// ln f(1) = ln 2 + a ln a − a − lnΓ(a), with a = df/2. For larger a the Stirling series is subtracted by hand, because
/// the large terms cancel.
fn ln_density_at_one(df: f64) -> f64 {
    let a = df / 2.0;
    let rest = if a < 20.0 {
        a * a.ln() - a - ln_gamma(a)
    } else {
        let i2 = 1.0 / (a * a);
        0.5 * (a / (2.0 * PI)).ln() - (1.0 / 12.0 - i2 * (1.0 / 360.0 - i2 * (1.0 / 1260.0 - i2 / 1680.0))) / a
    };
    std::f64::consts::LN_2 + rest
}

/// The nodes and weights of 16-point Gauss-Legendre quadrature on [−1, 1]: the roots of the Legendre polynomial P₁₆, by
/// Newton's method.
fn nodes() -> &'static [(f64, f64); 16] {
    static NODES: OnceLock<[(f64, f64); 16]> = OnceLock::new();
    NODES.get_or_init(|| {
        const N: usize = 16;
        std::array::from_fn(|i| {
            let mut x = (PI * (i as f64 + 0.75) / (N as f64 + 0.5)).cos();
            let mut slope = 0.0;
            for _ in 0..50 {
                let (mut before, mut p) = (1.0, x);
                for k in 2..=N {
                    let k = k as f64;
                    (before, p) = (p, ((2.0 * k - 1.0) * x * p - (k - 1.0) * before) / k);
                }
                slope = N as f64 * (x * p - before) / (x * x - 1.0);
                let step = p / slope;
                x -= step;
                if step.abs() < 1e-16 {
                    break;
                }
            }
            (x, 2.0 / ((1.0 - x * x) * slope * slope))
        })
    })
}

/// The root of a decreasing function between `lo` and `hi`, by bisection to full precision.
fn root_of_decreasing(f: impl Fn(f64) -> f64, mut lo: f64, mut hi: f64) -> f64 {
    for _ in 0..400 {
        let mid = 0.5 * (lo + hi);
        if mid == lo || mid == hi {
            break;
        }
        if f(mid) > 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// The confidence interval of the noncentrality parameter of a t statistic `t` with `df` degrees of freedom: the values of
/// ncp for which the observed t is the (1 - a) and the a quantile, with a = (1 - level) / 2. Multiplied by the scale that
/// turns a noncentrality parameter into an effect size (1 / sqrt(n) for one sample or pairs, sqrt(1/n1 + 1/n2) for two
/// groups) it is the exact interval of Cohen's d.
pub fn noncentral_t_interval(t: f64, df: f64, level: f64) -> Option<(f64, f64)> {
    if !(t.is_finite() && df > 0.0 && level > 0.0 && level < 1.0) {
        return None;
    }
    let a = (1.0 - level) / 2.0;
    let lim = (t.abs() + 40.0).max(40.0);
    // P(T <= t | ncp) falls as ncp rises, so each limit is where it crosses a fixed probability.
    let lo = root_of_decreasing(|ncp| t_cdf_noncentral(t, df, ncp) - (1.0 - a), -lim, lim);
    let hi = root_of_decreasing(|ncp| t_cdf_noncentral(t, df, ncp) - a, -lim, lim);
    (lo.is_finite() && hi.is_finite()).then_some((lo, hi))
}
