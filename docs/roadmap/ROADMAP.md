<!-- Derived from docs/roadmap/roadmap.toml. Edit the TOML first. -->

# CamCraft roadmap

Work is done one area at a time. When an area is about 80% functional, the next area opens. Every issue has a place in an area. The file docs/roadmap/roadmap.toml is the source, and this file is derived from it. If they disagree, the TOML is correct.

## How an area opens and closes

> Core issues of an area are the issues listed in its milestones (not parked, not in close) that carry label P1, P2, P3 or P4 when the board runs; if an area has fewer than 10 such issues, every issue listed in its milestones is a core issue. An issue counts as done when it is closed on GitHub (completed or not planned). Area percent = done core issues / all core issues x 100, rounded down. An area is 80% functional when (1) area percent >= its target_percent, (2) no open issue with label P1 is listed in its milestones, and (3) a person has checked its exit_criteria and at most two of them fail; the check is recorded, one line per criterion with pass or fail, in the roadmap PR that moves the area to status later and the next area by order to status active. The board computes (1) and (2); (3) is the only manual step. A new core issue filed into an active area lowers the percent; that is intended.

The key `open_areas` sets how many areas are active at one time, and it is 1 today.

## Areas at a glance

| Order | Area | Status | Issues in milestones | Parked |
|---|---|---|---|---|
| 1 | Path kernel and 2D milling | active | 283 | 18 |
| 2 | Safe G-code for the common controls | next | 68 | 8 |
| 3 | Simulation and verify that tell the truth | later | 63 | 24 |
| 4 | Finish a job in the app: import, setup, workspace | later | 117 | 27 |
| 5 | 3D pocket and finish | later | 45 | 5 |
| 6 | Turning and mill-turn | later | 28 | 2 |
| 7 | Sheet cutting, nesting and EDM | later | 57 | 21 |
| 8 | Multi-axis and rotary | later | 58 | 13 |
| 9 | More machines and posts | later | 31 | 5 |
| 10 | MCP, scripting and AI | later | 27 | 5 |
| 11 | Release, CI and process | later | 77 | 19 |
| | **Total** | | **854** | **147** |

"Issues in milestones" counts every issue listed in an area's milestones, including the "In review" milestone.

## 1. Path kernel and 2D milling

Status: **active**. Target: 80%.

This area makes correct, gouge-free toolpaths for everyday 2D and 2.5D jobs, on one path kernel (Pathplanner V2, #4023). The jobs are Pocket, Contour, Face, Drill, Slot, Chamfer, Bore and Thread. The order changed on 2026-12-22. First, land the fixes that are in review. Then do the V2 steps 1 to 10: land the V2 work that is in review, wire V2 through the application, give 2D Contour, 2D Pocket, 2D Adaptive and 2D Offset each feature of today, move the other phase-1 kinds, then move each other family. The open 2D safety defects and the refusals of the old planners come after these steps. Each open P1 and P2 is still picked first. A V2 path stays behind DEBUGGING V2 PATHS, which is off by default. A V2 path is not posted until the maintainer switches its kind.

**Path kernel V2 order, all families.** The maintainer decided on 2026-12-22 that the V2 work of all families is in this area (record on #4023). Step 1: the V2 work in review. Step 2: application wiring. Step 3: the four kinds of #4895. Step 4: the other 2D phase-1 kinds. Step 5: 3D Pocket. Step 6: Drill, Probe, Center Punch and the sheet profiles. Step 7: turning. Step 8: 3D Finish and Deburr. Step 9: wire and sinker EDM. Step 10: multi-axis and rotary. Each step is one milestone below.

**Why here.** A machinist buys a CAM program for 2D pockets, contours and holes first. A gouge or a wrong plunge here hurts the most users. The path kernel (#4023, #4878 to #4881) blocks the 3D, lathe, multi-axis and sheet areas. It must land before any of those areas.

**Exit criteria**

- [ ] A 2D pocket with two islands and a helix entry generates, simulates with zero gouge findings and posts for Haas, Fanuc and LinuxCNC without a manual edit.
- [ ] A 2D contour with tabs and a stated start point generates, and the tabs stand at the stated height above Bottom Z.
- [ ] Drilling top-face holes on a model whose top is below the stock top posts the correct R plane and depth.
- [ ] Every pocket entry that has no room for a ramp or helix is refused or pre-drilled; no axial plunge into solid posts with only a note.
- [ ] The fig8 and lobe pockets with Inside, Outside and Auto start generate a complete path on the kernel with no crossing warnings.
- [ ] The path kernel side branch is merged to main behind the planner setting and the post-merge gate stays under its time limit.
- [ ] Each 2D operation (Offset, Face, Contour, Circular, Bore, Thread, Trace, Engrave, Chamfer, Drill) can be planned on the kernel behind the setting and the four controls of #4895 pass as law tests on the kernel.

### In review: land kernel and 2D fixes

Goal: Merge the fixes that already wait on side branches, safety first; their merge is cheap.

Issues: #4555, #4615, #4636, #4556, #4557, #4629, #4648, #4652, #4800, #4619, #4679, #4745, #4852, #5003, #5608, #5611, #5612, #5641, #5671, #5781, #5826, #4879, #4714, #4715, #5603, #1449, #3325, #3868, #3933, #4308, #4444, #4718, #4878, #3753, #4634, #4801, #4819, #4881, #5035

### Path kernel V2, step 1: land the V2 work that is in review

Goal: Merge the open V2 pull requests in the order of their stacks, each with its counted review: the guides and recipes of #4895 step c and the finish step (#7689, #7701, #7709, #7718); the kernel stage fixes; 2D Contour outside and conventional (#8051, #8176); then 2D Pocket (#7797) and 2D Adaptive (#7894) on V2 with their first feature slices (#7952, #7957). #5332 is closed without a merge; what is missing comes in small PRs.

Issues: #4895, #7613, #7378, #7646, #7656, #7753, #7783, #7941, #7990, #7944, #7775, #7786, #7798, #7796, #7793

### Path kernel V2, step 2: V2 wired through the application

Goal: A V2 path is handled correctly in each layer, for each kind that V2 plans now or later: one parity table for the features of each kind (#8186), the experimental mark in the status line and the operation list (#8179), no path of the other planner shown as current (#8181), planner choice and planner report on MCP, CLI and script (#8180), one file set for each operation (#4880), and the post-merge gate inside its time limit with the kernel tests (#4883, #4743). The post hold on app, script, CLI and MCP is on main already; #8193 adds one test for each route. #8193, #8194 and #8195 come from the comparison of side/path-kernel with main (#5332 does not merge).

Issues: #8186, #8179, #8193, #8181, #8180, #8194, #8195, #4880, #7710, #4883, #4743, #7382

### Path kernel V2, step 3: 2D Contour, 2D Pocket, 2D Adaptive and 2D Offset with each feature of today

Goal: Each feature that the old planner of these four kinds has works on V2 or is refused by name with an issue: first 2D Contour (#7778, #7780, #7782, #8182 to #8185, #7928, #7537), then 2D Pocket (#7790 to #7792, #7794, #7795, #7945, #7494, #7438), then 2D Adaptive (#7799 to #7802; the old-planner defects #7374 to #7376 close as fixed by the core, #7377 stays P1), then 2D Offset (#4884). The two-planner comparison test reads each feature. The three controls of #4895 pass as law tests. Then the maintainer has the readings to decide the switch of each kind.

Issues: #4023, #4886, #7778, #7780, #7782, #8182, #8183, #8184, #8185, #7928, #7537, #7790, #7791, #7792, #7794, #7795, #7945, #7494, #7438, #7799, #7800, #7801, #7802, #7377, #7374, #7375, #7376, #4884, #3750, #3752, #3754, #3756, #4574, #4610, #5356, #4558, #4241, #4260, #4236, #4760

### Path kernel V2, step 4: the other 2D phase-1 kinds

Goal: One kind at a time, in this order: Face, Circular, Bore, Thread, Trace, Engrave, 2D Chamfer, V-Carve, Slot, Trochoidal slot, Slot Undercut. Each kind: record the baseline (on main for each kind), add the recipe behind DEBUGGING V2 PATHS, add the kind to the two-planner comparison test, file one issue for each refused feature group. 3D Pocket (#4887) is step 5.

Issues: #4885, #4888, #4889, #4890, #4891, #4892, #4893, #4894, #4896, #4897, #4898

### Path kernel V2, step 5: 3D Pocket

Goal: 3D Pocket planned on the kernel behind DEBUGGING V2 PATHS, with the reach judge of the old side, each feature of today or a refusal by name, and the two-planner comparison test.

Issues: #4887

### Path kernel V2, step 6a: Drill, Probe and Center Punch

Goal: Point sites, cycle steps and cycle linking in the kernel, then axial Drill, Probe and Center Punch behind the planner choice. The baseline and the safety matrix (#4946) come first.

Issues: #4946, #4947, #4948, #4949, #4950, #8187

### Path kernel V2, step 6b: sheet profiles (plasma, waterjet, laser)

Goal: First the baseline and the safety matrix (#4907), then the kerf, containment, process-off travel and pierce stages (#4908 to #4911), then Plasma, Waterjet and Laser Profile behind the planner choice. #4914 (Laser Profile) waits for #4081 (the Laser Profile operation), which is in sheet-edm-m3.

Issues: #4907, #4908, #4909, #4910, #4911, #4912, #4913, #4914

### Path kernel V2, step 7: turning

Goal: First the lathe Z-X plan and the list of the 12 turning kinds on the switch (#4934), then the nose offset (#4938), then one kind at a time, in the order of the blocked-by links: Profile Finish, Profile Rough, Facing, Groove, Chamfer, Taper and Multi-Pass, Parting, Boring, Threading, Form, the start and exit picks, and the live-tooling cross Drill.

Issues: #4934, #4938, #4936, #4935, #4937, #4939, #4940, #4941, #4942, #4944, #4945, #4943, #4951

### Path kernel V2, step 8: 3D Finish and Deburr

Goal: First the baseline and the safety matrix (#4953), then the ball contact (#4954), then each guide stage with its recipes: Waterline, Parallel and its family, Pencil and Corner, Flow, Geodesic, then Deburr.

Issues: #4953, #4954, #4955, #4956, #4957, #4958, #4959, #4960, #4961, #4962, #4963, #4964, #4965, #4966, #4968, #4969, #4970, #4971, #4972

### Path kernel V2, step 9: wire and sinker EDM

Goal: First the checked motion contracts for EDM and multi-axis (#4915), then vertical and tapered Wire Contour, Sinker Burn and Sinker Side Burn, off by default.

Issues: #4915, #4916, #4917, #4918, #4919

### Path kernel V2, step 10: multi-axis and rotary

Goal: First the oriented links and tool sweeps (#4920), then 5-axis Contour, Parallel and Flow, Multi-Axis Contour, Swarf and Advanced Swarf, the rotary kinds with Rotary Guided (#8188), Multi-Axis Rough and Multi-Axis Deburr, off by default.

Issues: #4920, #4921, #4922, #4923, #4924, #4925, #4926, #4927, #4928, #4929, #4930, #4931, #4932, #8188

### 2D safety defects

Goal: No open 2D defect can post a gouge, a plunge into solid or a wrong depth.

Issues: #5640, #5730, #5784, #5821, #3323, #5619, #5613, #3926, #2032, #4559, #4570, #4272, #4300, #3292, #1929, #2269, #6233, #6234, #6382, #6780, #6853, #7840

### 2D jobs a user cannot finish

Goal: Legal 2D jobs that are refused today generate and post.

Issues: #5811, #4324, #2734, #5621, #2108, #3702, #2884, #2912, #987, #6869

### 2D quality and owed polish

Goal: Wrong-direction and wasteful paths fixed, owed review notes and tests closed.

Issues: #3237, #5605, #897, #5776, #5606, #2672, #2674, #3397, #4131, #5568, #3366, #2562, #3821, #3697, #2759, #1010, #1570, #1523, #2645, #3282, #4669, #2635, #2930, #4668, #2768, #4667, #2539, #2673, #4659, #2658, #2494, #1448, #3327, #3934, #2753, #3570, #3581, #3594, #3527, #3705, #3696, #3685, #3734, #3867, #4309, #4311, #3238, #1132, #2325, #3482, #2832, #4476, #4990, #5319, #5370, #5371, #3042, #3433, #3555, #4676, #2771, #5857, #5872, #6386, #7853, #7860, #7863, #7882

### Parked (area 1)

- later: #5, #47, #220, #1587, #2849, #3932, #3373, #3375, #3198, #4284
- needs-research: #1590, #1763, #5799
- wanted-not-needed: #3074, #3197, #3202, #3203, #4582

## 2. Safe G-code for the common controls

Status: **next**. Target: 80%.

The posts that ship today write correct, guarded G-code. They are Haas, Fanuc, Mazak, Doosan, Heidenhain, Siemens, LinuxCNC and the Tormach mill, Mach3 and Mach4. The app reads each posted program back. It checks the program against the toolpath. Machine limits are enforced: tool numbers, slide stroke and feed.

**Why here.** Correct toolpaths are worthless if the post writes a wrong cycle. The same holds for a tool change without a retract, or a move past the slide. The read-back check (#5761 to #5765) is the last line of defence for every later area. It comes right after the 2D core.

**Exit criteria**

- [ ] Every NC file saved from the app passes the post read-back check, or the save is refused with the failing line number.
- [ ] A tool number above the machine's limit, a move past a stated slide stroke and a feed above the machine rating are refused at post time for every shipped machine file.
- [ ] No shipped post changes tool without a Z retract (G49/G28 or equivalent) before the tool change.
- [ ] Haas, Fanuc, Mazak and Doosan rigid tapping and canned cycles after a probe post in the order the maker manual states.
- [ ] Heidenhain posts inch documents and writes no F0 or Q200=0.
- [ ] Opening a saved project and posting again gives byte-identical output.
- [ ] A fresh operation does not write M8 unless the user picked coolant.

### In review: post guards and Haas fixes

Goal: Merge the post and machine-limit fixes that wait on side branches.

Issues: #5767, #5774, #5800, #5614, #5762, #1979, #5172, #5595, #5841, #7820

### Post safety and read-back

Goal: Posted programs are checked against the toolpath and no shipped post writes an unsafe word.

Issues: #5594, #5763, #5764, #5765, #5761, #5749, #5817, #4372, #3364, #3321, #4225, #4095, #4344, #4531, #4661, #4350, #4663, #5674, #3491, #3463, #4675, #3063, #2603, #3095, #3498, #5852, #7821

### Legal jobs the common posts refuse

Goal: Ordinary words and cycles that the shipped posts refuse today are written.

Issues: #4291, #976, #2886, #4345, #4519, #5315, #5320, #5855

### Post quality and cleanup

Goal: Clean, stable output and the internal post cleanups.

Issues: #3124, #3454, #5790, #2520, #5367, #3565, #3530, #4313, #2725, #3291, #1978, #5801, #5215, #924, #2322, #2949, #4130, #5884, #6385, #7850, #7851, #7855, #7856

### Parked (area 2)

- later: #2070, #2071, #2072, #2073, #3372
- needs-research: #485
- wanted-not-needed: #5272
- tracking: #5620

## 3. Simulation and verify that tell the truth

Status: **later**. Target: 80%.

Stock simulation, the gouge gate, the shank and holder law and the fixture check must catch every real collision. They must also stop refusing safe programs. After that, external NC files can be played and checked.

**Why here.** A machinist trusts the green verify light. A missed rapid through stock, or a false refusal, breaks that trust. This area follows the posts because the read-back check feeds it. It must be right before 3D and multi-axis add harder cases.

**Exit criteria**

- [ ] A rapid through remaining raw stock is flagged in both app and external NC simulation.
- [ ] A shank or holder buried in stock above the flutes is flagged, and a leaning move that clears the part is not.
- [ ] The fixture check includes the spindle housing and the Cycle 32 deviation, and its verdict updates when a fixture moves.
- [ ] A drill after a Face, a tap into a gap under a lug and a G41/G42 program simulate without a false refusal.
- [ ] A freed slug or core is reported instead of a silent ok.
- [ ] An external G-code file from Haas or Fanuc can be loaded and played against the project stock.

### In review: verify safety fixes

Goal: Merge the shank, ramp, crossing and clearance fixes that wait on side branches.

Issues: #5448, #5698, #5447, #4698, #2902, #5455, #5747, #5769, #5616, #5741, #4327, #5623

### Missed collisions and gouges

Goal: Every open case where verify says ok on unsafe motion is closed.

Issues: #5770, #5773, #5775, #5449, #4855, #2153, #2846, #1565, #4124, #895, #3607, #3529, #5854, #5873

### False refusals

Goal: Safe programs that verify refuses today pass.

Issues: #5645, #5622, #5766, #5798, #5695, #5637, #4784, #4785, #5082, #5365, #1041, #3919, #4465, #5878

### Clearer verdicts and speed

Goal: Messages name the operation and cause; playback and slicing stop stalling.

Issues: #5690, #4812, #5760, #2193, #3593, #3600, #3722, #808, #5859, #6716, #7858, #7861

### External NC playback and machine models

Goal: Read external G-code, check it against the toolpath and play it on the machine model.

Issues: #2219, #2222, #2223, #2225, #2221, #2591, #4126, #2587, #2588, #2589, #2220

### Parked (area 3)

- later: #26, #586, #589, #637, #928, #896, #2622, #2630, #2631, #3534, #3370, #3371, #4125, #4127, #4128, #2227, #2228, #3013, #3014, #3017
- needs-research: #3239, #5406
- wanted-not-needed: #832, #986

## 4. Finish a job in the app: import, setup, workspace

Status: **later**. Target: 80%.

A user imports a STEP, DXF or native CAD model. The user sets up the machine and the stock. Then the user reaches Generate, Simulate and Post with no dead end. The revD workspace and the user guide describe what ships.

**Why here.** Once output is safe, the next loss is a user who cannot get a model in. Or a user who cannot find a command. This area comes before the breadth areas. 3D, turning and sheet work all start with the same import and setup screens.

**Exit criteria**

- [ ] Changing the machine mode tab warns and replaces the post and the unfit operations, never silently.
- [ ] Every ribbon command is reachable at 1024 px width.
- [ ] A valid Fusion STEP, a degree 8x7 B-spline STEP and a 3.7 MB rotor STEP import as solids within the import bound.
- [ ] A STEP with a units question imports after one answer, also when two files are dropped.
- [ ] A project saved after Generate reopens with current, not stale, operations.
- [ ] The browser build offers the same exports as the desktop.
- [ ] Every feature merged since v0.28.0 has a user guide page.

### In review: workspace and guide pieces

Goal: Merge the revD pieces, measure tool, i18n parts and guide pages that wait on side branches.

Issues: #5176, #5502, #5504, #5506, #5545, #5547, #5706, #5707, #5553, #4255, #4256, #1511, #7822

### Dead ends and unsafe UI

Goal: No UI path loses the post, the file or the command a user needs.

Issues: #5489, #2909, #2903, #5493, #3252, #3659, #5792, #4200, #1437, #4274, #5787, #5866, #6077, #5886, #6366, #6629, #6520, #6877, #6878, #6880, #6881, #6882, #6884, #6885, #6887, #6888, #6889, #6890, #6891, #6892, #6893, #6894, #6896, #6897, #6875, #7002, #7859, #7862, #7864

### Model import

Goal: STEP, DXF, SVG and native CAD files come in with clear refusals and one unit rule.

Issues: #1875, #1876, #4831, #1592, #2733, #2721, #2722, #2723, #5144, #5145, #5146, #5147, #5148, #5149, #5143, #5856, #5863, #6374

### revD workspace and theme

Goal: The redesigned workspace and theme tokens replace the old layout.

Issues: #4245, #655, #1122, #3393, #5501, #5507, #2514, #5508, #5525, #4577, #1677, #4209, #4485, #2039, #2067, #4479, #5574, #4566, #3025, #2500, #2501, #2507, #1998, #1323, #5548, #5860, #5861, #5862, #5867, #5933, #5889, #6387, #6365, #6367, #6369, #6370, #6371, #6372, #7814, #7815, #7817, #7841

### User guide current

Goal: The guide describes what ships and names no closed issue as open.

Issues: #5656, #4861, #5667, #3076, #6368

### Parked (area 4)

- later: #93, #661, #853, #4257, #1119, #1956, #1957, #2428, #3016, #4215, #4508, #4637, #4638, #4639, #4640, #4641, #4642, #5292, #4285
- needs-research: #1118, #3677, #4525
- wanted-not-needed: #3075, #5596

## 5. 3D pocket and finish

Status: **later**. Target: 80%.

3D Pocket (rings and Adaptive) and 3D Finish (waterline, parallel, scallop and the other kinds) rough and finish mould and part surfaces. They must do this without plunges, silent fallbacks or unreported rest stock. The path kernel work of this family is in area 1 since 2026-12-22.

**Why here.** 3D work is the first breadth step a mill shop needs after 2D. It depends on the kernel, the posts and verify being right. The path kernel work of this family is in area 1 since 2026-12-22.

**Exit criteria**

- [ ] A mould core roughs with 3D Pocket Adaptive in under 2 minutes and reports any fallback to rings.
- [ ] No 3D Pocket pass-end lift or first pass runs through stock, and verify catches it if it does.
- [ ] Rest slivers the tool could reach are cut or reported.
- [ ] A waterline finish with a refused ramp entry is refused, never plunged.
- [ ] 3D Finish with an area runs after drilling operations without running out of memory.
- [ ] A flat-bottom drill and a fillet finish with a flat end mill can be defined and used.

### In review: 3D fixes

Goal: Merge the 3D pocket and finish fixes that wait on side branches.

Issues: #5624, #5618, #1531, #3035, #5625, #5628, #3380, #5440, #5696, #5795, #5587

### 3D safety defects

Goal: No 3D pass plunges, lifts or reaches through stock or a vise.

Issues: #5680, #5681, #2472, #4967, #5771, #1850

### 3D jobs a user cannot finish

Goal: Valid 3D finish and pocket jobs that are refused today generate.

Issues: #5617, #5678, #5442, #1950, #3902, #1892

### 3D quality

Goal: Fewer extra levels and laps, logged fallbacks, faster finishing.

Issues: #5445, #5446, #3621, #3877, #1851, #6, #3624, #3634, #2467, #5591, #3511, #3512, #4671, #2743, #3760, #2371, #5837, #5864, #5865, #5875, #5907, #7854

### Parked (area 5)

- later: #27, #939, #2922, #1893, #3374

## 6. Turning and mill-turn

Status: **later**. Target: 80%.

Lathe jobs cover face, turn, groove, bore, thread and part-off. They post verified code for Tormach, LinuxCNC and Fanuc lathes. Part-in-spindle and sub-spindle setups can be programmed without hand edits. The path kernel work of this family is in area 1 since 2026-12-22.

**Why here.** Turning is the second machine family most shops own. It needs its own posts and tool models. It reuses the core. Its unverified G76 and collet checks are safety items. So it comes before the advanced areas.

**Exit criteria**

- [ ] A face, turn, drill and thread part on a Tormach 8L posts code that runs on PathPilot without a manual edit.
- [ ] Fanuc G76 threading passes match the stated thread depth and stop clear of the shoulder.
- [ ] The collet nose and gang tool blocks are checked for collisions in part-in-spindle setups.
- [ ] A part-in-spindle setup is made from the UI, not by editing the project file.
- [ ] A plain LinuxCNC lathe post exists and passes its air-cut test.
- [ ] Tapered threads and oil grooves can be cut.

### Turning safety

Goal: Lathe threading and part-in-spindle collisions are verified.

Issues: #1842, #3408, #3409

### Lathe jobs a user cannot post

Goal: Lathe posts and setups that users need exist and accept ordinary words.

Issues: #4599, #3643, #612, #3481, #4229, #5555, #3410, #4487, #5566, #3407, #33

### Lathe tools and quality

Goal: Insert shapes, thread data and lathe examples.

Issues: #4351, #892, #893, #5564, #5565, #1039, #1468, #3201, #5828, #2470, #2226, #3434, #1906, #6383

### Parked (area 6)

- later: #3200, #4740

## 7. Sheet cutting, nesting and EDM

Status: **later**. Target: 80%.

The area covers plasma, laser and waterjet profiles. It covers nesting of many parts on a sheet. It covers wire and sinker EDM posts. Those posts must accept the ordinary words of their controls.

**Why here.** Profile cutting and EDM serve a separate set of shops. The mill core must be right first. Its kernel sheet recipes (#4907 to #4914) are in area 1 since 2026-12-22.

**Exit criteria**

- [ ] A DXF plate with holes cuts on plasma, laser and waterjet with pierce data for each process.
- [ ] Rapids never cross freed parts on a nested sheet.
- [ ] Twenty DXF parts with quantities nest on sheets and post as one job.
- [ ] Waterjet profiles get a 2D verify before posting.
- [ ] Sodick and Charmilles wire posts accept condition ids C1/C2 and wire offsets above G59.
- [ ] Every EXAMPLE condition warning shows in the app, not only in a program comment.

### In review: sheet fixes

Goal: Merge the kerf and plasma chain fixes that wait on side branches.

Issues: #5450, #1870

### Sheet and EDM safety

Goal: Tip-up crashes, unverified waterjet cuts and unconfirmed control formats are closed.

Issues: #4591, #1885, #3596, #4672, #1872, #1500, #3281

### Profiles and EDM words a user needs

Goal: Laser profile, pierce data for each process and the wire control words.

Issues: #4081, #1521, #1447, #4357, #4358, #4662, #4355, #4356, #4354, #2130, #1809

### Many parts and nesting

Goal: Many parts in one job, nested on sheets with grain.

Issues: #4578, #2160, #2163, #2161, #2166, #2398, #4579, #4725, #4987

### Sheet quality

Goal: Lead rules, job reports and wire healing. The sheet recipes on the path kernel (#4907 to #4914) are in area pathkernel-2d since 2026-12-22.

Issues: #4590, #1884, #3047, #4589, #4595, #5052, #5053, #5054, #5107, #5318, #5060, #5102, #1905, #2873, #2695, #2696, #2692, #3842, #2703, #3179, #3183, #3218, #3613, #3983, #2871, #5858, #6384, #7811

### Parked (area 7)

- later: #2164, #2399, #2402, #2404, #2405, #2406, #2408, #2409, #2613, #2614, #2615, #2616, #2617, #4580, #4592, #4593, #4594, #5101, #5103, #2702, #3941

## 8. Multi-axis and rotary

Status: **later**. Target: 80%.

3+2 indexing, 4th-axis rotary strategies, 5-axis contour and swarf, and multi-axis deburr must generate, verify and post. They must work on the common trunnion and rotary machines. The path kernel work of this family is in area 1 since 2026-12-22.

**Why here.** Multi-axis is the advanced tier. It has fewer buyers and the hardest checks. It leans on every earlier area. Its open safety items are taken at once through the P1 exception. These are the kinematics mismatch, and the deburr that cuts 28 percent and says ok.

**Exit criteria**

- [ ] A 3+2 job on a Haas TR trunnion and on a non-RTCP AC trunnion posts and verifies.
- [ ] Multi-axis deburr on a closed loop cuts the whole loop or reports what it skipped.
- [ ] A 5-axis contour through a window cuts the window.
- [ ] Rotary Offset and Rotary Contour accept picked faces and a drum with a wrapped pocket.
- [ ] The same wrapped-catalog NC is byte-identical on two build hosts.
- [ ] Simulated rotary moves follow the posted path, not a long swing.

### In review: multi-axis fixes

Goal: Merge the rotary, trunnion and 5-axis fixes that wait on side branches.

Issues: #5643, #5584, #1973, #5330, #5313

### Multi-axis safety

Goal: Kinematics, travel and read-back checks hold for rotary and 5-axis output.

Issues: #1969, #5636, #5013, #4604, #4665, #904, #1986, #4653, #7372

### Multi-axis jobs a user cannot finish

Goal: Deburr, rotary and 3+2 jobs that are refused today generate and post.

Issues: #5602, #1984, #5777, #5312, #5823, #5810, #5635, #5638, #3568, #2851, #2852, #5794, #5793, #5797, #3330, #1052, #2772, #3649, #5325, #4597, #3591, #2224, #5435, #5436, #5437, #6076, #7522, #7839

### Multi-axis quality

Goal: Fewer air cuts, clearer notes, pinned tests.

Issues: #5009, #3658, #763, #5216, #5585, #5465, #5666, #2495, #3067, #3123, #3580, #3794, #4618, #6919, #7852, #7857

### Parked (area 8)

- later: #821, #1955, #1974, #2592, #2628, #2824, #2826, #3015, #3376, #5116, #5314, #5557
- wanted-not-needed: #5615

## 9. More machines and posts

Status: **later**. Target: 80%.

This area adds new posts and machine files. They cover controls that have none today. Examples are Okuma, Brother, Hurco, Fagor, ProtoTRAK, routers and hobby machines. It also adds air-cut test kits for shop checks.

**Why here.** Each new post widens the market but serves few users. The shipped posts must be safe first, which is area 2. A new post only makes sense on a toolpath and verify base that already holds.

**Exit criteria**

- [ ] Okuma OSP, Brother Speedio, Hurco WinMax and Fagor 8055 mill posts exist and pass an air-cut kit.
- [ ] UCCNC, WinCNC and Weihong NK105 router posts exist.
- [ ] Every new post has a machine file with tool limit and slide stroke stated.
- [ ] Each new post is listed with its support tier in the post picker.

### Posts for production controls

Goal: Okuma, Brother, Hurco, Haas pre-NGC, Fagor and ProtoTRAK users can post.

Issues: #1964, #1975, #1980, #2573, #4113, #4647, #5410, #5554, #5559, #5576, #7518

### Routers, hobby and sheet machines

Goal: Router and hobby controls and the missing sheet machines can post.

Issues: #3101, #1918, #1915, #3735, #4293, #4419, #5200, #4631, #1886, #3071

### Machine files, options and test kits

Goal: Machine variants, maker options and air-cut kits for shop checks.

Issues: #1967, #1982, #1985, #1972, #1983, #5556, #1916, #1971, #1981, #1987

### Parked (area 9)

- later: #2401
- needs-research: #5157
- wanted-not-needed: #5160, #5162, #5163

## 10. MCP, scripting and AI

Status: **later**. Target: 80%.

Every shipped command gets an MCP tool and a skill row. Scripts drive the open window. The in-app chat and the external MCP client become safe to switch on.

**Why here.** The agent surface follows what shipped (P5). It adds no value to a machinist until the core is right. The external MCP trust switch (#5179) has no caller yet. So it is safe to leave until this area.

**Exit criteria**

- [ ] Every command in the ribbon has an MCP tool and a row in the agent skill.
- [ ] An agent can import a native CAD file with units, set the post and pick the stock source.
- [ ] Scripts run against the open window and can add optional stops.
- [ ] External MCP servers run only after the user's approval, and the trust switches are enforced.

### In review: MCP tools

Goal: Merge the setup post and stock source tools.

Issues: #5409, #5772

### MCP parity with shipped commands

Goal: Agents can do what the UI does.

Issues: #1877, #1887, #3484, #3817, #5234, #5802, #5224, #5302, #3164, #6876, #6879, #6883, #6898, #7842

### Scripting

Goal: Scripts drive the open window; DXF-to-project skill.

Issues: #3850, #3199

### External MCP client and AI chat

Goal: External tool servers with enforced trust, and a useful in-app assistant.

Issues: #3812, #5179, #3816, #3813, #3783, #3789, #3784, #3785, #3803

### Parked (area 10)

- later: #2165
- needs-research: #3826, #4447
- wanted-not-needed: #1948, #4446

## 11. Release, CI and process

Status: **later**. Target: 80%.

Release packaging must install on every platform. Gates must be fast and must not flake. Cuts must take hours, not days. Process rules must match the skills.

**Why here.** This area serves the team, not the machinist. So it is last as a planned area. A red main or a broken release still jumps the queue. The triage rule takes it at once. It never waits for its turn.

**Exit criteria**

- [ ] Every file of a published release installs and starts, and the browser app at /app/ starts after each cut.
- [ ] The Windows quick gate is green at clippy -D warnings.
- [ ] The post-merge batch finishes under its time limit on the slowest runner.
- [ ] A cut from cut line to tag takes under 3 hours.
- [ ] No skill carries a copy of an AGENTS.md rule table.

### In review: cut speed and process fixes

Goal: Merge the cut-speed, merge-train and process fixes that wait on side branches.

Issues: #5153, #5344, #5346, #5720, #5648, #5279, #5368, #5420, #5480, #5844

### Red gates and broken releases

Goal: Release files and gates are green and honest.

Issues: #5832, #5833, #4730, #5727, #5655, #3601, #1690, #3163, #5836, #6084, #7765, #7749, #7812, #7813, #7823, #7824, #7825, #7866

### Build and test speed

Goal: Shorter quick, batch and release gates.

Issues: #2908, #3557, #3320, #3427, #3429, #5263, #3430, #3432, #3493, #900, #3191, #3190, #925, #929, #5868, #7764

### Cut and process rules

Goal: Cuts reuse gate results; the review and merge rules match the skills.

Issues: #5345, #5347, #5133, #3835, #3836, #3764, #3400, #5249, #5207, #5416, #5280, #5282, #5276, #5277, #5278, #1414, #3461, #4678, #5303, #5630, #5740, #5744, #5780, #3436, #3437, #4660, #5835, #5839, #5851, #6886, #6895, #7348, #6638

### Parked (area 11)

- later: #72, #2582, #2590, #2605, #3049, #3415, #3416, #3417, #3418, #3419, #3420, #4304, #4305, #4306, #4307, #5433
- needs-research: #2557
- pinned: #681

## Issues to close

| Issue | Duplicate or obsolete | Reason |
|---|---|---|
| #31 | Obsolete | A browser build ships today (#1437, #5832 track its gaps). |
| #2251 | Duplicate of #5153 | Cut time is tracked by the umbrella #5153 and merge trains #5720. |
| #2634 | Duplicate of #2635 | Same question (chamfer with no picks); #2635 carries the chosen answer. |
| #3269 | Obsolete | The cut workflow runs on a dedicated runner (#3254). The remaining label gap is #3400. |
| #3528 | Duplicate of #5370 | The asked tracking issues exist: #5370 (Slot) and #5371 (Chamfer). |
| #4670 | Duplicate of #2733 | Bundle of #1592 and #2733 with one wording fix; both stay open in workflow-ui m3. |
| #5203 | Duplicate of #5200 | Same Weihong NK105 request; #5200 covers post and machine file. |
| #5687 | Obsolete | The v0.30.0 cut list; the cut has happened. |

## Known limits

- **Accepted dependency inversions.** Some in-review or claimed child issues point at a parent that is still open. The fix exists for each child, so merging it first is correct. The cases are:
  - #3325 needs #1448.
  - #3753 needs #3752.
  - #4619 needs #4324.
  - #4879 and #4881 need #4023.
  - #5502, #5504 and #5506 need #4245.
  - #5313 needs #1986.
  - #5587 needs #2467.
  - #5762 and #5763 need #5761.
- **Parked reason `tracking`.** It marks a standing issue that is never done. Only #5620 has it.
- **Parked reason `pinned`.** It marks a standing issue that is never done. Only #681 has it.
- **P labels as a stand-in.** The 80% rule uses the P1 to P4 labels to pick core issues. The digest's S and U values are not on GitHub, so the labels stand in for them.
- **Parked issues do not count.** Parked issues do not count toward the 80% share.
