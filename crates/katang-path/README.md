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

Arc-length inversion, distance-based path sampling, and time-based path
following remain separate follow-up work.

No renderer, platform API, clock, easing implementation, or unsafe code is
used.
