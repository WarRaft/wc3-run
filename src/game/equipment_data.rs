//! What Reforged's bags and equipment are in a map's files, for 1.26a's
//! engine that has none of them (docs/extensions.md "Bags and equipment"):
//! the abilities `AInx`, `AIni` (a bag) and `AEqu` (the slots), the items'
//! fields `iequ`, `itag`.
//!
//! Only a map that names one of them gets anything. The abilities are rows
//! of ours in the game's tables, their code one of the game's that does
//! nothing (`Agyb`, the gyrocopter's bombs: an ability an upgrade asks
//! for): an archive of the tables with them is opened over the map's (its
//! own rows and tables kept in it). The items' fields are read here.

use crate::win::fs;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;
use w3abdhqtu_rs::{Kind as ObjectKind, Value as FieldValue};

const ABILITIES: &str = "Units\\AbilityData.slk";
const FIELDS: &str = "Units\\AbilityMetaData.slk";
const ITEMS: &str = "Units\\ItemData.slk";
/// Where the abilities' names and icons go: read with no language's own.
const TEXTS: &str = "Units\\ItemAbilityFunc.txt";

/// The game's code our abilities are made by.
const CODE: &str = "Agyb";
/// The inventory with no slots a unit with a bag alone has under it.
pub const COMPANION: u32 = u32::from_be_bytes(*b"AInw");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ability {
    Bag,
    Slots,
}

#[derive(Default, Debug)]
pub struct Data {
    pub abilities: HashMap<u32, Ability>,
    /// An item type's equipment type and tag.
    pub items: HashMap<u32, (u8, u8)>,
    /// The archive to open over the map's.
    archive: Option<PathBuf>,
}

const TYPES: [&str; 9] = ["none", "head", "chest", "gloves", "boots", "ring", "primary", "offhand", "trinket"];
const TAGS: [&str; 8] = ["undefined", "droppable", "questreward", "bossdrop", "secret", "puzzle", "world", "shop"];

/// A value of a list's by its name (spaces and case aside) or its number.
fn named(names: &[&str], v: &str) -> u8 {
    let v: String = v.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
    names.iter().position(|n| *n == v).or_else(|| v.parse().ok().filter(|n| *n < names.len())).unwrap_or(0) as u8
}

fn id(s: &str) -> Option<u32> {
    <[u8; 4]>::try_from(s.as_bytes()).ok().map(u32::from_be_bytes)
}

fn has(bytes: &[u8], what: &[u8]) -> bool {
    bytes.windows(what.len()).any(|w| w == what)
}

/// Whether a map's file names any of ours.
fn names_ours(name: &str, b: &[u8]) -> bool {
    let codes: [&[u8; 4]; 3] = [b"AInx", b"AIni", b"AEqu"];
    let turned = |c: &[u8; 4]| [c[3], c[2], c[1], c[0]];
    match name {
        // (A program's numbers.)
        "war3map.jvm" => codes.iter().any(|c| has(b, &turned(c))),
        "war3map.w3t" => codes.iter().copied().chain([b"iequ", b"itag"]).any(|c| has(b, c)),
        ITEMS => codes.iter().any(|c| has(b, *c)) || has(b, b"\"equipment\"") || has(b, b"\"tag\""),
        _ => codes.iter().any(|c| has(b, *c)),
    }
}

const ASKED: [&str; 9] = ["war3map.jvm", "war3map.j", "scripts\\war3map.j", "war3map.w3a", "war3map.w3u", "war3map.w3t", ABILITIES, ITEMS, "Units\\UnitAbilities.slk"];

type Kept = Option<(PathBuf, Option<SystemTime>, Option<Arc<Data>>)>;
static LAST: Mutex<Kept> = Mutex::new(None);

/// What the map at `path` has of ours, none if it names nothing.
pub fn of(path: &Path) -> Option<Arc<Data>> {
    let changed = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let mut last = LAST.lock().unwrap();
    if let Some((p, c, d)) = last.as_ref()
        && p == path
        && *c == changed
    {
        return d.clone();
    }
    let d = read(path).map(Arc::new);
    *last = Some((path.into(), changed, d.clone()));
    d
}

/// The archive opened over the map's, if it has one.
pub fn archive(map: &Path) -> Option<PathBuf> {
    of(map)?.archive.clone()
}

fn read(path: &Path) -> Option<Data> {
    let map = storm_rs::MpqArchive::open(path).ok()?;
    if !ASKED.iter().any(|n| map.read_file(n).is_ok_and(|b| names_ours(n, &b))) {
        return None;
    }
    let (game, errors) = storm_rs::archive::Layers::open(&[fs::game()], &storm_rs::archive::WAR3_ARCHIVES);
    errors.iter().for_each(|e| log::warn!("equipment: {e}"));
    let file = |name: &str| map.read_file(name).ok().or_else(|| game.read(name).map(|(b, _)| b));
    let mut d = Data::default();
    let table = String::from_utf8_lossy(&file(ABILITIES)?).into_owned();
    let table = abilities(&table, &mut d.abilities);
    if let Some(o) = map.read_file("war3map.w3a").ok().and_then(|b| w3abdhqtu_rs::parse(&b, ObjectKind::Ability).ok()) {
        for c in &o.customs {
            if let Some(k) = d.abilities.get(&u32::from_be_bytes(c.base.0)).copied() {
                d.abilities.insert(u32::from_be_bytes(c.id.0), k);
            }
        }
    }
    if let Ok(b) = map.read_file(ITEMS) {
        item_rows(&String::from_utf8_lossy(&b), &mut d.items);
    }
    if let Some(o) = map.read_file("war3map.w3t").ok().and_then(|b| w3abdhqtu_rs::parse(&b, ObjectKind::Item).ok()) {
        item_objects(&o, &mut d.items);
    }
    let fields = fields(&String::from_utf8_lossy(&file(FIELDS)?));
    // (Bytes as they are: a language's own.)
    let mut texts = file(TEXTS).unwrap_or_default();
    texts.extend(TEXT.replace('\n', "\r\n").as_bytes());
    match made(&[(ABILITIES, table.into_bytes()), (FIELDS, fields.into_bytes()), (TEXTS, texts)]) {
        Ok(p) => d.archive = Some(p),
        Err(e) => log::error!("equipment: the tables of {}: {e}", path.display()),
    }
    log::info!("{}: bags and equipment: {} abilities, {} items", path.display(), d.abilities.len(), d.items.len());
    Some(d)
}

/// (An option of a map's own profile, `war3mapSkin.txt` or the ability's
/// fields, is over these.)
const TEXT: &str = "
[AInx]
Name=Bag
Tip=Bag
Ubertip=\"Holds the items that don't fit in the inventory. They give nothing while they are in it.\"
Art=ReplaceableTextures\\CommandButtons\\BTNDust.blp
Buttonpos=0,2
[AIni]
Name=Bag
Tip=Bag
Ubertip=\"Holds the items that don't fit in the inventory. They give nothing while they are in it.\"
Art=ReplaceableTextures\\CommandButtons\\BTNDust.blp
Buttonpos=0,2
[AEqu]
Name=Equipment
Buttonpos=0,-11
";

/// A table with cells and rows of ours: by the columns' names.
struct Sheet {
    table: slk_rs::Table,
    /// (In order: the same table gives the same text.)
    columns: std::collections::BTreeMap<String, u32>,
    rows: u32,
    added: String,
    text: String,
}

impl Sheet {
    fn new(text: &str) -> Sheet {
        let table = slk_rs::Table::new(&slk_rs::parse(text));
        let columns = (1..=table.cols()).map(|c| (table.text(1, c).to_ascii_lowercase(), c)).collect();
        Sheet { rows: table.rows(), columns, table, added: String::new(), text: text.into() }
    }

    fn get(&self, row: u32, column: &str) -> String {
        self.columns.get(&column.to_ascii_lowercase()).map(|c| self.table.text(row, *c)).unwrap_or_default()
    }

    /// The row whose first column is `key`, if it's there.
    fn row(&self, key: &str) -> Option<u32> {
        (2..=self.table.rows()).find(|r| self.table.text(*r, 1) == key)
    }

    /// A row more, its cells `with`, the others as those of the row `like`.
    fn add(&mut self, like: u32, with: &[(&str, &str)]) {
        self.rows += 1;
        for (name, &c) in &self.columns {
            let own = with.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.to_string());
            let v = own.unwrap_or_else(|| self.table.text(like, c));
            if !v.is_empty() {
                let v = if v.parse::<f64>().is_ok() { v } else { format!("\"{}\"", v.replace(';', ";;")) };
                self.added += &format!("C;X{c};Y{};K{v}\r\n", self.rows);
            }
        }
    }

    /// The table's text: its size and the new rows before its end.
    fn done(self) -> String {
        let mut out = String::with_capacity(self.text.len() + self.added.len());
        for line in self.text.lines() {
            if line.starts_with("B;") {
                out += &format!("B;X{};Y{};D0\r\n", self.table.cols(), self.rows);
            } else if line == "E" || line.starts_with("E;") {
                break;
            } else {
                out += line;
                out += "\r\n";
            }
        }
        out + &self.added + "E\r\n"
    }
}

/// `AbilityData.slk` with our rows (a map's own are kept, their code the
/// game's), and which of its abilities are ours.
fn abilities(text: &str, ours: &mut HashMap<u32, Ability>) -> String {
    let doc = slk_rs::parse(text);
    let s = Sheet::new(text);
    let mut edits = Vec::new();
    for row in 2..=s.table.rows() {
        let kind = match s.get(row, "code").as_str() {
            "AInx" => Ability::Bag,
            "AEqu" => Ability::Slots,
            _ => continue,
        };
        if let Some(i) = id(&s.get(row, "alias")) {
            ours.insert(i, kind);
            edits.extend(slk_rs::edit::set_cell(&doc, row, s.columns["code"], Some(&slk_rs::Value::Str(CODE.into()))));
        }
    }
    let mut s = if edits.is_empty() { s } else { Sheet::new(&slk_rs::edit::apply(text, &edits)) };
    let (Some(passive), Some(inventory)) = (s.row(CODE), s.row("AInv")) else { return s.done() };
    let bag = [("comments", "Extended Inventory"), ("race", "other"), ("DataA1", "30"), ("DataB1", "0"), ("DataC1", "1"), ("DataD1", "1"), ("DataE1", "1")];
    for (alias, sort) in [("AInx", "unit"), ("AIni", "item")] {
        ours.insert(id(alias).unwrap(), Ability::Bag);
        if s.row(alias).is_none() {
            let mut with = vec![("alias", alias), ("sort", sort)];
            with.extend(bag);
            s.add(passive, &with);
        }
    }
    ours.insert(id("AEqu").unwrap(), Ability::Slots);
    if s.row("AEqu").is_none() {
        s.add(passive, &[("alias", "AEqu"), ("comments", "Equipment Slots"), ("race", "other"), ("levels", "3"), ("DataA1", "9"), ("DataA2", "9"), ("DataA3", "9")]);
    }
    s.add(inventory, &[("alias", "AInw"), ("comments", "The bag's alone"), ("useInEditor", "0"), ("DataA1", "0")]);
    s.done()
}

/// `AbilityMetaData.slk` with the fields of the bag and the slots, for the
/// game to put a map's into the tables.
fn fields(text: &str) -> String {
    let mut s = Sheet::new(text);
    let Some(like) = s.row("inv1") else { return s.done() };
    for (field, of, most) in [("inv6", "AInx,AIni", "30"), ("equ1", "AEqu", "99999")] {
        if s.row(field).is_none() {
            s.add(like, &[("ID", field), ("data", "6"), ("useSpecific", of), ("maxVal", most)]);
        }
    }
    s.done()
}

/// The two columns of a map's own `ItemData.slk`.
fn item_rows(text: &str, items: &mut HashMap<u32, (u8, u8)>) {
    let s = Sheet::new(text);
    if !s.columns.contains_key("equipment") && !s.columns.contains_key("tag") {
        return;
    }
    for row in 2..=s.table.rows() {
        let v = (named(&TYPES, &s.get(row, "equipment")), named(&TAGS, &s.get(row, "tag")));
        if let Some(i) = id(&s.table.text(row, 1)).filter(|_| v != (0, 0)) {
            items.insert(i, v);
        }
    }
}

/// A map's items: one made of another has what the table says of that.
fn item_objects(o: &w3abdhqtu_rs::ObjectData, items: &mut HashMap<u32, (u8, u8)>) {
    let table = items.clone();
    for (object, custom) in o.customs.iter().map(|c| (c, true)).chain(o.originals.iter().map(|c| (c, false))) {
        let mut v = table.get(&u32::from_be_bytes(object.base.0)).copied().unwrap_or_default();
        for m in object.mods() {
            let text = match &m.value {
                FieldValue::Str(s) => s.clone(),
                FieldValue::Int(n) => n.to_string(),
                _ => continue,
            };
            match &m.field.0 {
                b"iequ" => v.0 = named(&TYPES, &text),
                b"itag" => v.1 = named(&TAGS, &text),
                _ => {}
            }
        }
        let of = u32::from_be_bytes(if custom { object.id.0 } else { object.base.0 });
        if v == (0, 0) { items.remove(&of) } else { items.insert(of, v) };
    }
}

/// The archive of `files`, made once (`assets.rs`' folder: gone two weeks
/// after the last game with it).
fn made(files: &[(&str, Vec<u8>)]) -> Result<PathBuf, String> {
    let all: Vec<u8> = files.iter().flat_map(|(n, b)| n.bytes().chain(b.iter().copied())).collect();
    let dir = std::env::temp_dir().join("wc3-assets");
    let to = dir.join(format!("{}.mpq", wc3_build::assets::sha_hex(&all)));
    if std::fs::File::options().append(true).open(&to).is_ok_and(|f| f.set_modified(SystemTime::now()).is_ok() || to.is_file()) {
        return Ok(to);
    }
    super::assets::old_gone(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let part = to.with_extension(format!("{}.part", std::process::id()));
    let mut b = storm_rs::archive::MpqArchiveBuilder::new(&part).options(storm_rs::archive::create::MpqCreateOptions::v1().max_files(64));
    for (name, bytes) in files {
        b = b.add_file_with_flags(name.to_string(), bytes.clone(), storm_rs::MPQ_FILE_EXISTS);
    }
    b.build().map_err(|e| e.to_string())?;
    std::fs::rename(&part, &to).map_err(|e| e.to_string())?;
    Ok(to)
}

#[cfg(test)]
#[path = "equipment_data.test.rs"]
mod tests;
