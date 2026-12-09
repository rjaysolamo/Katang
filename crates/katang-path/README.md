# katang-path

Renderer-independent 2D path geometry for KATANG.

The first version provides validated cubic Bezier segments and a connected
path builder. Coordinates use the existing katang_interpolate::Point2 type.
Samples use normalized segment-local progress in the inclusive [0, 1] range.
Out-of-range or non-finite progress is rejected.

The builder connects each cubic segment to the previous segment's endpoint.
It does not imply arc-length parameterization: progress is a Bezier parameter,
not a constant-distance parameter. Arc-length approximation and time-based
path following are deliberately deferred until their numerical error and
clock integration contracts are specified.

No renderer, platform API, clock, easing implementation, or unsafe code is
used.
