# Reference values for the noncentral t distribution where pt(q, df, ncp) loses its precision: P(T <= t) from the definition,
# the integral over s of pnorm(t s - ncp) times the density of s = sqrt(chi-square(df) / df), by R's own integrate().
# Base R only: Rscript make_noncentral_reference.R prints the lines the_noncentral_t_holds_where_the_series_does_not uses.
reference <- function(t, df, ncp) {
  f <- function(s) pnorm(t * s - ncp) * exp(dchisq(df * s^2, df, log = TRUE)) * 2 * df * s
  width <- 1 / sqrt(2 * df)
  edges <- c(max(0, 1 - 14 * width), 1 + (-6:6) * width, 1 + 14 * width)
  edges <- sort(unique(edges[edges >= 0]))
  sum(mapply(function(a, b) integrate(f, a, b, rel.tol = 1e-13, abs.tol = 1e-16, subdivisions = 1000)$value, head(edges, -1), tail(edges, -1)))
}
for (case in list(c(40, 1e5, 36), c(30, 5000, 28), c(-1, 20, 3), c(45, 60, 38), c(-4, 200, 0.8))) {
  cat(sprintf("        (%s, %s, %s, %.16g),\n", format(case[1], nsmall = 1), format(case[2], nsmall = 1, scientific = FALSE), format(case[3], nsmall = 1), reference(case[1], case[2], case[3])))
}
