## #8645 - A stock face in the plane of a part face is one even tint

**Decided.** The see-through stock and the fill of the machining region are drawn with
a small depth bias toward the eye. In the plane of a part face they win each pixel.

- **Why a bias:** the two faces have other triangles, so their depths differ by rounding
  and each pixel took the one or the other.
- **Dropped:** to leave out the stock faces that lie on the part (a comparison of two
  meshes at each change, and a stock face can lie on the part for only a piece).

**Cost to change later:** one constant, `ON_MODEL`.

## #8696 - The bias is -4, and it has a reach

**Decided.** `ON_MODEL` is `constant: -4`, `slope_scale: -1.0` (was -16), and the perspective near
plane rides the distance: `Camera::near_plane` is a thousandth of the distance to the target, 1e-5
at least (was the same, but never over 0.1 mm).

- **Why a smaller bias:** the bias is a step of the depth value, and a step of a `Depth32Float`
  near 1 is 2^-24, which is `2^-24 * d^2 / (2 * near)` mm at the distance `d`. With -16 a stock top
  10 mm below the top of a 600 mm part was tinted over it. -4 is the smallest bias that still gives one
  even tint in the plane of a face (-2 left patches).
- **The limit is the square law, not a share of the width** (review of #8751). With a fixed
  `near` of 0.1 mm the reach of the constant term grew with the square of the camera distance, and
  with the zoom: 1.2e-6 x d^2 mm, about 9 mm per step at 5 m. So "1.7 % of the width" was wrong for
  a large part or a view zoomed out (on Apple Metal, 600 mm seen from three times as far: 30 mm, 5 %,
  still tinted).
- **Why the near plane too (#8780; #8751 kept the near plane and moved the pin):** with `near` = d / 1000 the same formula gives
  `4 * 2^-24 * d * 1000 / 2` = 1.2e-4 x d mm: in proportion to the distance, about 50 times smaller
  at 5 m (0.7 mm, not 36 mm). The depth row is the OpenGL span and wgpu clips at z = 0, so what is drawn starts at about
  twice `near` (10 mm at 5 m); that is the 2 in the formula. Only what is nearer to the eye than that
  is clipped (a part or a holder 5 mm in front of the eye in a zoomed-out view of a large assembly
  cannot be seen there anyway), and the target is 500 times further. Picking does not read the near
  plane: `ray_through` and `project_uv` use x, y and w of the matrix, and a pin shows the picking
  ray of a screen point missing the projected point by under 0.5 mm at 5 m. Pins render a zoom to a detail (0.5 mm), a 6 m
  part seen end on, and a part 5 m away (`gpu_render::near_plane`).
- **The slope term** (`slope_scale: -1.0`) adds to the constant term, more in a low view than in a
  steep one. Measured, the gap of a stock top below the part top at which the part's top is bare
  (0 of 1,600 points tinted), as a multiple of the constant term `4 * 2^-24 * d^2 / (2 * near)` at that
  case's distance, for part widths of 60, 600 and 1800 mm, framed and seen from three times as far,
  in three views (oblique, steep from above, low from the side):
  - llvmpipe (software Vulkan) and Apple M1 Max (Metal) agree: bare from 32 times in all three
    views (tinted at 24 times: 0 to 660 points), bare from 6 times in the steep view (tinted at 4
    times: 0 to 1,000).
  - In millimetres that is about 0.7 mm (60 mm part), 7 mm (600 mm) and 21 mm (1800 mm) at the
    framed distance; 2 to 3 times that when the camera is three times as far.
- **What the pins hold:** each gap is a multiple of the reach that the test calculates from
  `near`, the distance and the bias (40 times in all views, 6 times in the steep one), and at least
  2 times it, never a number that was found by trying. With -16 the 6-times row is red (-16 leaves
  1,597 to 1,600 of 1,600 points tinted at 6 times on llvmpipe, 1,600 on the Apple GPU); with the near plane back at "never over
  0.1 mm" the 40-times rows of the larger cases are red.
- **Dropped:** a bias that does not grow with the distance (reverse or logarithmic depth): it changes
  every pipeline for a drawing aid.

**Cost to change later:** one constant, `ON_MODEL`, and one line, `Camera::near_plane`.
