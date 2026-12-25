{
  "general": { "model": "Grbl 4-axis", "vendor": "Camcraft", "kind": "mill",
    "description": "EXAMPLE: a homed Grbl mill with an A rotary table about +X. It needs a firmware build with an A axis (for example grbl-Mega-5X with A as the 4th axis): stock Grbl 1.1 has three axes, X, Y and Z. Keep the model name when calibrating this template: the Grbl 1.1 post writes A only for it. The post indexes A for a tilted operation, and turns A during the cuts of a rotary operation in inverse-time feed (G93), which the build must support. Its 4th-axis output is not verified on a machine: run an air cut first. A does not roll over: a cut that goes on past 180 degrees needs a longer A travel, which the table and the control must really have. Replace the example travels, speeds and spindle range with the values of the real machine. Verify the safe machine Z (safe_retract) and state the measured spindle nose to axis distance on each setup. Home before each program. Align each effective work zero Y0 Z0 with the A centerline. A0 is the part upright; A90 must bring its front (-Y) face up. The table must hold its angle during a cut without a manual clamp." },
  "kinematics": { "default": {
    "units": { "length": "mm", "angle": "degrees" },
    "parts": [
      { "id": "base", "name": "table", "type": "table", "parts": [
        { "id": "col", "name": "Z", "type": "linear", "travel": { "min": -100.0, "max": 100.0 }, "safe_retract": 0.0, "parts": [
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
  "controller": { "post": "Grbl 1.1", "rtcp": false, "synced_configuration": { "parts": {
    "X": { "coordinate": 0, "max_normal_speed": 4000.0, "max_rapid_speed": 5000.0 },
    "Y": { "coordinate": 1, "max_normal_speed": 4000.0, "max_rapid_speed": 5000.0 },
    "Z": { "coordinate": 2, "max_normal_speed": 1500.0, "max_rapid_speed": 2000.0 },
    "A": { "coordinate": 3, "max_normal_speed": 3600.0, "max_rapid_speed": 5400.0 }
  } } }
}
