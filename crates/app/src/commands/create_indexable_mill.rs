//! #6120: one-step undoable creation of an indexable milling tool from a
//! cutter body component, a shared group insert (with optional per-seat
//! overrides), and a seat count. Keeps tool definition, physical assembly,
//! and machine tool number separate (no tool number is assigned here).

use flecs_ecs::prelude::World;

use camcraft_tools::milling_cutter::{MillingBody, SeatAssignment, check_lead_angle, effective_seats};
use camcraft_tools::tool_assembly::Mount;

use crate::commands::{AddTool, Command, CommandError};
use crate::component_library::LibraryComponent;
use crate::model;
use crate::schema::{AssemblyLink, DocumentComponent, LibraryRef, ToolAssembly, ToolBody};
use crate::tool_assembly::{self as ta, components, set_assembly, table_set};
use crate::tool_body;
use crate::tools::{Tool, ToolKind};

/// Create an indexable mill in the document: ensures the body and insert
/// rows exist in `DocumentComponents`, adds the derived `Tool` (without
/// assigning a machine tool number), and attaches its `ToolAssembly` in
/// one undoable step.
pub struct CreateIndexableMill {
    tool_name: String,
    prev_components: Vec<DocumentComponent>,
    next_components: Vec<DocumentComponent>,
    add_tool: AddTool,
    assembly: ToolAssembly,
    body: Option<ToolBody>,
}

impl CreateIndexableMill {
    /// Build and validate the indexable mill command.
    ///
    /// Refuses by name:
    /// - empty or duplicate tool name;
    /// - body without `MillingBody` facts;
    /// - any incomplete or incompatible seat (via [`derive_seats`]);
    /// - invalid seat count or tool geometry.
    pub fn new(
        world: &World,
        tool_name: &str,
        body: &LibraryComponent,
        group_insert: Option<&LibraryComponent>,
        seat_count: u32,
        overrides: &[(String, Option<&LibraryComponent>)],
    ) -> Result<Self, CommandError> {
        Self::new_with_lead(world, tool_name, body, group_insert, seat_count, overrides, None)
    }

    /// As [`Self::new`], with a lead angle (`KAPR`, degrees) that replaces
    /// the body's own (#6543). A lead angle that is not finite, not in
    /// (0, 90], or that an effective insert cannot give (a round insert, or
    /// a corner that makes the end edge rub) is refused by name here, never
    /// bent to a near value. The angle is stored on the document's body row.
    #[allow(clippy::too_many_arguments)]
    pub fn new_with_lead(
        world: &World,
        tool_name: &str,
        body: &LibraryComponent,
        group_insert: Option<&LibraryComponent>,
        seat_count: u32,
        overrides: &[(String, Option<&LibraryComponent>)],
        lead_angle_deg: Option<f64>,
    ) -> Result<Self, CommandError> {
        let tool_name = tool_name.trim();
        if tool_name.is_empty() {
            return Err(CommandError::Invalid(
                "the indexable mill needs a name".into(),
            ));
        }
        let Some(mut spec) = body.milling else {
            return Err(CommandError::Invalid(format!(
                "component '{}' has no indexable cutter body facts",
                body.component.name()
            )));
        };
        spec.seat_count = Some(seat_count);
        if let Some(k) = lead_angle_deg {
            spec.kapr_deg = k;
        }

        // Resolve every seat's effective insert (group + per-seat overrides):
        // incomplete or incompatible seats are refused by name, and an unused
        // group insert (when all seats are overridden) is never mounted.
        let mut seat_assign = SeatAssignment {
            group_insert: group_insert.map(|i| &i.component),
            overrides: Vec::with_capacity(overrides.len()),
        };
        for (port, ov) in overrides {
            seat_assign
                .overrides
                .push((port.clone(), ov.map(|i| &i.component)));
        }
        let resolved_seats = effective_seats(&body.component, &spec, &seat_assign)
            .map_err(|e| CommandError::Invalid(e.to_string()))?;
        let seat_entries: Vec<(String, &LibraryComponent)> = resolved_seats
            .iter()
            .map(|(label, comp)| {
                let entry = overrides
                    .iter()
                    .filter_map(|(_, ov)| *ov)
                    .chain(group_insert)
                    .find(|c| c.component.id() == comp.id())
                    .ok_or_else(|| {
                        CommandError::Invalid(format!(
                            "seat '{label}' insert '{}' is missing from the library selection",
                            comp.id()
                        ))
                    })?;
                Ok((label.clone(), entry))
            })
            .collect::<Result<Vec<_>, CommandError>>()?;
        if lead_angle_deg.is_some() {
            for (_, ins) in &seat_entries {
                if let Some(spec_ins) = ins.component.insert() {
                    check_lead_angle(body.component.name(), spec.kapr_deg, spec_ins)
                        .map_err(|e| CommandError::Invalid(e.to_string()))?;
                }
            }
        }
        let Some((_, primary_insert)) = seat_entries.first() else {
            return Err(CommandError::Invalid(
                "pick a compatible insert for the cutter body".into(),
            ));
        };

        // Seed base tool record from the primary effective insert's running data.
        let mut base = base_milling_tool();
        if let Some(first) = primary_insert
            .running
            .as_ref()
            .and_then(|run| run.cutting.first())
        {
            base.rpm = first.rpm;
            base.feed = first.feed;
        }

        // Prepare document components table (copy body with chosen seat_count
        // if needed, plus every effective insert row).
        let prev_components = components(world);
        let mut next_components = prev_components.clone();

        let body_row = body_row_with_seats(body, spec, seat_count, &next_components)?;
        let body_id = body_row.component.id().to_owned();
        if !next_components.iter().any(|r| r.component.id() == body_id) {
            next_components.push(body_row);
        }
        for (_, ins) in &seat_entries {
            if !next_components
                .iter()
                .any(|r| r.component.id() == ins.component.id())
            {
                next_components.push(linked_row(ins));
            }
        }

        // Build assembly stack: body (root) -> effective seat inserts. Uniform
        // seats mount one shared insert on the first port; mixed seats mount
        // every effective seat explicitly so rederivation via SetToolAssembly
        // preserves exact mixed-seat geometry.
        let first_id = primary_insert.component.id();
        let uniform = seat_entries
            .iter()
            .all(|(_, ins)| ins.component.id() == first_id);
        let mut links = Vec::with_capacity(if uniform { 2 } else { 1 + seat_entries.len() });
        links.push(AssemblyLink {
            component: body_id,
            mount: None,
        });
        if uniform {
            let first_port = body
                .component
                .ports()
                .first()
                .copied()
                .unwrap_or("CSW1")
                .to_owned();
            links.push(AssemblyLink {
                component: first_id.to_owned(),
                mount: Some(Mount {
                    parent: 0,
                    port: Some(first_port),
                    z_rot_deg: 0.0,
                    projection_mm: None,
                }),
            });
        } else {
            for (seat_label, ins) in &seat_entries {
                links.push(AssemblyLink {
                    component: ins.component.id().to_owned(),
                    mount: Some(Mount {
                        parent: 0,
                        port: Some(seat_label.clone()),
                        z_rot_deg: 0.0,
                        projection_mm: None,
                    }),
                });
            }
        }

        // Derive both Tool and ToolBody through the standard assembly derivation
        // so creation and later SetToolAssembly rederivation share one path.
        let derived = ta::derive(tool_name, &base, &links, &next_components)
            .map_err(CommandError::Invalid)?;

        let add_tool = AddTool::new(world, tool_name, derived.tool)?;
        Ok(Self {
            tool_name: tool_name.to_owned(),
            prev_components,
            next_components,
            add_tool,
            assembly: ToolAssembly(links),
            body: derived.body,
        })
    }
}

impl Command for CreateIndexableMill {
    fn apply(&self, world: &World) {
        table_set(world, self.next_components.clone());
        self.add_tool.apply(world);
        if let Some(entity) = model::find_by_name(world, &self.tool_name) {
            set_assembly(world, &entity, Some(&self.assembly));
            tool_body::set_body(world, &entity, self.body.as_ref());
        }
    }

    fn invert(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.tool_name) {
            set_assembly(world, &entity, None);
            tool_body::set_body(world, &entity, None);
        }
        self.add_tool.invert(world);
        table_set(world, self.prev_components.clone());
    }
}

fn linked_row(entry: &LibraryComponent) -> DocumentComponent {
    let mut row = entry.clone().into_row();
    row.library_ref = Some(LibraryRef {
        id: entry.component.id().to_owned(),
        content_hash: entry.content_hash(),
    });
    row
}

fn body_row_with_seats(
    body: &LibraryComponent,
    spec: MillingBody,
    seat_count: u32,
    existing: &[DocumentComponent],
) -> Result<DocumentComponent, CommandError> {
    let own = body.milling;
    let same_lead = own.is_some_and(|m| m.kapr_deg.to_bits() == spec.kapr_deg.to_bits());
    if own.and_then(|m| m.seat_count) == Some(seat_count) && same_lead {
        return Ok(linked_row(body));
    }
    // Custom seat count gets its own user component id so we never mutate
    // a shared library body row with a different seat count.
    let base_slug = body.component.id().trim_start_matches("builtin:");
    let lead = if same_lead { String::new() } else { format!("-k{}", spec.kapr_deg) };
    let mut id = format!("user:{base_slug}-{seat_count}z{lead}");
    let mut n = 2u32;
    while existing.iter().any(|r| r.component.id() == id) {
        id = format!("user:{base_slug}-{seat_count}z{lead}-{n}");
        n += 1;
    }
    let name = if same_lead {
        format!("{} ({seat_count} seats)", body.component.name())
    } else {
        format!("{} ({seat_count} seats, {} deg lead)", body.component.name(), spec.kapr_deg)
    };
    let comp =
        camcraft_tools::component::ToolComponent::new(&id, &name, body.component.kind().clone())
            .map_err(|e| {
                CommandError::Invalid(format!("cutter body '{}': {e}", body.component.name()))
            })?;
    Ok(DocumentComponent {
        milling: Some(spec),
        ..DocumentComponent::new(comp, body.geometry.clone())
    })
}

fn base_milling_tool() -> Tool {
    crate::tools::catalog()
        .into_iter()
        .map(|(_, t)| t)
        .find(|t| t.kind == ToolKind::EndMill)
        .unwrap_or_else(|| Tool {
            kind: ToolKind::EndMill,
            diameter: 10.0,
            corner_r: 0.0,
            tip_angle: 0.0,
            thread_form: Default::default(),
            pitch: 0.0,
            pitch_min: 0.0,
            thread_hand: Default::default(),
            cutter_hand: Default::default(),
            nose_radius: 0.0,
            width: 0.0,
            flute_len: 10.0,
            shank_d: 10.0,
            shank_len: 20.0,
            holder_d: 30.0,
            holder_len: 30.0,
            material_group: "aluminum".into(),
            rpm: 4000.0,
            feed: 1200.0,
            tool_material: None,
            flutes: Some(4),
            center_cutting: false,
            orientation: None,
            catalog: Default::default(),
            cutting: Vec::new(),
            outline: Vec::new(),
            turning: None,
            tip_form: Default::default(),
            tip_diameter: 0.0,
            form: None,
            indexable: None,
            manual_load: false,
            max_chip_load: None,
        })
}
