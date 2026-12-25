{
  "general": { "model": "HORIZONTAL 5-AXIS A-SWIVEL B-ROTARY (G550-STYLE)", "vendor": "Camcraft", "kind": "mill",
    "description": "#7522: a horizontal 5-axis mill in the G550 layout - the spindle is horizontal (machine Z), the table sits on a swivel arm (A, about X) and the rotary table (B, about Y when A is 0) rides on the arm. It matches the Five-axis CNC mill of the game Milling Machine Simulator 2 (docs/user-guide/milling-machine-simulator-2.md). Stated by the game's player: X 510, Y 825, Z 1350 mm; A -45 to +225 deg; B continuous; Fanuc-style G-code with G43.4 tool centre point control. At A0 B0 the table faces up (+Y), and the work offset is set there. EXAMPLE values that are not known and that you must replace: nose_to_axis 500 mm on A and B (the spindle nose to the rotary centre at the retract; CamCraft's index-swing check reads it, the G43.4 output does not), the +A direction (table_rh: +A turns the table face from up toward the spindle, inferred from the -45..+225 travel) and the +B direction (tool_rh, the ISO 841 default). Not stated because not known: rapid and feed rates, spindle speed, tool count, the tool change position and the safe retract Z. With the Fanuc post, set the post option toolOffsetWords to 'mounted' for the game (no H and no D words)." },
  "kinematics": { "default": {
    "units": { "length": "mm", "angle": "degrees" },
    "parts": [
      { "id": "base", "name": "table", "type": "table", "parts": [
        { "id": "a_axis", "name": "A", "type": "rotary", "axis": [1.0, 0.0, 0.0],
          "travel": { "min": -45.0, "max": 225.0 }, "resolution": 0.0001,
          "nose_to_axis": 500.0, "sign_convention": "table_rh", "rollover": false, "parts": [
          { "id": "b_axis", "name": "B", "type": "rotary", "axis": [0.0, 1.0, 0.0],
            "resolution": 0.0001, "nose_to_axis": 500.0, "sign_convention": "tool_rh", "rollover": false }
        ] },
        { "id": "x_axis", "name": "X", "type": "linear", "travel": { "min": -510.0, "max": 510.0 }, "stroke": 510.0, "parts": [
          { "id": "y_axis", "name": "Y", "type": "linear", "travel": { "min": -825.0, "max": 825.0 }, "stroke": 825.0 }
        ] },
        { "id": "z_axis", "name": "Z", "type": "linear", "travel": { "min": -1350.0, "max": 1350.0 }, "stroke": 1350.0 },
        { "id": "head", "name": "head", "type": "head",
          "tool_station": { "coolants": [ { "name": "Flood", "mCode": "M8" } ] } }
      ] }
    ] } },
  "controller": {
    "post": "Fanuc",
    "rtcp": true,
    "synced_configuration": { "parts": {
      "X": { "coordinate": 0 },
      "Y": { "coordinate": 1 },
      "Z": { "coordinate": 2 },
      "A": { "coordinate": 3 },
      "B": { "coordinate": 4 }
    } }
  }
}
