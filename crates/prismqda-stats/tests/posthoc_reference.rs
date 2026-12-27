//! The post-hoc comparisons, the Shapiro-Wilk test, the exact Spearman and Kendall tests, the noncentral t, and the exact
//! interval of Cohen's d must match R (specification 17.4).
//!
//! `reference/posthoc_reference.json` is made by `reference/make_posthoc_reference.R` with base R 4.5.3. Tukey's test is R's own
//! `TukeyHSD`; Games-Howell and Scheffe are not in base R, so the script writes them from their published formulas with R's
//! `ptukey`, `qtukey`, `pt`, and `pf`.

use prismqda_stats::anova::{compare_pairs, one_way, PostHoc};
use prismqda_stats::correlation::{kendall, spearman};
use prismqda_stats::dist::norm_cdf;
use prismqda_stats::noncentral::{noncentral_t_interval, t_cdf_noncentral};
use prismqda_stats::normality::shapiro_wilk;
use prismqda_stats::studentized::{ptukey, qtukey};
use prismqda_stats::ttest::{independent, one_sample, paired};
use serde_json::Value;

fn load() -> Value {
    read("posthoc")
}

fn read(name: &str) -> Value {
    let path = format!("{}/tests/reference/{name}_reference.json", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("run make_{name}_reference.R to create the reference file: {e}"));
    serde_json::from_str(&text).unwrap()
}

fn floats(v: &Value) -> Vec<f64> {
    match v {
        Value::Array(a) => a.iter().map(|n| n.as_f64().unwrap()).collect(),
        Value::Number(n) => vec![n.as_f64().unwrap()],
        other => panic!("not numbers: {other}"),
    }
}

fn rows(v: &Value) -> Vec<Vec<f64>> {
    v.as_array().unwrap().iter().map(floats).collect()
}

fn relative(got: f64, want: f64) -> f64 {
    if got == want {
        return 0.0;
    }
    (got - want).abs() / want.abs().max(1e-300)
}

/// How closely R's `ptukey` is right, against the definition: about 1e-8, but less with few degrees of freedom, and over
/// 25,000, which it takes as infinite. The crate's own answers are held to the definition, far more closely, below.
fn r_is_right_to(df: f64) -> f64 {
    if df < 5.0 || df > 25_000.0 {
        3e-4
    } else if df < 10.0 {
        1e-5
    } else if df < 20.0 {
        1e-7
    } else {
        1e-8
    }
}

/// A p-value of Tukey's test or Games-Howell against R's, as closely as R's is right with these degrees of freedom.
fn tail_close(what: &str, df: f64, got: f64, want: f64) {
    assert!((got - want).abs() <= r_is_right_to(df), "{what}: PrismQDA {got:e}, R {want:e}");
}

/// The worst relative error over the cases, which must be within `tol`.
fn within(name: &str, tol: f64, cases: impl Iterator<Item = (String, f64, f64)>) {
    let (mut worst, mut at, mut n) = (0.0f64, String::new(), 0);
    for (what, got, want) in cases {
        n += 1;
        let e = relative(got, want);
        if e > worst {
            worst = e;
            at = format!("{what}: PrismQDA {got:e}, R {want:e}");
        }
    }
    assert!(n > 4, "{name}: only {n} values compared");
    assert!(worst <= tol, "{name}: the worst relative error is {worst:e} (tolerance {tol:e}) at {at}");
}

/// The answers that count: the studentized range from its definition, by R's `integrate` (make_studentized_reference.R).
#[test]
fn the_studentized_range_matches_its_definition() {
    let d = read("studentized");
    let p = rows(&d["p"]);
    assert_eq!(p.len(), 120);
    for r in p {
        let got = ptukey(r[0], r[1], r[2]);
        assert!((got - r[3]).abs() < 1e-11, "q={} k={} df={}: {got:e} against {:e}", r[0], r[1], r[2], r[3]);
    }
    within("qtukey", 1e-10, rows(&d["quantile"]).into_iter().map(|r| (format!("p={} k={} df={}", r[0], r[1], r[2]), qtukey(r[0], r[1], r[2]), r[3])));
}

#[test]
fn the_studentized_range_matches_r() {
    let d = load();
    for r in rows(&d["ptukey"]) {
        let got = ptukey(r[0], r[1], r[2]);
        assert!((got - r[3]).abs() < r_is_right_to(r[2]), "q={} k={} df={}: {got:e} against R's {:e}", r[0], r[1], r[2], r[3]);
    }
    let quantiles = || rows(&d["qtukey"]).into_iter().filter(|r| r[2] >= 8.0).map(|r| (format!("p={} k={} df={}", r[0], r[1], r[2]), qtukey(r[0], r[1], r[2]), r));
    // The fifth column is the root of R's `ptukey`; the fourth is R's `qtukey`, which stops at about 1e-4 in q.
    within("qtukey, solved", 5e-8, quantiles().map(|(at, got, r)| (at, got, r[4])));
    within("qtukey against R's printed value", 2e-4, quantiles().map(|(at, got, r)| (at, got, r[3])));
}

#[test]
fn tukey_games_howell_and_scheffe_match_r() {
    let d = load();
    let mut seen = 0;
    for set in d["posthoc"].as_array().unwrap() {
        let name = set["name"].as_str().unwrap();
        let groups: Vec<Vec<f64>> = set["groups"].as_array().unwrap().iter().map(floats).collect();
        let a = one_way(&groups).unwrap();
        let tukey = compare_pairs(&a, PostHoc::Tukey, 0.95);
        let gh = compare_pairs(&a, PostHoc::GamesHowell, 0.95);
        let sc = compare_pairs(&a, PostHoc::Scheffe, 0.95);
        let pairs = set["pairs"].as_array().unwrap();
        assert_eq!(pairs.len(), tukey.len(), "{name}: the number of pairs");
        for (i, e) in pairs.iter().enumerate() {
            let at = format!("{name} pair {}-{}", e["i"], e["j"]);
            // R's differences are the later group minus the earlier; PrismQDA's are the earlier minus the later.
            let diff = e["diff"].as_f64().unwrap();
            assert!((tukey[i].difference + diff).abs() < 1e-12, "{at}: difference");
            let tk = floats(&e["tukey"]);
            // [lwr, upr, p adj] as R printed them (4 digits of the quantile), then the full-accuracy interval.
            tail_close(&format!("{at} Tukey p"), tukey[i].df, tukey[i].p_adjusted, tk[2]);
            within(&format!("{at} Tukey interval (full accuracy)"), 5e-8, [(at.clone(), -tukey[i].ci.1, tk[3]), (at.clone(), -tukey[i].ci.0, tk[4])].into_iter().chain(std::iter::repeat_with(|| (at.clone(), 1.0, 1.0)).take(5)));
            // Against R's printed interval the difference is R's 1e-4 stopping rule.
            assert!((-tukey[i].ci.1 - tk[0]).abs() < 2e-3 * (1.0 + tk[0].abs()), "{at}: Tukey lower limit {} against R's {}", -tukey[i].ci.1, tk[0]);
            let g = floats(&e["games_howell"]);
            within(&format!("{at} Games-Howell t and df"), 1e-9, [(format!("{at} t"), -gh[i].t, g[0]), (format!("{at} df"), gh[i].df, g[1])].into_iter().chain(std::iter::repeat_with(|| (at.clone(), 1.0, 1.0)).take(5)));
            // The limits are as close as R's quantile, which has the same trouble with few degrees of freedom.
            let limits = if gh[i].df < 10.0 { 1e-5 } else { 5e-8 };
            within(&format!("{at} Games-Howell interval"), limits, [(format!("{at} lo"), -gh[i].ci.1, g[3]), (format!("{at} hi"), -gh[i].ci.0, g[4])].into_iter().chain(std::iter::repeat_with(|| (at.clone(), 1.0, 1.0)).take(5)));
            tail_close(&format!("{at} Games-Howell p"), gh[i].df, gh[i].p_adjusted, g[2]);
            let s = floats(&e["scheffe"]);
            within(&format!("{at} Scheffe"), 1e-9, [(format!("{at} F"), sc[i].t * sc[i].t / (groups.len() as f64 - 1.0), s[0]), (format!("{at} p"), sc[i].p_adjusted, s[1]), (format!("{at} lo"), -sc[i].ci.1, s[2]), (format!("{at} hi"), -sc[i].ci.0, s[3])].into_iter().chain(std::iter::repeat_with(|| (at.clone(), 1.0, 1.0)).take(5)));
            seen += 1;
        }
    }
    assert!(seen >= 20, "{seen} pairs compared");
}

#[test]
fn shapiro_wilk_matches_r() {
    let d = load();
    let samples = d["shapiro"].as_array().unwrap();
    assert!(samples.len() >= 15);
    for s in samples {
        let x = floats(&s["x"]);
        let r = shapiro_wilk(&x).unwrap_or_else(|| panic!("no result for n = {}", x.len()));
        let (w, p) = (s["w"].as_f64().unwrap(), s["p"].as_f64().unwrap());
        assert!((r.w - w).abs() < 1e-9, "n = {}: W {} against R's {w}", x.len(), r.w);
        assert!(relative(r.p, p) < 1e-6, "n = {}: p {:e} against R's {p:e}", x.len(), r.p);
    }
    assert!(shapiro_wilk(&[1.0, 2.0]).is_none(), "two values");
    assert!(shapiro_wilk(&[4.0, 4.0, 4.0, 4.0]).is_none(), "no spread");
}

#[test]
fn exact_spearman_and_kendall_match_r() {
    let d = load();
    let mut spearman_exact = 0;
    for c in d["exact_cor"].as_array().unwrap() {
        let (x, y) = (floats(&c["x"]), floats(&c["y"]));
        let n = x.len();
        let sp = spearman(&x, &y, 0.95).unwrap();
        assert!((sp.r - c["rho"].as_f64().unwrap()).abs() < 1e-12, "n = {n}: rho");
        assert!(relative(sp.p, c["p_spearman"].as_f64().unwrap()) < 1e-6, "n = {n}: Spearman p {:e} against R's {:e}", sp.p, c["p_spearman"].as_f64().unwrap());
        let tied = |v: &[f64]| {
            let mut s = v.to_vec();
            s.sort_by(|a, b| a.partial_cmp(b).unwrap());
            s.windows(2).any(|w| w[0] == w[1])
        };
        let ties = tied(&x) || tied(&y);
        assert_eq!((sp.exact, sp.edgeworth), (!ties && n <= 9, !ties && n > 9), "n = {n}: how the p-value was found");
        spearman_exact += 1;
        if n < 50 {
            let kd = kendall(&x, &y, 0.95).unwrap();
            assert!((kd.r - c["tau"].as_f64().unwrap()).abs() < 1e-12, "n = {n}: tau");
            assert!(relative(kd.p, c["p_kendall"].as_f64().unwrap()) < 1e-9, "n = {n}: Kendall p {:e} against R's {:e}", kd.p, c["p_kendall"].as_f64().unwrap());
            assert_eq!(kd.exact, !ties, "n = {n}: Kendall is exact only without ties");
        }
    }
    assert!(spearman_exact >= 10);
    // Orders of 1 to n against 1 to n, with R's `cor.test(..., exact = TRUE)`: both tails of the series.
    for (y, rho, p) in [
        (vec![9.0, 10.0, 7.0, 8.0, 4.0, 6.0, 5.0, 2.0, 3.0, 1.0], -0.927272727272727, 0.000130162394465273),
        (vec![5.0, 3.0, 8.0, 1.0, 10.0, 2.0, 9.0, 4.0, 7.0, 6.0], 0.2, 0.583540584566421),
        (vec![12.0, 3.0, 9.0, 10.0, 4.0, 8.0, 11.0, 1.0, 6.0, 2.0, 7.0, 5.0], -0.405594405594406, 0.192612183946047),
    ] {
        let x: Vec<f64> = (1..=y.len()).map(|i| i as f64).collect();
        let got = spearman(&x, &y, 0.95).unwrap();
        assert!((got.r - rho).abs() < 1e-12 && relative(got.p, p) < 1e-10, "rho {rho}: {} and p {:e} against R's {p:e}", got.r, got.p);
    }
    // With ties the t approximation is used, as R does.
    let tied = spearman(&[1.0, 2.0, 2.0, 4.0, 5.0], &[2.0, 1.0, 3.0, 5.0, 4.0], 0.95).unwrap();
    assert!(!tied.exact && !tied.edgeworth && tied.statistic.is_some());
}

#[test]
fn the_noncentral_t_matches_r() {
    let d = load();
    within("pt(q, df, ncp)", 1e-8, rows(&d["pnt"]).into_iter().filter(|r| r[3] > 1e-4 && r[3] < 1.0 - 1e-4).map(|r| (format!("q={} df={} ncp={}", r[0], r[1], r[2]), t_cdf_noncentral(r[0], r[1], r[2]), r[3])));
    // Near 0 and 1 it is compared by absolute error, because R's own is up to about 1e-12 there: against the definition, its
    // pt(-4, 200, 0.8) is right to 6 digits and this crate's to 14 (the next test).
    for r in rows(&d["pnt"]) {
        let got = t_cdf_noncentral(r[0], r[1], r[2]);
        assert!((got - r[3]).abs() < 1e-11, "q={} df={} ncp={}: {got:e} against {:e}", r[0], r[1], r[2], r[3]);
    }
    assert!(noncentral_t_interval(f64::NAN, 5.0, 0.95).is_none());
}

/// Far out, with many degrees of freedom, R's `pt` runs out of terms: it gives 0.99999999999918 here and warns that it may
/// not be exact. These values are from R's `integrate` on the definition instead (make_noncentral_reference.R).
#[test]
fn the_noncentral_t_holds_where_the_series_does_not() {
    for (t, df, ncp, want) in [
        (40.0, 100000.0, 36.0, 0.999966117523721),
        (30.0, 5000.0, 28.0, 0.972210691804833),
        (-1.0, 20.0, 3.0, 4.061502127026288e-05),
        (45.0, 60.0, 38.0, 0.9493446034928564),
        (-4.0, 200.0, 0.8, 1.279758499618592e-06),
    ] {
        let got = t_cdf_noncentral(t, df, ncp);
        assert!(relative(got, want) < 1e-11, "t={t} df={df} ncp={ncp}: {got:e} against {want:e}");
    }
    assert_eq!((t_cdf_noncentral(f64::INFINITY, 5.0, 2.0), t_cdf_noncentral(f64::NEG_INFINITY, 5.0, 2.0)), (1.0, 0.0));
    for df in [1e8, 0.99e12, 1.01e12, 1e300] {
        assert!((t_cdf_noncentral(3.0, df, 2.0) - norm_cdf(1.0)).abs() < 1e-7, "df={df}");
    }
    let (below, above) = (t_cdf_noncentral(3.0, 0.99e12, 2.0), t_cdf_noncentral(3.0, 1.01e12, 2.0));
    assert!((below - above).abs() < 1e-10, "{below} against {above}");
    assert!(t_cdf_noncentral(1.0, 0.0, 2.0).is_nan() && t_cdf_noncentral(1.0, 5.0, f64::NAN).is_nan());
}

#[test]
fn the_exact_interval_of_d_matches_r() {
    let d = load();
    let mut compared = 0;
    for c in d["d_intervals"].as_array().unwrap() {
        let x = floats(&c["x"]);
        for level_row in c["intervals"].as_array().unwrap() {
            let row = floats(level_row);
            let level = row[0];
            let r = match c["kind"].as_str().unwrap() {
                "one" => one_sample(&x, c["mu"].as_f64().unwrap(), level),
                "paired" => paired(&x, &floats(&c["y"]), level),
                _ => independent(&x, &floats(&c["y"]), false, level),
            }
            .unwrap();
            assert!((r.d - c["d"].as_f64().unwrap()).abs() < 1e-12, "{}: d", c["kind"]);
            within(&format!("{} at {level}", c["kind"]), 1e-8, [("lower".to_string(), r.d_ci.0, row[1]), ("upper".to_string(), r.d_ci.1, row[2])].into_iter().chain(std::iter::repeat_with(|| ("-".to_string(), 1.0, 1.0)).take(5)));
            compared += 1;
        }
    }
    assert_eq!(compared, 12);
}
