//! The .frand files: everything the app shows comes from them. Each is a zip, read without unpacking anything to disk.
//!  assets/frand/bodies/<kind>.frand           body.json and, if it has them, body.glb, character.json, sockets.json and drawings
//!  assets/frand/pieces/<slot>/<piece>.frand   piece.json, <body>.glb and <body>.json
//!  assets/frand/drawings/<folder>/<code>.frand   drawings that came later (drawing.rs)
//! Bevy loads the models by "frand://pieces/hat/straw.frand/male_body.glb" (the reader is at the end).
use bevy::asset::io::{AssetReader, AssetReaderError, AssetSourceBuilder, PathStream, Reader, VecReader};
use serde_json::Value;
use std::{collections::BTreeMap, fs, io::{Read, Write}, path::{Component, Path, PathBuf}, sync::LazyLock};

pub const EXT: &str = "frand";
pub const SOURCE: &str = "frand";
/// FRAND=folder uses another one, to check an export before changing the app's.
static FOLDER: LazyLock<PathBuf> = LazyLock::new(|| std::env::var("FRAND").map(PathBuf::from).unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/assets/frand").into()));
pub fn folder() -> &'static Path { &FOLDER }
pub fn body_file(id: &str) -> PathBuf { folder().join("bodies").join(format!("{id}.{EXT}")) }
pub fn piece_file(slot: &str, id: &str) -> PathBuf { folder().join("pieces").join(slot).join(format!("{id}.{EXT}")) }
/// How Bevy finds a model that is inside a .frand.
pub fn body_model(id: &str) -> String { format!("{SOURCE}://bodies/{id}.{EXT}/body.glb") }
pub fn piece_model(slot: &str, id: &str, body: &str) -> String { format!("{SOURCE}://pieces/{slot}/{id}.{EXT}/{body}.glb") }

type Zip = zip::ZipArchive<fs::File>;
fn zip_of(p: &Path) -> Option<Zip> { fs::File::open(p).ok().and_then(|f| zip::ZipArchive::new(f).map_err(|e| eprintln!("FRAND with error {}: {e}", p.display())).ok()) }
pub fn read(p: &Path, entry: &str) -> Option<Vec<u8>> { let mut z = zip_of(p)?; let mut d = vec![]; z.by_name(entry).ok()?.read_to_end(&mut d).ok()?; Some(d) }
pub fn read_json(p: &Path, entry: &str) -> Option<Value> { serde_json::from_slice(&read(p, entry)?).map_err(|e| eprintln!("FRAND with error {}/{entry}: {e}", p.display())).ok() }
/// Names and sizes of what is inside.
pub fn entries(p: &Path) -> Vec<(String, u64)> {
    let Some(mut z) = zip_of(p) else { return vec![] };
    (0..z.len()).filter_map(|i| { let f = z.by_index(i).ok()?; Some((f.name().ok()?.to_string(), f.size())) }).collect()
}
/// Saves next to it and only renames at the end: if something fails, nothing is left half done.
pub fn write(p: &Path, files: &BTreeMap<String, Vec<u8>>) -> Result<(), String> {
    let tmp = p.with_extension("tmp");
    let makes = || -> Result<(), Box<dyn std::error::Error>> {
        fs::create_dir_all(p.parent().ok_or("no folder")?)?; let mut z = zip::ZipWriter::new(fs::File::create(&tmp)?);
        for (n, d) in files { z.start_file(n.as_str(), zip::write::SimpleFileOptions::default())?; z.write_all(d)? } z.finish()?; Ok(fs::rename(&tmp, p)?)
    };
    makes().map_err(|e| { let _ = fs::remove_file(&tmp); format!("could not save: {e}") })
}
fn listing(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut r: Vec<_> = fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|x| x == EXT)).filter_map(|p| Some((p.file_stem()?.to_str()?.to_string(), p))).collect();
    r.sort(); r
}
/// The body kinds: id -> body.json.
pub fn bodies() -> crate::body::Files { listing(&folder().join("bodies")).into_iter().filter_map(|(id, p)| Some((id, read_json(&p, "body.json")?))).collect() }
/// The pieces: (slot, id) -> piece.json. The file's place and name must say the same as the file.
pub fn pieces() -> BTreeMap<(String, String), Value> {
    let mut r = BTreeMap::new();
    for s in fs::read_dir(folder().join("pieces")).into_iter().flatten().flatten() {
        let slot = s.file_name().to_string_lossy().to_string();
        for (id, p) in listing(&s.path()) { if let Some(j) = read_json(&p, "piece.json") {
            if j["slot"] == *slot && j["id"] == *id { r.insert((slot.clone(), id), j); } else { eprintln!("FRAND {}: it says it is {}/{}", p.display(), j["slot"], j["id"]) }
        } }
    }
    r
}
/// What the program needs to know about a body: its own character.json on top of what it inherits.
pub fn character(chain: &[String]) -> Value {
    let mut r = serde_json::Map::new();
    for id in chain.iter().rev() { if let Some(Value::Object(j)) = read_json(&body_file(id), "character.json") { r.extend(j) } }
    Value::Object(r)
}
/// The drawings that came later: folder, code and file.
pub fn loose_drawings() -> Vec<(String, String, PathBuf)> {
    let mut r: Vec<_> = fs::read_dir(folder().join("drawings")).into_iter().flatten().flatten().flat_map(|s| { let f = s.file_name().to_string_lossy().to_string(); listing(&s.path()).into_iter().map(move |(id, p)| (f.clone(), id, p)) }).collect(); r.sort(); r
}
/// The drawings of every body: "iris/rays" -> png.
pub fn drawings() -> Vec<(String, Vec<u8>)> {
    let mut r = vec![];
    for (_, p) in listing(&folder().join("bodies")) { for (n, _) in entries(&p) { if let Some(x) = n.strip_prefix("drawings/").and_then(|n| n.strip_suffix(".png")) && let Some(d) = read(&p, &n) { r.push((x.to_string(), d)) } } }
    r
}
/// "pieces/hat/straw.frand/male_body.glb" -> the file and what to read inside it.
fn split(p: &Path) -> Option<(PathBuf, String)> {
    let ps: Vec<&str> = p.components().map(|c| match c { Component::Normal(x) => x.to_str(), _ => None }).collect::<Option<_>>()?;
    let i = ps.iter().position(|x| x.ends_with(&format!(".{EXT}")))?; let inside = ps[i + 1..].join("/");
    (!inside.is_empty()).then(|| (ps[..=i].iter().collect(), inside))
}
struct FrandReader;
impl AssetReader for FrandReader {
    async fn read<'a>(&'a self, path: &'a Path) -> Result<impl Reader + 'a, AssetReaderError> {
        split(path).and_then(|(f, n)| read(&folder().join(f), &n)).map(VecReader::new).ok_or_else(|| AssetReaderError::NotFound(path.to_path_buf()))
    }
    async fn read_meta<'a>(&'a self, path: &'a Path) -> Result<impl Reader + 'a, AssetReaderError> { Err::<VecReader, _>(AssetReaderError::NotFound(path.to_path_buf())) }
    async fn read_directory<'a>(&'a self, path: &'a Path) -> Result<Box<PathStream>, AssetReaderError> { Err(AssetReaderError::NotFound(path.to_path_buf())) }
    async fn is_directory<'a>(&'a self, _: &'a Path) -> Result<bool, AssetReaderError> { Ok(false) }
}
pub fn source() -> AssetSourceBuilder { AssetSourceBuilder::new(|| Box::new(FrandReader)) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn path_splits_at_the_frand() {
        let s = |p: &str| split(Path::new(p)).map(|(a, b)| (a.to_string_lossy().to_string(), b));
        assert_eq!(s("pieces/hat/straw.frand/male_body.glb"), Some(("pieces/hat/straw.frand".into(), "male_body.glb".into()))); assert_eq!(s("bodies/h.frand/drawings/iris/a.png"), Some(("bodies/h.frand".into(), "drawings/iris/a.png".into())));
        for p in ["pieces/hat/straw.glb", "a.frand", "../a.frand/b.glb", "/a.frand/b.glb", ""] { assert_eq!(s(p), None, "{p}") }
    }
    #[test] fn writes_and_reads() {
        let d = std::env::temp_dir().join(format!("frand_rw_{}", std::process::id())); let p = d.join("x/a.frand"); let f: BTreeMap<String, Vec<u8>> = [("piece.json".into(), b"{}".to_vec()), ("a.glb".into(), vec![7; 5000])].into();
        write(&p, &f).unwrap(); assert_eq!(read(&p, "a.glb").unwrap(), f["a.glb"]); assert_eq!(read(&p, "b.glb"), None); assert_eq!(entries(&p).len(), 2); assert_eq!(fs::read_dir(d.join("x")).unwrap().count(), 1, "nothing is left over"); fs::remove_dir_all(&d).unwrap();
    }
    #[test] fn child_numbers_win() { let c = character(&["female_body".into(), "human_body".into(), "body".into()]); assert!(c["parts"].is_array() && c["root"].is_object() && c["colliders"].is_array()); assert!(c["parts"].as_array().unwrap().iter().all(|p| p.get("variants").is_none()), "the pieces live in their own files"); }
    /// Only .frand: no loose model or data of the character is left in the app.
    #[test] fn nothing_outside() {
        fn look(d: &Path, r: &mut Vec<PathBuf>) { for f in fs::read_dir(d).into_iter().flatten().flatten() { let p = f.path(); if p.is_dir() { look(&p, r) } else if p.extension().is_some_and(|x| x == "glb") { r.push(p) } } }
        let mut r = vec![]; for f in fs::read_dir(crate::standalone::assets()).unwrap().flatten() { if f.file_name() == "pieces" { continue } let p = f.path(); if p.is_dir() { look(&p, &mut r) } else if p.extension().is_some_and(|x| x == "glb") { r.push(p) } } // "pieces": old folder, may hold someone's originals
        assert!(r.is_empty(), "{r:?}");
    }
}
