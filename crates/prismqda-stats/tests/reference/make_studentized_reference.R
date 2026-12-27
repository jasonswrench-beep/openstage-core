# Reference values for the studentized range, from its definition (Hartley, 1942) by R's `integrate`:
#   Rscript make_studentized_reference.R      writes studentized_reference.json next to this script
#
# R's own `ptukey` is an approximation. Against the exact two-group answer, 2 * pt(q / sqrt(2), df) - 1, it is out by 2e-4 for
# q = 15 with 2 degrees of freedom and by 1e-9 with 3, and it takes the degrees of freedom as infinite above 25,000. So these
# values, and not `ptukey`, are what the crate is held to; the comparison with `ptukey` is in make_posthoc_reference.R.

range_cdf <- function(r, k) vapply(r, function(r) {
  f <- function(z) k * dnorm(z) * (pnorm(z) - pnorm(z - r))^(k - 1)
  z <- c(-9, -4, -1.5, 0, 1.5, 4, 9)
  sum(vapply(1:6, function(i) integrate(f, z[i], z[i + 1], rel.tol = 1e-10, abs.tol = 1e-15)$value, 0))
}, 0)

studentized <- function(q, k, df) {
  # The density of S = sqrt(chi-square / df) is cut where it, or the range it is multiplied by, changes.
  tails <- c(1e-18, 1e-9, 1e-4, 0.02, 0.2, 0.5)
  s <- sqrt(c(qchisq(tails, df), qchisq(tails, df, lower.tail = FALSE)) / df)
  cuts <- sort(unique(c(s, pmin(pmax(c(0.3, 1, 2, 3.5, 5, 7, 10, 14) / q, min(s)), max(s)))))
  f <- function(x) range_cdf(q * x, k) * 2 * df * x * dchisq(df * x^2, df)
  sum(vapply(seq_len(length(cuts) - 1), function(i) integrate(f, cuts[i], cuts[i + 1], rel.tol = 1e-10, abs.tol = 1e-14)$value, 0))
}

# The two-group case has a closed form, which checks the integration itself.
for (df in c(2, 3, 20, 40000)) for (q in c(0.7, 3.5, 15)) {
  stopifnot(abs(studentized(q, 2, df) - (2 * pt(q / sqrt(2), df) - 1)) < 1e-12)
}

p <- list()
for (k in c(2, 3, 5, 12, 60)) for (df in c(2, 3, 5.5, 20, 200, 40000)) for (q in c(0.7, 3.5, 6, 15)) {
  p[[length(p) + 1]] <- c(q, k, df, studentized(q, k, df))
}
quantile <- list()
for (k in c(3, 10)) for (df in c(3, 8, 20, 1000)) for (level in c(0.5, 0.95, 0.99)) {
  root <- uniroot(function(q) studentized(q, k, df) - level, qtukey(level, k, df) * c(0.99, 1.01), tol = 1e-12, extendInt = "upX")$root
  quantile[[length(quantile) + 1]] <- c(level, k, df, root)
}

rows <- function(x) paste0("[", paste(vapply(x, function(r) paste0("[", paste(sprintf("%.15g", r), collapse = ", "), "]"), ""), collapse = ",\n"), "]")
script <- sub("^--file=", "", grep("^--file=", commandArgs(), value = TRUE))
writeLines(paste0("{\"p\": ", rows(p), ",\n\"quantile\": ", rows(quantile), "}"), file.path(dirname(script), "studentized_reference.json"))
