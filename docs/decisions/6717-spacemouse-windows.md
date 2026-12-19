## #6717 - 3D mouse (3Dconnexion SpaceMouse) navigation, Windows first

**Decided:** a 3Dconnexion SpaceMouse (and any multi-axis HID controller of
the two vendors whose wire format is assumed, see below) moves the 3D view:
tilt and twist orbit, pushing sideways and up/down pans, pushing in and
pulling out zooms. The reader is a background thread in `camcraft-ui`
(`egui_app/space_mouse/`): it finds the device through Plug and Play (never
asking any device on the bus anything), reads its input reports over one
overlapped `ReadFile` per wait, decodes them with the SolidCraft kit's
`solidcraft_space_mouse::Layout::default()` and publishes the latest six
axes. The shell's frame applies them to the camera while the window is
focused; the thread wakes the event loop while the cap is deflected (the
same `EventLoopProxy` pattern as the AI worker and the update check). The
settings live on the Navigation page of the Settings window: an on/off
switch (on by default), an overall speed (0.1 to 5, default 1) and one
invert checkbox per cap axis (X, Y, Z, Rx, Ry, Rz - the device's order).
They are per-user preferences (`spaceMouse*` keys in `prefs.json`, written
only away from their defaults), held and written by the Settings window
like every other setting.

**Why Windows first:** the maintainer's directive for this work: the machine
that runs the test is Windows, and only Windows is targeted. The module is
written so the rest of the world compiles unchanged (the reader is
`cfg(target_os = "windows")`; everywhere else the slot stays empty and the
frame update does nothing), so a Linux (spacenavd/hidraw) or macOS (IOKit)
reader can be added later without touching the mapping or the settings.

**Why no new dependency:** the build must work offline; only `flecs_ecs` is
vendored and the cargo registry cache holds `windows-sys` 0.61.2 (already a
direct dependency of `camcraft-ui` under `cfg(windows)`) - not hidapi. The
reader is hand-written Win32 FFI over the `windows-sys` features added to
the existing dependency (`Win32_Devices_*`, `Win32_Storage_FileSystem`,
`Win32_System_IO`), with the overlapped-read shape hidapi's own `hid.c`
uses. `solidcraft-space-mouse` (already in the lock through the UI kit at
the pinned rev) joins the kit's other packages as a direct dependency: the
kit maps axes and applies its dead zone, but it does not re-export the
report decoder, and the app side has to decode what Win32 reads.

**Why the vendor gate and the assumed wire format:** reading a report
descriptor (hidapi's `HidD_GetPreparsedData` route, or the kit's
`Descriptor::parse`) needs either hidapi or a good deal of C to port. The
kit's own documented fallback for a 3Dconnexion device whose descriptor
cannot be read is `Layout::default()` - numbered reports, 1 carrying X Y Z
and 2 carrying Rx Ry Rz as three signed 16-bit values each, scaled to
+-350 - and the kit pairs vendors `0x046d` (Logitech) and `0x256f`
(3Dconnexion) with it. v1 therefore opens only a multi-axis controller of
those two vendors (`HidD_GetAttributes` after Plug and Play named it) and
reads it with `Layout::default()`. A multi-axis device of any other vendor
is left alone; descriptor parsing for it is a follow-up.

**Axis mapping (documented choice, per-axis invert available):** HID X
(push left/right, + right) pans sideways, the view following the cap (push
right and the camera strafes right, the model slides left); HID Y (push
in/pull out, + towards the user) zooms, push in zooming in, at the kit's
1.5-per-second rate converted to `Camera::zoom`'s wheel steps; HID Z (push
up/down, + down - the kit's `Axes` convention) pans vertically, the view
following the cap (push down and the camera moves down), agreeing with X;
Rx (tilt, + the cap's top away) orbits up;
Rz (twist, + clockwise from above) orbits yaw, the model turning the way
the cap is turned; Ry (roll) moves nothing - CamCraft's camera never rolls,
and its invert row says so. The dead zone (|v| <= 20 of +-350), the pan
rate (0.6 viewport heights per second, 462 pan-pixels per second in
`Camera::pan`'s units), the turn rate (about 2 rad/s, 200 orbit-pixels per
second) and the frame clamp are the kit's own numbers
(`ui-egui`'s `normalized` and `device_camera` at the pinned rev
feb7a6ceaafe). The signs of CamCraft's roll-free camera are CamCraft's
choice: each is pinned by a unit test in `space_mouse/mapping.rs`, and the
invert setting exists precisely because a preference differs.

**Pan direction, confirmed on hardware (SpaceNavigator, 2026-12-19):** the
first build panned X so the *content* followed the cap while Z panned so the
*view* followed the cap - the two axes used opposite conventions, and the
tester read left/right as inverted next to up/down, which felt right. The
maintainer chose **view follows the cap** for both (push right -> the camera
strafes right; push down -> the camera moves down), so X now carries the
same minus Z always did. The per-axis invert still flips either from this
default.

**Focus, not hover:** the view moves while the window is focused, as
SolidCraft gates on the page showing the camera - not on the pointer being
over the viewport. A headless or browser build starts no reader: the slot
stays empty and nothing moves, with or without a device.

**Dropped (for v1, each a follow-up):** reading a report descriptor for
arbitrary multi-axis devices (the vendor gate above); the calibration
wizard, the settle/drift filter and the device buttons (all of the kit's
`solidcraft_space_mouse` extras, none needed to move the view); Linux
(spacenavd, hidraw) and macOS (IOKit) readers; a status-line word naming
the connected device (the product string is read and published, unused so
far); motion while the Settings window or another modal covers the viewport
(the cap still moves the view behind it).

**Cost to change later:** low for the mapping and the settings (one module
and the Navigation page); the reader's Win32 half is self-contained in
`space_mouse/device.rs` (discovery ported from SolidCraft's
`windows_hid.rs`, the read loop after hidapi's `hid.c`, both attributed at
the pinned rev, MIT OR Apache-2.0). A second platform is one more cfg-gated
module publishing into the same slot.