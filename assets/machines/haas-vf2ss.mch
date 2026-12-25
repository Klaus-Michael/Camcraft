{
  "general": {
    "model": "HAAS VF-2SS",
    "vendor": "Camcraft",
    "kind": "mill",
    "description": "Haas VF-2SS vertical mill. Stroke: each linear slide is as long as its travel in the Haas VF-2/VF-2SS/VF-2TR Machine Layout Drawing (2023), page 4: X 30 in (762 mm), Y 16 in (406 mm), Z 20 in (508 mm), so a program may span no more than it in one set-up (#7247)."
  },
  "kinematics": { "default": {
    "units": { "length": "mm", "angle": "degrees" },
    "parts": [
      { "id": "base", "name": "table", "type": "table", "parts": [
        { "id": "ram", "name": "Y", "type": "linear", "travel": { "min": -406.0, "max": 406.0 }, "stroke": 406.0, "parts": [
          { "id": "sld", "name": "X", "type": "linear", "travel": { "min": -762.0, "max": 762.0 }, "stroke": 762.0 }
        ] },
        { "id": "col", "name": "Z", "type": "linear", "travel": { "min": -508.0, "max": 508.0 }, "stroke": 508.0, "safe_retract": 0.0, "parts": [
          { "id": "head", "name": "head", "type": "head",
            "spindle": { "max_speed": 12000.0, "power": 22.4, "rigid_tapping": true },
            "tool_station": { "coolants": [ { "name": "Flood", "mCode": "M8" } ] } }
        ] }
      ] }
    ] } },
  "controller": { "post": "Haas", "synced_configuration": { "parts": {
    "X": { "coordinate": 0, "max_normal_speed": 21158.0, "max_rapid_speed": 35560.0 },
    "Y": { "coordinate": 1, "max_normal_speed": 21158.0, "max_rapid_speed": 35560.0 },
    "Z": { "coordinate": 2, "max_normal_speed": 21158.0, "max_rapid_speed": 35560.0 }
  } } },
  "tooling": { "number_of_tools": 30, "spindle_mount": "CAT40", "default_holder": "CAT40 ER32" }
}
