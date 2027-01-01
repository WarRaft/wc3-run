//! What a model's file says of it that the game's own model, once loaded,
//! has no names for: its textures, which of them each material's layers
//! draw, its nodes, its animations. Read of the game's files by the name its sprite has.

use crate::cpu::Cpu;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Default, Debug, PartialEq)]
pub(super) struct Parts {
    /// Their paths ("" for one the game puts in).
    pub textures: Vec<String>,
    /// Each material's layers: their textures' numbers.
    pub materials: Vec<Vec<u32>>,
    /// Their numbers and names, by the numbers.
    pub nodes: Vec<(u32, String)>,
    /// Its animations: their names, how seldom each comes.
    pub animations: Vec<(String, f32)>,
    /// The points things are attached at: their numbers and names.
    pub points: Vec<(u32, String)>,
}

static READ: Mutex<Option<HashMap<String, Arc<Parts>>>> = Mutex::new(None);

/// Another map's files may be others.
pub(super) fn forget() {
    *READ.lock().unwrap() = None;
}

/// A model's by its file (`.mdl` is `.mdx` there, as the game takes it).
pub(super) fn of(cpu: &mut dyn Cpu, file: &str) -> Arc<Parts> {
    let key = file.to_ascii_lowercase();
    if let Some(p) = READ.lock().unwrap().get_or_insert_default().get(&key) {
        return p.clone();
    }
    let name = key.strip_suffix(".mdl").or(key.strip_suffix(".mdx")).unwrap_or(&key);
    let mdx = super::reforged_interface::file(cpu, &format!("{name}.mdx"));
    let parts = Arc::new(mdx.and_then(|b| parse(&b)).unwrap_or_default());
    READ.lock().unwrap().get_or_insert_default().insert(key, parts.clone());
    parts
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn text(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).into_owned()
}

/// A node: how long it is, its name, its number.
fn node(b: &[u8], at: usize) -> Option<(usize, u32, String)> {
    let long = u32_at(b, at)? as usize;
    let name = text(b.get(at + 4..at + 84)?);
    (long >= 96).then_some((long, u32_at(b, at + 84)?, name))
}

/// None for what isn't one (what's read of a broken one before that is lost).
fn parse(b: &[u8]) -> Option<Parts> {
    if b.get(..4)? != b"MDLX" {
        return None;
    }
    let mut p = Parts::default();
    let mut at = 4;
    while at + 8 <= b.len() {
        let tag: [u8; 4] = b[at..at + 4].try_into().ok()?;
        let long = u32_at(b, at + 4)? as usize;
        let c = b.get(at + 8..(at + 8).checked_add(long)?)?;
        at += 8 + long;
        let mut i = 0;
        while i < c.len() {
            i += match &tag {
                b"TEXS" => {
                    p.textures.push(text(c.get(i + 4..i + 264)?));
                    268
                }
                b"SEQS" => {
                    p.animations.push((text(c.get(i..i + 80)?), f32::from_bits(u32_at(c, i + 96)?)));
                    132
                }
                b"MTLS" => {
                    let size = u32_at(c, i)? as usize;
                    let mut layers = Vec::new();
                    let mut l = i + 20;
                    for _ in 0..u32_at(c, i + 16)? {
                        layers.push(u32_at(c, l + 12)?);
                        l += (u32_at(c, l)? as usize).max(4);
                    }
                    p.materials.push(layers);
                    size.max(4)
                }
                // The node, then a bone's geoset and its animation.
                b"BONE" | b"HELP" => {
                    let (long, n, name) = node(c, i)?;
                    p.nodes.push((n, name));
                    long + if &tag == b"BONE" { 8 } else { 0 }
                }
                // How long the whole is, the node, the rest.
                b"LITE" | b"PREM" | b"PRE2" | b"RIBB" | b"ATCH" => {
                    let size = u32_at(c, i)? as usize;
                    let (long, n, name) = node(c, i + 4)?;
                    if &tag == b"ATCH" {
                        p.points.push((u32_at(c, i + 4 + long + 260)?, name.clone()));
                    }
                    p.nodes.push((n, name));
                    size.max(100)
                }
                b"EVTS" => {
                    let (long, n, name) = node(c, i)?;
                    p.nodes.push((n, name));
                    long + 12 + 4 * u32_at(c, i + long + 4)? as usize
                }
                // A box, a sphere (one point, how far).
                b"CLID" => {
                    let (long, n, name) = node(c, i)?;
                    p.nodes.push((n, name));
                    long + if u32_at(c, i + long)? == 2 { 20 } else { 28 }
                }
                _ => c.len(),
            };
        }
    }
    p.nodes.sort_by_key(|n| n.0);
    Some(p)
}

/// Which of these a script's name is: the first with it in its own,
/// whatever the letters' case ("Head" is "Bone_Head"); else the first with
/// all its words, in any order ("right hand": "Hand Right Ref").
pub(super) fn named(of: &[(u32, String)], name: &str) -> Option<u32> {
    let name = name.to_ascii_lowercase();
    let own: Vec<(u32, String)> = of.iter().map(|(n, s)| (*n, s.to_ascii_lowercase())).collect();
    let words = |s: &str| s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect::<Vec<_>>();
    let asked = words(&name);
    own.iter()
        .find(|(_, s)| s.contains(&name))
        .or_else(|| own.iter().find(|(_, s)| !asked.is_empty() && asked.iter().all(|w| words(s).contains(w))))
        .map(|n| n.0)
}

#[cfg(test)]
#[path = "model_parts.test.rs"]
mod tests;
