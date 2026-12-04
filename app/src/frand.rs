//! The .frand files: everything the app shows comes from them. Each is a zip, read without unpacking anything to disk.
//!  assets/frand/bases/<base>.frand    base.json (bodies, regions, slots) and bodies/<body>.glb
//! Bevy loads the models by "frand://bases/my_pick.frand/bodies/male.glb" (the reader is at the end).
use bevy::asset::io::{AssetReader, AssetReaderError, AssetSourceBuilder, PathStream, Reader, VecReader};
use serde_json::Value;
use std::{fs, io::Read, path::{Component, Path, PathBuf}, sync::LazyLock};

pub const EXT: &str = "frand";
pub const SOURCE: &str = "frand";
/// FRAND=folder uses another one, to check an export before changing the app's.
static FOLDER: LazyLock<PathBuf> = LazyLock::new(|| std::env::var("FRAND").map(PathBuf::from).unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/assets/frand").into()));
pub fn folder() -> &'static Path { &FOLDER }
#[cfg(test)] pub fn base_file(id: &str) -> PathBuf { folder().join("bases").join(format!("{id}.{EXT}")) }
/// How Bevy finds a body that is inside a base.
pub fn body_model(base: &str, body: &str) -> String { format!("{SOURCE}://bases/{base}.{EXT}/bodies/{body}.glb") }

type Zip = zip::ZipArchive<fs::File>;
fn zip_of(p: &Path) -> Option<Zip> { fs::File::open(p).ok().and_then(|f| zip::ZipArchive::new(f).map_err(|e| eprintln!("FRAND with error {}: {e}", p.display())).ok()) }
pub fn read(p: &Path, entry: &str) -> Option<Vec<u8>> { let mut z = zip_of(p)?; let mut d = vec![]; z.by_name(entry).ok()?.read_to_end(&mut d).ok()?; Some(d) }
pub fn read_json(p: &Path, entry: &str) -> Option<Value> { serde_json::from_slice(&read(p, entry)?).map_err(|e| eprintln!("FRAND with error {}/{entry}: {e}", p.display())).ok() }
/// Names of what is inside.
#[cfg(test)] pub fn entries(p: &Path) -> Vec<String> {
    let Some(mut z) = zip_of(p) else { return vec![] };
    (0..z.len()).filter_map(|i| Some(z.by_index(i).ok()?.name().ok()?.to_string())).collect()
}
/// The bases: (id, base.json), sorted. The file's name must be the base's id.
pub fn bases() -> Vec<(String, Value)> {
    let mut r: Vec<_> = fs::read_dir(folder().join("bases")).into_iter().flatten().flatten().map(|f| f.path())
        .filter(|p| p.extension().is_some_and(|x| x == EXT))
        .filter_map(|p| { let id = p.file_stem()?.to_str()?.to_string(); let j = read_json(&p, "base.json")?;
            if j["id"] == *id { Some((id, j)) } else { eprintln!("FRAND {}: it says it is {}", p.display(), j["id"]); None } })
        .collect();
    r.sort_by(|a, b| a.0.cmp(&b.0)); r
}

/// "bases/my_pick.frand/bodies/male.glb" -> the file and what to read inside it.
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
        assert_eq!(s("bases/my_pick.frand/bodies/male.glb"), Some(("bases/my_pick.frand".into(), "bodies/male.glb".into())));
        for p in ["bases/my_pick.glb", "a.frand", "../a.frand/b.glb", "/a.frand/b.glb", ""] { assert_eq!(s(p), None, "{p}") }
    }
    /// Only .frand: no loose model is left in the app's assets.
    #[test] fn nothing_outside() {
        fn look(d: &Path, r: &mut Vec<PathBuf>) { for f in fs::read_dir(d).into_iter().flatten().flatten() { let p = f.path(); if p.is_dir() { look(&p, r) } else if p.extension().is_some_and(|x| x == "glb" || x == "gltf") { r.push(p) } } }
        let mut r = vec![]; look(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/assets")), &mut r); assert!(r.is_empty(), "{r:?}");
    }
    /// Every body the base lists is inside its file.
    #[test] fn bases_have_their_bodies() {
        let bs = bases(); assert!(!bs.is_empty(), "no base: run blender/update.sh");
        for (id, j) in &bs { let inside = entries(&base_file(id)); for b in j["bodies"].as_array().unwrap() { let n = format!("bodies/{}.glb", b["id"].as_str().unwrap()); assert!(inside.contains(&n), "{id}: {n}") } }
    }
}
