{
  "general": { "model": "Brother HS-70A", "vendor": "Brother", "kind": "wire_edm",
    "description": "Brother HS-70A wire EDM (#7518). Axes X, Y, Z, U and V, from the HS-70A Safety and Operation Manual (2004, page 40); the B axis is an option. No travel is stated: none of the three Brother manuals that CamCraft used (HS-70A operation, HS-50A maintenance, HS-300 user's guide) gives the strokes, and the control stops on its own stroke limits. Open the Machine editor and enter the X/Y/U/V travels from your machine's specification plate or sheet. No taper limit and no guide height are stated, and the Brother HS post refuses a taper (the taper code is not confirmed). Automatic wire threading is an option of the machine (page 45, for wire of 0.2 mm or more); this file states none, and the post stops (M00) for the operator to thread and cut the wire. EXAMPLE STARTER SET: the conditions 1 and 2 are examples so that a first Wire Contour generates and posts - they are not Brother figures; replace the gap and the wire diameter with the values of the condition that you load at the control. Its post is Brother HS Wire EDM; the post output is not verified on a control - read docs/user-guide/brother-hs70a-first-test.md before the first cut." },
  "kinematics": { "default": {
    "units": { "length": "mm", "angle": "degrees" },
    "parts": [
      { "id": "base", "name": "table", "type": "table", "parts": [
        { "id": "x", "name": "X", "type": "linear", "parts": [
          { "id": "y", "name": "Y", "type": "linear" }
        ] },
        { "id": "u", "name": "U", "type": "linear", "parts": [
          { "id": "v", "name": "V", "type": "linear" }
        ] },
        { "id": "head", "name": "guides", "type": "head" }
      ] }
    ] } },
  "controller": { "post": "Brother HS Wire EDM" },
  "edm": {
    "awt": false,
    "conditions": [
      { "id": "1", "name": "First cut (example)", "role": "rough", "gap": 0.04, "wire_diameter": 0.25,
        "notes": "EXAMPLE - not a Brother figure; replace with the condition that you load at the control" },
      { "id": "2", "name": "Second cut (example)", "role": "skim", "gap": 0.02, "wire_diameter": 0.25,
        "notes": "EXAMPLE - not a Brother figure; replace with the condition that you load at the control" }
    ]
  }
}
