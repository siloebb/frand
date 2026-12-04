//! Camera similar to Blender's.
//!  two fingers (or drag)        rotates
//!  shift + two fingers          moves
//!  ctrl/cmd + two fingers, pinch zooms (mouse wheel too)
use crate::{panel::Screen, State};
use bevy::{input::{gestures::PinchGesture, mouse::{MouseMotion, MouseScrollUnit, MouseWheel}}, prelude::*};

#[derive(Component)] pub struct Gaze;
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct CamView { pub yaw: f32, pub tilt: f32, pub zoom: f32, pub target: Vec3 }
impl Default for CamView { fn default() -> Self { Self { yaw: 0.35, tilt: 0.08f32.atan(), zoom: 1.6, target: Vec3::new(0.0, 0.5, 0.0) } } }
pub const BOUND: f32 = 1.5; // almost from above / almost from below: past that the image would flip upside down
const FIELD: f32 = std::f32::consts::FRAC_PI_4; // default field of view of Bevy's camera
impl CamView {
    pub fn place(&self) -> Transform {
        let (s, c) = self.tilt.sin_cos();
        Transform::from_translation(self.target + Vec3::new(self.yaw.sin() * c, s, self.yaw.cos() * c) * self.zoom).looking_at(self.target, Vec3::Y)
    }
    /// d: how far the fingers moved, in pixels (x to the right, y down). The puppet follows the fingers.
    pub fn rotate(&mut self, d: Vec2) {
        self.yaw = (self.yaw - d.x * 0.006 + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        self.tilt = (self.tilt + d.y * 0.006).clamp(-BOUND, BOUND);
    }
    pub fn mover(&mut self, d: Vec2, window_height: f32) {
        let t = self.place(); let k = 2.0 * self.zoom * (FIELD / 2.0).tan() / window_height.max(1.0); // one pixel, in world size
        self.target = (self.target - t.right() * (d.x * k) + t.up() * (d.y * k)).clamp(Vec3::splat(-2.0), Vec3::splat(3.0));
    }
    /// positive zooms in
    pub fn zoom_in(&mut self, d: f32) { self.zoom = (self.zoom * (-d).exp()).clamp(0.1, 6.0) }
}

pub fn moves(
    mut est: ResMut<State>, screen: Res<Screen>, mut started_outside: Local<bool>, keys_down: Res<ButtonInput<KeyCode>>, buttons: Res<ButtonInput<MouseButton>>,
    mut wheels: MessageReader<MouseWheel>, mut pinch: MessageReader<PinchGesture>, mut walk: MessageReader<MouseMotion>,
) {
    let wheels: Vec<_> = wheels.read().copied().collect(); let pinch: f32 = pinch.read().map(|x| x.0).sum(); let walk: Vec2 = walk.read().map(|m| m.delta).sum();
    if buttons.any_just_pressed([MouseButton::Left, MouseButton::Middle]) { *started_outside = !screen.livre }
    if !screen.livre { return } // the mouse is over the panel
    let alt = screen.height;
    let shift = keys_down.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let ctrl = keys_down.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight, KeyCode::SuperLeft, KeyCode::SuperRight]);
    let mut v = est.view;
    let gesture = |v: &mut CamView, d: Vec2| if shift { v.mover(d, alt) } else if ctrl { v.zoom_in(-d.y * 0.005) } else { v.rotate(d) };
    for r in wheels {
        match r.unit {
            MouseScrollUnit::Pixel => gesture(&mut v, Vec2::new(r.x, r.y)),      // trackpad
            MouseScrollUnit::Line => v.zoom_in((r.y + r.x) * 0.12),          // wheel (macOS swaps x and y with shift)
        }
    }
    if buttons.any_pressed([MouseButton::Left, MouseButton::Middle]) && !*started_outside && walk != Vec2::ZERO { gesture(&mut v, walk) }
    if pinch != 0.0 { v.zoom_in(pinch * 1.2) }
    if v != est.view { est.view = v }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// where a world point lands on the screen (x right, y down), in pixels
    fn screen(v: &CamView, p: Vec3) -> Vec2 {
        let q = v.place().to_matrix().inverse().transform_point3(p); let k = 720.0 / (2.0 * (FIELD / 2.0).tan());
        Vec2::new(q.x / -q.z * k, -q.y / -q.z * k)
    }
    #[test] fn puppet_follows_the_fingers_when_turning() {
        let (a, mut b) = (CamView::default(), CamView::default()); b.rotate(Vec2::new(20.0, 0.0));
        let front = a.target + (a.place().translation - a.target).normalize() * 0.1;
        assert!(screen(&b, front).x > screen(&a, front).x + 1.0);
        let mut c = a; c.rotate(Vec2::new(0.0, 20.0)); assert!(screen(&c, front).y > screen(&a, front).y + 1.0);
    }
    #[test] fn panning_moves_as_much_as_the_fingers() {
        let mut v = CamView { yaw: 1.1, tilt: 0.4, ..default() }; let p = v.target; let a = screen(&v, p);
        v.mover(Vec2::new(30.0, -12.0), 720.0); let d = screen(&v, p) - a;
        assert!((d - Vec2::new(30.0, -12.0)).length() < 0.2, "{d:?}");
    }
    #[test] fn bounds() {
        let mut v = CamView::default();
        for _ in 0..500 { v.rotate(Vec2::new(37.0, 50.0)); v.zoom_in(1.0); }
        assert!(v.tilt <= BOUND && v.zoom >= 0.1 && v.yaw.abs() <= std::f32::consts::PI + 1e-4 && v.place().is_finite());
        for _ in 0..500 { v.rotate(Vec2::new(-37.0, -50.0)); v.zoom_in(-1.0); }
        assert!(v.tilt >= -BOUND && v.zoom <= 6.0 && v.place().is_finite());
    }
    #[test] fn positive_zoom_gets_closer() { let mut v = CamView::default(); v.zoom_in(0.2); assert!(v.zoom < CamView::default().zoom); }
}
