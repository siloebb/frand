//! Camera parecida com a do Blender.
//!   dois dedos (ou arrastar)     gira
//!   shift + dois dedos           move
//!   ctrl/cmd + dois dedos, pinca aproxima (rodinha do mouse tambem)
use crate::{painel::Tela, Estado};
use bevy::{input::{gestures::PinchGesture, mouse::{MouseMotion, MouseScrollUnit, MouseWheel}}, prelude::*};

#[derive(Component)] pub struct Olhar;
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Vista { pub giro: f32, pub inclina: f32, pub zoom: f32, pub alvo: Vec3 }
impl Default for Vista { fn default() -> Self { Self { giro: 0.35, inclina: 0.08f32.atan(), zoom: 1.6, alvo: Vec3::new(0.0, 0.5, 0.0) } } }
pub const LIMITE: f32 = 1.5; // quase de cima / quase de baixo: passando disso a imagem viraria de ponta-cabeca
const CAMPO: f32 = std::f32::consts::FRAC_PI_4; // abertura padrao da camera do Bevy
impl Vista {
    pub fn lugar(&self) -> Transform {
        let (s, c) = self.inclina.sin_cos();
        Transform::from_translation(self.alvo + Vec3::new(self.giro.sin() * c, s, self.giro.cos() * c) * self.zoom).looking_at(self.alvo, Vec3::Y)
    }
    /// d: quanto os dedos andaram, em pixels (x para a direita, y para baixo). O boneco acompanha os dedos.
    pub fn girar(&mut self, d: Vec2) {
        self.giro = (self.giro - d.x * 0.006 + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        self.inclina = (self.inclina + d.y * 0.006).clamp(-LIMITE, LIMITE);
    }
    pub fn mover(&mut self, d: Vec2, altura_janela: f32) {
        let t = self.lugar(); let k = 2.0 * self.zoom * (CAMPO / 2.0).tan() / altura_janela.max(1.0); // um pixel, em tamanho do mundo
        self.alvo = (self.alvo - t.right() * (d.x * k) + t.up() * (d.y * k)).clamp(Vec3::splat(-2.0), Vec3::splat(3.0));
    }
    /// positivo aproxima
    pub fn aproximar(&mut self, d: f32) { self.zoom = (self.zoom * (-d).exp()).clamp(0.25, 6.0) }
}

pub fn mexe(
    mut est: ResMut<Estado>, tela: Res<Tela>, mut comecou_fora: Local<bool>, teclas: Res<ButtonInput<KeyCode>>, botoes: Res<ButtonInput<MouseButton>>,
    mut rodas: MessageReader<MouseWheel>, mut pinca: MessageReader<PinchGesture>, mut anda: MessageReader<MouseMotion>,
) {
    let rodas: Vec<_> = rodas.read().copied().collect(); let pinca: f32 = pinca.read().map(|x| x.0).sum(); let anda: Vec2 = anda.read().map(|m| m.delta).sum();
    if botoes.any_just_pressed([MouseButton::Left, MouseButton::Middle]) { *comecou_fora = !tela.livre }
    if !tela.livre { return } // o mouse esta no painel
    let alt = tela.altura;
    let shift = teclas.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let ctrl = teclas.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight, KeyCode::SuperLeft, KeyCode::SuperRight]);
    let mut v = est.vista;
    let gesto = |v: &mut Vista, d: Vec2| if shift { v.mover(d, alt) } else if ctrl { v.aproximar(-d.y * 0.005) } else { v.girar(d) };
    for r in rodas {
        match r.unit {
            MouseScrollUnit::Pixel => gesto(&mut v, Vec2::new(r.x, r.y)),      // trackpad
            MouseScrollUnit::Line => v.aproximar((r.y + r.x) * 0.12),          // rodinha (o macOS troca x e y com shift)
        }
    }
    if botoes.any_pressed([MouseButton::Left, MouseButton::Middle]) && !*comecou_fora && anda != Vec2::ZERO { gesto(&mut v, anda) }
    if pinca != 0.0 { v.aproximar(pinca * 1.2) }
    if v != est.vista { est.vista = v }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// onde um ponto do mundo cai na tela (x direita, y baixo), em pixels
    fn tela(v: &Vista, p: Vec3) -> Vec2 {
        let q = v.lugar().to_matrix().inverse().transform_point3(p); let k = 720.0 / (2.0 * (CAMPO / 2.0).tan());
        Vec2::new(q.x / -q.z * k, -q.y / -q.z * k)
    }
    #[test] fn boneco_acompanha_os_dedos_ao_girar() {
        let (a, mut b) = (Vista::default(), Vista::default()); b.girar(Vec2::new(20.0, 0.0));
        let frente = a.alvo + (a.lugar().translation - a.alvo).normalize() * 0.1;
        assert!(tela(&b, frente).x > tela(&a, frente).x + 1.0);
        let mut c = a; c.girar(Vec2::new(0.0, 20.0)); assert!(tela(&c, frente).y > tela(&a, frente).y + 1.0);
    }
    #[test] fn mover_anda_o_mesmo_tanto_que_os_dedos() {
        let mut v = Vista { giro: 1.1, inclina: 0.4, ..default() }; let p = v.alvo; let a = tela(&v, p);
        v.mover(Vec2::new(30.0, -12.0), 720.0); let d = tela(&v, p) - a;
        assert!((d - Vec2::new(30.0, -12.0)).length() < 0.2, "{d:?}");
    }
    #[test] fn limites() {
        let mut v = Vista::default();
        for _ in 0..500 { v.girar(Vec2::new(37.0, 50.0)); v.aproximar(1.0); }
        assert!(v.inclina <= LIMITE && v.zoom >= 0.25 && v.giro.abs() <= std::f32::consts::PI + 1e-4 && v.lugar().is_finite());
        for _ in 0..500 { v.girar(Vec2::new(-37.0, -50.0)); v.aproximar(-1.0); }
        assert!(v.inclina >= -LIMITE && v.zoom <= 6.0 && v.lugar().is_finite());
    }
    #[test] fn aproximar_positivo_chega_perto() { let mut v = Vista::default(); v.aproximar(0.2); assert!(v.zoom < Vista::default().zoom); }
}
