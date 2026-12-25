{
  "general": { "model": "Tormach PCNC 1100 (Series II)", "vendor": "Camcraft", "kind": "mill", "description": "Travel and stroke: X 18, Y 9.5, Z 16.25 in, from Tormach document 31138 Rev B1-4 (Using Tormach PCNC 1100 Series II, page 9-2) and the current Tormach PCNC 1100 technical specifications page. The manual prints Z 16.5 in and the page prints Z 16.25 in: the smaller is kept, so no span longer than the slide can post. Each slide is that long (stroke), so a program may span no more than it in one set-up." },
  "kinematics": { "default": {
    "units": { "length": "inch", "angle": "degrees" },
    "parts": [
      { "id": "base", "name": "table", "type": "table", "parts": [
        { "id": "ram", "name": "Y", "type": "linear", "travel": { "min": -9.5, "max": 9.5 }, "stroke": 9.5, "parts": [
          { "id": "sld", "name": "X", "type": "linear", "travel": { "min": -18.0, "max": 18.0 }, "stroke": 18.0 }
        ] },
        { "id": "col", "name": "Z", "type": "linear", "travel": { "min": -16.25, "max": 16.25 }, "stroke": 16.25, "safe_retract": 0.0, "parts": [
          { "id": "head", "name": "head", "type": "head",
            "spindle": { "min_speed": 100.0, "max_speed": 5140.0, "power": 1.12,
              "ranges": [{ "min_speed": 100.0, "max_speed": 2000.0 }, { "min_speed": 250.0, "max_speed": 5140.0 }],
              "rigid_tapping": false,
              "body_diameter": 3.375, "body_length": 1.2598, "body_nose_only": true,
              "body_source": "Tormach PCNC 1100: nose diameter 3 3/8 in from 31138 Rev B1-4 Using Tormach PCNC 1100 Series II, page 9-2; spindle face to the lower edge of the head at the column side 32 mm from drawing D40283 Rev A, 1100 Spindle Head Assembly (31757). The head above the nose (250 mm wide, drawing D40283) is not stated" },
            "tool_station": {
              "coolants": [
                { "name": "Flood", "mCode": "M8" },
                { "name": "Mist", "mCode": "M7" }
              ] } }
        ] }
      ] }
    ] } },
  "controller": { "synced_configuration": { "parts": {
    "X": { "coordinate": 0, "max_normal_speed": 90.0, "max_rapid_speed": 90.0 },
    "Y": { "coordinate": 1, "max_normal_speed": 90.0, "max_rapid_speed": 90.0 },
    "Z": { "coordinate": 2, "max_normal_speed": 65.0, "max_rapid_speed": 65.0 }
  } } },
  "tooling": { "spindle_mount": "TTS", "default_holder": "TTS ER20",
    "mount_source": "https://www.tormach.com/tormach_mills/ - PCNC and M machines have an R8 collet in the spindle and use TTS tool holders" }
}
