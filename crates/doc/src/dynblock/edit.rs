//! Lossless, targeted edits to existing parameter metadata. Never regenerate an imported graph.
use std::collections::{HashMap, HashSet};

use crate::foreign::ForeignObject;
use crate::{Drawing, Handle, RawTag};

use super::ParameterKind;

fn unique_subclass<'a>(object: &'a ForeignObject, marker: &str) -> Result<&'a [RawTag], String> {
    let mut starts = object.tags.iter().enumerate().filter(|(_, t)| t.code == 100 && t.value.eq_ignore_ascii_case(marker));
    let start = starts.next().map(|(i, _)| i + 1).ok_or("Missing identity subclass.")?;
    if starts.next().is_some() {
        return Err("Ambiguous identity subclass.".into());
    }
    let rest = object.tags.get(start..).ok_or("Missing identity subclass.")?;
    let end = rest.iter().position(|t| t.code == 100).unwrap_or(rest.len());
    rest.get(..end).ok_or_else(|| "Invalid identity subclass.".into())
}

/// Editing cannot use the import reader's tolerant zero defaults or its partial member list.
/// Validate every raw member, including standalone grips and opaque members, before admission.
fn validate_graph_identity(d: &Drawing, block: &str) -> Result<(), String> {
    let mut objects = HashMap::new();
    for object in &d.foreign.objects {
        if objects.insert(object.handle, object).is_some() {
            return Err("Ambiguous graph object handle.".into());
        }
    }
    let key = ("BLOCK_RECORD".to_string(), block.trim().to_ascii_uppercase());
    let xdict = d.foreign.records.get(&key).and_then(|r| r.xdict).ok_or("Missing graph dictionary.")?;
    let dict = objects.get(&xdict).ok_or("Missing graph dictionary object.")?;
    let mut entries = dict.tags.iter().enumerate().filter(|(_, t)| t.code == 3 && t.value.eq_ignore_ascii_case("ACAD_ENHANCEDBLOCK"));
    let entry = entries.next().map(|(i, _)| i).ok_or("Missing graph dictionary entry.")?;
    if entries.next().is_some() {
        return Err("Ambiguous graph dictionary entry.".into());
    }
    let graph = dict
        .tags
        .get(entry + 1)
        .filter(|t| matches!(t.code, 350 | 360))
        .and_then(|t| Handle::parse_hex(&t.value))
        .and_then(|h| objects.get(&h))
        .filter(|o| o.kind.eq_ignore_ascii_case("ACAD_EVALUATION_GRAPH"))
        .ok_or("Missing evaluation graph.")?;
    let tags = unique_subclass(graph, "AcDbEvalGraph")?;
    let mut handles = HashSet::new();
    let mut nodes = HashSet::new();
    for member in tags.iter().filter(|t| t.code == 360) {
        if handles.len() >= super::MAX_NODES {
            return Err("Evaluation graph exceeds the edit limit.".into());
        }
        let handle = Handle::parse_hex(&member.value).ok_or("Invalid graph member handle.")?;
        if !handles.insert(handle) {
            return Err("Ambiguous graph member handle.".into());
        }
        let member = objects.get(&handle).ok_or("Missing graph member.")?;
        let mut ids = unique_subclass(member, "AcDbEvalExpr")?.iter().filter(|t| t.code == 90);
        let id = ids.next().and_then(|t| t.value.trim().parse::<i32>().ok()).ok_or("Missing or invalid graph node identity.")?;
        if ids.next().is_some() || !nodes.insert(id) {
            return Err("Ambiguous graph node identity.".into());
        }
    }
    Ok(())
}

/// Prepare a label/description edit without mutating the drawing. The caller installs the
/// returned object only after all validation succeeds. Unknown subclasses, connections,
/// dictionaries, node ids and object handles remain unchanged.
pub fn edited_parameter_metadata(
    d: &Drawing,
    block: &str,
    node: i32,
    label: Option<&str>,
    description: Option<&str>,
) -> Result<ForeignObject, String> {
    if label.is_none() && description.is_none() {
        return Err("Specify a label or description to edit.".into());
    }
    if label.is_some_and(|s| s.trim().is_empty() || s.len() > 1024 || s.chars().any(char::is_control))
        || description.is_some_and(|s| s.len() > 4096 || s.chars().any(char::is_control))
    {
        return Err("Invalid parameter label or description.".into());
    }
    validate_graph_identity(d, block)?;
    let graph = super::dynamic_block(d, block).ok_or("No readable dynamic-block graph in this block.")?;
    let mut parameters = graph.parameters.iter().filter(|p| p.node == node);
    let parameter = parameters.next().ok_or("Parameter node not found.")?;
    if parameters.next().is_some() || graph.actions.iter().any(|a| a.node == node) {
        return Err("Ambiguous parameter node.".into());
    }
    if let Some(label) = label
        && graph.parameters.iter().any(|p| p.handle != parameter.handle && p.kind.label().is_some_and(|s| s.eq_ignore_ascii_case(label)))
    {
        return Err("Another parameter already uses that label.".into());
    }
    let (subclass, label_code, description_code) = match &parameter.kind {
        ParameterKind::Linear { .. } => ("AcDbBlockLinearParameter", 305, 306),
        ParameterKind::Rotation { .. } => ("AcDbBlockRotationParameter", 305, 306),
        ParameterKind::Point { .. } => ("AcDbBlockPointParameter", 303, 304),
        ParameterKind::Flip { .. } => ("AcDbBlockFlipParameter", 305, 306),
        _ => return Err("Metadata editing is available for Linear, Rotation, Point and Flip parameters only.".into()),
    };
    let mut objects = d.foreign.objects.iter().filter(|o| o.handle == parameter.handle);
    let mut object = objects.next().ok_or("Parameter object not found.")?.clone();
    if objects.next().is_some() {
        return Err("Ambiguous parameter object handle.".into());
    }
    let mut sections = object.tags.iter().enumerate().filter(|(_, t)| t.code == 100 && t.value.eq_ignore_ascii_case(subclass));
    let start = sections.next().map(|(i, _)| i + 1).ok_or("Missing parameter subclass.")?;
    if sections.next().is_some() {
        return Err("Ambiguous parameter subclass.".into());
    }
    let end = object.tags.iter().enumerate().skip(start).find(|(_, t)| t.code == 100).map_or(object.tags.len(), |(i, _)| i);
    for (code, value) in [(label_code, label), (description_code, description)] {
        if let Some(value) = value {
            let mut matches = object.tags.iter().enumerate().take(end).skip(start).filter(|(_, t)| t.code == code);
            let at = matches.next().map(|(i, _)| i).ok_or("Missing metadata field; refusing a structural rewrite.")?;
            if matches.next().is_some() {
                return Err("Ambiguous metadata field.".into());
            }
            let tag = object.tags.get_mut(at).ok_or("Metadata field not found.")?;
            tag.value = value.to_string();
        }
    }
    Ok(object)
}
