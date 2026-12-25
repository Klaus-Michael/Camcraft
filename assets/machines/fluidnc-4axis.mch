{
  "general": { "model": "FluidNC 4-axis", "vendor": "Camcraft", "kind": "mill",
    "description": "EXAMPLE: a homed FluidNC mill with an A rotary table about +X. The FluidNC configuration must state an a: axis whose steps_per_mm is the steps per DEGREE: FluidNC reads A in degrees and never scales it by G20 or G21. Keep the model name when calibrating this template: the FluidNC post writes A only for it. The post indexes A for a tilted operation, and turns A during the cuts of a rotary operation in inverse-time feed (G93), which the installed FluidNC version must support. Its 4th-axis output is not verified on a machine: run an air cut first. Replace the example travels, speeds and spindle range with the values of the real machine: max_normal_speed is the max_rate_mm_per_min of each axis in the configuration (for A, degrees per minute). A does not roll over: a cut that goes on past 180 degrees needs a longer A travel, which the table and max_travel_mm of the a: axis must really have. So an index across the +/-180 seam turns the long way, close to a full turn, at the safe Z: the part and the fixture must clear that whole swing there. The post checks the programmed A against this travel and cannot see the A work offset, so the check assumes an A offset of 0: with any other offset, set soft_limits to true for the a: axis (it is false by default) and max_travel_mm to its real travel. Verify the safe machine Z (safe_retract, an MPos value: it depends on mpos_mm of the Z homing) and state the measured spindle nose to axis distance on each setup. Home before each program, and set the A of the work offset so that A0 is the part upright. Align each effective work zero Y0 Z0 with the A centerline. A90 must bring its front (-Y) face up. The table must hold its angle during a cut without a manual clamp, and at a stop (M0) too: keep idle_ms at 255 (always enabled), or set idle_disable to false for the a: axis, because any other idle_ms releases the motors that long after the last step." },
  "kinematics": { "default": {
    "units": { "length": "mm", "angle": "degrees" },
    "parts": [
      { "id": "base", "name": "table", "type": "table", "parts": [
        { "id": "col", "name": "Z", "type": "linear", "travel": { "min": -100.0, "max": 100.0 }, "safe_retract": -1.0, "parts": [
          { "id": "ram", "name": "Y", "type": "linear", "travel": { "min": -300.0, "max": 300.0 }, "parts": [
            { "id": "sld", "name": "X", "type": "linear", "travel": { "min": -300.0, "max": 300.0 } }
          ] }
        ] },
        { "id": "a_axis", "name": "A", "type": "rotary", "axis": [1.0, 0.0, 0.0],
          "travel": { "min": -180.0, "max": 180.0 }, "resolution": 0.001, "rollover": false },
        { "id": "head", "name": "head", "type": "head",
          "spindle": { "min_speed": 1000.0, "max_speed": 24000.0 },
          "tool_station": {
            "coolants": [
              { "name": "Flood", "mCode": "M8" },
              { "name": "Mist", "mCode": "M7" }
            ],
            "default_coolant": "Off" } }
      ] }
    ] } },
  "controller": { "post": "FluidNC", "rtcp": false, "synced_configuration": { "parts": {
    "X": { "coordinate": 0, "max_normal_speed": 4000.0, "max_rapid_speed": 5000.0 },
    "Y": { "coordinate": 1, "max_normal_speed": 4000.0, "max_rapid_speed": 5000.0 },
    "Z": { "coordinate": 2, "max_normal_speed": 1500.0, "max_rapid_speed": 2000.0 },
    "A": { "coordinate": 3, "max_normal_speed": 3600.0, "max_rapid_speed": 5400.0 }
  } } }
}
