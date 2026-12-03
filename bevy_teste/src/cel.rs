//! Cel shading: material em faixas (Toon) e contorno por malha virada do avesso (Contorno).
use bevy::{asset::RenderAssetUsages,
    mesh::MeshVertexBufferLayoutRef, pbr::{MaterialPipeline, MaterialPipelineKey}, prelude::*,
    render::render_resource::{AsBindGroup, Extent3d, Face, TextureDimension, TextureFormat, RenderPipelineDescriptor, SpecializedMeshPipelineError},
    shader::ShaderRef,
};

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct Toon {
    #[uniform(0)] pub cor: LinearRgba,
    #[uniform(0)] pub sombra: LinearRgba,
    #[uniform(0)] pub luz: Vec4,
    #[uniform(0)] pub ajuste: Vec4,
    #[uniform(0)] pub brilho: Vec4, // x = 1 se tem textura propria, y = 1 se a cor vem da paleta
    #[texture(1)] #[sampler(2)] pub paleta: Option<Handle<Image>>,
    #[texture(3, dimension = "3d")] #[sampler(4)] pub sombras: Option<Handle<Image>>,
}
impl Material for Toon {
    fn vertex_shader() -> ShaderRef { "shaders/toon.wesl".into() }
    fn fragment_shader() -> ShaderRef { "shaders/toon.wesl".into() }
    fn specialize(_: &MaterialPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        d.primitive.cull_mode = None; Ok(())
    }
}

/// Tabela com a sombra de qualquer cor, para as pecas com textura (o shader procura nela).
pub fn tabela(k: &crate::Cel) -> Image {
    let n = 33; let de = |i: usize| (i as f32 / (n - 1) as f32).powf(2.2); let mut px = Vec::with_capacity(n * n * n * 4);
    for b in 0..n { for g in 0..n { for r in 0..n { let s = Srgba::from(sombra(LinearRgba::rgb(de(r), de(g), de(b)), k)); px.extend([s.red, s.green, s.blue, 1.0].map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8)) } } }
    let mut im = Image::new(Extent3d { width: n as u32, height: n as u32, depth_or_array_layers: n as u32 }, TextureDimension::D3, px, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
    im.sampler = bevy::image::ImageSampler::linear(); im
}
/// Cor do contorno: a da peca bem escura, ou a cor unica.
pub fn linha(cor: LinearRgba, k: &crate::Cel) -> LinearRgba {
    if !k.linha_propria { return LinearRgba::rgb(k.linha[0], k.linha[1], k.linha[2]) }
    let c = Oklcha::from(cor); let x = LinearRgba::from(Oklcha::new(0.10 + k.linha_clara * c.lightness, c.chroma * 0.7, c.hue, 1.0)); let v = |x: f32| x.clamp(0.0, 1.0);
    LinearRgba::rgb(v(x.red), v(x.green), v(x.blue))
}
/// Cor da parte na sombra. Propria: mais escura e um pouco mais viva. Pele e amarelo puxam para o rosado/laranja, verde e azul para o violeta,
/// quase nada nas cores escuras; branco e cinza ganham um azulado leve. Senao, a cor unica multiplicada.
pub fn sombra(cor: LinearRgba, k: &crate::Cel) -> LinearRgba {
    if !k.propria { return LinearRgba::rgb(cor.red * k.sombra[0], cor.green * k.sombra[1], cor.blue * k.sombra[2]) }
    let c = Oklcha::from(cor); let (f, l) = (k.forca, c.lightness); let volta = |g: f32| (c.hue - g).to_radians();
    let quente = volta(45.0).cos().max(0.0) * l * l; // so pele e cores claras quentes ganham cor
    // as cores quentes giram para um lado, as frias para o outro; vermelho e verde ficam parados
    let onda = |de: f32, ate: f32| if (de..ate).contains(&c.hue) { ((c.hue - de) / (ate - de) * std::f32::consts::PI).sin() } else { 0.0 };
    let gira = 20.0 * onda(140.0, 320.0) - 26.0 * onda(20.0, 140.0);
    let claro = quente * (c.chroma / 0.03).min(1.0); // branco continua branco; pele clara cora
    let (h, croma) = ((c.hue + gira * l * f).to_radians(), c.chroma * (1.0 + f * (0.06 + 0.15 * quente)) + 0.022 * f * claro);
    let frio = 0.014 * f * l * (1.0 - c.chroma / 0.05).max(0.0); let v = 285f32.to_radians();
    let (a, b) = (croma * h.cos() + frio * v.cos(), croma * h.sin() + frio * v.sin());
    let mut s = Oklaba::new(l * (1.0 - 0.19 * f), a, b, 1.0);
    for _ in 0..40 { // cor que a tela nao mostra: perde vida ate caber
        let x = LinearRgba::from(s); if [x.red, x.green, x.blue].iter().all(|v| (-0.0005..=1.0005).contains(v)) { break }
        s.a *= 0.95; s.b *= 0.95;
    }
    let x = LinearRgba::from(s); LinearRgba::rgb(x.red.clamp(0.0, 1.0), x.green.clamp(0.0, 1.0), x.blue.clamp(0.0, 1.0))
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct Contorno {
    #[uniform(0)] pub cor: LinearRgba,
    #[uniform(0)] pub medida: Vec4, // x = pixels, y = maximo no mundo, z = 1 se tem textura
    #[texture(1)] #[sampler(2)] pub textura: Option<Handle<Image>>,
}
impl Material for Contorno {
    fn vertex_shader() -> ShaderRef { "shaders/contorno.wesl".into() }
    fn fragment_shader() -> ShaderRef { "shaders/contorno.wesl".into() }
    fn enable_prepass() -> bool { false }
    fn enable_shadows() -> bool { false }
    fn specialize(_: &MaterialPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        d.primitive.cull_mode = Some(Face::Front); Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*; use crate::Cel;
    fn todas() -> Vec<LinearRgba> { let mut v = vec![]; for r in 0..9 { for g in 0..9 { for b in 0..9 { v.push(Srgba::rgb(r as f32 / 8.0, g as f32 / 8.0, b as f32 / 8.0).into()) } } } v }
    #[test] fn sombra_sempre_mais_escura_e_da_mesma_familia() {
        for f in [0.5, 1.0, 2.0] { for c in todas() {
            let s = sombra(c, &Cel { forca: f, ..default() }); let (o, p) = (Oklcha::from(c), Oklcha::from(s));
            assert!([s.red, s.green, s.blue].iter().all(|x| x.is_finite() && (0.0..=1.0).contains(x)), "{c:?}");
            assert!(p.lightness <= o.lightness + 0.005, "{f} {c:?} {s:?}");
            let d = (o.hue - p.hue + 540.0).rem_euclid(360.0) - 180.0;
            if o.chroma > 0.06 && p.chroma > 0.02 { assert!(d.abs() < 27.0 * f.max(1.0), "{f} {c:?} {d}") }
        } }
    }
    #[test] fn pele_puxa_para_o_rosado_e_branco_para_o_azulado() {
        let d = Cel::default(); let h = |c: &str| { let c = LinearRgba::from(Srgba::hex(c).unwrap()); (Oklcha::from(c), Oklcha::from(sombra(c, &d))) };
        for c in ["#F3BC97", "#FFE0C8", "#8A5A3C"] { let (a, b) = h(c); assert!(b.hue < a.hue - 2.0, "{c} {a:?} {b:?}") }
        let (a, b) = h("#7CB85A"); assert!((b.hue - a.hue).abs() < 20.0, "{a:?} {b:?}"); // verde continua verde
        let (a, b) = h("#FFFF00"); assert!(b.hue < a.hue - 8.0, "{a:?} {b:?}"); // amarelo vira alaranjado, nao oliva
        let (_, b) = h("#FFFFFF"); assert!(b.chroma > 0.005 && b.chroma < 0.03 && (250.0..310.0).contains(&b.hue), "{b:?}");
    }
    #[test] fn forca_zero_nao_tem_sombra_e_cor_unica_multiplica() {
        for c in todas() { let s = sombra(c, &Cel { forca: 0.0, ..default() }); for (a, b) in [(c.red, s.red), (c.green, s.green), (c.blue, s.blue)] { assert!((a - b).abs() < 0.004, "{c:?} {s:?}") } }
        let s = sombra(LinearRgba::rgb(0.5, 0.5, 1.0), &Cel { propria: false, sombra: [0.5, 1.0, 0.1], ..default() }); assert_eq!((s.red, s.green, s.blue), (0.25, 0.5, 0.1));
    }
}
