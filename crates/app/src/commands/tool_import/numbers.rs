//! The T/H number laws of an import (#2442, #2566): a library's own
//! numbers checked whole, and each landing tool's number claimed against
//! the document's. Moved out of `tool_import` (#3645) to keep the module
//! under 400 lines. Our own command model.

use flecs_ecs::prelude::World;

use crate::commands::CommandError;
use crate::tool_library::LibraryTool;

pub(super) fn validate_library_numbers(
    library: &[LibraryTool],
    force_renumber_on_clash: bool,
) -> Result<(), CommandError> {
    let mut seen: Vec<(&str, u32)> = Vec::new();
    for entry in library {
        let Some(n) = entry.number else { continue };
        if !crate::tool_numbers::valid(n) {
            return Err(CommandError::Invalid(format!(
                "tool '{}': tool number {n} is out of range - tool numbers run {}",
                entry.name,
                crate::tool_numbers::RANGE_TEXT
            )));
        }
        if !(entry.renumber_on_clash || force_renumber_on_clash)
            && let Some((other, _)) = seen.iter().find(|(_, num)| *num == n)
        {
            return Err(CommandError::Invalid(format!(
                "tools '{other}' and '{}' both claim T{n}",
                entry.name
            )));
        }
        seen.push((entry.name.as_str(), n));
    }
    Ok(())
}

/// #7045: the number that one library entry asks to keep, with the tool
/// name and kind that judge it; `None` when the entry keeps no file number.
pub(super) type Want = Option<(String, crate::tools::ToolKind, u32)>;

/// #7045: one [`Want`] for each library entry, in file order. With
/// `keep_file_numbers` off no entry keeps its file number.
pub(super) fn wants(library: &[LibraryTool], keep_file_numbers: bool) -> Vec<Want> {
    library
        .iter()
        .map(|l| l.number.filter(|_| keep_file_numbers).map(|n| (l.name.clone(), l.tool.kind, n)))
        .collect()
}

/// #7045: the file numbers that a later entry of the same file can keep:
/// in range, not owned by a different tool, and allowed for that tool by
/// the machine. A new number for a colliding tool avoids them, so one
/// collision does not move each tool after it. A number that the machine
/// refuses to the later tool (a reserved probe pocket for a cutter) is not
/// held, so it does not use up a pocket.
fn held_by_later(world: &World, later: &[Want], owners: &[(String, u32)]) -> Vec<u32> {
    later
        .iter()
        .flatten()
        .filter(|(name, _, n)| crate::tool_numbers::valid(*n) && !owners.iter().any(|(o, num)| num == n && o != name))
        .filter(|(name, kind, n)| crate::tool_reservations::for_tool(world, name, *kind, *n).is_ok())
        .map(|(_, _, n)| *n)
        .collect()
}

pub(super) fn claim_number(
    world: &World,
    kind: crate::tools::ToolKind,
    owners: &mut Vec<(String, u32)>,
    name: &str,
    explicit: Option<u32>,
    renumber_on_clash: bool,
    later: &[Want],
) -> Result<u32, CommandError> {
    if let Some(n) = explicit {
        let world_ok = crate::tool_reservations::for_tool(world, name, kind, n);
        let owner_clash = owners.iter().find(|(o, num)| *num == n && o != name).map(|(o, _)| o.clone());
        match (world_ok, owner_clash) {
            (Ok(()), None) => {
                if !owners.iter().any(|(o, _)| o == name) {
                    owners.push((name.to_owned(), n));
                }
                return Ok(n);
            }
            (Err(e), _) if !renumber_on_clash => return Err(CommandError::Invalid(e)),
            (_, Some(other)) if !renumber_on_clash => {
                return Err(CommandError::Invalid(format!(
                    "tool '{name}': tool number T{n} is already '{other}''s"
                )));
            }
            _ => {}
        }
    }
    let held = held_by_later(world, later, owners);
    let taken: Vec<u32> = owners.iter().map(|(_, n)| *n).chain(held).collect();
    let n = crate::tool_reservations::allocate(world, name, kind, &taken).map_err(CommandError::Invalid)?;
    owners.push((name.to_owned(), n));
    Ok(n)
}
