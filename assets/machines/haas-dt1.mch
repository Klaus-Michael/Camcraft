{
  "general": { "model": "HAAS DT-1", "vendor": "Camcraft", "kind": "mill",
    "description": "Haas DT-1 drill/tap. Stroke: each linear slide is as long as its travel in the Haas Drill/Taps DT series flyer 39-20007B, page 2, DT-1, TRAVELS: X 20.0 in (508 mm), Y 16.0 in (406 mm), Z 15.5 in (394 mm), so a program may span no more than it in one set-up (#8057)." },
  "kinematics": { "default": {
    "units": { "length": "mm", "angle": "degrees" },
    "parts": [
      { "id": "base", "name": "table", "type": "table", "parts": [
        { "id": "ram", "name": "Y", "type": "linear", "travel": { "min": -406.0, "max": 406.0 }, "stroke": 406.0, "parts": [
          { "id": "sld", "name": "X", "type": "linear", "travel": { "min": -508.0, "max": 508.0 }, "stroke": 508.0 }
        ] },
        { "id": "col", "name": "Z", "type": "linear", "travel": { "min": -394.0, "max": 394.0 }, "stroke": 394.0, "safe_retract": 0.0, "parts": [
          { "id": "head", "name": "head", "type": "head",
            "spindle": { "max_speed": 10000.0, "power": 11.2, "rigid_tapping": true },
            "tool_station": { "coolants": [ { "name": "Flood", "mCode": "M8" } ] } }
        ] }
      ] }
    ] } },
  "controller": { "post": "Haas", "synced_configuration": { "parts": {
    "X": { "coordinate": 0, "max_normal_speed": 30480.0, "max_rapid_speed": 60960.0 },
    "Y": { "coordinate": 1, "max_normal_speed": 30480.0, "max_rapid_speed": 60960.0 },
    "Z": { "coordinate": 2, "max_normal_speed": 30480.0, "max_rapid_speed": 60960.0 }
  } } },
  "tooling": { "number_of_tools": 20, "spindle_mount": "BT30", "default_holder": "BT30 ER32" }
}
