//! The Kolmogorov-Smirnov tests: one sample against a given distribution, and two samples against each other.
//!
//! The choices of R's `ks.test` are followed. The one-sample p-value is exact (found step by step from the definition, below)
//! for fewer than 100 values with no ties, and the limiting distribution otherwise. The two-sample p-value is exact, by
//! counting the paths of the empirical distributions that stay within the observed distance (with ties handled as R does, by
//! looking only where a block of equal values ends), when the product of the sizes is under 10,000, and the limiting
//! distribution otherwise. R stops its series for the limiting distribution at 1e-6; this one sums it fully.

use crate::dist::norm_cdf;

/// A Kolmogorov-Smirnov test.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct KolmogorovSmirnov {
    pub n1: usize,
    /// The second sample's size, or 0 for a test against a distribution.
    pub n2: usize,
    /// The largest distance between the two cumulative distributions.
    pub d: f64,
    pub p: f64,
    /// True when the p-value is exact.
    pub exact: bool,
}

/// P(D_n < d) for a sample of n from a continuous distribution, from the definition.
///
/// The distribution can be taken as uniform on 0 to 1. D_n is under d when the number of values up to t, N(t), stays between
/// n(t - d) and n(t + d) for every t. N(t) is a whole number, so that only has to be checked where a bound passes one:
/// N(i/n - d) <= i - 1 and N(i/n + d) >= i + 1. Between those places N grows as a Poisson process does, given that the process
/// has n events by t = 1. So the probability of each count is carried from place to place, dropping the counts that break a
/// bound, and the end is divided by the probability of n events. Every term is positive, so no digits are lost.
fn exact_below(d: f64, n: usize) -> f64 {
    let nf = n as f64;
    // Each place, with the smallest and the largest count allowed there.
    let mut places: Vec<(f64, usize, usize)> = Vec::with_capacity(2 * n + 1);
    for i in 0..=n {
        let share = i as f64 / nf;
        if i > 0 && share - d > 0.0 {
            places.push((share - d, 0, i - 1));
        }
        if i < n && share + d < 1.0 {
            places.push((share + d, i + 1, n));
        }
    }
    places.push((1.0, n, n));
    places.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut chance = vec![0.0; n + 1];
    chance[0] = 1.0;
    let mut from = 0.0;
    for (to, least, most) in places {
        let growth = poisson(nf * (to - from), n);
        chance = (0..=n)
            .map(|count| if count < least || count > most { 0.0 } else { (0..=count).map(|before| chance[before] * growth[count - before]).sum() })
            .collect();
        from = to;
    }
    chance[n] / poisson(nf, n)[n]
}

/// The probabilities of 0 to `most` events when `mean` are expected.
fn poisson(mean: f64, most: usize) -> Vec<f64> {
    let mut term = (-mean).exp();
    (0..=most)
        .map(|k| {
            if k > 0 {
                term *= mean / k as f64;
            }
            term
        })
        .collect()
}

/// P(sqrt(n) D > x) in the limit of large samples (Kolmogorov, 1933). It has two series, equal for every x: one that converges
/// fast when x is large, and one that does when x is small.
fn kolmogorov_limit_upper(x: f64) -> f64 {
    use std::f64::consts::PI;
    if x <= 0.0 {
        return 1.0;
    }
    let upper = if x < 1.0 {
        let below: f64 = [1.0, 3.0, 5.0, 7.0, 9.0].iter().map(|odd: &f64| (-(odd * PI / x).powi(2) / 8.0).exp()).sum();
        1.0 - (2.0 * PI).sqrt() / x * below
    } else {
        2.0 * [1.0, -2.0, 3.0, -4.0, 5.0].iter().map(|k: &f64| k.signum() * (-2.0 * (k * x).powi(2)).exp()).sum::<f64>()
    };
    upper.clamp(0.0, 1.0)
}

fn has_ties(sorted: &[f64]) -> bool {
    sorted.windows(2).any(|w| w[0] == w[1])
}

/// The one-sample test of the finite values of `x` against the distribution whose cumulative function is `cdf`. None under
/// one value.
pub fn ks_one_sample(x: &[f64], cdf: &dyn Fn(f64) -> f64) -> Option<KolmogorovSmirnov> {
    let mut v: Vec<f64> = x.iter().copied().filter(|a| a.is_finite()).collect();
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n < 1 {
        return None;
    }
    let nf = n as f64;
    let mut d: f64 = 0.0;
    for (i, a) in v.iter().enumerate() {
        let f = cdf(*a);
        d = d.max((i as f64 + 1.0) / nf - f).max(f - i as f64 / nf);
    }
    let exact = n < 100 && !has_ties(&v);
    let p = if exact { (1.0 - exact_below(d, n)).clamp(0.0, 1.0) } else { kolmogorov_limit_upper(nf.sqrt() * d) };
    Some(KolmogorovSmirnov { n1: n, n2: 0, d, p, exact })
}

/// The one-sample test against a normal distribution with the mean and standard deviation given (not estimated from the sample:
/// a normal with estimated parameters needs Lilliefors' table, and the Shapiro-Wilk test is the better test of normality).
pub fn ks_normal(x: &[f64], mean: f64, sd: f64) -> Option<KolmogorovSmirnov> {
    if sd.is_nan() || sd <= 0.0 {
        return None;
    }
    ks_one_sample(x, &|a| norm_cdf((a - mean) / sd))
}

/// The two-sample test of the finite values of `x` and `y`. None when either has no values.
pub fn ks_two_sample(x: &[f64], y: &[f64]) -> Option<KolmogorovSmirnov> {
    let xs: Vec<f64> = x.iter().copied().filter(|a| a.is_finite()).collect();
    let ys: Vec<f64> = y.iter().copied().filter(|a| a.is_finite()).collect();
    let (m, n) = (xs.len(), ys.len());
    if m == 0 || n == 0 {
        return None;
    }
    // Walk through the pooled values in order, tracking how many of each sample have been passed. The distance is measured where a
    // block of equal values ends, which is the only place the two cumulative distributions are defined.
    let mut pooled: Vec<(f64, bool)> = xs.iter().map(|v| (*v, true)).chain(ys.iter().map(|v| (*v, false))).collect();
    pooled.sort_by(|a, b| a.0.total_cmp(&b.0));
    let total = m + n;
    let mut checkpoint = vec![false; total + 1];
    let (mut i, mut j) = (0usize, 0usize);
    let mut s_obs: i64 = 0;
    for (k, (v, is_x)) in pooled.iter().enumerate() {
        if *is_x {
            i += 1;
        } else {
            j += 1;
        }
        let end_of_block = k + 1 == total || pooled[k + 1].0 != *v;
        if end_of_block {
            checkpoint[k + 1] = true;
            s_obs = s_obs.max((i as i64 * n as i64 - j as i64 * m as i64).abs());
        }
    }
    let d = s_obs as f64 / (m as f64 * n as f64);
    let exact = (m as u64) * (n as u64) < 10_000;
    let p = if exact {
        // f[j] = the share of the paths to (i, j) that have stayed inside at every checkpoint so far.
        let mut f = vec![0.0f64; n + 1];
        let allowed = |a: usize, b: usize| !checkpoint[a + b] || ((a as i64 * n as i64 - b as i64 * m as i64).abs() < s_obs);
        f[0] = 1.0;
        for jj in 1..=n {
            f[jj] = if allowed(0, jj) { f[jj - 1] } else { 0.0 };
        }
        for ii in 1..=m {
            f[0] = if allowed(ii, 0) { f[0] } else { 0.0 };
            for jj in 1..=n {
                let w = ii as f64 / (ii + jj) as f64;
                // The old f[jj] is the value at (ii - 1, jj); f[jj - 1] has just been made for (ii, jj - 1).
                f[jj] = if allowed(ii, jj) { w * f[jj] + (1.0 - w) * f[jj - 1] } else { 0.0 };
            }
        }
        (1.0 - f[n]).clamp(0.0, 1.0)
    } else {
        kolmogorov_limit_upper((m as f64 * n as f64 / (m + n) as f64).sqrt() * d)
    };
    Some(KolmogorovSmirnov { n1: m, n2: n, d, p, exact })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(got: f64, want: f64) {
        assert!((got - want).abs() < 1e-13, "{got} against {want}");
    }

    #[test]
    fn the_exact_distribution_agrees_with_its_closed_forms() {
        // One value: D is the larger of u and 1 - u.
        close(exact_below(0.7, 1), 0.4);
        // Up to d = 1/n it is n! (2d - 1/n)^n, and it can't be under 1/(2n).
        close(exact_below(0.08, 10), 3_628_800.0 * 0.06f64.powi(10));
        assert_eq!(exact_below(0.04, 10), 0.0);
        // From d = 1 - 1/n on it is 1 - 2 (1 - d)^n.
        close(exact_below(0.92, 10), 1.0 - 2.0 * 0.08f64.powi(10));
        close(exact_below(0.6, 2), 1.0 - 2.0 * 0.16);
    }

    #[test]
    fn the_two_series_of_the_limit_meet() {
        assert!((kolmogorov_limit_upper(1.0 - 1e-15) - kolmogorov_limit_upper(1.0)).abs() < 1e-14);
    }
}
