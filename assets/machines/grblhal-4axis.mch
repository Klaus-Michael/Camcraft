{
  "general": { "model": "grblHAL 4-axis", "vendor": "Camcraft", "kind": "mill",
    "description": "EXAMPLE: a homed grblHAL mill with an A table about +X. Keep the model name when calibrating this template. Replace the example A travel and resolution with measured values. Verify the safe machine Z and set the measured spindle nose to axis distance. Align each effective work zero Y0 Z0 with the A centerline. Set work A0 at the upright home and start each program there. The indexer must accept absolute A degrees without rollover and hold its angle during cutting without a manual clamp." },
  "kinematics": { "default": {
    "units": { "length": "mm", "angle": "degrees" },
    "parts": [
      { "id": "base", "name": "table", "type": "table", "parts": [
        { "id": "a_axis", "name": "A", "type": "rotary", "axis": [1, 0, 0],
          "travel": { "min": -180, "max": 180 }, "resolution": 0.001, "rollover": false },
        { "id": "x_axis", "name": "X", "type": "linear", "parts": [
          { "id": "y_axis", "name": "Y", "type": "linear" }
        ] },
        { "id": "z_axis", "name": "Z", "type": "linear", "safe_retract": 0, "parts": [
          { "id": "head", "name": "head", "type": "head", "tool_station": {
            "coolants": [{ "name": "Flood", "mCode": "M8" }, { "name": "Mist", "mCode": "M7" }], "default_coolant": "Off"
          } }
        ] }
      ] }
    ] } },
  "controller": { "post": "grblHAL", "rtcp": false, "synced_configuration": { "parts": {
    "X": { "coordinate": 0 }, "Y": { "coordinate": 1 }, "Z": { "coordinate": 2 }, "A": { "coordinate": 3 }
  } } }
}
