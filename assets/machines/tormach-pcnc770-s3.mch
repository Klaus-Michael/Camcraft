{
  "general": { "model": "Tormach PCNC 770 (Series 3)", "vendor": "Camcraft", "kind": "mill", "description": "Travel and stroke: X 14, Y 7.5, Z 13.25 in, from Tormach document 32426 Rev C1-1 (Using Tormach PCNC 770, page 9-2). Each slide is that long (stroke), so a program may span no more than it in one set-up." },
  "kinematics": { "default": {
    "units": { "length": "inch", "angle": "degrees" },
    "parts": [
      { "id": "base", "name": "table", "type": "table", "parts": [
        { "id": "ram", "name": "Y", "type": "linear", "travel": { "min": -7.5, "max": 7.5 }, "stroke": 7.5, "parts": [
          { "id": "sld", "name": "X", "type": "linear", "travel": { "min": -14.0, "max": 14.0 }, "stroke": 14.0 }
        ] },
        { "id": "col", "name": "Z", "type": "linear", "travel": { "min": -13.25, "max": 13.25 }, "stroke": 13.25, "safe_retract": 0.0, "parts": [
          { "id": "head", "name": "head", "type": "head",
            "spindle": { "min_speed": 175.0, "max_speed": 10200.0, "power": 0.75,
              "ranges": [{ "min_speed": 175.0, "max_speed": 3250.0 }, { "min_speed": 525.0, "max_speed": 10200.0 }],
              "rigid_tapping": false,
              "body_diameter": 3.375, "body_length": 2.6772, "body_nose_only": true,
              "body_source": "Tormach PCNC 770: nose diameter 3 3/8 in from 32426 Rev C1-1 Using Tormach PCNC 770, page 9-2; spindle face to the lower edge of the head 68 mm from drawing D40284, 770 Spindle Head Assembly (31758). The head above the nose (200 mm wide, drawing D40284) is not stated" },
            "tool_station": {
              "coolants": [
                { "name": "Flood", "mCode": "M8" },
                { "name": "Mist", "mCode": "M7" }
              ] } }
        ] }
      ] }
    ] } },
  "controller": { "synced_configuration": { "parts": {
    "X": { "coordinate": 0, "max_normal_speed": 135.0, "max_rapid_speed": 135.0 },
    "Y": { "coordinate": 1, "max_normal_speed": 135.0, "max_rapid_speed": 135.0 },
    "Z": { "coordinate": 2, "max_normal_speed": 100.0, "max_rapid_speed": 100.0 }
  } } },
  "tooling": { "spindle_mount": "TTS", "default_holder": "TTS ER20",
    "mount_source": "https://www.tormach.com/tormach_mills/ - PCNC and M machines have an R8 collet in the spindle and use TTS tool holders" }
}
