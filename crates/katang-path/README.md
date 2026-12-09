# katang-path

Renderer-independent 2D path geometry for KATANG.

The first version provides validated cubic Bezier segments and a connected
path builder. Coordinates use the existing katang_interpolate::Point2 type.
Samples use normalized segment-local progress in the inclusive [0, 1] range.
Out-of-range or non-finite progress is rejected.

The builder connects each cubic segment to the previous segment's endpoint.
It does not imply arc-length parameterization: progress is a Bezier parameter,
not a constant-distance parameter.

## Arc-length bounds

Cubic segments expose an adaptive arc-length estimate with a conservative
lower and upper bound. Each accepted subdivision uses its endpoint chord as
the lower bound and its control polygon as the upper bound. De Casteljau
subdivision continues until the total interval width is no greater than the
requested absolute tolerance, expressed in logical coordinate units.

The midpoint of the returned interval is the reported estimate; its maximum
absolute error is at most half the interval width, subject to floating-point
rounding. Work is bounded by a maximum subdivision depth of 20 and 65,536
visited nodes. If the requested tolerance cannot be met within those limits,
the method returns `PathError::ToleranceNotMet` rather than returning an
unqualified estimate. Invalid or non-positive tolerances are rejected.

## Distance-based sampling

`CubicBezier::sample_at_distance` inverts the estimated arc length to sample
at an absolute distance from the segment start. `sample_at_distance_progress`
accepts normalized distance progress in the inclusive [0, 1] interval. Both
methods require the same positive absolute tolerance used by the arc-length
estimator and use a fixed 40-step bisection for deterministic inversion.
Distances outside the estimated total length are rejected. A zero-length
segment always samples its single point. The tolerance bounds the length
estimates; the fixed bisection provides deterministic parameter refinement,
not a separate formal bound on positional error.

Time-based path following remains separate follow-up work and must reuse the
existing KATANG clock, easing, tween, and scheduler contracts.

No renderer, platform API, clock, easing implementation, or unsafe code is
used.
