//! The MCP tool table (#128): name, description, JSON input schema and
//! the Rust handler, one row each - `tools/list` and `tools/call` read
//! the same rows, so a listed tool always runs and a running one is
//! always listed (the script host's VERBS law, at the MCP door).
//!
//! Provenance: our own tool surface over this repo's commands and the
//! script verbs; schemas are JSON Schema as the MCP spec carries them.

use super::{area, do_not_touch, edit, features, holders, job, pick, pockets, render, tool_delete, tool_edit};
use crate::script::{api, Env};

use serde_json::{json, Map, Value};

pub(super) mod generate;

pub(super) type Handler = fn(&mut Env, &Map<String, Value>) -> Result<Value, String>;

pub(super) struct Tool {
    pub(super) name: &'static str,
    pub(super) description: &'static str,
    pub(super) schema: fn() -> Value,
    pub(super) run: Handler,
}

const TOOLS: &[Tool] = &[
    Tool { name: "open_project", description: "Open a project file (.cc, or the old name .camproj), replacing the current document and clearing undo history. With read_only: true, save_project does not write over this file; give it a different path to write a copy, which also ends read-only.", schema: s_open_project, run: open_project },
    Tool { name: "save_project", description: "Save the document as a project file; a new project uses the .cc extension. Without a path, saves over the file last opened or saved. If that file on disk changed after this session opened or saved it, the save is refused by name; overwrite: true replaces the file. Refused for the file of a project open read-only: give a different path.", schema: s_save, run: save_project },
    Tool { name: "import_model", description: "Import a model (STL, STEP, OBJ, or a SolidCraft .sc/.solidcraft design) through the app's importers. The answer's source is the file the model is now linked to, with its SHA-256. A name already used by a model updates that model: changes then counts the faces, patches and chains it carried, added and lost, its operations go stale, and nothing is generated or posted by itself. A STEP model too large to import at full detail, or one whose file's edges lie off their surfaces, answers with reduced_fidelity: how closely its surfaces are approximated, in mm - gouge checks against it are stricter, and its operations are refused at the post when it is too coarse to check; import it again with a larger facet_budget, or export the file again with a tighter tolerance, to clear that. A STEP closed shell that meshes open imports incomplete: reduced_fidelity then says incomplete and names the hole, and every operation on the model is refused at the post. notes lists what the importer changed, e.g. a STEP face wound against its neighbours that was flipped, by name, or a closed STEP solid wound inward that was turned outward; for a STEP file it also states the length unit the model was read in. A STEP file that states no length unit is refused until units gives one. A STEP import also says modeled_threads, the count of the modeled internal threads that its scan found (list_threads names them), and threads_not_checked with the reason when the scan did not run to its end: a count of zero then does not mean no threads. Nothing is replaced. An update of a model with replaced threads brings its modeled threads back, and thread_callouts_removed counts the callouts that went.", schema: s_import, run: import_model },
    Tool { name: "get_job", description: "The whole document as JSON: setups (each with model_reference: a solid part, or the virtual reference of its placed DXF profiles), stock, work offsets, models (one imported at reduced fidelity carries reduced_fidelity), persistent model_groups, DXF profiles, tools, and operations with their parameters, status, warnings and blocking counts (status \"unsafe\" or \"needs_review\", never \"ok\", when its own warnings or review notes hold the post; one on a DXF profile says what it checks against). Each generated operation carries notes: the notes of its current path (for example refused ring entries or uncut flanks), as generate answers them; the key is absent when there is none. A current operation carries its estimate (est_s, est_cut_s, est_rapid_s, est_dwell_s, est_feed_mm, est_rapid_mm); program_time gives each operation of the program that posts with its cutting and rapid time, feed length and share, and the totals with the tool changes apart, and says what the estimate does not count. With summary, a short form for a small context window: no machine definition, and each operation lists only the fields changed from its defaults.", schema: super::compact::s_get_job, run: job::get_job },
    Tool { name: "get_selection", description: "Read currently selected entities, active setup, active operation, viewport pick mode (model, face, edge, vertex), and active geometry picks.", schema: s_empty, run: super::selection::get_selection },
    Tool { name: "list_operation_types", description: "Every operation kind with its parameter fields, JSON types and default values, and the tool kinds it accepts. kind or section lists only those kinds.", schema: super::compact::s_list_operation_types, run: job::list_operation_types },
    Tool { name: "list_tool_catalog", description: "The built-in tool catalog: names and definitions add_tool can copy into the document. The whole catalog is long: narrow it with \"kind\" (a definition's kind word, for example \"drill\"), \"min_diameter\" / \"max_diameter\" in mm and \"query\" (text in the name), and ask for \"compact\": true rows (name, kind, diameter, corner_r, flutes). The reply gives \"count\" of \"of\". An unknown kind is refused with the list of kinds.", schema: super::tool_catalog_tools::schema, run: super::tool_catalog_tools::list_tool_catalog },
    Tool { name: "list_holder_library", description: "The built-in holder library: the steep-taper (BT, CAT, SK, ISO30, SF32), HSK and TTS holders with ER collet, Weldon side-lock, keyless drill chuck or shrink-fit noses, and standalone ER11-ER40 chucks - names set_tool_holder takes, with their dimensions and the shanks they clamp.", schema: s_empty, run: holders::list_holder_library },
    Tool { name: "set_tool_holder", description: "Set a document tool's holder: from the holder library by name (optional gauge_len and projection, mm; the tool stores the reference to the entry, shown as holder.library, not a copy of its outline), from a drawn spun profile (points; a custom holder), or back to the holder cylinder (clear). One undo step; an unknown entry, a shank the holder cannot take or a bad profile is refused by name.", schema: holders::s_set_tool_holder, run: holders::set_tool_holder },
    Tool { name: "add_tool", description: "Add a tool to the document, from the catalog by name or from a full definition (the shape get_job shows). Assigns the lowest unused tool number in 1-99999 that the mounted machine does not reserve (a probe takes the machine's reserved probe pocket; a cutter on a reserved number or name is refused) and starts with the machine's default holder unless \"holder\" says otherwise; one undo removes the tool and its holder. A form mill (kind \"form_mill\") states \"form\": a \"preset\" (kind roundover, cove, ogee, v_groove or bead, with its numbers) or drawn \"points\" [z, r, arc] from the tip up, and \"pilot_len\" (the non-cutting bearing at the tip); the preset writes the points, and the outline sets diameter and flute_len. No operation cuts with a form mill yet.", schema: s_add_tool, run: edit::add_tool },
    Tool { name: "edit_tool", description: "Edit a document tool: \"patch\" is a partial tool definition (the shape add_tool's definition and get_job show, JSON merge patch - null removes an optional key). It runs the app's undoable ChangeTool, one undo step, so every gate applies (a retype that strands an operation, bad cutting_data rows, catalog values) and refuses by tool name. An unknown key is refused by name. Operations using the tool go stale. A form mill (kind \"form_mill\") states \"form\": a \"preset\" (kind roundover, cove, ogee, v_groove or bead, with its numbers) or drawn \"points\" [z, r, arc] from the tip up, and \"pilot_len\" (the non-cutting bearing at the tip); the preset writes the points, and the outline sets diameter and flute_len. No operation cuts with a form mill yet.", schema: s_edit_tool, run: tool_edit::edit_tool },
    Tool { name: "delete_tool", description: "Delete a document tool through the app's undoable DeleteTool, one undo step (undo restores it with its number, holder body and cutter). Refused by tool name, changing nothing: an unknown name, an entity that is not a tool, or a tool an operation still uses (give that operation another tool with set_tool first).", schema: s_name_only_tool, run: tool_delete::delete_tool },
    Tool { name: "export_tool_library", description: "Write the document's tools to a CamCraft library (.camtools), a Tormach PathPilot tool table (.csv), or a Hurco WinMax tool library (.TCM), detected from path or chosen with format. units (mm or inch) applies to controller tables and defaults to document units. Refuses a document with no tools, an unwriteable path, or a tool that cannot fit the target table. A Hurco file refuses a tool whose holder states no gauge length (a drawn profile, an imported body, a component stack): export such a tool to .camtools, which keeps its holder.", schema: super::tool_library_tools::s_library, run: super::tool_library_tools::export_tool_library },
    Tool { name: "import_tool_library", description: "Import a CamCraft library (.camtools/.json), Tormach PathPilot tool table (.csv), or Hurco WinMax tool library (.TCM) as one undo step. format (default auto) overrides detection; units (mm or inch) applies to controller tables and defaults to document units. mode add (default): skips an identical tool, renames a clashing name; update: updates matching names in place; replace: removes absent tools unless used. holders (default true) takes holders from .camtools files. Malformed rows and unsupported Hurco tool types refuse by name, as do tool-number clashes in controller tables; a .camtools tool-number clash renumbers the tool and the summary names the old and new number.", schema: super::tool_library_tools::s_import_library, run: super::tool_library_tools::import_tool_library },
    Tool { name: "set_stock", description: "Set the active setup's stock: a box, a cylinder, or a copy of a model, through the undoable SetStock. Optional axis (z, x or y) or angles_deg {yaw, pitch, roll} turns it; the simulation refuses a stock tilted off the axes, by name. A box or cylinder stays where the setup's stock already sits (for example after fit_stock; the origin when there is none or it is a copy of a model) unless origin [x, y, z] places it; fit_stock already sizes and places the stock, so it needs no set_stock after it.", schema: s_stock, run: super::stock_tools::set_stock },
    Tool { name: "add_operation", description: "Add an operation of a kind (see list_operation_types) with a tool, on the stock, a model or a placed DXF profile (2D milling, plasma, waterjet, laser and wire EDM kinds only; a kind that needs a solid model refuses a profile by name), seeded with the kind's defaults and an optional params patch. Not generated until generate runs.", schema: s_add_op, run: edit::add_operation },
    Tool { name: "edit_operation", description: "Patch an operation's parameters: the given fields replace the current ones (JSON merge patch over the kind's fields; null clears an optional field). One undo step.", schema: s_edit_op, run: edit::edit_operation },
    Tool { name: "detect_holes", description: "With name: fill a Drill, Bore or Thread operation's hole list from its source model's holes (optional min_diameter, max_diameter, hole_type filter); a Thread operation whose params say external: true gets the model's upright round bosses instead. A Bore operation leaves out holes wider than its tool's ring clears without a core (3 x tool diameter + 2 x stock to leave) and names each in `skipped`. A Bore operation takes a counterbore ring that opens at a hole's mouth as its own blind hole and names each in `counterbores`; a stepped hole whose ring does not open at its mouth is left out and named in `skipped`. A Drill operation on a mill stores no radial hole (a mill has no turret) and names each in `skipped`. A Drill operation keeps a hole wider than its Drill-kind drill (a pilot is valid) and names each in `undersize`; its toolpath then carries a `drill_undersize` warning per such hole that does not hold the post. With model: group axial holes by diameter and hole type (through, blind, counterbored, tapped), and with create add one Drill, Tap or Thread operation per group. One undo step. With model, the answer also names the modeled threads that the STEP import found. A hole on a thread axis has `modeled_thread` (with more than one thread, `modeled_threads`): label, state and cause. `threads` lists every thread with the holes that hold it. It only names: no hole leaves its group and nothing is replaced. `threads_checked` is complete, not_checked or not_applicable, and `threads_reason` says why when it is not complete. A model that is not checked is never no threads. A thread that replace_threads replaced says `replaced: true`: its hole is the tap-drill bore. When other facets landed since the scan, the zones may be wrong: `threads_checked` is then not_checked, with the reason, and no hole is named.", schema: super::hole_groups::s_detect_holes, run: super::hole_groups::detect_holes },
    Tool { name: "detect_pockets", description: "A model's recognised pockets and slots (closed or open pockets, straight slots with open, round or square ends): boundary, floor and top Z, depth, tightest inside corner, slot width and open sides. With create, adds the operation that machines one of them (a Pocket over its floor, or a Slot along its centreline). One undo step.", schema: pockets::s_detect_pockets, run: pockets::detect_pockets },
    Tool { name: "delete_operation", description: "Delete an operation and its cached toolpath.", schema: s_name, run: edit::delete_operation },
    Tool { name: "set_tool", description: "Assign a document tool to an operation (the tool must suit the operation's kind).", schema: s_set_tool, run: edit::set_tool },
    Tool { name: "list_features", description: "List pickable model, fixture or DXF features in world coordinates; open-chain Left/Right looks from drawn_start to drawn_end, flipped by Reverse; start/end stay canonical.", schema: pick::s_list_features, run: features::list_features },
    Tool { name: "get_operation_geometry", description: "What an operation machines: its source (stock, a model, a DXF profile, or picked features), per-chain overrides, its area controls, and what the picks resolve to.", schema: pick::s_op, run: pick::get_operation_geometry },
    Tool { name: "set_operation_geometry", description: "Set picks by list_features ids, with per-chain overrides; open Left/Right looks from drawn_start to drawn_end, flipped by Reverse. Undo restores the previous source.", schema: pick::s_set_geometry, run: pick::set_operation_geometry },
    Tool { name: "set_operation_area", description: "Replace an operation's area controls (containment, offset, outer_offset, corner, extension, extra include/exclude boundaries, open boundary). One undo step.", schema: area::s_set_area, run: area::set_operation_area },
    Tool { name: "get_operation_do_not_touch", description: "Read an operation's 'Do not touch' protected faces/edges and standoff clearance (mm).", schema: pick::s_op, run: do_not_touch::get_operation_do_not_touch },
    Tool { name: "set_operation_do_not_touch", description: "Set protected faces or edge chains (plus standoff clearance, mm) that 2D Contour, 2D Pocket, Trace, 2D Offset, 2D Adaptive, 3D Pocket, Face, 3D Finish, Engrave, Slot, 2D Chamfer, Rotary Parallel and Rotary Guided paths must stay clear of across flutes, shank, and holder. Refuses unsupported operation kinds, vertex picks, and overlap with the machining selection. One undo step.", schema: do_not_touch::s_set_do_not_touch, run: do_not_touch::set_operation_do_not_touch },
    Tool { name: "undo", description: "Undo the last document change.", schema: s_empty, run: edit::undo },
    Tool { name: "redo", description: "Redo the last undone change.", schema: s_empty, run: edit::redo },
    Tool { name: "generate", description: "Generate toolpaths: one named operation (always regenerated) or, with no name, every operation that is not current when reached in program order, including operations made stale by earlier generations in this call. Each row has its status, warning_count and blocking (the warnings that block the post); a current path whose own warnings or review notes hold the post has status \"unsafe\" (a blocking warning: a gouge, a fixture hit, a rapid into the part) or \"needs_review\" (review notes), never \"ok\". The program gate (model fidelity, the spindle and tool laws) is not in the status: verify judges it. With all: true (not with name), every operation of the program is regenerated in program order, current or not, and the whole call is one undo step. A refused operation does not stop the call: every later one is still generated, and the call answers with an error that names each refused operation, one per line, then the operations it generated. A row whose operation drills, bores or threads an axial hole that holds a modeled thread has `modeled_thread_notes`: the hole, the thread and a note. It changes no status, finding or blocking flag. A model with threads not checked says so in the same field. Only the axial holes of an operation are matched: a radial hole of a Drill operation gets no note, and no note there does not mean that it holds no thread.", schema: generate::schema, run: generate::generate },
    Tool { name: "verify", description: "Verify the job without posting: per-operation status and findings (op, move index, kind, message, whether it blocks the post) plus the program-level post gate. Each problem of the gate is also a finding with kind post_gate and no move, and gate_kind, the stable name of the gate clause that found it (gate.problem_kinds gives the same names in the order of gate.problems). A program gouge's post_gate finding lists in ops the operations whose moves reach the cut that it refuses (their labels), and gives that operation in op only when it is the one operation named; other post_gate findings have no ops. \"ok\" is true only when the post would write: every operation of the program fresh, the gate passed, and no operation's own warning blocking the post (those operations are listed under \"held_by\"; their status is \"unsafe\" or \"needs_review\", never \"ok\"). The post is the document's own, with its own file split; a different post that a call of post names is judged by that call only. A suppressed operation is not in the program: its status and warnings hold nothing, its row says \"suppressed\": true and it is listed under \"not_in_program\"; verify of a suppressed operation by name answers \"ok\": false. A row whose operation drills, bores or threads an axial hole that holds a modeled thread has `modeled_thread_notes`: the hole, the thread and a note. It changes no status, finding or blocking flag. A model with threads not checked says so in the same field. Only the axial holes of an operation are matched: a radial hole of a Drill operation gets no note, and no note there does not mean that it holds no thread.", schema: s_opt_name, run: job::verify },
    Tool { name: "post", description: "Post the program to an NC file through a post processor (a built-in name or a .cps path; default the document's own). Returns the written files, or refuses with the reasons and one clause on the target: nothing was written, and a file already at the path is unchanged. A refusal by the gate or by a warning keeps that text and also carries structured content: reason (the same text) and findings, in the shape of verify's findings (op, move, kind, message, blocks_post, and gate_kind for a gate problem; kind is null for a post script's own text). The answer of a written post has findings too: its warnings, which block nothing. between_setups chooses what the program does at a setup change (pause by default). The answer carries program_time (as get_job gives it) and fixture_clearance (minimum tool/holder distances to fixtures, warnings, and unchecked scopes).", schema: s_post, run: super::post_tools::post },
    Tool { name: "render_stock", description: "Render the program's simulated stock as a PNG (an image content block), painted by deviation class (clean, rest, gouge, unjudged), optionally with the toolpath over it; plus rest and gouge volume, the bounds of the stock and the rest, and `off_part`: the material where the model has no surface (outside the footprint or in a through opening), above the model's lowest point, with its volume and place; `clean` is false while it stands (`surface_clean` is the model-surface verdict alone). Generate first.", schema: render::schema, run: render::render_stock },
];

/// Every row: this table, then the setup furniture's (#181), then the
/// part placement (#716), ..., then operation names and order (#45), then the DXF profiles (#1862).
pub(super) fn all(headless: bool) -> impl Iterator<Item = &'static Tool> {
    // Three groups: one flat chain is deeper than the compiler's query limit (#7866).
    let first = TOOLS
        .iter()
        .chain(headless.then_some(&super::nc_sim_tools::TOOL))
        .chain(super::document_tools::TOOLS)
        .chain(super::setup_tools::TOOLS)
        .chain(super::setup_probe_tools::TOOLS)
        .chain(super::fixture_tools::TOOLS)
        .chain(super::fixture_clearance_tools::TOOLS)
        .chain(super::fixture_turn_tools::TOOLS)
        .chain(super::fixture_fixed_tools::TOOLS)
        .chain(super::fixture_profile_tools::TOOLS)
        .chain(super::align_tools::TOOLS)
        .chain(super::wcs_circle::TOOLS)
        .chain(super::coolant_tools::TOOLS)
        .chain(super::wcs_tools::TOOLS).chain(super::wcs_flip_tools::TOOLS)
        .chain(super::thread_tools::TOOLS)
        .chain(super::detect_threads::TOOLS).chain(super::replace_threads::TOOLS)
        .chain(super::model_tools::TOOLS)
        .chain(super::model_group_tools::all())
        .chain(super::model_group_transform_tools::TOOLS)
        .chain(super::model_align_tools::TOOLS)
        .chain(super::tilt_face_tools::TOOLS)
        .chain(super::model_link_tools::TOOLS)
        .chain(super::vouch_tools::TOOLS)
        .chain(super::vise_tools::TOOLS);
    let second = super::accessory_tools::TOOLS
        .iter()
        .chain(super::cutter_tools::TOOLS)
        .chain(super::indexable_mill_tools::TOOLS)
        .chain(super::cutting_tools::TOOLS)
        .chain(super::body_tools::TOOLS)
        .chain(super::plate_tools::TOOLS)
        .chain(super::modvise_tools::TOOLS)
        .chain(super::stack_tools::TOOLS)
        .chain(super::units_tools::TOOLS).chain(super::planner_tools::TOOLS)
        .chain(super::stock_fit_tools::TOOLS)
        .chain(super::box_pick::TOOLS)
        .chain(super::rotary_tools::TOOLS)
        .chain(super::trunnion_tools::TOOLS)
        .chain(super::thread_infeed_tools::TOOLS)
        .chain(super::workholding_tools::TOOLS)
        .chain(super::sheet_job_tools::TOOLS)
        .chain(super::sheet_report_tools::TOOLS).chain(super::sim_job_tools::TOOLS)
        .chain(super::setup_guide_tools::TOOLS)
        .chain(super::setup_sheet_pdf_tools::TOOLS)
        .chain(super::setup_stock_tools::TOOLS)
        .chain(super::part_in_spindle_tools::TOOLS)
        .chain(super::face_to_size_tools::TOOLS)
        .chain(super::order_tools::TOOLS)
        .chain(super::program_entry_tools::TOOLS)
        .chain(super::op_suppress_tools::TOOLS)
        .chain(super::pattern_tools::TOOLS)
        .chain(super::hole_pattern_tools::TOOLS)
        .chain(super::hole_pick_tools::all());
    let third = super::sinker_tools::TOOLS
        .iter()
        .chain(super::machine_tools::TOOLS)
        .chain(super::tool_number_tools::TOOLS)
        .chain(super::tool_duplicate::TOOLS)
        .chain(super::tool_rename::TOOLS)
        .chain(super::agie_inspection::TOOLS)
        .chain(super::probe_import_tools::TOOLS)
        .chain(super::post_tools::all())
        .chain(super::sketch_tools::TOOLS)
        .chain(super::sketch_recipe_tools::TOOLS)
        .chain(super::svg_tools::TOOLS)
        .chain(super::outline_text_tools::TOOLS)
        .chain(super::holder_dxf_tools::TOOLS)
        .chain(super::recipe_tools::TOOLS)
        .chain(super::component_tools::all())
        .chain(super::tips::TOOLS)
        .chain(super::nest_sheet_tools::TOOLS);
    first.chain(second).chain(third)
}

/// The `tools/list` rows (#4445: with the `outputSchema` of a fixed answer).
pub(super) fn list(headless: bool) -> Vec<Value> {
    all(headless).map(super::output_schemas::row).collect()
}

/// The script bridge can only use tools available to a script run.
pub(crate) fn call_from_script(env: &mut Env, name: &str, args: &Value) -> Result<Value, String> {
    call(env, name, args, false)
}

/// Run one tool by name. An unknown name is a refusal like any other.
pub(super) fn call(env: &mut Env, name: &str, args: &Value, headless: bool) -> Result<Value, String> {
    if !headless && name == super::nc_sim_tools::TOOL.name {
        return Err(super::nc_sim_tools::HEADLESS_ONLY.into());
    }
    let Some(tool) = all(headless).find(|t| t.name == name) else {
        let names: Vec<&str> = all(headless).map(|t| t.name).collect();
        return Err(format!("unknown tool '{name}' - tools: {}", names.join(", ")));
    };
    let empty = Map::new();
    let map = args.as_object().unwrap_or(&empty);
    // Typos are refused, never ignored: an argument the schema does not
    // name would otherwise read as "done as asked".
    let schema = (tool.schema)();
    let known = schema["properties"].as_object();
    for key in map.keys() {
        if known.is_none_or(|k| !k.contains_key(key)) {
            return Err(format!("{name}: unknown argument \"{key}\""));
        }
    }
    // #4783: the same law for the nested objects whose keys the schema lists.
    if let Some(why) = super::nested_keys::unlisted(&schema, args, "") {
        return Err(format!("{name}: {why}"));
    }
    (tool.run)(env, map).map_err(|e| format!("{name}: {e}"))
}

// ---- argument readers -------------------------------------------------

pub(super) fn req_str<'a>(a: &'a Map<String, Value>, key: &str) -> Result<&'a str, String> {
    match a.get(key) {
        Some(Value::String(s)) if !s.is_empty() => Ok(s),
        None | Some(Value::Null) => Err(format!("\"{key}\" is required")),
        Some(other) => Err(format!("\"{key}\" must be a non-empty string, got {other}")),
    }
}

pub(super) fn opt_str<'a>(a: &'a Map<String, Value>, key: &str) -> Result<Option<&'a str>, String> {
    match a.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s)),
        Some(other) => Err(format!("\"{key}\" must be a string, got {other}")),
    }
}

// ---- handlers that are a script verb, re-dressed ----------------------

fn open_project(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let path = req_str(a, "path")?;
    let read_only = super::compact::flag(a, "read_only")?;
    let mut out = api::v_load(env, vec![json!(path)])?;
    // #3609: `api::v_save` refuses a save over this file while read-only.
    env.doc_read_only = read_only;
    if read_only {
        out["read_only"] = json!(true);
    }
    Ok(out)
}

fn save_project(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let mut args = vec![opt_str(a, "path")?.map_or(Value::Null, |p| json!(p))];
    // #3608: `overwrite` rides to cam.save as its options object.
    if let Some(overwrite) = a.get("overwrite") {
        args.push(json!({ "overwrite": overwrite }));
    }
    api::v_save(env, args)
}

fn import_model(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let name = opt_str(a, "name")?.map_or(Value::Null, |n| json!(n));
    let budget = a.get("facet_budget").cloned().unwrap_or(Value::Null);
    let units = opt_str(a, "units")?.map_or(Value::Null, |u| json!(u));
    // #3915: an update answers with what moved (`changes`).
    let before = super::reimport_changes::before(env);
    let mut out = api::v_import(env, vec![json!(req_str(a, "path")?), name, budget, units])?;
    super::reimport_changes::add(env, &before, &mut out);
    Ok(out)
}

// ---- input schemas ----------------------------------------------------

pub(super) fn obj(props: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": props, "required": required, "additionalProperties": false })
}

fn s_empty() -> Value {
    obj(json!({}), &[])
}

fn s_open_project() -> Value {
    obj(json!({ "path": { "type": "string", "description": "File path." }, "read_only": { "type": "boolean", "description": "Open read-only: save_project does not write over this file (default false)." } }), &["path"])
}

fn s_save() -> Value {
    obj(
        json!({
            "path": { "type": "string", "description": "File path (optional)." },
            "overwrite": { "type": "boolean", "description": "Replace the file even if the file on disk changed after this session opened or saved it. Without this, that save is refused." }
        }),
        &[],
    )
}

fn s_import() -> Value {
    obj(
        json!({
            "path": { "type": "string", "description": "An .stl, .step/.stp, .obj or Solidcraft .sc/.solidcraft file (a Solidcraft design imports its cached final body)." },
            "name": { "type": "string", "description": "Model name; defaults to the file stem." },
            "facet_budget": { "type": "integer", "minimum": crate::geometry::import::step_budget::MIN, "maximum": crate::geometry::import::step_budget::CEILING, "description": "STEP facet budget: the most triangles a STEP model may be meshed into (default 30000000). Raise it to import a large model at full detail; STEP files only." },
            "units": { "type": "string", "enum": ["mm", "in"], "description": "The length unit of a STEP file that states none. Such a file is refused without it: the model is never read in a guessed unit. A file that states its own unit keeps it, and notes says so. STEP files only." }
        }),
        &["path"],
    )
}

fn s_name() -> Value {
    obj(json!({ "name": { "type": "string", "description": "Operation name (key or label)." } }), &["name"])
}

fn s_opt_name() -> Value {
    obj(json!({ "name": { "type": "string", "description": "Operation name; omit for all." } }), &[])
}

fn s_add_tool() -> Value {
    obj(
        json!({
            "name": { "type": "string", "description": "Tool name in the document; defaults to the catalog name." },
            "catalog": { "type": "string", "description": "A list_tool_catalog name to copy." },
            "definition": { "type": "object", "description": "A full tool definition (get_job's tool shape). Optional catalog keys part_number, vendor, coating, helix_deg (0-90), max_ramp_deg (above 0, at most 90: the maker's maximum ramp angle, which verify's advisory ramp law reads) and notes ride it; unusable ones refuse the add by tool name. Optional cutting_data: [{material, rpm, feed, stepdown?, stepover?}] per workpiece material word (aluminium_6061, mild_steel, stainless_304, grey_cast_iron, brass, plastics_pom, softwood, hardwood, mdf, plywood, acrylic, hdpe, copper) or unknown (the tool's default row; added from its own rpm/feed when absent), feed mm/min, stepdown/stepover mm; a material twice, a non-positive rpm/feed/step or a stepover wider than the cutter refuses the add by tool name. The tool runs its row for the document material (else its unknown row); add_operation seeds a milling op's feed from a row naming the material in force (the active setup stock's, else the document's) and its stepdown/stepover from that row, each missing one from the unknown row. Optional manual_load: true marks a tool the operator loads by hand (a wired touch probe): the posts write a load stop before its first operation and an unload stop after its last instead of a tool change, a post that cannot refuses by name, and the changer-capacity check does not count it. Optional max_chip_load (mm per tooth, finite and over 0, else the add refuses by name): the tool maker's stated maximum chip load; the tool library's held feed edits refuse a chip load over it." },
            "holder": { "type": "string", "description": "A built-in library holder for it (\"BT30 ER20\", or a taper's Weldon or shrink-fit pick \"BT40 Weldon\", \"BT40 Shrink\": the bore for the tool's shank), or \"none\" for no holder body. Omitted: the active setup's machine's default holder (tooling.default_holder), when it states one and the holder takes the tool. The reply names the holder it landed with (holder, holder_from) or why the default was left off (note). A speed outside the mounted machine's spindle range comes back as warning: the machine check will hold the post until edit_tool or apply_cutting_data sets a speed in range." }
        }),
        &[],
    )
}

fn s_name_only_tool() -> Value {
    obj(json!({ "name": { "type": "string", "description": "The document tool's name (get_job's tools[].name)." } }), &["name"])
}

fn s_edit_tool() -> Value {
    obj(
        json!({
            "name": { "type": "string", "description": "The document tool's name (get_job's tools[].name)." },
            "patch": { "type": "object", "description": "Fields of the tool definition to change (geometry, kind, rpm, feed, flutes, part_number, vendor, coating, helix_deg, max_ramp_deg, notes, cutting_data, manual_load, max_chip_load (null clears it), ...). Number, body and cutter are not editable here." }
        }),
        &["name", "patch"],
    )
}

fn s_stock() -> Value {
    obj(
        json!({
            "box": { "type": "object", "description": "{dx, dy, dz} in mm; centered in XY, z from 0 to dz.",
                "properties": { "dx": {"type": "number"}, "dy": {"type": "number"}, "dz": {"type": "number"} },
                "required": ["dx", "dy", "dz"] },
            "cylinder": { "type": "object", "description": "{diameter, height} in mm.",
                "properties": { "diameter": {"type": "number"}, "height": {"type": "number"} },
                "required": ["diameter", "height"] },
            "from_model": { "type": "string", "description": "A model name whose mesh becomes the stock." },
            "origin": { "type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3,
                "description": "[x, y, z] mm: where the stock's bottom-centre sits in the setup frame (box or cylinder). Default: where the setup's stock already sits, or the origin." },
            "axis": { "type": "string", "enum": ["z", "x", "y"],
                "description": "The direction of the cylinder axis or the box height (default z). x and y lay the stock on its side." },
            "angles_deg": { "type": "object", "description": "A custom turn in degrees instead of axis: {yaw, pitch, roll}, each 0 when absent.",
                "properties": { "yaw": {"type": "number"}, "pitch": {"type": "number"}, "roll": {"type": "number"} } }
        }),
        &[],
    )
}

fn s_add_op() -> Value {
    obj(
        json!({
            "kind": { "type": "string", "description": "Operation kind: label or key from list_operation_types." },
            "tool": { "type": "string", "description": "A document tool name (add_tool first). Required, except for a kind that mounts no tool (list_operation_types says \"mounts_tool\": false): omit it there; naming one is refused." },
            "name": { "type": "string", "description": "Operation name; defaults to the kind's label plus a number." },
            "source": { "type": "string", "description": "\"stock\", a model name, or a placed DXF profile's name. Omitted: the stock, except a turning kind in a document with one part takes that part." },
            "params": { "type": "object", "description": "Fields to change from the kind's defaults, plus optional spindle_rpm (positive number or null) to override the tool's spindle speed. For Drill, top_z is the cycle R plane (where the rapid stops and feed starts, not the hole mouth); it defaults to 2 mm above model top." },
            "after": { "type": "string", "enum": ["none", "optional-stop", "program-stop", "go-home"], "description": "Optional post-operation stop or home action." }
        }),
        &["kind"],
    )
}

fn s_edit_op() -> Value {
    // #3324 / #3339: the start / exit picks, named, with the kinds that take them.
    let ring: Vec<&str> = crate::operation::KindInfo::ALL.iter().filter(|k| k.pick() == crate::operation::PickCapability::Ring).map(|k| k.label).collect();
    // #3331: the turning kinds whose pick is a point of the lathe (Z, X) plane.
    let lathe: Vec<&str> = crate::operation::KindInfo::ALL.iter().filter(|k| k.pick() == crate::operation::PickCapability::Meridian).map(|k| k.label).collect();
    // #3330: the raster kinds, whose pick is a corner of the raster.
    // #3329: the 3D Finish says its limits beside its name.
    let raster: Vec<&str> = crate::operation::KindInfo::ALL.iter().filter(|k| k.pick() == crate::operation::PickCapability::Raster).map(|k| if k.ty == crate::operation::OpType::Finish3D { "3D Finish (the Parallel pattern only; an exit point is refused when the waterline rings cut after the raster, and a pick is refused when the area controls clip its corner)" } else { k.label }).collect();
    // #3329: the chain kinds, whose pick chooses the edge chain cut first and last.
    // #3325: Trace and Engrave say their limits beside their names.
    let chain: Vec<&str> = crate::operation::KindInfo::ALL.iter().filter(|k| k.pick() == crate::operation::PickCapability::Chain).map(|k| match k.ty {
        crate::operation::OpType::Trace => "Trace (its chains are closed loops, read in X and Y; a start and an exit on one loop are refused unless they meet it at one place; refused on a sketch pick and on a tilt; with an edge follow record, no pick is taken. #6509: edge { radial, depth, side, keep? } rides the picked model edges in 3D (mm): the tool axis stands radial from the edge to the side (on, left or right of an open chain, outside or inside of a closed loop) and the tip rides depth under the edge height; keep [[x, y], [x, y]] cuts one picked edge only from the first point to the second; null clears it. The part is judged with no mark allowance)",
        crate::operation::OpType::Engrave => "Engrave (its chains are closed loops, read in X and Y; a start and an exit on one loop are refused unless they meet it at one place; refused on a sketch pick, on a tilt, and with 'Do not touch')",
        crate::operation::OpType::Chamfer2D => "2D Chamfer (closed model boundaries only, in X and Y, upright and at zero tip offset; a start and an exit on one loop must meet it at one place)",
        _ => k.label,
    }).collect();
    let params = format!("Fields to change (see get_job for the current ones). Start / exit picks: picks {{ start: [[x, y, z?], ...], exit: [...] }} in model mm, null or {{}} clears (2D Contour also takes picks.tabs: [[x, y], ...], one stated tab position each, with tab_count equal to their number, #7882); taken by {} (Wire Contour: start is the threading point; exit ends an open run at its nearest end, or leaves a closed profile there; Face: the start is the corner of the first raster row, the exit is the side where the last row ends, refused when the row count cannot reach it; Sinker Burn: the angles round the burn position at which its orbit starts and ends; Sinker Side Burn: the end of its side move, the burn position or the wall end, at which the move starts and ends; Drill, Bore and Thread: a point on a hole of the list makes it the first or the last hole) and by {} (a point in the lathe (Z, X) plane: z is required); and by {} (a raster corner: the cut starts at the end of the first or the last pass nearest the start pick, and the exit pick chooses where the last pass ends); and by {} (an edge chain: the chain nearest the start pick is cut first from its end nearest it, a closed chain from its point nearest it; the chain nearest the exit pick is cut last to its end nearest it; a pick with z is measured in 3D). Each kind's start_exit in list_operation_types says if it takes a pick.", ring.join(", "), lathe.join(", "), raster.join(", "), chain.join(", "));
    // #3329: the region kinds, whose start is the descent place of each level.
    let region: Vec<&str> = crate::operation::KindInfo::ALL.iter().filter(|k| k.pick() == crate::operation::PickCapability::Region).map(|k| k.label).collect();
    let params = format!("{params} Region picks, taken by {}: each level's first pass starts at its point nearest the start pick (a ring is re-seated there) and the descent rides the entry rule; the last pass ends at its point nearest the exit pick; the X and Y are read. 3D Pocket: a zigzag row chain starts at its nearer end; refused under Adaptive and with Rest roughing. 2D Offset: the first ring is the one that Pass starts at gives; a pick farther than 1.5 tool diameters from its ring or from the entry is refused; refused on a tilt. Circular (flat): a pick is a ray from the circle's centre, the X and Y are read; the first ring starts on the start ray and the last ring cuts a full turn, then runs on to the exit ray; a pick at the centre, outside the circle, or on a vault Circular is refused; refused on a tilt.", region.join(", "));
    // #3327: the 2D Adaptive takes a start point only.
    let params = format!(
        "{params} 2D Adaptive: picks.start places the entry of the first pass - the helix or the dive, on the Spiral method with the Helix or Plunge entry and Pass starts at Auto - at that model X and Y; a point outside the area the tool centre can reach (or inside a Do not touch keep-out), a helix that does not fit about it, or a plan that cannot grow from it is refused by name, never moved; an exit point is refused (next slice of #3327)."
    );
    let params = format!(
        "{params} Trochoidal Slot picks select the nearest authored end in model X and Y. The start chooses the bore and the exit chooses the opposite cap. An exit pick alone puts the bore at the other end. For Drill, top_z is the cycle R plane (where the rapid stops and feed starts, not the hole mouth); it defaults to 2 mm above model top. spindle_rpm (positive number, or null to clear) overrides the tool's spindle speed for this operation."
    );
    obj(
        json!({
            "name": { "type": "string", "description": "Operation name (key or label)." },
            "params": { "type": "object", "description": params },
            "after": { "type": "string", "enum": ["none", "optional-stop", "program-stop", "go-home"], "description": "Optional post-operation stop or home action." }
        }),
        &["name"],
    )
}

fn s_set_tool() -> Value {
    obj(
        json!({
            "operation": { "type": "string", "description": "Operation name (key or label)." },
            "tool": { "type": "string", "description": "A document tool name." }
        }),
        &["operation", "tool"],
    )
}

fn s_post() -> Value {
    // #2374: every registry post, so an agent learns each name from the list.
    let names: Vec<&str> = crate::posting::BUILTINS.iter().map(|(n, _)| *n).collect();
    let post_doc = format!("A built-in post name ({}) or a .cps path.", names.join(", "));
    obj(
        json!({
            "output": { "type": "string", "description": "The .nc file to write." },
            "post": { "type": "string", "description": post_doc },
            "between_setups": {
                "type": "string",
                "enum": ["pause", "optional-stop", "continue", "file-per-setup"],
                "description": "What the program does where it changes setup (the part re-clamped): pause (M0, the default), optional-stop (M1), continue (run straight on), or file-per-setup (one NC file per setup). Set before posting as its own undo step; omitted keeps the document's choice."
            }
        }),
        &["output"],
    )
}
