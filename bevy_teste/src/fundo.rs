//! Fundo da cena: uma cor, um degrade de duas cores ou uma imagem de assets/fundos. As opcoes prontas moram em assets/fundos.json.
use crate::Estado;
use bevy::{camera::visibility::NoFrustumCulling, prelude::*, render::render_resource::AsBindGroup, shader::ShaderRef};
use std::{fs, path::Path};

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct Pintura {
    #[uniform(0)] cima: LinearRgba,
    #[uniform(0)] baixo: LinearRgba,
    #[uniform(0)] ajuste: Vec4, // x = 1 se tem imagem
    #[texture(1)] #[sampler(2)] imagem: Option<Handle<Image>>,
}
impl Material for Pintura {
    fn vertex_shader() -> ShaderRef { "shaders/fundo.wesl".into() }
    fn fragment_shader() -> ShaderRef { "shaders/fundo.wesl".into() }
    fn enable_prepass() -> bool { false }
    fn enable_shadows() -> bool { false }
}
#[derive(Clone, PartialEq, Debug)]
pub struct Fundo { pub cima: [f32; 3], pub baixo: [f32; 3], pub imagem: Option<String> }
impl Default for Fundo { fn default() -> Self { prontos().remove(0).1 } }

fn cor(v: &serde_json::Value) -> [f32; 3] { let c = LinearRgba::from(Srgba::hex(v.as_str().expect("cor do fundo")).expect("cor do fundo")); [c.red, c.green, c.blue] }
/// Os fundos de fabrica. O primeiro e o padrao.
pub fn prontos() -> Vec<(String, Fundo)> {
    let j: Vec<serde_json::Value> = serde_json::from_str(include_str!("../assets/fundos.json")).expect("fundos.json");
    j.iter().map(|f| (f["nome"].as_str().expect("nome do fundo").to_string(), Fundo { cima: cor(&f["cima"]), baixo: cor(&f["baixo"]), imagem: None })).collect()
}
/// Imagens que estao na pasta, em ordem.
pub fn imagens() -> Vec<String> { lista(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/fundos"))) }
fn lista(p: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(p).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| !n.starts_with('.') && [".png", ".jpg", ".jpeg"].iter().any(|x| n.to_lowercase().ends_with(x))).collect();
    v.sort(); v
}
#[derive(Resource)] pub struct Tela(Handle<Pintura>);
pub fn abre(mut c: Commands, mut malhas: ResMut<Assets<Mesh>>, mut ps: ResMut<Assets<Pintura>>) {
    let h = ps.add(Pintura { cima: LinearRgba::WHITE, baixo: LinearRgba::WHITE, ajuste: Vec4::ZERO, imagem: None });
    c.spawn((Mesh3d(malhas.add(Rectangle::new(1.0, 1.0))), MeshMaterial3d(h.clone()), NoFrustumCulling, Transform::default()));
    c.insert_resource(Tela(h));
}
pub fn pinta(est: Res<Estado>, tela: Res<Tela>, srv: Res<AssetServer>, mut ps: ResMut<Assets<Pintura>>, mut limpa: ResMut<ClearColor>, mut antes: Local<Option<Fundo>>) {
    if antes.as_ref() == Some(&est.fundo) { return }
    let f = est.fundo.clone(); let l = |c: [f32; 3]| LinearRgba::rgb(c[0], c[1], c[2]);
    limpa.0 = l(f.cima).into(); // aparece se a imagem nao abrir
    if let Some(mut p) = ps.get_mut(&tela.0) {
        p.cima = l(f.cima); p.baixo = l(f.baixo); p.ajuste.x = f.imagem.is_some() as u8 as f32;
        p.imagem = f.imagem.as_ref().map(|n| srv.load(format!("fundos/{n}")));
    }
    *antes = Some(f);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn arquivo_de_fabrica_vale() { let p = prontos(); assert!(p.len() > 3); assert_eq!(p[0].1, Fundo::default()); let mut n: Vec<_> = p.iter().map(|x| &x.0).collect(); n.sort(); n.dedup(); assert_eq!(n.len(), p.len()); }
    #[test] fn so_imagens_e_pasta_vazia_nao_quebra() { assert!(lista(Path::new("/nao/existe")).is_empty()); assert!(imagens().iter().all(|n| n.contains('.') && !n.starts_with('.'))); }
}
