//! Window interface: panel on the left, built from the base (bodies, regions, slots), a bar at the bottom and the puppet in the rest.
use crate::{base::{Base, Bases}, camera::{self, CamView, Gaze}, lang::{self, pretty, tr}, State};
use bevy::{camera::{CameraOutputMode, Viewport, visibility::RenderLayers}, core_pipeline::tonemapping::Tonemapping, prelude::*, render::render_resource::BlendState, window::PrimaryWindow};
use bevy_egui::{egui::{self, RichText}, EguiContexts, EguiGlobalSettings, PrimaryEguiContext};

#[derive(Resource, Default)]
pub struct Screen { pub free: bool, pub height: f32, ready: bool }
pub const GRAY: egui::Color32 = egui::Color32::from_gray(160);

/// Interface-only camera, above the puppet's. That way the puppet's camera can use just the middle of the window.
pub fn opens(mut c: Commands, mut conf: ResMut<EguiGlobalSettings>) {
    conf.auto_create_primary_context = false;
    c.spawn((PrimaryEguiContext, Camera3d::default(), Tonemapping::None, Msaa::Off, RenderLayers::none(), Camera {
        order: 1, clear_color: ClearColorConfig::Custom(Color::NONE),
        output_mode: CameraOutputMode::Write { blend_state: Some(BlendState::ALPHA_BLENDING), clear_color: ClearColorConfig::None }, ..default()
    }));
}
fn title(ui: &mut egui::Ui, t: &str) { ui.label(RichText::new(tr(t)).strong().size(15.0)); ui.add_space(2.0); }
/// A block with its own background: one subject in each.
fn card<R>(ui: &mut egui::Ui, inside: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.add_space(2.0);
    egui::Frame::new().fill(egui::Color32::from_gray(37)).corner_radius(6).inner_margin(egui::Margin { left: 10, right: 10, top: 8, bottom: 10 }).show(ui, |ui| { ui.set_width(ui.available_width()); inside(ui) }).inner
}
fn color32(c: [f32; 3]) -> egui::Color32 { let s = Srgba::from(LinearRgba::rgb(c[0], c[1], c[2])); egui::Color32::from_rgb((s.red * 255.0) as u8, (s.green * 255.0) as u8, (s.blue * 255.0) as u8) }
/// "eye_L" -> "Eye (left)", in the chosen language.
pub fn region_name(base: &Base, id: &str) -> String {
    let Some(r) = base.regions.get(id) else { return id.into() };
    let n = tr(pretty(&r.name));
    match r.side.as_str() { "L" => tr(format!("{n} (left)")), "R" => tr(format!("{n} (right)")), _ => n }
}

pub fn panel(mut ctx: EguiContexts, mut est: ResMut<State>, bases: Res<Bases>, mut screen: ResMut<Screen>, mut cams: Query<&mut Camera, With<Gaze>>, win: Query<&Window, With<PrimaryWindow>>) -> Result {
    let (ctx, est, screen) = (ctx.ctx_mut()?.clone(), &mut *est, &mut *screen);
    if !screen.ready {
        screen.ready = true;
        ctx.all_styles_mut(|s| { s.spacing.item_spacing = egui::vec2(6.0, 6.0); s.spacing.button_padding = egui::vec2(8.0, 4.0); s.spacing.interact_size.y = 26.0; s.visuals.override_text_color = Some(egui::Color32::from_gray(222)); s.visuals.selection.bg_fill = egui::Color32::from_rgb(52, 108, 176); });
    }
    let Some(base) = bases.0.get(est.base).cloned() else { return Ok(()) };
    let mut root = egui::Ui::new(ctx.clone(), "window".into(), egui::UiBuilder::new().layer_id(egui::LayerId::background()).max_rect(ctx.viewport_rect()));
    let mut hover = None;
    egui::Panel::left("panel").resizable(true).default_size(340.0).size_range(300.0..=460.0).show(&mut root, |ui| {
        ui.add_space(8.0);
        // base and body: one button each, from the files
        if bases.0.len() > 1 { ui.horizontal_wrapped(|ui| { for (i, b) in bases.0.iter().enumerate() { if ui.add(egui::Button::new(tr(&b.title)).selected(est.base == i)).clicked() && est.base != i { est.base = i; est.body = b.bodies[0].id.clone(); est.animation = None } } }); }
        else { ui.label(RichText::new(tr(&base.title)).strong().size(17.0)); }
        ui.horizontal(|ui| {
            let n = base.bodies.len(); let w = (ui.available_width() - ui.spacing().item_spacing.x * (n - 1) as f32) / n as f32;
            for b in &base.bodies { if ui.add_sized([w.floor(), 30.0], egui::Button::new(tr(&b.title)).selected(est.body == b.id)).clicked() && est.body != b.id { est.body = b.id.clone(); est.animation = None } }
        });
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin { left: 2, right: 12, top: 0, bottom: 12 }).show(ui, |ui| {
                card(ui, |ui| {
                    title(ui, "Skin");
                    ui.horizontal(|ui| { ui.label(tr("Color")); ui.color_edit_button_rgb(&mut est.skin); if ui.button(tr("Default")).clicked() { est.skin = base.skin } });
                });
                card(ui, |ui| {
                    title(ui, "Body regions");
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new(tr("Show colors")).selected(est.regions)).clicked() { est.regions = !est.regions }
                        if ui.add_enabled(!est.hidden.is_empty(), egui::Button::new(tr("Show all"))).clicked() { est.hidden.clear() }
                    });
                    ui.label(RichText::new(tr("Click a region to hide it.")).color(GRAY).size(12.0));
                    let Some(body) = base.body(&est.body) else { return };
                    for g in &base.groups {
                        let mine: Vec<&String> = body.regions.iter().filter(|r| base.regions.get(*r).is_some_and(|x| &x.group == g)).collect();
                        if mine.is_empty() { continue }
                        egui::CollapsingHeader::new(format!("{} ({})", tr(pretty(g)), mine.len())).id_salt(format!("g_{g}")).default_open(g == "face").show(ui, |ui| {
                            for r in mine {
                                let off = est.hidden.contains(r);
                                let a = ui.horizontal(|ui| {
                                    let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                                    ui.painter().rect_filled(rect, 3.0, if off { egui::Color32::from_gray(70) } else { color32(base.regions[r].color) });
                                    let t = RichText::new(region_name(&base, r)); ui.add(egui::Button::new(if off { t.color(GRAY).strikethrough() } else { t }).frame_when_inactive(false))
                                }).inner;
                                if a.hovered() { hover = Some(r.clone()) }
                                if a.clicked() { if off { est.hidden.remove(r); } else { est.hidden.insert(r.clone()); } }
                            }
                        });
                    }
                });
                card(ui, |ui| {
                    title(ui, "Slots");
                    for s in &base.slots { ui.horizontal(|ui| { ui.label(tr(&s.title)); ui.label(RichText::new(tr("nothing yet")).color(GRAY)); }); }
                });
                card(ui, |ui| {
                    title(ui, "Visual");
                    ui.horizontal(|ui| { if ui.add(egui::Button::new(tr("Cel shading")).selected(est.cel.on)).clicked() { est.cel.on = !est.cel.on } });
                    ui.horizontal(|ui| {
                        ui.label(tr("Language"));
                        for (code, name) in lang::all() { if ui.add(egui::Button::new(name).selected(lang::now() == code)).clicked() { lang::set(&code) } }
                    });
                });
            });
        });
    });
    if est.hover != hover { est.hover = hover }
    egui::Panel::bottom("bar").resizable(false).show(&mut root, |ui| {
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.set_row_height(26.0); ui.label(RichText::new(tr("Animation")).strong());
            if ui.add(egui::Button::new(tr("Still")).selected(est.animation.is_none())).clicked() { est.animation = None }
            for a in base.body(&est.body).map(|b| b.animations.clone()).unwrap_or_default() { if ui.add(egui::Button::new(tr(pretty(&a))).selected(est.animation.as_ref() == Some(&a))).clicked() { est.animation = Some(a) } }
            ui.add_space(8.0); ui.separator(); ui.add_space(8.0);
            ui.label(RichText::new(tr("Camera")).strong());
            for (t, g, i) in [("Front", 0.0, 0.0), ("Side", 1.571, 0.0), ("Back", std::f32::consts::PI, 0.0), ("Top", 0.0, camera::BOUND)] { if ui.button(tr(t)).clicked() { est.view.yaw = g; est.view.tilt = i } }
            if ui.button(tr("Face")).clicked() { est.view = CamView { zoom: 0.45, target: Vec3::new(0.0, 0.87, 0.0), ..default() } }
            if ui.button(tr("Center")).clicked() { est.view = CamView::default() }
        });
        ui.add_space(4.0);
    });
    // the puppet takes what is left
    let stage = root.available_rect_before_wrap(); let Ok(j) = win.single() else { return Ok(()) };
    let mouse = ctx.input(|i| i.pointer.latest_pos());
    screen.free = mouse.is_some_and(|p| stage.contains(p) && ctx.layer_id_at(p).is_none_or(|l| l.order == egui::Order::Background)) && !ctx.egui_is_using_pointer();
    screen.height = stage.height();
    let e = j.scale_factor(); let room = UVec2::new(j.physical_width(), j.physical_height());
    let pos = (Vec2::new(stage.min.x, stage.min.y) * e).as_uvec2().min(room.saturating_sub(UVec2::ONE)); let size = (Vec2::new(stage.width(), stage.height()) * e).as_uvec2().min(room - pos.min(room)).max(UVec2::ONE);
    if room.x > 1 && room.y > 1 { for mut c in &mut cams { c.viewport = Some(Viewport { physical_position: pos, physical_size: size, ..default() }) } }
    Ok(())
}
