//! #3645: the user tool component library - the `camcraft-components/1`
//! file format, the built-in read-only components (the holder library
//! and the starter tool catalog), and the sync status of a document
//! component against the library. The file and its folder are in
//! [`store`]; the undoable pull into a document is
//! `crate::commands::SyncDocumentComponent`.
//!
//! The laws here:
//! - **All or nothing.** A library file is read whole: a bad envelope,
//!   a refused row (named by its id), an id twice, a library link on a
//!   row, or an id in the built-in space refuses the whole file.
//! - **Built-ins are read-only.** Their ids start with [`BUILTIN_PREFIX`];
//!   a user file can not hold such an id, so a save never shadows one.
//! - **A link is never applied silently.** [`sync_status`] compares a
//!   document row with its library copy by content hash and says so; only
//!   the explicit sync command changes the document.
//!
//! Provenance: our own format over our own project DTOs
//! (`project::component_wire`); no vendor library format consulted.

pub mod store;

use serde_json::{Value, json};

use camcraft_tools::component::{ComponentKind, CuttingItem, ToolComponent, ADAPTIVE_PORT};
use camcraft_tools::component_geometry::ComponentGeometry;
use camcraft_tools::connection_code::ConnectionCode;
use camcraft_tools::holder_library::{self, Clamp};
use camcraft_tools::milling_cutter::MillingBody;

use crate::commands::tool_assembly::row_refusal;
use crate::project::{component_from_dto, component_to_dto, content_hash_with_facts, ComponentDto};
use crate::schema::{DocumentComponent, InsertRunning};

/// The envelope's `format` tag.
pub const FORMAT: &str = "camcraft-components";
/// The envelope version this build reads and writes.
pub const VERSION: u64 = 1;
/// The id space of the built-in components.
pub const BUILTIN_PREFIX: &str = "builtin:";

/// One component of a library.
#[derive(Clone, Debug, PartialEq)]
pub struct LibraryComponent {
    pub component: ToolComponent,
    pub geometry: ComponentGeometry,
    pub milling: Option<MillingBody>,
    pub running: Option<InsertRunning>,
}

impl LibraryComponent {
    /// A library entry without cutter facts or insert running data.
    #[must_use]
    pub fn new(component: ToolComponent, geometry: ComponentGeometry) -> Self {
        Self { component, geometry, milling: None, running: None }
    }

    /// The content hash a document link records.
    #[must_use]
    pub fn content_hash(&self) -> String {
        content_hash_with_facts(&self.component, &self.geometry, self.milling.as_ref(), self.running.as_ref())
    }

    /// The library copy of a document row (its library link dropped).
    /// Refused by name: an invalid row, a mesh record or a lathe body.
    pub fn from_row(row: DocumentComponent) -> Result<Self, String> {
        if row.mesh.is_some() {
            return Err(format!(
                "tool component '{}' holds a mesh record, which the component library does not hold",
                row.component.id()
            ));
        }
        if row.lathe_body.is_some() {
            return Err(format!(
                "tool component '{}' holds a lathe body, which the component library does not hold",
                row.component.id()
            ));
        }
        if let Some(why) = row_refusal(&row) {
            return Err(why);
        }
        Ok(Self { component: row.component, geometry: row.geometry, milling: row.milling, running: row.running })
    }

    /// The library copy as a document row without a library link.
    #[must_use]
    pub fn into_row(self) -> DocumentComponent {
        DocumentComponent {
            milling: self.milling,
            running: self.running,
            ..DocumentComponent::new(self.component, self.geometry)
        }
    }

    /// Is this a built-in, read-only component?
    #[must_use]
    pub fn is_builtin(&self) -> bool {
        is_builtin_id(self.component.id())
    }
}

/// Is `id` in the built-in id space?
#[must_use]
pub fn is_builtin_id(id: &str) -> bool {
    id.trim().starts_with(BUILTIN_PREFIX)
}

/// Read a library file's text, whole (see the module laws).
pub fn parse(text: &str) -> Result<Vec<LibraryComponent>, String> {
    let root: Value = serde_json::from_str(text).map_err(|e| format!("not a component library (bad JSON: {e})"))?;
    let Value::Object(o) = &root else {
        return Err("not a component library: expected an object".into());
    };
    match o.get("format").and_then(Value::as_str) {
        Some(FORMAT) => {}
        Some(other) => return Err(format!("not a component library: format is '{other}', not '{FORMAT}'")),
        None => return Err(format!("not a component library: no \"format\": \"{FORMAT}\"")),
    }
    match o.get("version").and_then(Value::as_u64) {
        Some(VERSION) => {}
        Some(v) => return Err(format!("component library version {v} is not supported (this build reads {VERSION})")),
        None => return Err("not a component library: no \"version\"".into()),
    }
    match o.get("units").and_then(Value::as_str) {
        Some("mm") => {}
        Some(u) => return Err(format!("component library units '{u}' are not supported (lengths are mm)")),
        None => return Err("not a component library: no \"units\": \"mm\"".into()),
    }
    let rows = o.get("components").and_then(Value::as_array).ok_or("not a component library: no \"components\" array")?;
    let mut out: Vec<LibraryComponent> = Vec::with_capacity(rows.len());
    for (i, raw) in rows.iter().enumerate() {
        let n = i.saturating_add(1);
        let label = raw.get("id").and_then(Value::as_str).map_or_else(|| format!("#{n}"), |s| format!("'{}'", s.trim()));
        let dto: ComponentDto =
            serde_json::from_value(raw.clone()).map_err(|e| format!("tool component {label} is malformed: {e}"))?;
        if dto.library_ref.is_some() {
            return Err(format!("tool component {label}: a library component has no library link"));
        }
        if dto.mesh.is_some() {
            return Err(format!("tool component {label}: a library component holds no mesh record"));
        }
        if dto.lathe_body.is_some() {
            return Err(format!("tool component {label}: a library component holds no lathe body"));
        }
        if is_builtin_id(&dto.id) {
            return Err(format!("tool component {label}: the id space '{BUILTIN_PREFIX}' is for the built-in components"));
        }
        let row = component_from_dto(&dto)?;
        if out.iter().any(|c| c.component.id() == row.component.id()) {
            return Err(format!("tool component '{}' is in the library twice", row.component.id()));
        }
        out.push(LibraryComponent::from_row(row)?);
    }
    Ok(out)
}

/// The library file's text (pretty, so a person can read it).
pub fn to_text(entries: &[LibraryComponent]) -> Result<String, String> {
    let mut rows = Vec::with_capacity(entries.len());
    for entry in entries {
        let row = entry.clone().into_row();
        if let Some(why) = row_refusal(&row) {
            return Err(why);
        }
        rows.push(component_to_dto(&row));
    }
    let doc = json!({ "format": FORMAT, "version": VERSION, "units": "mm", "components": rows });
    serde_json::to_string_pretty(&doc).map_err(|e| format!("component library not written: {e}"))
}

/// The holder library's entries that have a taper, as adaptive items
/// (machine side the taper, workpiece side the collet or the bore). A
/// standalone straight-shank chuck states no shank size, so it is not
/// a built-in component. A shrink-fit chuck holds a plain shank of its
/// bore directly, with no collet: its workpiece side is a plain bore
/// (`CYL <bore>`), which takes a plain or a Weldon shank of that size
/// and no other. Its body is the holder library's own conservative
/// outline, as for the other clamps.
fn builtin_holders() -> Vec<LibraryComponent> {
    let mut out = Vec::new();
    for entry in holder_library::library() {
        let Some(taper) = entry.taper else { continue };
        let csw = match entry.clamp {
            Clamp::DrillChuck { min_shank, max_shank, .. } => ConnectionCode::DrillChuck { min_shank, max_shank }.canonical(),
            Clamp::Er(er) => ConnectionCode::parse(er.name),
            Clamp::Weldon { bore, .. } => ConnectionCode::parse(&format!("WELDON {bore}")),
            Clamp::Shrink { bore, .. } | Clamp::Hydraulic { bore, .. } => ConnectionCode::parse(&format!("CYL {bore}")),
        };
        let (Ok(mcs), Ok(csw)) = (ConnectionCode::parse(taper.name), csw) else { continue };
        let name = entry.name();
        let id = format!("{BUILTIN_PREFIX}holder:{name}");
        let Ok(component) = ToolComponent::new(&id, &name, ComponentKind::AdaptiveItem { mcs, csw }) else { continue };
        let Ok(geometry) = ComponentGeometry::holder(&entry, ADAPTIVE_PORT, entry.gauge_len) else { continue };
        out.push(LibraryComponent::new(component, geometry));
    }
    out
}

/// The starter catalog's tools, as solid tools on a plain shank.
fn builtin_tools() -> Vec<LibraryComponent> {
    let mut out = Vec::new();
    for (name, tool) in camcraft_tools::tools::catalog() {
        let mcs = ConnectionCode::Cylindrical { d: tool.shank_d };
        let id = format!("{BUILTIN_PREFIX}tool:{name}");
        let kind = ComponentKind::CuttingItem(CuttingItem::Solid { tool: Box::new(tool), mcs });
        let Ok(component) = ToolComponent::new(&id, name, kind) else { continue };
        out.push(LibraryComponent::new(component, ComponentGeometry::default()));
    }
    out
}

/// #3898: the metric ER collets of the holder library's one ER table
/// (`holder_library::ER_SIZES`, ISO 15488 sizes, DIN 6499 collet
/// ranges): one collet for each whole millimetre from the series'
/// smallest stated bore (1 mm at the least) up to its largest. The
/// machine side is the ER seat, the tool side a plain bore of the
/// nominal size, so a built-in ER chuck takes the collet. The collet
/// clamps from that nominal down by its series' `collapse`, and not
/// below the series minimum (#6939, #4274). The collet sits inside the
/// chuck's nose and adds no length: the stick-out is measured from the
/// chuck's port.
fn builtin_collets() -> Vec<LibraryComponent> {
    let mut out = Vec::new();
    for er in holder_library::ER_SIZES {
        let Ok(mcs) = ConnectionCode::parse(er.name) else { continue };
        let Ok(geometry) = ComponentGeometry::axial(ADAPTIVE_PORT, 0.0, None) else { continue };
        let first = er.min_bore.ceil().max(1.0);
        // The table's bores are a few tens of mm: the count is small and finite.
        let mut d = first;
        while d <= er.max_bore + 1e-9 {
            let name = format!("{} collet {d} mm", er.name);
            let id = format!("{BUILTIN_PREFIX}collet:{} {d}", er.name);
            let kind = ComponentKind::AdaptiveItem { mcs: mcs.clone(), csw: ConnectionCode::Cylindrical { d } };
            if let Ok(component) = ToolComponent::new(&id, &name, kind) {
                out.push(LibraryComponent::new(component, geometry.clone()));
            }
            d += 1.0;
        }
    }
    out
}

/// #6120: the built-in starter indexable milling cutter bodies and ISO
/// inserts across the four common milling families.
pub fn builtin_indexable_mills() -> Result<Vec<LibraryComponent>, String> {
    let mut out = Vec::new();
    let bodies = camcraft_tools::indexable_catalog::starter_bodies().map_err(|e| e.to_string())?;
    for b in bodies {
        out.push(LibraryComponent { component: b.component, geometry: b.geometry, milling: Some(b.milling), running: None });
    }
    let inserts = camcraft_tools::indexable_catalog::starter_inserts().map_err(|e| e.to_string())?;
    for ins in inserts {
        let running = InsertRunning {
            tool_material: Some(ins.tool_material),
            insert_grade: Some(ins.insert_grade.to_owned()),
            cutting: ins.cutting,
        };
        out.push(LibraryComponent {
            component: ins.component,
            geometry: ComponentGeometry::default(),
            milling: None,
            running: Some(running),
        });
    }
    Ok(out)
}

/// Every built-in, read-only component together with any diagnostic from
/// constructing the starter indexable milling catalog.
#[must_use]
pub fn builtins_checked() -> (Vec<LibraryComponent>, Option<String>) {
    let mut out = builtin_holders();
    out.extend(builtin_collets());
    let indexable_error = match builtin_indexable_mills() {
        Ok(items) => {
            out.extend(items);
            None
        }
        Err(e) => Some(e),
    };
    out.extend(builtin_tools());
    (out, indexable_error)
}

/// Every built-in, read-only component: the holders, the collets, the
/// indexable mill bodies and inserts, then the solid tools.
#[must_use]
pub fn builtins() -> Vec<LibraryComponent> {
    builtins_checked().0
}

/// The library a document syncs from: the built-ins, then the user's
/// own components, together with any built-in starter catalog diagnostic.
#[must_use]
pub fn with_builtins_checked(user: Vec<LibraryComponent>) -> (Vec<LibraryComponent>, Option<String>) {
    let (mut out, error) = builtins_checked();
    out.extend(user);
    (out, error)
}

/// The library a document syncs from: the built-ins, then the user's
/// own components.
#[must_use]
pub fn with_builtins(user: Vec<LibraryComponent>) -> Vec<LibraryComponent> {
    with_builtins_checked(user).0
}

/// How a document component stands against the library.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SyncStatus {
    /// The row has no library link.
    NotLinked,
    /// The document copy matches the content stated by the library copy.
    UpToDate,
    /// The stated library content differs from the document copy (a
    /// newer library copy, or a document edit). `library_hash` is the library copy's.
    UpdateAvailable { library_hash: String },
    /// The library holds no component with the linked id.
    MissingFromLibrary,
}

/// The sync status of `row` against `library`.
#[must_use]
pub fn sync_status(row: &DocumentComponent, library: &[LibraryComponent]) -> SyncStatus {
    let Some(link) = &row.library_ref else {
        return SyncStatus::NotLinked;
    };
    let Some(entry) = library.iter().find(|e| e.component.id() == link.id) else {
        return SyncStatus::MissingFromLibrary;
    };
    let library_hash = entry.content_hash();
    let document_hash = content_hash_with_facts(
        &row.component,
        &row.geometry,
        entry.milling.as_ref().and(row.milling.as_ref()),
        entry.running.as_ref().and(row.running.as_ref()),
    );
    if library_hash == document_hash {
        SyncStatus::UpToDate
    } else {
        SyncStatus::UpdateAvailable { library_hash }
    }
}
