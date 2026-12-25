## #7947 - prefs.rs gives two parts to modules of their own

**What was decided**

1. `WheelPrefs` and `clamp_wheel_speed` are in `prefs_wheel.rs`, re-exported from `prefs.rs`. Decision 2 of `7558-wheel-and-key-moves.md` names their first place, `prefs.rs`.
2. The layout of `prefs.json` (`OnDisk` and `ThemeOnDisk`) is in `prefs_disk.rs`, for the crate only.

**Why**

- `prefs.rs` had 432 lines after #7717. With only `WheelPrefs` moved, it had 406. With the layout moved too, it has 337, so the next setting fits under the 400-line rule.
- The code of the moved types is the same. `OnDisk`, `ThemeOnDisk` and their fields are `pub(crate)` now, and `prefs_wheel.rs` has more doc comments. The format of `prefs.json` does not change.

**What was considered and dropped**

- **Move `ThemeOnDisk` and `vision_word` in place of the whole layout.** It gives room for about 20 lines, and each new setting adds lines to `OnDisk`.

**Cost to change later**

A move between modules of one crate. The public names do not change.
