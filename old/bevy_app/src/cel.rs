//! Cel shading: banded material (Toon) and an outline made of an inside-out mesh (Outline).
use bevy::{asset::RenderAssetUsages,
    mesh::MeshVertexBufferLayoutRef, pbr::{MaterialPipeline, MaterialPipelineKey}, prelude::*,
    render::render_resource::{AsBindGroup, Extent3d, Face, TextureDimension, TextureFormat, RenderPipelineDescriptor, SpecializedMeshPipelineError},
    shader::ShaderRef,
};

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct Toon {
    #[uniform(0)] pub color: LinearRgba,
    #[uniform(0)] pub shadow: LinearRgba,
    #[uniform(0)] pub light: Vec4,
    #[uniform(0)] pub tweak: Vec4,
    #[uniform(0)] pub glow: Vec4, // x = 1 if it has its own texture, y = 1 if the color comes from the palette
    #[texture(1)] #[sampler(2)] pub palette: Option<Handle<Image>>,
    #[texture(3, dimension = "3d")] #[sampler(4)] pub shadows: Option<Handle<Image>>,
}
impl Material for Toon {
    fn vertex_shader() -> ShaderRef { "shaders/toon.wesl".into() }
    fn fragment_shader() -> ShaderRef { "shaders/toon.wesl".into() }
    fn specialize(_: &MaterialPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        d.primitive.cull_mode = None; Ok(())
    }
}

/// Table with the shadow of any color, for textured pieces (the shader looks it up).
pub fn table(k: &crate::Cel) -> Image {
    let n = 33; let from = |i: usize| (i as f32 / (n - 1) as f32).powf(2.2); let mut px = Vec::with_capacity(n * n * n * 4);
    for b in 0..n { for g in 0..n { for r in 0..n { let s = Srgba::from(shadow(LinearRgba::rgb(from(r), from(g), from(b)), k)); px.extend([s.red, s.green, s.blue, 1.0].map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8)) } } }
    let mut im = Image::new(Extent3d { width: n as u32, height: n as u32, depth_or_array_layers: n as u32 }, TextureDimension::D3, px, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
    im.sampler = bevy::image::ImageSampler::linear(); im
}
/// Outline color: the piece's own, much darker, or the single color.
pub fn line(color: LinearRgba, k: &crate::Cel) -> LinearRgba {
    if !k.own_line { return LinearRgba::rgb(k.line[0], k.line[1], k.line[2]) }
    let c = Oklcha::from(color); let x = LinearRgba::from(Oklcha::new(0.10 + k.line_light * c.lightness, c.chroma * 0.7, c.hue, 1.0)); let v = |x: f32| x.clamp(0.0, 1.0);
    LinearRgba::rgb(v(x.red), v(x.green), v(x.blue))
}
/// Color of the part in shadow. Own: darker and a bit more vivid. Skin and yellow lean to rosy/orange, green and blue to violet,
/// almost nothing on dark colors; white and gray get a light blue tint. Otherwise, the single color multiplied.
pub fn shadow(color: LinearRgba, k: &crate::Cel) -> LinearRgba {
    if !k.own { return LinearRgba::rgb(color.red * k.shadow[0], color.green * k.shadow[1], color.blue * k.shadow[2]) }
    let c = Oklcha::from(color); let (f, l) = (k.strength, c.lightness); let back_to = |g: f32| (c.hue - g).to_radians();
    let warm = back_to(45.0).cos().max(0.0) * l * l; // only skin and light warm colors gain color
    // warm colors turn one way, cold ones the other; red and green stay put
    let wave = |from: f32, until: f32| if (from..until).contains(&c.hue) { ((c.hue - from) / (until - from) * std::f32::consts::PI).sin() } else { 0.0 };
    let spin = 20.0 * wave(140.0, 320.0) - 26.0 * wave(20.0, 140.0);
    let lit = warm * (c.chroma / 0.03).min(1.0); // white stays white; light skin blushes
    let (h, croma) = ((c.hue + spin * l * f).to_radians(), c.chroma * (1.0 + f * (0.06 + 0.15 * warm)) + 0.022 * f * lit);
    let cold = 0.014 * f * l * (1.0 - c.chroma / 0.05).max(0.0); let v = 285f32.to_radians();
    let (a, b) = (croma * h.cos() + cold * v.cos(), croma * h.sin() + cold * v.sin());
    let mut s = Oklaba::new(l * (1.0 - 0.19 * f), a, b, 1.0);
    for _ in 0..40 { // a color the screen cannot show: loses vividness until it fits
        let x = LinearRgba::from(s); if [x.red, x.green, x.blue].iter().all(|v| (-0.0005..=1.0005).contains(v)) { break }
        s.a *= 0.95; s.b *= 0.95;
    }
    let x = LinearRgba::from(s); LinearRgba::rgb(x.red.clamp(0.0, 1.0), x.green.clamp(0.0, 1.0), x.blue.clamp(0.0, 1.0))
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct Outline {
    #[uniform(0)] pub color: LinearRgba,
    #[uniform(0)] pub measure: Vec4, // x = pixels, y = maximum in the world, z = 1 if it has a texture
    #[texture(1)] #[sampler(2)] pub texture: Option<Handle<Image>>,
}
impl Material for Outline {
    fn vertex_shader() -> ShaderRef { "shaders/outline.wesl".into() }
    fn fragment_shader() -> ShaderRef { "shaders/outline.wesl".into() }
    fn enable_prepass() -> bool { false }
    fn enable_shadows() -> bool { false }
    fn specialize(_: &MaterialPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        d.primitive.cull_mode = Some(Face::Front); Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*; use crate::Cel;
    fn all_items() -> Vec<LinearRgba> { let mut v = vec![]; for r in 0..9 { for g in 0..9 { for b in 0..9 { v.push(Srgba::rgb(r as f32 / 8.0, g as f32 / 8.0, b as f32 / 8.0).into()) } } } v }
    #[test] fn shadow_is_always_darker_and_same_family() {
        for f in [0.5, 1.0, 2.0] { for c in all_items() {
            let s = shadow(c, &Cel { strength: f, ..default() }); let (o, p) = (Oklcha::from(c), Oklcha::from(s));
            assert!([s.red, s.green, s.blue].iter().all(|x| x.is_finite() && (0.0..=1.0).contains(x)), "{c:?}");
            assert!(p.lightness <= o.lightness + 0.005, "{f} {c:?} {s:?}");
            let d = (o.hue - p.hue + 540.0).rem_euclid(360.0) - 180.0;
            if o.chroma > 0.06 && p.chroma > 0.02 { assert!(d.abs() < 27.0 * f.max(1.0), "{f} {c:?} {d}") }
        } }
    }
    #[test] fn skin_leans_rosy_and_white_leans_bluish() {
        let d = Cel::default(); let h = |c: &str| { let c = LinearRgba::from(Srgba::hex(c).unwrap()); (Oklcha::from(c), Oklcha::from(shadow(c, &d))) };
        for c in ["#F3BC97", "#FFE0C8", "#8A5A3C"] { let (a, b) = h(c); assert!(b.hue < a.hue - 2.0, "{c} {a:?} {b:?}") }
        let (a, b) = h("#7CB85A"); assert!((b.hue - a.hue).abs() < 20.0, "{a:?} {b:?}"); // green stays green
        let (a, b) = h("#FFFF00"); assert!(b.hue < a.hue - 8.0, "{a:?} {b:?}"); // yellow turns orange, not olive
        let (_, b) = h("#FFFFFF"); assert!(b.chroma > 0.005 && b.chroma < 0.03 && (250.0..310.0).contains(&b.hue), "{b:?}");
    }
    #[test] fn zero_strength_has_no_shadow_and_single_color_multiplies() {
        for c in all_items() { let s = shadow(c, &Cel { strength: 0.0, ..default() }); for (a, b) in [(c.red, s.red), (c.green, s.green), (c.blue, s.blue)] { assert!((a - b).abs() < 0.004, "{c:?} {s:?}") } }
        let s = shadow(LinearRgba::rgb(0.5, 0.5, 1.0), &Cel { own: false, shadow: [0.5, 1.0, 0.1], ..default() }); assert_eq!((s.red, s.green, s.blue), (0.25, 0.5, 0.1));
    }
}
