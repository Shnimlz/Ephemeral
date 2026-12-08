//! Pixel signature linkage for the geometry-stage barycentric fallback.
//! Adapted from RAZDA4A-XEN a62a2c3, GPL-3.0-or-later.

use super::container::SigElement;
use crate::ShaderError;

pub(super) const WEIGHTS: &str = "EPHEMERAL_BARYCENTRICS";
const CORNERS: [&str; 3] = [
    "EPHEMERAL_CORNER0_",
    "EPHEMERAL_CORNER1_",
    "EPHEMERAL_CORNER2_",
];

pub(super) fn corner_source(name: &str) -> Option<(usize, u8, &str)> {
    CORNERS.iter().enumerate().find_map(|(corner, prefix)| {
        let (column, source) = name.strip_prefix(prefix)?.split_once('_')?;
        let column = column.parse().ok().filter(|&column| column < 4)?;
        Some((corner, column, source))
    })
}

pub(super) fn synthetic(e: &SigElement) -> bool {
    e.kind == 0 && (e.name == WEIGHTS || corner_source(&e.name).is_some())
}

pub(super) fn free_row(inputs: &[SigElement], preferred: Option<u32>) -> Option<u32> {
    let free = |row| row < 32 && !inputs.iter().any(|e| e.row == Some(row));
    preferred
        .filter(|&row| free(row))
        .or_else(|| (0..32).rev().find(|&row| free(row)))
}

/// Packs only the requested flat components together. The other elements
/// keep their original interpolation and locations.
pub(super) fn corner_slot(elements: &[SigElement], comp: u8) -> Option<(u32, u8)> {
    let mut masks = [0u8; 32];
    for e in elements {
        if let Some(row) = e.row.and_then(|r| masks.get_mut(r as usize)) {
            *row |= if e.comp == comp && corner_source(&e.name).is_some() {
                ((1 << e.cols) - 1) << e.col
            } else {
                15
            };
        }
    }
    masks
        .iter()
        .enumerate()
        .rev()
        .find(|&(_, &mask)| mask != 15)
        .map(|(row, &mask)| (row as u32, mask.trailing_ones() as u8))
}

pub(super) fn corner_input(
    inputs: &mut Vec<SigElement>,
    source: usize,
    column: u8,
    corner: u8,
) -> Result<usize, &'static str> {
    let e = &inputs[source];
    if e.kind != 0 || e.row.is_none() || synthetic(e) || !matches!(e.comp, 4 | 5 | 9) {
        return Err("unsupported per-vertex input for triangle geometry shader");
    }
    if inputs
        .iter()
        .enumerate()
        .any(|(id, other)| id != source && same_source(e, other, &e.name))
    {
        return Err("ambiguous triangle corner source");
    }
    let name = format!("{}{column}_{}", CORNERS[usize::from(corner)], e.name);
    if let Some(id) = inputs.iter().position(|other| same_source(e, other, &name)) {
        let other = &inputs[id];
        return if id > source
            && other.name == name
            && other.comp == e.comp
            && other.interp == 1
            && other.cols == 1
        {
            Ok(id)
        } else {
            Err("a triangle corner input semantic collision")
        };
    }
    let (row, col) = corner_slot(inputs, e.comp).unwrap_or((32, 0));
    inputs.push(SigElement {
        name,
        row: Some(row),
        col,
        cols: 1,
        interp: 1,
        usage: 0,
        half: false,
        ..e.clone()
    });
    Ok(inputs.len() - 1)
}

fn same_source(wanted: &SigElement, e: &SigElement, semantic: &str) -> bool {
    e.kind == 0 && e.index == wanted.index && e.name.eq_ignore_ascii_case(semantic)
}

pub(super) fn match_source(
    inputs: &[SigElement],
    wanted: &SigElement,
    semantic: &str,
    column: u8,
) -> Result<usize, ShaderError> {
    let mut matches = inputs
        .iter()
        .enumerate()
        .filter(|(_, e)| same_source(wanted, e, semantic));
    let error = |what| ShaderError::Unsupported { offset: 0, what };
    let (id, e) = matches
        .next()
        .ok_or_else(|| error("missing vertex output for a triangle corner"))?;
    if matches.next().is_some() || e.comp != wanted.comp || e.cols <= column {
        return Err(error("incompatible vertex output for a triangle corner"));
    }
    Ok(id)
}
