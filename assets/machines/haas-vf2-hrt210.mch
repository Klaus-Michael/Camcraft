{
  "general": {
    "model": "HAAS VF-2 + HRT210",
    "vendor": "Camcraft",
    "kind": "mill",
    "description": "Haas VF-2 with an HRT210 4th axis bolted to the right-hand end of the table, platter facing -X: an A rotary about X that turns the work (3+1 indexing). Centerline 152.4 mm (6.00 in) above the table: Haas HRT210/HT Installation Dimensions drawing, Rev 1, 2019-11-11 (the factory STEP model agrees). nose_to_axis 457.6 mm: the VF-2's 610 mm (24 in) spindle nose to table at the top of Z (Haas VF-2/VF-2SS/VF-2TR Machine Layout Drawing, 2023-01-17, Z-axis travel and clearance) less 152.4. Direction: on an HRT210 mounted this way a + A turns the part right-handed about +X, a point at +Y toward +Z (dial-verified on a VF-2SS YT, 2026-09-15: at G0 A36. a +Y-facing 36 degree slope dialed level), so sign_convention is table_rh. A unit mounted the other way round, or set up with the other direction, must be checked the same way before a program runs. A travel unstated: the HRT210 turns continuously. A max_normal_speed 4500 deg/min (75 deg/s): Haas HRT Operator Manual 96-5047 Rev L (June 2005), \"75 deg./sec. for HRT210\"; the current Haas HRT210 page lists 100 deg/s, so the lower figure is stated (a slower stated rate only slows a G93 move). X Y Z, spindle and coolant are the Haas VF-2 file's. Stroke: each linear slide is as long as its travel in the same layout drawing (2023), page 4: X 30 in (762 mm), Y 16 in (406 mm), Z 20 in (508 mm), so a program may span no more than it in one set-up (#7247)."
  },
  "kinematics": { "default": {
    "units": { "length": "mm", "angle": "degrees" },
    "parts": [
      { "id": "base", "name": "table", "type": "table", "parts": [
        { "id": "ram", "name": "Y", "type": "linear", "travel": { "min": -406.0, "max": 406.0 }, "stroke": 406.0, "parts": [
          { "id": "sld", "name": "X", "type": "linear", "travel": { "min": -762.0, "max": 762.0 }, "stroke": 762.0, "parts": [
            { "id": "hrt210", "name": "A", "type": "rotary", "axis": [1.0, 0.0, 0.0], "sign_convention": "table_rh",
              "nose_to_axis": 457.6, "axis_to_table": 152.4 }
          ] }
        ] },
        { "id": "col", "name": "Z", "type": "linear", "travel": { "min": -508.0, "max": 508.0 }, "stroke": 508.0, "safe_retract": 0.0, "parts": [
          { "id": "head", "name": "head", "type": "head",
            "spindle": { "max_speed": 8100.0, "power": 22.4, "rigid_tapping": true },
            "tool_station": { "coolants": [ { "name": "Flood", "mCode": "M8" } ] } }
        ] }
      ] }
    ] } },
  "controller": { "post": "Haas", "synced_configuration": { "parts": {
    "X": { "coordinate": 0, "max_normal_speed": 16510.0, "max_rapid_speed": 25400.0 },
    "Y": { "coordinate": 1, "max_normal_speed": 16510.0, "max_rapid_speed": 25400.0 },
    "Z": { "coordinate": 2, "max_normal_speed": 16510.0, "max_rapid_speed": 25400.0 },
    "A": { "coordinate": 3, "max_normal_speed": 4500.0 }
  } } },
  "tooling": { "number_of_tools": 20, "spindle_mount": "CAT40", "default_holder": "CAT40 ER32" }
}
