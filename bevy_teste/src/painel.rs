//! Interface da janela: painel com abas na esquerda, barra de movimentos embaixo e o boneco no espaco que sobra.
use crate::{camera::{self, Olhar, Vista}, ficha, medidas::Medidas, propriedade::Valor, Estado, CORPOS};
use bevy::{camera::{CameraOutputMode, Viewport, visibility::RenderLayers}, core_pipeline::tonemapping::Tonemapping, prelude::*, render::render_resource::BlendState, window::PrimaryWindow};
use bevy_egui::{egui::{self, RichText}, EguiContexts, EguiGlobalSettings, PrimaryEguiContext};

#[derive(Clone, Copy, PartialEq, Default, Debug)] pub enum Aba { #[default] Ficha, Corpo, Rosto, Cabelo, Roupa, Visual }
pub const ABAS: [Aba; 6] = [Aba::Ficha, Aba::Corpo, Aba::Rosto, Aba::Cabelo, Aba::Roupa, Aba::Visual];
#[derive(Resource, Default)]
pub struct Tela { pub aba: Aba, lados: bool, pub livre: bool, pub altura: f32, fichas: Vec<String>, pronta: bool }
const CINZA: egui::Color32 = egui::Color32::from_gray(160);
const ROUPAS: [&str; 4] = ["camisa", "calca", "calcado", "luva"]; // ordem no painel; roupa nova que nao estiver aqui vai para o fim
const GRUPOS: [(&str, &[&str]); 4] = [("Geral", &["altura", "cabeca", "pescoco"]), ("Tronco", &["ombro", "tronco", "barriga", "quadril"]), ("Braços", &["braco_comp", "braco_gross", "mao"]), ("Pernas", &["perna_comp", "perna_gross", "pe"])];

/// Nome bonito de um codigo. O que nao esta na lista so ganha letra maiuscula e espacos.
fn nome(id: &str) -> String {
    let t = match id {
        "cabeca" => "Cabeça", "pescoco" => "Pescoço", "braco_comp" | "perna_comp" => "Comprimento", "braco_gross" | "perna_gross" => "Grossura", "mao" => "Mão", "pe" => "Pé",
        "calca" => "Calça", "calcado" => "Calçado", "padrao" => "Padrão", "robo" => "Robô", "longo_retangular" => "Comprido", "aberta_O" => "Aberta", "tras" => "Atrás",
        "duvida" => "Dúvida", "boca_fechada" => "Fechada", "piscar" => "Fechar", "olho_feliz" => "Feliz", "olho_bravo" => "Bravo", "olho_triste" => "Triste", "olho_sono" => "Sono", "olho_susto" => "Susto",
        "sobr_sobe" => "Subir", "sobr_brava" => "Brava", "sobr_triste" => "Triste", "boca_sorriso" => "Sorriso", "boca_riso" => "Riso", "boca_triste" => "Triste", "boca_brava" => "Brava", "boca_susto" => "Susto", "boca_reta" => "Reta", "olhar_esq" => "Para a esquerda", "olhar_dir" => "Para a direita", "olhar_cima" => "Para cima", "olhar_baixo" => "Para baixo",
        _ => { let mut c = id.replace('_', " ").chars().collect::<Vec<_>>(); if let Some(x) = c.first_mut() { *x = x.to_ascii_uppercase() } return c.into_iter().collect() }
    };
    t.into()
}
/// Camera so da interface, por cima da do boneco. Assim a do boneco pode ocupar so o meio da janela.
pub fn abre(mut c: Commands, mut conf: ResMut<EguiGlobalSettings>) {
    conf.auto_create_primary_context = false;
    c.spawn((PrimaryEguiContext, Camera3d::default(), Tonemapping::None, Msaa::Off, RenderLayers::none(), Camera {
        order: 1, clear_color: ClearColorConfig::Custom(Color::NONE),
        output_mode: CameraOutputMode::Write { blend_state: Some(BlendState::ALPHA_BLENDING), clear_color: ClearColorConfig::None }, ..default()
    }));
}
fn titulo(ui: &mut egui::Ui, t: &str) { ui.add_space(10.0); ui.label(RichText::new(t).strong().size(15.0)); ui.add_space(2.0); }
fn titulo_cor(ui: &mut egui::Ui, t: &str, cor: &mut [f32; 3]) -> bool {
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(t).strong().size(15.0));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.color_edit_button_rgb(cor).changed()).inner
    }).inner
}
/// Botoes do mesmo tamanho, em 3 colunas. Devolve o clicado.
fn opcoes(ui: &mut egui::Ui, atual: Option<&str>, lista: &[String], mostra: fn(&str) -> String) -> Option<String> {
    let (n, sp) = (3, ui.spacing().item_spacing.x); let w = ((ui.available_width() - sp * (n - 1) as f32) / n as f32).floor(); let mut r = None;
    for linha in lista.chunks(n) {
        ui.horizontal(|ui| for x in linha {
            if ui.add_sized([w, 28.0], egui::Button::new(mostra(x)).selected(atual == Some(x.as_str())).truncate()).clicked() { r = Some(x.clone()) }
        });
    }
    r
}
/// Linhas "nome | controle deslizante", alinhadas.
fn deslizes(ui: &mut egui::Ui, id: &str, linhas: &mut [(String, f32, f32, f32, bool)]) -> Option<usize> {
    let mut mudou = None; let largura = ui.available_width();
    egui::Grid::new(id).num_columns(2).spacing([8.0, 6.0]).min_col_width(104.0).show(ui, |ui| {
        ui.spacing_mut().slider_width = (largura - 104.0 - 8.0 - 62.0).max(60.0);
        for (i, (t, v, a, z, livre)) in linhas.iter_mut().enumerate() {
            ui.label(t.as_str());
            if ui.add_enabled(*livre, egui::Slider::new(v, *a..=*z).fixed_decimals(2)).changed() { mudou = Some(i) }
            ui.end_row();
        }
    });
    mudou
}
fn com_nenhuma(med: &Medidas, b: &str) -> Vec<String> { std::iter::once("nenhuma".to_string()).chain(med.roupas[b].cobre.keys().cloned()).collect() }

fn aba_ficha(ui: &mut egui::Ui, est: &mut Estado, med: &mut Medidas, fichas: &mut Vec<String>) {
    titulo(ui, "Salvar personagem");
    ui.horizontal(|ui| {
        let w = ui.available_width() - 120.0;
        ui.add_sized([w, 28.0], egui::TextEdit::singleline(&mut est.nome).hint_text("nome do personagem").vertical_align(egui::Align::Center));
        let n = ficha::nome_limpo(&est.nome); let ja = fichas.contains(&n);
        if ui.add_enabled_ui(!n.is_empty(), |ui| ui.add_sized([112.0, 28.0], egui::Button::new(if ja { "Salvar por cima" } else { "Salvar" }))).inner.clicked() {
            est.recado = match ficha::salva(&n, est, med) { Ok(t) => t, Err(e) => format!("nao salvou: {e}") };
            *fichas = ficha::lista();
        }
    });
    if !est.recado.is_empty() { ui.add_space(4.0); ui.label(RichText::new(est.recado.clone()).italics().color(CINZA)); }
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Abrir").strong().size(15.0));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| if ui.small_button("Atualizar lista").clicked() { *fichas = ficha::lista() });
    });
    let atual = est.nome.clone();
    if let Some(n) = opcoes(ui, Some(&atual), fichas, |x| x.to_string()) {
        est.recado = match ficha::carrega(&n, est, med) { Ok(t) => t, Err(e) => format!("nao carregou {n}: {e}") };
        est.nome = n;
    }
}
fn pecas(ui: &mut egui::Ui, est: &mut Estado, quais: &[&str]) {
    for b in quais {
        titulo(ui, &nome(b)); let vs = est.variantes.get(*b).cloned().unwrap_or_default(); let at = est.escolha.get(*b).cloned();
        if let Some(v) = opcoes(ui, at.as_deref(), &vs, nome) { est.escolha.insert(b.to_string(), v); }
    }
}
/// Cores e numeros de uma parte. O que aparece vem do arquivo de propriedades.
fn propriedades(ui: &mut egui::Ui, est: &mut Estado, med: &Medidas, parte: &str) {
    if !med.props.iter().any(|d| d.parte == parte) { return }
    egui::CollapsingHeader::new("Cores e detalhes").id_salt(format!("p_{parte}")).default_open(matches!(parte, "cabelo")).show(ui, |ui| {
        for d in med.props.iter().filter(|d| d.parte == parte) {
            let v = d.valor(&est.props);
            if let Valor::Numero(n) = v {
                let mut l = [(d.nome.clone(), n, d.faixa.0, d.faixa.1, true)];
                if deslizes(ui, &format!("{parte}{}", d.id), &mut l).is_some() { d.por(&mut est.props, Valor::Numero(l[0].1)) }
                continue
            }
            ui.horizontal(|ui| {
                let mut liga = v != Valor::Nada; let mut c = if let Valor::Cor(c) = v { c } else { d.liga };
                let mudou = if d.tipo == "cor_opcional" { ui.checkbox(&mut liga, d.nome.as_str()).changed() } else { ui.label(d.nome.as_str()); false };
                let pegou = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| liga && ui.color_edit_button_rgb(&mut c).changed()).inner;
                if mudou || pegou { d.por(&mut est.props, if liga { Valor::Cor(c) } else { Valor::Nada }) }
            });
        }
        if ui.button("Voltar ao normal").clicked() { for d in med.props.iter().filter(|d| d.parte == parte) { d.por(&mut est.props, d.padrao) } }
    });
}
fn aba_corpo(ui: &mut egui::Ui, est: &mut Estado, med: &mut Medidas) {
    let mut p = est.pele; if titulo_cor(ui, "Pele", &mut p) { est.pele = p }
    for (g, ks) in GRUPOS {
        titulo(ui, g);
        let mut l: Vec<_> = ks.iter().filter_map(|k| med.faixa.iter().find(|x| x.0 == *k)).map(|(k, a, z)| (nome(k), med.valor[k], *a, *z, true)).collect();
        if let Some(i) = deslizes(ui, g, &mut l) { let k = ks[i].to_string(); med.valor.insert(k, l[i].1); }
    }
    ui.add_space(8.0);
    if ui.add_sized([ui.available_width(), 28.0], egui::Button::new("Voltar as medidas ao normal")).clicked() { med.medir(&[]) }
    pecas(ui, est, &["mao", "pe"]);
}
fn aba_rosto(ui: &mut egui::Ui, est: &mut Estado, med: &Medidas, lados: &mut bool) {
    let ex = &med.expressoes;
    titulo(ui, "Expressão"); let agora = ex.limpa(&est.rosto);
    let at = ex.prontas.iter().find(|x| *x.1 == agora).map(|x| x.0.clone());
    if let Some(n) = opcoes(ui, at.as_deref(), &ex.prontas.keys().cloned().collect::<Vec<_>>(), nome) { ex.expressa(&mut est.rosto, &ex.prontas[&n]) }
    ui.add_space(6.0);
    egui::CollapsingHeader::new("Ajuste fino").show(ui, |ui| {
        ui.checkbox(lados, "Um lado de cada vez");
        for (g, p) in [("Olhar", "olhar_"), ("Sobrancelhas", "sobr_"), ("Pálpebras", "olho_"), ("Boca", "boca_"), ("Piscar", "piscar_")] {
            titulo(ui, g);
            // cada linha mexe num controle ou, com os dois lados juntos, no par
            let mut linhas: Vec<(String, Vec<String>)> = vec![];
            for k in ex.controles.iter().filter(|k| k.starts_with(p) && !ex.fala.contains(k)) {
                let par = k.strip_suffix("_E").or(k.strip_suffix("_D"));
                match par {
                    Some(b) if !*lados => if k.ends_with("_E") { linhas.push((nome(b), vec![k.clone(), format!("{b}_D")])) },
                    Some(b) => linhas.push((format!("{} {}", nome(b), if k.ends_with("_E") { "esq." } else { "dir." }), vec![k.clone()])),
                    None => linhas.push((nome(k), vec![k.clone()])),
                }
            }
            let livre = p != "piscar_" || !est.piscar;
            let mut l: Vec<_> = linhas.iter().map(|(t, ks)| (t.clone(), est.rosto.get(&ks[0]).copied().unwrap_or(0.0), 0.0, 1.0, livre)).collect();
            if let Some(i) = deslizes(ui, p, &mut l) { for k in &linhas[i].1 { est.rosto.insert(k.clone(), l[i].1); } }
            if !livre { ui.label(RichText::new("Para mexer, desligue Piscar (barra de baixo).").size(12.5).color(CINZA)); }
        }
    });
    if let Some((at, cor)) = est.roupa.get("sobrancelha").cloned() {
        let mut c = cor; if titulo_cor(ui, "Sobrancelha", &mut c) { est.roupa.get_mut("sobrancelha").unwrap().1 = c }
        if let Some(v) = opcoes(ui, Some(&at), &com_nenhuma(med, "sobrancelha"), nome) { est.roupa.get_mut("sobrancelha").unwrap().0 = v }
        if let Some(c) = est.roupa.get("cabelo-base").map(|x| x.1) && ui.add_sized([ui.available_width(), 28.0], egui::Button::new("Usar a cor do cabelo")).clicked() { est.roupa.get_mut("sobrancelha").unwrap().1 = c }
        propriedades(ui, est, med, "sobrancelha");
    }
    for b in ["olho", "boca", "nariz", "orelha"] { pecas(ui, est, &[b]); propriedades(ui, est, med, b); }
}
fn aba_cabelo(ui: &mut egui::Ui, est: &mut Estado, med: &Medidas) {
    let partes: Vec<String> = med.roupas.keys().filter(|b| b.starts_with("cabelo-")).cloned().collect();
    let Some(cor) = partes.first().and_then(|b| est.roupa.get(b)).map(|x| x.1) else { return };
    let mut c = cor; if titulo_cor(ui, "Cor do cabelo", &mut c) { for b in &partes { if let Some(x) = est.roupa.get_mut(b) { x.1 = c } } }
    titulo(ui, "Penteados prontos");
    let at = med.penteados.iter().find(|(_, p)| p.iter().all(|(b, v)| est.roupa.get(b).is_some_and(|x| &x.0 == v))).map(|x| x.0.clone());
    if let Some(n) = opcoes(ui, at.as_deref(), &med.penteados.keys().cloned().collect::<Vec<_>>(), nome) {
        for (b, v) in &med.penteados[&n] { if let Some(x) = est.roupa.get_mut(b) { x.0 = v.clone() } }
    }
    propriedades(ui, est, med, "cabelo");
    ui.add_space(8.0); ui.separator();
    for b in &partes {
        titulo(ui, &nome(b.trim_start_matches("cabelo-"))); let at = est.roupa[b].0.clone();
        if let Some(v) = opcoes(ui, Some(&at), &com_nenhuma(med, b), nome) { est.roupa.get_mut(b).unwrap().0 = v }
    }
}
fn aba_roupa(ui: &mut egui::Ui, est: &mut Estado, med: &Medidas) {
    let mut tipos: Vec<&String> = med.roupas.keys().filter(|b| !b.starts_with("cabelo-") && *b != "sobrancelha").collect();
    tipos.sort_by_key(|b| ROUPAS.iter().position(|x| x == b).unwrap_or(ROUPAS.len()));
    for b in tipos {
        let Some((at, cor)) = est.roupa.get(b).cloned() else { continue }; let mut c = cor;
        if titulo_cor(ui, &nome(b), &mut c) { est.roupa.get_mut(b).unwrap().1 = c }
        if let Some(v) = opcoes(ui, Some(&at), &com_nenhuma(med, b), nome) { est.roupa.get_mut(b).unwrap().0 = v }
        propriedades(ui, est, med, b);
    }
}
fn aba_visual(ui: &mut egui::Ui, est: &mut Estado) {
    titulo(ui, "Desenho");
    let mut k = est.cel.clone();
    ui.checkbox(&mut k.liga, "Cel shading (cara de desenho)");
    ui.add_enabled_ui(k.liga, |ui| {
        ui.checkbox(&mut k.tres, "Sombra em 3 tons");
        ui.add_space(4.0);
        let mut l = vec![("Contorno".to_string(), k.contorno, 0.0, 6.0, true), ("Tamanho da sombra".into(), k.corte, 0.2, 0.9, true), ("Maciez da sombra".into(), k.maciez, 0.0, 0.25, true), ("Brilho na borda".into(), k.borda, 0.0, 1.0, true)];
        deslizes(ui, "cel", &mut l); (k.contorno, k.corte, k.maciez, k.borda) = (l[0].1, l[1].1, l[2].1, l[3].1);
        titulo_cor(ui, "Cor da sombra", &mut k.sombra);
    });
    if k != est.cel { est.cel = k }
    titulo(ui, "Conferência");
    ui.checkbox(&mut est.por_parte, "Pintar cada parte do corpo de uma cor");
    titulo(ui, "Mexer a câmera");
    for t in ["Girar: dois dedos, ou arrastar", "Mover: shift + dois dedos", "Aproximar: ctrl, cmd ou pinça"] { ui.label(RichText::new(t).color(CINZA)); }
}

pub fn painel(mut ctx: EguiContexts, mut est: ResMut<Estado>, mut med: ResMut<Medidas>, mut tela: ResMut<Tela>, mut cams: Query<&mut Camera, With<Olhar>>, janela: Query<&Window, With<PrimaryWindow>>) -> Result {
    let (ctx, est, med, tela) = (ctx.ctx_mut()?.clone(), &mut *est, &mut *med, &mut *tela);
    if !tela.pronta {
        tela.pronta = true; tela.fichas = ficha::lista();
        ctx.all_styles_mut(|s| { s.spacing.item_spacing = egui::vec2(6.0, 6.0); s.spacing.button_padding = egui::vec2(8.0, 4.0); s.spacing.interact_size.y = 26.0; s.visuals.override_text_color = Some(egui::Color32::from_gray(222)); s.visuals.selection.bg_fill = egui::Color32::from_rgb(52, 108, 176); });
    }
    let mut raiz = egui::Ui::new(ctx.clone(), "janela".into(), egui::UiBuilder::new().layer_id(egui::LayerId::background()).max_rect(ctx.viewport_rect()));
    egui::Panel::left("abas").resizable(true).default_size(340.0).size_range(300.0..=460.0).show(&mut raiz, |ui| {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let w = (ui.available_width() - ui.spacing().item_spacing.x * (CORPOS.len() - 1) as f32) / CORPOS.len() as f32;
            for (n, _) in CORPOS { if ui.add_sized([w.floor(), 30.0], egui::Button::new(format!("Corpo {n}")).selected(est.corpo == n)).clicked() { est.corpo = n.into() } }
        });
        ui.add_space(4.0); ui.separator();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0; ui.spacing_mut().button_padding.x = 2.0; let w = ((ui.available_width() - 15.0) / 6.0).floor();
            for a in ABAS { if ui.add_sized([w, 30.0], egui::Button::new(RichText::new(format!("{a:?}")).size(13.5)).selected(tela.aba == a)).clicked() { tela.aba = a } }
        });
        ui.separator();
        egui::ScrollArea::vertical().id_salt(format!("{:?}", tela.aba)).auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin { left: 2, right: 12, top: 0, bottom: 12 }).show(ui, |ui| match tela.aba {
                Aba::Ficha => aba_ficha(ui, est, med, &mut tela.fichas),
                Aba::Corpo => aba_corpo(ui, est, med),
                Aba::Rosto => aba_rosto(ui, est, med, &mut tela.lados),
                Aba::Cabelo => aba_cabelo(ui, est, med),
                Aba::Roupa => aba_roupa(ui, est, med),
                Aba::Visual => aba_visual(ui, est),
            });
        });
    });
    egui::Panel::bottom("barra").resizable(false).show(&mut raiz, |ui| {
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.set_row_height(26.0); ui.label(RichText::new("Movimento").strong());
            for (v, t) in [(&mut est.anda, "Andar"), (&mut est.piscar, "Piscar"), (&mut est.falar, "Falar"), (&mut est.gira, "Virar"), (&mut est.mola, "Balanço")] { if ui.add(egui::Button::new(t).selected(*v)).clicked() { *v = !*v } }
            ui.add_space(8.0); ui.separator(); ui.add_space(8.0);
            ui.label(RichText::new("Câmera").strong());
            for (t, g, i) in [("Frente", 0.0, 0.0), ("Lado", 1.571, 0.0), ("Costas", 3.1415, 0.0), ("Cima", 0.0, camera::LIMITE)] { if ui.button(t).clicked() { est.vista.giro = g; est.vista.inclina = i } }
            if ui.button("Centralizar").clicked() { est.vista = Vista::default() }
        });
        ui.add_space(4.0);
    });
    // o boneco ocupa o que sobrou
    let palco = raiz.available_rect_before_wrap(); let Ok(j) = janela.single() else { return Ok(()) };
    let mouse = ctx.input(|i| i.pointer.latest_pos());
    tela.livre = mouse.is_some_and(|p| palco.contains(p) && ctx.layer_id_at(p).is_none_or(|l| l.order == egui::Order::Background)) && !ctx.egui_is_using_pointer();
    tela.altura = palco.height();
    let e = j.scale_factor(); let cabe = UVec2::new(j.physical_width(), j.physical_height());
    let pos = (Vec2::new(palco.min.x, palco.min.y) * e).as_uvec2().min(cabe.saturating_sub(UVec2::ONE)); let tam = (Vec2::new(palco.width(), palco.height()) * e).as_uvec2().min(cabe - pos.min(cabe)).max(UVec2::ONE);
    if cabe.x > 1 && cabe.y > 1 { for mut c in &mut cams { c.viewport = Some(Viewport { physical_position: pos, physical_size: tam, ..default() }) } }
    Ok(())
}

/// FOTO_UI=pasta: fotografa a propria janela em cada aba e fecha. So para conferir o layout.
pub fn fotografa(mut n: Local<usize>, mut tela: ResMut<Tela>, mut c: Commands, mut sair: MessageWriter<AppExit>, mut est: ResMut<Estado>, mut janela: Query<&mut Window, With<PrimaryWindow>>) {
    let Ok(dir) = std::env::var("FOTO_UI") else { return };
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    let (aba, q) = (*n / 60, *n % 60); *n += 1;
    if aba < ABAS.len() {
        tela.aba = ABAS[aba];
        if q == 50 { c.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{dir}/aba_{aba}.png"))); }
    } else if aba == ABAS.len() {      // janela pequena e outro corpo
        if q == 0 && let Ok(mut j) = janela.single_mut() { j.resolution.set(820.0, 560.0); est.corpo = "feminino".into() }
        if q == 50 { c.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{dir}/pequena.png"))); }
    } else if q == 40 { sair.write(AppExit::Success); }
}
#[cfg(test)]
mod tests {
    #[test] fn nomes() { assert_eq!(super::nome("manga_longa"), "Manga longa"); assert_eq!(super::nome("tras"), "Atrás"); assert_eq!(super::nome(""), ""); }
    #[test] fn toda_medida_aparece() { let m = crate::Medidas::ler(&crate::CORPOS); for (k, _, _) in &m.faixa { assert!(super::GRUPOS.iter().any(|g| g.1.contains(&k.as_str())), "{k} sem lugar no painel") } assert_eq!(super::GRUPOS.iter().map(|g| g.1.len()).sum::<usize>(), m.faixa.len()); }
}
