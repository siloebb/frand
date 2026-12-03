//! Interface da janela: painel com abas na esquerda, barra de movimentos embaixo e o boneco no espaco que sobra.
use crate::{avulsas::Avulsas, camera::{self, Olhar, Vista}, ficha, fundo, medidas::Medidas, partes::{Campo, Catalogo, Parte, Valor}, Estado, CORPOS};
use bevy::{camera::{CameraOutputMode, Viewport, visibility::RenderLayers}, core_pipeline::tonemapping::Tonemapping, prelude::*, render::render_resource::BlendState, window::PrimaryWindow};
use std::collections::BTreeMap;
use bevy_egui::{egui::{self, RichText}, EguiContexts, EguiGlobalSettings, PrimaryEguiContext};

#[derive(Clone, Copy, PartialEq, Default)] enum Lado { #[default] Dois, E, D }
#[derive(Resource, Default)]
pub struct Tela { pub aba: String, lados: bool, lado: BTreeMap<String, Lado>, pub livre: bool, pub altura: f32, fichas: Vec<String>, fundos: Vec<String>, pronta: bool }
/// As abas fixas e as que as partes pedem.
pub fn abas(cat: &Catalogo) -> Vec<String> {
    let mut r: Vec<String> = ["Ficha", "Corpo", "Rosto"].map(String::from).into();
    for p in &cat.partes { if !r.contains(&p.aba) { r.push(p.aba.clone()) } }
    r.extend(["Visual", "Importar", crate::ver::ABA].map(String::from)); r
}
pub const CINZA: egui::Color32 = egui::Color32::from_gray(160);
const GRUPOS: [(&str, &[&str]); 4] = [("Geral", &["altura", "cabeca", "pescoco"]), ("Tronco", &["ombro", "tronco", "barriga", "quadril"]), ("Braços", &["braco_comp", "braco_gross", "mao"]), ("Pernas", &["perna_comp", "perna_gross", "pe"])];

/// Nome bonito de um codigo. O que nao esta na lista so ganha letra maiuscula e espacos.
pub fn nome(id: &str) -> String {
    let t = match id {
        "cabeca" => "Cabeça", "pescoco" => "Pescoço", "braco_comp" | "perna_comp" => "Comprimento", "braco_gross" | "perna_gross" => "Grossura", "mao" => "Mão", "pe" => "Pé",
        "aneis" => "Anéis", "coracao" => "Coração", "petalas" => "Pétalas",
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
pub fn titulo(ui: &mut egui::Ui, t: &str) { ui.add_space(10.0); ui.label(RichText::new(t).strong().size(15.0)); ui.add_space(2.0); }
fn titulo_cor(ui: &mut egui::Ui, t: &str, cor: &mut [f32; 3]) -> bool {
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(t).strong().size(15.0));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.color_edit_button_rgb(cor).changed()).inner
    }).inner
}
/// Botoes do mesmo tamanho, em 3 colunas: (codigo, nome). Devolve o clicado.
pub fn opcoes(ui: &mut egui::Ui, atual: Option<&str>, lista: &[(String, String)]) -> Option<String> {
    let (n, sp) = (3, ui.spacing().item_spacing.x); let w = ((ui.available_width() - sp * (n - 1) as f32) / n as f32).floor(); let mut r = None;
    for linha in lista.chunks(n) {
        ui.horizontal(|ui| for (x, t) in linha {
            if ui.add_sized([w, 28.0], egui::Button::new(t.as_str()).selected(atual == Some(x.as_str())).truncate()).clicked() { r = Some(x.clone()) }
        });
    }
    r
}
fn com_nome<'a>(l: impl IntoIterator<Item = &'a String>) -> Vec<(String, String)> { l.into_iter().map(|x| (x.clone(), nome(x))).collect() }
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
    if let Some(n) = opcoes(ui, Some(&atual), &fichas.iter().map(|x| (x.clone(), x.clone())).collect::<Vec<_>>()) {
        est.recado = match ficha::carrega(&n, est, med) { Ok(t) => t, Err(e) => format!("nao carregou {n}: {e}") };
        est.nome = n;
    }
}
/// Um campo numa linha. Devolve o valor novo.
fn linha(ui: &mut egui::Ui, id: &str, rotulo: &str, d: &Campo, v: Valor) -> Option<Valor> {
    if let Valor::Numero(n) = v { let mut l = [(rotulo.to_string(), n, d.faixa.0, d.faixa.1, true)]; return deslizes(ui, id, &mut l).map(|_| Valor::Numero(l[0].1)) }
    if let Valor::Opcao(i) = v {
        ui.label(rotulo); let l: Vec<(String, String)> = d.opcoes.iter().map(|x| (x.clone(), nome(x))).collect();
        return opcoes(ui, Some(&d.opcoes[i]), &l).and_then(|x| d.opcoes.iter().position(|o| *o == x)).map(Valor::Opcao)
    }
    ui.horizontal(|ui| {
        let mut liga = v != Valor::Nada; let mut c = if let Valor::Cor(c) = v { c } else { d.liga };
        let mudou = if d.tipo == "cor_opcional" { ui.checkbox(&mut liga, rotulo).changed() } else { ui.label(rotulo); false };
        let pegou = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| liga && ui.color_edit_button_rgb(&mut c).changed()).inner;
        (mudou || pegou).then_some(if liga { Valor::Cor(c) } else { Valor::Nada })
    }).inner
}
/// Campos em grupos, um dentro do outro. Grupo de um campo so vira uma linha com o nome do grupo.
pub fn grupos(ui: &mut egui::Ui, id: &str, nivel: usize, ds: &[(Campo, Valor)], muda: &mut Vec<(Campo, Valor)>) {
    let mut i = 0;
    while i < ds.len() {
        let Some(g) = ds[i].0.grupo.get(nivel).cloned() else { if let Some(v) = linha(ui, &format!("{id}{}", ds[i].0.id), &ds[i].0.nome, &ds[i].0, ds[i].1) { muda.push((ds[i].0.clone(), v)) } i += 1; continue };
        let n = ds[i..].iter().take_while(|x| x.0.grupo.get(nivel) == Some(&g)).count(); let dentro = &ds[i..i + n]; i += n;
        if n == 1 { if let Some(v) = linha(ui, &format!("{id}{}", dentro[0].0.id), &g, &dentro[0].0, dentro[0].1) { muda.push((dentro[0].0.clone(), v)) } }
        else { egui::CollapsingHeader::new(g.as_str()).id_salt(format!("{id}{g}{nivel}")).default_open(true).show(ui, |ui| grupos(ui, id, nivel + 1, dentro, muda)); }
    }
}
/// Uma parte inteira: nome, lado, pecas e os campos da peca escolhida. Nao conhece nenhuma parte pelo nome.
fn parte(ui: &mut egui::Ui, est: &mut Estado, av: &Avulsas, p: &Parte, lado: &mut BTreeMap<String, Lado>) {
    let ss = p.slots(); let l = lado.entry(p.base.clone()).or_default();
    let mexe: Vec<&String> = match l { _ if !p.lados => ss.iter().collect(), Lado::Dois => ss.iter().collect(), Lado::E => vec![&ss[0]], Lado::D => vec![&ss[1]] };
    let uso = est.partes[mexe[0]].clone(); let campos: Vec<(Campo, Valor)> = p.campos(&uso.peca).into_iter().map(|d| (d.clone(), uso.valor(d))).collect(); let mut muda = vec![];
    // a cor principal mora ao lado do nome
    let principal = campos.iter().find(|(d, v)| d.id == "cor" && d.nome == "Cor" && matches!(v, Valor::Cor(_)));
    match principal { Some((d, Valor::Cor(c))) => { let mut c = *c; if titulo_cor(ui, &p.nome, &mut c) { muda.push((d.clone(), Valor::Cor(c))) } } _ => titulo(ui, &p.nome) }
    if p.lados {
        ui.horizontal(|ui| { let w = ((ui.available_width() - 2.0 * ui.spacing().item_spacing.x) / 3.0).floor(); for (x, t) in [(Lado::Dois, "Os dois"), (Lado::E, "Esquerdo"), (Lado::D, "Direito")] { if ui.add_sized([w, 24.0], egui::Button::new(RichText::new(t).size(13.0)).selected(*l == x)).clicked() { *l = x } } });
        if *l == Lado::Dois && est.partes[&ss[0]] != est.partes[&ss[1]] { ui.label(RichText::new("Os lados estão diferentes. Aqui, a mudança vale para os dois.").size(12.5).color(CINZA)); }
        ui.add_space(2.0);
    }
    let mut lista: Vec<(String, String)> = if p.roupa { vec![("nenhuma".into(), "Nenhuma".into())] } else { vec![] };
    lista.extend(p.variantes.iter().filter(|v| av.vai(&est.corpo, &p.base, &v.id)).map(|v| (v.id.clone(), if v.nome.is_empty() { nome(&v.id) } else { v.nome.clone() })));
    if let Some(v) = opcoes(ui, Some(&uso.peca), &lista) { for s in &mexe { est.partes.get_mut(*s).unwrap().peca = v.clone() } }
    if !av.vai(&est.corpo, &p.base, &uso.peca) { ui.label(RichText::new(format!("A peça '{}' não serve neste corpo.", p.variantes.iter().find(|v| v.id == uso.peca).map_or(uso.peca.as_str(), |v| &v.nome))).size(12.5).color(CINZA)); return }
    let resto: Vec<(Campo, Valor)> = campos.iter().filter(|x| principal.is_none_or(|y| y.0.id != x.0.id)).cloned().collect();
    if !resto.is_empty() && uso.peca != "nenhuma" {
        let mut volta = false;
        let mut corpo = |ui: &mut egui::Ui| { grupos(ui, &p.base, 0, &resto, &mut muda); if campos.iter().any(|(d, v)| *v != d.padrao) { volta = ui.button("Voltar ao normal").clicked() } };
        if resto.len() > 3 { egui::CollapsingHeader::new("Cores e detalhes").id_salt(format!("p_{}", p.base)).default_open(std::env::var("FOTO_UI").is_ok()).show(ui, |ui| corpo(ui)); } else { corpo(ui) }
        if volta { muda = campos.iter().map(|(d, _)| (d.clone(), d.padrao)).collect() }
    }
    for (d, v) in muda { for s in &mexe { let u = est.partes.get_mut(*s).unwrap(); let meu = p.campos(&u.peca).into_iter().find(|x| x.id == d.id).cloned(); if let Some(x) = meu { u.por(&x, v) } } }
}
/// Todas as partes de uma aba, na ordem do arquivo.
fn partes(ui: &mut egui::Ui, est: &mut Estado, av: &Avulsas, med: &Medidas, aba: &str, lado: &mut BTreeMap<String, Lado>) {
    let ps: Vec<&Parte> = med.cat.partes.iter().filter(|p| p.aba == aba).collect();
    if med.penteados.values().any(|x| x.keys().any(|b| ps.iter().any(|p| p.base == *b))) {
        titulo(ui, "Penteados prontos");
        let at = med.penteados.iter().find(|(_, p)| p.iter().all(|(b, v)| est.partes.get(b).is_some_and(|x| &x.peca == v))).map(|x| x.0.clone());
        if let Some(n) = opcoes(ui, at.as_deref(), &com_nome(med.penteados.keys())) { for (b, v) in &med.penteados[&n] { med.cat.veste(&mut est.partes, b, v) } }
        ui.add_space(8.0); ui.separator();
    }
    for p in ps { parte(ui, est, av, p, lado) }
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
}
fn aba_rosto(ui: &mut egui::Ui, est: &mut Estado, med: &Medidas, lados: &mut bool) {
    let ex = &med.expressoes;
    titulo(ui, "Expressão"); let agora = ex.limpa(&est.rosto);
    let at = ex.prontas.iter().find(|x| *x.1 == agora).map(|x| x.0.clone());
    if let Some(n) = opcoes(ui, at.as_deref(), &com_nome(ex.prontas.keys())) { ex.expressa(&mut est.rosto, &ex.prontas[&n]) }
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
}
fn aba_fundo(ui: &mut egui::Ui, est: &mut Estado, fundos: &mut Vec<String>) {
    titulo(ui, "Fundo");
    let mut f = est.fundo.clone(); let prontos = fundo::prontos();
    let at = prontos.iter().find(|x| x.1 == f).map(|x| x.0.clone());
    if let Some(n) = opcoes(ui, at.as_deref(), &prontos.iter().map(|x| (x.0.clone(), x.0.clone())).collect::<Vec<_>>()) { f = prontos.into_iter().find(|x| x.0 == n).unwrap().1 }
    let mut duas = f.cima != f.baixo; let tinha = duas;
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let vira = ui.checkbox(&mut duas, "Degradê").changed();
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // o seletor arredonda a cor mesmo parado: so vale quando a pessoa mexe
            let (mut a, mut b) = (f.cima, f.baixo);
            if tinha { if ui.color_edit_button_rgb(&mut b).changed() { f.baixo = b } ui.label("embaixo"); }
            if ui.color_edit_button_rgb(&mut a).changed() { f.cima = a; if !tinha { f.baixo = a } }
            ui.label(if tinha { "em cima" } else { "Cor" });
        });
        if vira { f.baixo = if duas { f.cima.map(|x| if f.cima.iter().sum::<f32>() > 0.6 { x * 0.45 } else { x * 0.5 + 0.15 }) } else { f.cima } }
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label("Imagem");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| if ui.small_button("Atualizar lista").clicked() { *fundos = fundo::imagens() });
    });
    let mut l = vec![(String::new(), "Nenhuma".to_string())]; l.extend(fundos.iter().map(|n| (n.clone(), nome(n.rsplit_once('.').map_or(n.as_str(), |x| x.0)))));
    if let Some(n) = opcoes(ui, Some(f.imagem.as_deref().unwrap_or("")), &l) { f.imagem = Some(n).filter(|n| !n.is_empty()) }
    ui.label(RichText::new("Suas imagens: bevy_teste/assets/fundos").size(12.5).color(CINZA));
    if f != est.fundo { est.fundo = f }
}
fn aba_visual(ui: &mut egui::Ui, est: &mut Estado, fundos: &mut Vec<String>) {
    aba_fundo(ui, est, fundos);
    titulo(ui, "Desenho");
    let mut k = est.cel.clone();
    ui.checkbox(&mut k.liga, "Cel shading (cara de desenho)");
    ui.add_enabled_ui(k.liga, |ui| {
        ui.checkbox(&mut k.tres, "Sombra em 3 tons");
        ui.add_space(4.0);
        let mut l = vec![("Contorno".to_string(), k.contorno, 0.0, 6.0, true), ("Tamanho da sombra".into(), k.corte, 0.2, 0.9, true), ("Maciez da sombra".into(), k.maciez, 0.0, 0.25, true), ("Brilho na borda".into(), k.borda, 0.0, 1.0, true)];
        for (n, v, z, livre) in [("Força da sombra", k.forca, 2.0, k.propria), ("Contorno claro", k.linha_clara, 0.8, k.linha_propria)] { l.push((n.into(), v, 0.0, z, livre)) }
        deslizes(ui, "cel", &mut l); (k.contorno, k.corte, k.maciez, k.borda, k.forca, k.linha_clara) = (l[0].1, l[1].1, l[2].1, l[3].1, l[4].1, l[5].1);
        ui.add_space(4.0);
        ui.checkbox(&mut k.propria, "Sombra da cor de cada peça");
        ui.checkbox(&mut k.linha_propria, "Contorno da cor de cada peça");
        if !k.linha_propria { let mut c = k.linha; if titulo_cor(ui, "Cor do contorno", &mut c) { k.linha = c } }
        if !k.propria { let mut c = k.sombra; if titulo_cor(ui, "Cor da sombra", &mut c) { k.sombra = c } }
    });
    if k != est.cel { est.cel = k }
    titulo(ui, "Conferência");
    ui.checkbox(&mut est.por_parte, "Pintar cada parte do corpo de uma cor");
    titulo(ui, "Mexer a câmera");
    for t in ["Girar: dois dedos, ou arrastar", "Mover: shift + dois dedos", "Aproximar: ctrl, cmd ou pinça"] { ui.label(RichText::new(t).color(CINZA)); }
}

pub fn painel(mut ctx: EguiContexts, mut est: ResMut<Estado>, mut med: ResMut<Medidas>, mut tela: ResMut<Tela>, (mut im, mut ver, av): (ResMut<crate::importa::Importa>, ResMut<crate::ver::Ver>, Res<crate::avulsas::Avulsas>), mut cams: Query<&mut Camera, With<Olhar>>, janela: Query<&Window, With<PrimaryWindow>>) -> Result {
    let (ctx, est, med, tela) = (ctx.ctx_mut()?.clone(), &mut *est, &mut *med, &mut *tela);
    let abas = abas(&med.cat); if tela.aba.is_empty() { tela.aba = abas[0].clone() }
    if !tela.pronta {
        tela.pronta = true; tela.fichas = ficha::lista(); tela.fundos = fundo::imagens(); if let Some(z) = std::env::var("FOTO_ZOOM").ok().and_then(|z| z.parse().ok()) { ctx.set_zoom_factor(z) }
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
        // ate 6 abas cabem numa linha; depois disso, 4 ou 3 por linha
        let cada = match abas.len() { n @ 0..=6 => n, 7..=8 => 4, _ => 3 };
        for fila in abas.chunks(cada) { ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0; ui.spacing_mut().button_padding.x = 2.0; let w = ((ui.available_width() - 3.0 * (cada - 1) as f32) / cada as f32).floor();
            for a in fila { if ui.add_sized([w, 28.0], egui::Button::new(RichText::new(a).size(13.5)).selected(tela.aba == *a)).clicked() { tela.aba = a.clone() } }
        }); }
        ui.separator();
        egui::ScrollArea::vertical().id_salt(tela.aba.clone()).auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin { left: 2, right: 12, top: 0, bottom: 12 }).show(ui, |ui| {
                match tela.aba.as_str() { "Ficha" => aba_ficha(ui, est, med, &mut tela.fichas), "Corpo" => aba_corpo(ui, est, med), "Rosto" => aba_rosto(ui, est, med, &mut tela.lados), "Visual" => aba_visual(ui, est, &mut tela.fundos), "Importar" => crate::importa::aba(ui, &mut im, est, med), crate::ver::ABA => { let mut vai = None; crate::ver::aba(ui, &mut ver, est, med, &av, &mut vai); if let Some(a) = vai { tela.aba = a } } _ => {} }
                partes(ui, est, &av, med, &tela.aba, &mut tela.lado);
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
            for (t, g, i) in [("Frente", 0.0, 0.0), ("Lado", 1.571, 0.0), ("Costas", std::f32::consts::PI, 0.0), ("Cima", 0.0, camera::LIMITE)] { if ui.button(t).clicked() { est.vista.giro = g; est.vista.inclina = i } }
            if ui.button("Centralizar").clicked() { est.vista = Vista::default() }
        });
        ui.add_space(4.0);
    });
    // o boneco ocupa o que sobrou
    let palco = raiz.available_rect_before_wrap(); let Ok(j) = janela.single() else { return Ok(()) };
    crate::ver::escreve(&ctx, palco, &ver);
    let mouse = ctx.input(|i| i.pointer.latest_pos());
    tela.livre = mouse.is_some_and(|p| palco.contains(p) && ctx.layer_id_at(p).is_none_or(|l| l.order == egui::Order::Background)) && !ctx.egui_is_using_pointer();
    tela.altura = palco.height();
    let e = j.scale_factor(); let cabe = UVec2::new(j.physical_width(), j.physical_height());
    let pos = (Vec2::new(palco.min.x, palco.min.y) * e).as_uvec2().min(cabe.saturating_sub(UVec2::ONE)); let tam = (Vec2::new(palco.width(), palco.height()) * e).as_uvec2().min(cabe - pos.min(cabe)).max(UVec2::ONE);
    if cabe.x > 1 && cabe.y > 1 { for mut c in &mut cams { c.viewport = Some(Viewport { physical_position: pos, physical_size: tam, ..default() }) } }
    Ok(())
}

/// FOTO_UI=pasta: fotografa a propria janela em cada aba e fecha. So para conferir o layout.
pub fn fotografa(mut n: Local<usize>, mut tela: ResMut<Tela>, mut c: Commands, mut sair: MessageWriter<AppExit>, med: Res<Medidas>, mut est: ResMut<Estado>, mut janela: Query<&mut Window, With<PrimaryWindow>>) {
    let Ok(dir) = std::env::var("FOTO_UI") else { return };
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    let (aba, q, abas) = (*n / 60, *n % 60, abas(&med.cat)); *n += 1;
    if *n == 1 && let Ok(l) = std::env::var("FOTO_LADOS") { for b in l.split(',') { tela.lado.insert(b.into(), Lado::D); } }
    if *n == 1 && let Ok(l) = std::env::var("FOTO_PECAS") { for (b, v) in l.split(',').filter_map(|x| x.split_once('/')) { med.cat.veste(&mut est.partes, b, v) } }
    if let Ok(p) = std::env::var("FOTO_PENTE") { for (b, v) in &med.penteados[&p] { med.cat.veste(&mut est.partes, b, v) } }
    if *n == 5 && let Ok(i) = std::env::var("FOTO_FUNDO") { est.fundo = fundo::prontos().into_iter().find(|x| x.0 == i).map(|x| x.1).unwrap_or(fundo::Fundo { imagem: Some(i), ..default() }) }
    if aba < abas.len() {
        tela.aba = abas[aba].clone();
        if q == 50 { c.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{dir}/aba_{aba}.png"))); }
    } else if aba == abas.len() {      // janela pequena e outro corpo
        if q == 0 && let Ok(mut j) = janela.single_mut() { j.resolution.set(820.0, 560.0); est.corpo = "feminino".into() }
        if q == 50 { c.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{dir}/pequena.png"))); }
    } else if q == 40 { sair.write(AppExit::Success); }
}
#[cfg(test)]
mod tests {
    #[test] fn abas_vem_das_partes() { assert_eq!(super::abas(&crate::Medidas::ler(&crate::CORPOS).cat), ["Ficha", "Corpo", "Rosto", "Cabelo", "Roupa", "Acessórios", "Visual", "Importar", "Peça"]); }
    #[test] fn nomes() { assert_eq!(super::nome("manga_longa"), "Manga longa"); assert_eq!(super::nome("pe"), "Pé"); assert_eq!(super::nome(""), ""); }
    #[test] fn toda_medida_aparece() { let m = crate::Medidas::ler(&crate::CORPOS); for (k, _, _) in &m.faixa { assert!(super::GRUPOS.iter().any(|g| g.1.contains(&k.as_str())), "{k} sem lugar no painel") } assert_eq!(super::GRUPOS.iter().map(|g| g.1.len()).sum::<usize>(), m.faixa.len()); }
}
