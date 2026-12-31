//! Desenho compartilhado das telas: folha, chips, CRT, logo,
//! cartucho e gradientes. Sem estado do App.

use crate::ajustes::Moldura;
use crate::biblioteca::decodificar_imagem;
use crate::tema::{pal, rgb, texto_que_cabe};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

/// Folha (sheet) sobre o jogo: véu lavanda +
/// card branco arredondado. Devolve o card.
pub(crate) fn folha(p: &egui::Painter, area: Rect, largura_max: f32) -> Rect {
    p.rect_filled(area, 0.0, Color32::from_rgba_unmultiplied(43, 34, 74, 90));
    let largura = (area.width() - 24.0).min(largura_max);
    let card = Rect::from_min_size(
        Pos2::new(area.center().x - largura / 2.0, area.top() + 56.0),
        Vec2::new(largura, area.height() - 72.0));
    p.rect_filled(card.translate(Vec2::new(0.0, 6.0)), 24.0,
        Color32::from_black_alpha(44));
    p.rect_filled(card, 24.0, pal().card);
    p.rect_stroke(card, 24.0, Stroke::new(1.0_f32, pal().lavanda_clara), StrokeKind::Inside);
    card
}

/// Cabeçalho da folha: título, subtítulo e botão ✕.
/// Devolve true se o ✕ foi tocado.
pub(crate) fn cabecalho_folha(ui: &mut egui::Ui, p: &egui::Painter, card: Rect,
                   titulo: &str, subtitulo: &str) -> bool {
    p.text(Pos2::new(card.left() + 20.0, card.top() + 34.0), Align2::LEFT_CENTER,
        texto_que_cabe(p, titulo, FontId::proportional(21.0), card.width() - 92.0),
        FontId::proportional(21.0), pal().titulo);
    if !subtitulo.is_empty() {
        p.text(Pos2::new(card.left() + 20.0, card.top() + 58.0), Align2::LEFT_CENTER,
            texto_que_cabe(p, subtitulo, FontId::proportional(13.0), card.width() - 92.0),
            FontId::proportional(13.0), pal().fraco);
    }
    let fechar = Rect::from_center_size(
        Pos2::new(card.right() - 30.0, card.top() + 34.0), Vec2::splat(38.0));
    let resp = ui.interact(fechar, egui::Id::new(("folha-fechar", titulo)), Sense::click());
    p.circle_filled(fechar.center(), 17.0, pal().lavanda_clara);
    p.text(fechar.center(), Align2::CENTER_CENTER, "×",
        FontId::proportional(14.0), pal().titulo);
    resp.clicked()
}

/// Interruptor. Devolve true se foi tocado.
pub(crate) fn interruptor(ui: &mut egui::Ui, p: &egui::Painter, rect: Rect, ligado: bool,
               id: egui::Id) -> bool {
    let resp = ui.interact(rect, id, Sense::click());
    p.rect_filled(rect, rect.height() / 2.0,
        if ligado { pal().verde } else { pal().lavanda_clara });
    let knob = Pos2::new(
        if ligado { rect.right() - rect.height() / 2.0 } else { rect.left() + rect.height() / 2.0 },
        rect.center().y);
    p.circle_filled(knob + Vec2::new(0.0, 1.5), rect.height() / 2.0 - 3.0,
        Color32::from_black_alpha(36));
    p.circle_filled(knob, rect.height() / 2.0 - 3.0, Color32::WHITE);
    resp.clicked()
}

/// Chips segmentados. Devolve o índice tocado.
pub(crate) fn chips(ui: &mut egui::Ui, p: &egui::Painter, rect: Rect, opcoes: &[&str],
         ativo: usize, id: &str) -> Option<usize> {
    p.rect_filled(rect, rect.height() / 2.0, pal().superficie);
    let largura = rect.width() / opcoes.len() as f32;
    let mut tocado = None;
    for (i, opcao) in opcoes.iter().enumerate() {
        let r = Rect::from_min_size(
            Pos2::new(rect.left() + i as f32 * largura, rect.top()),
            Vec2::new(largura, rect.height()));
        let resp = ui.interact(r, egui::Id::new((id, i)), Sense::click());
        if i == ativo {
            let interno = r.shrink(3.0);
            p.rect_filled(interno.translate(Vec2::new(0.0, 2.0)),
                interno.height() / 2.0, Color32::from_black_alpha(28));
            p.rect_filled(interno, interno.height() / 2.0, pal().card);
        }
        let fonte = if opcao.chars().count() as f32 * 7.0 > largura - 8.0 {
            11.0
        } else {
            12.5
        };
        p.text(r.center(), Align2::CENTER_CENTER, *opcao,
            FontId::proportional(fonte),
            if i == ativo { pal().titulo } else { pal().fraco });
        if resp.clicked() {
            tocado = Some(i);
        }
    }
    tocado
}

pub(crate) fn campo_texto(ui: &mut egui::Ui, rect: Rect, texto: &mut String, dica: &str) {
    let p = ui.painter().clone();
    p.rect_filled(rect, 12.0, pal().superficie);
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink2(Vec2::new(12.0, 2.0))), |ui| {
        ui.visuals_mut().extreme_bg_color = pal().superficie;
        ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
        ui.visuals_mut().widgets.hovered.bg_stroke = Stroke::NONE;
        ui.visuals_mut().widgets.active.bg_stroke = Stroke::NONE;
        ui.add_sized(rect.shrink2(Vec2::new(12.0, 2.0)).size(),
            egui::TextEdit::singleline(texto)
                .hint_text(dica)
                .text_color(pal().texto)
                .frame(false));
    });
}

pub(crate) fn cores_moldura(m: Moldura) -> (Color32, Color32, Color32) {
    match m {
        Moldura::Capixaba => (pal().corpo_topo, pal().corpo_base, pal().card),
        Moldura::Lavanda => (rgb(214,204,246), rgb(168,140,230), rgb(238,232,255)),
        Moldura::Menta => (rgb(190,245,220), rgb(94,222,172), rgb(232,250,242)),
        Moldura::Escura => (rgb(38,36,58), rgb(16,15,28), rgb(30,28,46)),
        Moldura::Colorida => (rgb(255,214,224), rgb(168,240,214), Color32::WHITE),
        Moldura::SemMoldura => (rgb(24,22,38), rgb(24,22,38), rgb(24,22,38)),
    }
}

/// CRT desenhado (sem shader GPU): máscara RGB, scanlines,
/// vinheta, brilho de tubo e cantos curvados simulados.
pub(crate) fn desenhar_crt(p: &egui::Painter, tela: Rect, intensidade: u8) {
    let k = f32::from(intensidade.min(100)) / 100.0;
    let clip = p.with_clip_rect(tela);
    let passo = 3.0;
    let mut x = tela.left();
    let cores = [(255,60,60),(60,255,120),(70,120,255)];
    let mut i = 0;
    while x < tela.right() {
        let (r,g,b) = cores[i % 3];
        clip.rect_filled(Rect::from_min_size(Pos2::new(x,tela.top()),Vec2::new(1.0,tela.height())),
            0.0, Color32::from_rgba_unmultiplied(r,g,b,(28.0*k) as u8));
        x += passo; i += 1;
    }
    let mut y = tela.top();
    while y < tela.bottom() {
        clip.line_segment([Pos2::new(tela.left(),y),Pos2::new(tela.right(),y)],
            Stroke::new(1.0_f32, Color32::from_black_alpha((70.0*k) as u8)));
        y += 3.0;
    }
    clip.circle_filled(tela.center(), tela.width()*0.42,
        Color32::from_white_alpha((14.0*k) as u8));
    for j in 0..6 {
        let r = tela.shrink(j as f32 * 3.0);
        clip.rect_stroke(r, 10.0, Stroke::new(3.0_f32,
            Color32::from_black_alpha(((46 - j*6) as f32 * k) as u8)), StrokeKind::Inside);
    }
    let c = 18.0 + 26.0*k;
    for (canto, dx, dy) in [(tela.left_top(),1.0,1.0),(tela.right_top(),-1.0,1.0),
                            (tela.left_bottom(),1.0,-1.0),(tela.right_bottom(),-1.0,-1.0)] {
        clip.add(egui::Shape::convex_polygon(vec![canto,
            canto+Vec2::new(dx*c,0.0), canto+Vec2::new(0.0,dy*c)],
            Color32::from_black_alpha((120.0*k) as u8), Stroke::NONE));
    }
}

pub(crate) fn encaixar(area: Rect, proporcao: f32) -> Rect {
    let mut w = area.width();
    let mut h = w / proporcao;
    if h > area.height() {
        h = area.height();
        w = h * proporcao;
    }
    Rect::from_center_size(area.center(), Vec2::new(w, h))
}

pub(crate) fn ajustar_capa(caixa: Rect, tamanho: Vec2) -> Rect {
    let escala = (caixa.width() / tamanho.x).min(caixa.height() / tamanho.y);
    Rect::from_center_size(caixa.center(), tamanho * escala)
}

pub(crate) fn uv_cover(tex: Vec2, alvo: Vec2) -> Rect {
    let escala = (alvo.x / tex.x).max(alvo.y / tex.y);
    let visivel = Vec2::new(alvo.x / (tex.x * escala), alvo.y / (tex.y * escala));
    let min = Pos2::new((1.0 - visivel.x) / 2.0, (1.0 - visivel.y) / 2.0);
    Rect::from_min_size(min, visivel)
}

pub(crate) fn truncar(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_owned()
    } else {
        format!("{}…", s.chars().take(max - 1).collect::<String>())
    }
}

pub(crate) fn cores_do_nome(nome: &str) -> (Color32, Color32) {
    const PALETA: [(u8, u8, u8); 8] = [
        (34, 197, 94), (56, 189, 248), (249, 115, 22), (168, 85, 247),
        (239, 68, 68), (234, 179, 8), (45, 212, 191), (99, 102, 241),
    ];
    let h = nome.bytes().fold(0usize, |a, b| a.wrapping_mul(31) + b as usize);
    let (r, g, b) = PALETA[h % PALETA.len()];
    (
        Color32::from_rgb(r, g, b),
        Color32::from_rgb(r / 3, g / 3, b / 3),
    )
}

pub(crate) const ECLIPSE_PNG: &[u8] = include_bytes!("../packaging/capixaba-emu.png");

pub(crate) fn desenhar_logo(p: &egui::Painter, centro: Pos2, tamanho: f32) {
    let ctx = p.ctx();
    let id = egui::Id::new("retronox-eclipse");
    let logo = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)).unwrap_or_else(|| {
        let pixels = decodificar_imagem(ECLIPSE_PNG).expect("ícone Eclipse inválido");
        let textura = ctx.load_texture("Eclipse", pixels, egui::TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(id, textura.clone()));
        textura
    });
    let r = Rect::from_center_size(centro, Vec2::splat(tamanho));
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    p.add(egui::epaint::RectShape::filled(r, 10.0, Color32::WHITE).with_texture(logo.id(), uv));
}

/// Cartucho retrô ilustrado do estado vazio.
pub(crate) fn desenhar_cartucho(p: &egui::Painter, centro: Pos2, escala: f32) {
    for i in 0..44 {
        let ang = i as f32 / 44.0 * std::f32::consts::TAU;
        let pos = centro + Vec2::new(ang.cos() * 128.0 * escala, ang.sin() * 112.0 * escala);
        p.circle_filled(pos, 2.0, Color32::from_rgba_unmultiplied(185, 168, 242, 120));
    }
    for (dx, dy, cor) in [(-118.0, -64.0, pal().lavanda), (112.0, -78.0, pal().lavanda),
                          (124.0, 26.0, pal().menta), (-126.0, 44.0, pal().menta)] {
        let c = centro + Vec2::new(dx * escala, dy * escala);
        p.line_segment([c - Vec2::new(7.0, 0.0), c + Vec2::new(7.0, 0.0)], Stroke::new(3.0_f32, cor));
        p.line_segment([c - Vec2::new(0.0, 7.0), c + Vec2::new(0.0, 7.0)], Stroke::new(3.0_f32, cor));
    }
    let coracao = centro + Vec2::new(98.0 * escala, -88.0 * escala);
    for (dx, dy) in [(-8.0, -4.0), (8.0, -4.0), (-12.0, 4.0), (0.0, 4.0), (12.0, 4.0),
                     (-8.0, 12.0), (8.0, 12.0), (0.0, 20.0)] {
        p.rect_filled(Rect::from_center_size(coracao + Vec2::new(dx, dy) * escala,
            Vec2::splat(9.0 * escala)), 2.0, pal().lavanda);
    }
    let corpo = Rect::from_center_size(centro, Vec2::new(168.0, 196.0) * escala);
    p.rect_filled(corpo.translate(Vec2::new(0.0, 12.0)), 16.0,
        Color32::from_rgba_unmultiplied(120, 100, 190, 70));
    gradiente_vertical(p, corpo, 16.0, pal().cartucho_topo,
        pal().cartucho_base);
    p.rect_stroke(corpo, 16.0, Stroke::new(1.5_f32, pal().cartucho_borda), StrokeKind::Inside);
    for i in 0..5 {
        let x = corpo.left() + 18.0 + i as f32 * 10.0;
        p.line_segment([Pos2::new(x, corpo.top() + 10.0), Pos2::new(x, corpo.top() + 34.0)],
            Stroke::new(3.0_f32, pal().cartucho_borda));
        let x2 = corpo.right() - 18.0 - i as f32 * 10.0;
        p.line_segment([Pos2::new(x2, corpo.top() + 10.0), Pos2::new(x2, corpo.top() + 34.0)],
            Stroke::new(3.0_f32, pal().cartucho_borda));
    }
    let rotulo = Rect::from_min_size(
        Pos2::new(corpo.left() + 20.0, corpo.top() + 48.0),
        Vec2::new(corpo.width() - 40.0, corpo.height() - 84.0));
    p.rect_filled(rotulo, 10.0, pal().superficie_clara);
    p.rect_stroke(rotulo, 10.0, Stroke::new(1.0_f32, pal().lavanda_clara), StrokeKind::Inside);
    desenhar_logo(p, Pos2::new(rotulo.center().x, rotulo.top() + 34.0), 44.0);
    p.text(Pos2::new(rotulo.center().x, rotulo.top() + 74.0), Align2::CENTER_CENTER,
        "RetroNox", FontId::proportional(15.0), pal().titulo);
    p.text(Pos2::new(rotulo.center().x, rotulo.top() + 94.0), Align2::CENTER_CENTER,
        "GAME BOY • GBA", FontId::proportional(10.0), pal().fraco);
    let seta = Pos2::new(corpo.center().x, corpo.bottom() - 16.0);
    p.add(egui::Shape::convex_polygon(
        vec![seta + Vec2::new(-11.0, -6.0), seta + Vec2::new(11.0, -6.0), seta + Vec2::new(0.0, 7.0)],
        pal().cartucho_borda, Stroke::NONE));
}

/// Lupa desenhada (a fonte não tem glifo confiável).
pub(crate) fn desenhar_lupa(p: &egui::Painter, centro: Pos2, cor: Color32) {
    let c = centro + Vec2::new(-2.0, -2.0);
    p.circle_stroke(c, 7.0, Stroke::new(2.2_f32, cor));
    p.line_segment(
        [c + Vec2::new(5.0, 5.0), c + Vec2::new(10.5, 10.5)],
        Stroke::new(2.6_f32, cor));
}

/// Cena de exemplo da prévia de vídeo (240x160): céu, sol,
/// montanhas, chão xadrez, personagem e moedas — cores e
/// bordas o bastante pra enxergar cada filtro.
pub(crate) fn imagem_exemplo() -> (usize, usize, Vec<u32>) {
    let (w, h) = (240usize, 160usize);
    let mut px = vec![0u32; w * h];
    let set = |px: &mut Vec<u32>, x: i32, y: i32, cor: u32| {
        if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
            px[y as usize * w + x as usize] = cor;
        }
    };
    for y in 0..110 {
        let t = y as f32 / 110.0;
        let cor = ((64.0 + 90.0 * t) as u32) << 16
            | ((140.0 + 80.0 * t) as u32) << 8
            | 235;
        for x in 0..w {
            set(&mut px, x as i32, y, cor);
        }
    }
    for y in -16..=16 {
        for x in -16..=16 {
            if x * x + y * y <= 256 {
                set(&mut px, 196 + x, 34 + y, 0xFFD93B);
            }
            if x * x + y * y <= 100 {
                set(&mut px, 44 + x * 2, 30 + y / 2, 0xFFFFFF);
                set(&mut px, 150 + x * 2, 52 + y / 2, 0xFFFFFF);
            }
        }
    }
    for x in 0..w as i32 {
        let pico = 108 - ((x - 60).abs() / 2).min(52);
        for y in pico..112 {
            set(&mut px, x, y, 0x6D54C4);
        }
        let pico2 = 112 - ((x - 185).abs() / 2).min(44);
        for y in pico2..112 {
            set(&mut px, x, y, 0x54389E);
        }
    }
    for y in 112..h as i32 {
        for x in 0..w as i32 {
            let cor = if ((x / 16) + (y / 12)) % 2 == 0 { 0x3ECF9B } else { 0x17A06E };
            set(&mut px, x, y, cor);
        }
    }
    for y in 96..104 {
        for x in 78..150 {
            set(&mut px, x, y, 0x8B5A2B);
        }
    }
    for y in 64..96 {
        for x in 102..126 {
            set(&mut px, x, y, 0xE63946);
        }
    }
    for y in 52..66 {
        for x in 104..124 {
            set(&mut px, x, y, 0xFFD6A5);
        }
    }
    for (x, y) in [(110, 58), (118, 58)] {
        set(&mut px, x, y, 0x1A1A2E);
        set(&mut px, x + 1, y, 0x1A1A2E);
        set(&mut px, x, y + 1, 0x1A1A2E);
        set(&mut px, x + 1, y + 1, 0x1A1A2E);
    }
    for cx in [88, 140, 164] {
        for y in -7..=7 {
            for x in -7..=7 {
                if x * x + y * y <= 49 {
                    set(&mut px, cx + x, 82 + y, 0xF5B731);
                }
            }
        }
    }
    for y in 146..154 {
        for x in 10..110 {
            set(&mut px, x, y, if x < 82 { 0xE63946 } else { 0x2B234A });
        }
        for x in 130..230 {
            set(&mut px, x, y, if x < 196 { 0x45D2BF } else { 0x2B234A });
        }
    }
    (w, h, px)
}

pub(crate) fn desenhar_estrela(p: &egui::Painter, centro: Pos2, raio: f32, cor: Color32) {
    let mut pontos = Vec::new();
    for i in 0..10 {
        let r = if i % 2 == 0 { raio } else { raio * 0.45 };
        let ang = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
        pontos.push(centro + Vec2::new(ang.cos() * r, ang.sin() * r));
    }
    p.add(egui::Shape::convex_polygon(pontos, cor, Stroke::NONE));
}

pub(crate) fn tempo_relativo(ts: u64) -> String {
    let agora = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(ts);
    let diff = agora.saturating_sub(ts);
    if diff < 3600 {
        "agora há pouco".into()
    } else if diff < 86_400 {
        format!("há {} h", diff / 3600)
    } else if diff < 172_800 {
        "ontem".into()
    } else {
        format!("há {} dias", diff / 86_400)
    }
}


pub(crate) fn gradiente_vertical(p: &egui::Painter, rect: Rect, raio: f32, topo: Color32, base: Color32) {
    let raio = raio.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let mut pontos: Vec<Pos2> = Vec::new();
    let cantos = [
        (Pos2::new(rect.right() - raio, rect.top() + raio), -90.0f32),
        (Pos2::new(rect.right() - raio, rect.bottom() - raio), 0.0),
        (Pos2::new(rect.left() + raio, rect.bottom() - raio), 90.0),
        (Pos2::new(rect.left() + raio, rect.top() + raio), 180.0),
    ];
    for (centro, inicio) in cantos {
        for i in 0..=8 {
            let ang = (inicio + i as f32 * 90.0 / 8.0).to_radians();
            pontos.push(centro + Vec2::new(ang.cos(), ang.sin()) * raio);
        }
    }
    let cor_em = |y: f32| mistura(topo, base, ((y - rect.top()) / rect.height()).clamp(0.0, 1.0));
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.center(), cor_em(rect.center().y));
    for pt in &pontos {
        mesh.colored_vertex(*pt, cor_em(pt.y));
    }
    let n = pontos.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    p.add(egui::Shape::mesh(mesh));
}

fn mistura(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

pub(crate) fn textura_corpo(p: &egui::Painter, corpo: Rect) {
    let clip = p.with_clip_rect(corpo.shrink(10.0));
    let passo = 14.0;
    let mut y = corpo.top() + 12.0;
    let mut linha = 0;
    while y < corpo.bottom() - 10.0 {
        let mut x = corpo.left() + 12.0 + if linha % 2 == 0 { 0.0 } else { passo / 2.0 };
        while x < corpo.right() - 10.0 {
            clip.circle_filled(Pos2::new(x, y), 1.1, Color32::from_rgba_unmultiplied(139, 116, 230, 34));
            x += passo;
        }
        y += passo;
        linha += 1;
    }
}
