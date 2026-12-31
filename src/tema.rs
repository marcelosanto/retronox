//! Tema visual: paletas clara/escura e medição de texto.

use eframe::egui::{self, Color32, FontId};

pub(crate) const TURQUESA: Color32 = Color32::from_rgb(45, 212, 191);
pub(crate) const TURQUESA_ESCURO: Color32 = Color32::from_rgb(13, 148, 136);
pub(crate) const ROSA_B: Color32 = Color32::from_rgb(244, 114, 182);

/// Paleta (lavanda/menta) em claro e escuro.
/// Trocada por frame conforme Ajustes > Aparência > Tema;
/// todas as telas desenham a partir daqui, sem cor fixa clara.
#[derive(Clone, Copy)]
pub(crate) struct Paleta {
    pub(crate) escuro: bool,
    pub(crate) fundo: Color32,
    pub(crate) fundo_topo: Color32,
    pub(crate) mancha_lavanda: Color32,
    pub(crate) mancha_menta: Color32,
    pub(crate) titulo: Color32,
    pub(crate) roxo_fundo: Color32,
    pub(crate) roxo_medio: Color32,
    pub(crate) roxo_vivo: Color32,
    pub(crate) lavanda: Color32,
    pub(crate) lavanda_clara: Color32,
    pub(crate) lavanda_texto: Color32,
    pub(crate) menta: Color32,
    pub(crate) verde: Color32,
    pub(crate) verde_escuro: Color32,
    pub(crate) verde_claro: Color32,
    pub(crate) verde_texto: Color32,
    pub(crate) texto: Color32,
    pub(crate) fraco: Color32,
    pub(crate) card: Color32,
    pub(crate) ouro: Color32,
    pub(crate) superficie: Color32,
    pub(crate) superficie_menta: Color32,
    pub(crate) superficie_clara: Color32,
    pub(crate) divisor: Color32,
    pub(crate) rosa_suave: Color32,
    pub(crate) desativado: Color32,
    pub(crate) texto_desativado: Color32,
    pub(crate) chip_fps: Color32,
    pub(crate) corpo_topo: Color32,
    pub(crate) corpo_base: Color32,
    pub(crate) cartucho_topo: Color32,
    pub(crate) cartucho_base: Color32,
    pub(crate) cartucho_borda: Color32,
    pub(crate) perigo: Color32,
}

pub(crate) const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

const PALETA_CLARA: Paleta = Paleta {
    escuro: false,
    fundo: rgb(244, 242, 251),
    fundo_topo: rgb(248, 247, 253),
    mancha_lavanda: rgb(233, 228, 250),
    mancha_menta: rgb(226, 246, 238),
    titulo: rgb(61, 43, 107),
    roxo_fundo: rgb(61, 43, 107),
    roxo_medio: rgb(84, 62, 160),
    roxo_vivo: rgb(139, 116, 230),
    lavanda: rgb(185, 168, 242),
    lavanda_clara: rgb(230, 224, 255),
    lavanda_texto: rgb(230, 224, 255),
    menta: rgb(143, 232, 200),
    verde: rgb(62, 207, 155),
    verde_escuro: rgb(23, 160, 110),
    verde_claro: rgb(94, 222, 172),
    verde_texto: rgb(23, 160, 110),
    texto: rgb(43, 34, 74),
    fraco: rgb(122, 114, 152),
    card: Color32::WHITE,
    ouro: rgb(245, 183, 49),
    superficie: rgb(238, 235, 250),
    superficie_menta: rgb(232, 248, 240),
    superficie_clara: rgb(248, 247, 252),
    divisor: rgb(243, 240, 252),
    rosa_suave: rgb(252, 231, 243),
    desativado: rgb(238, 236, 246),
    texto_desativado: rgb(190, 184, 214),
    chip_fps: rgb(214, 246, 231),
    corpo_topo: rgb(232, 226, 252),
    corpo_base: rgb(203, 240, 224),
    cartucho_topo: rgb(214, 204, 246),
    cartucho_base: rgb(178, 162, 228),
    cartucho_borda: rgb(150, 132, 210),
    perigo: rgb(190, 24, 93),
};

/// Versão escura coerente: fundo roxo-escuro, cards roxo
/// profundo, lavanda/menta como acentos claros.
const PALETA_ESCURA: Paleta = Paleta {
    escuro: true,
    fundo: rgb(24, 22, 38),
    fundo_topo: rgb(34, 30, 54),
    mancha_lavanda: rgb(50, 42, 82),
    mancha_menta: rgb(28, 56, 50),
    titulo: rgb(209, 196, 255),
    roxo_fundo: rgb(109, 84, 196),
    roxo_medio: rgb(96, 74, 180),
    roxo_vivo: rgb(167, 139, 250),
    lavanda: rgb(185, 168, 242),
    lavanda_clara: rgb(64, 56, 100),
    lavanda_texto: rgb(230, 224, 255),
    menta: rgb(143, 232, 200),
    verde: rgb(62, 207, 155),
    verde_escuro: rgb(23, 160, 110),
    verde_claro: rgb(94, 222, 172),
    verde_texto: rgb(94, 222, 172),
    texto: rgb(240, 238, 250),
    fraco: rgb(178, 170, 208),
    card: rgb(40, 36, 62),
    ouro: rgb(245, 183, 49),
    superficie: rgb(54, 48, 84),
    superficie_menta: rgb(30, 60, 52),
    superficie_clara: rgb(46, 42, 70),
    divisor: rgb(60, 54, 88),
    rosa_suave: rgb(80, 40, 62),
    desativado: rgb(56, 52, 80),
    texto_desativado: rgb(134, 126, 166),
    chip_fps: rgb(28, 66, 54),
    corpo_topo: rgb(62, 54, 98),
    corpo_base: rgb(38, 74, 66),
    cartucho_topo: rgb(92, 78, 150),
    cartucho_base: rgb(70, 58, 122),
    cartucho_borda: rgb(150, 132, 210),
    perigo: rgb(244, 114, 182),
};

thread_local! {
    static PALETA_ATUAL: std::cell::Cell<Paleta> =
        const { std::cell::Cell::new(PALETA_CLARA) };
}

pub(crate) fn pal() -> Paleta {
    PALETA_ATUAL.with(|c| c.get())
}

pub(crate) fn definir_paleta(escuro: bool) {
    PALETA_ATUAL.with(|c| c.set(if escuro { PALETA_ESCURA } else { PALETA_CLARA }));
}

/// Texto que cabe de verdade na largura (medido na fonte),
/// com elipse — nada de nome estourando o card.
pub(crate) fn texto_que_cabe(p: &egui::Painter, texto: &str, fonte: FontId, largura_max: f32) -> String {
    if largura_max <= 8.0 {
        return String::new();
    }
    if p.layout_no_wrap(texto.to_owned(), fonte.clone(), Color32::WHITE).size().x <= largura_max {
        return texto.to_owned();
    }
    let mut cortado: String = texto.trim_end().to_owned();
    while !cortado.is_empty() {
        cortado.pop();
        let candidato = format!("{}…", cortado.trim_end());
        if p.layout_no_wrap(candidato.clone(), fonte.clone(), Color32::WHITE).size().x
            <= largura_max
        {
            return candidato;
        }
    }
    "…".to_owned()
}

pub(crate) fn largura_texto(p: &egui::Painter, texto: &str, fonte: FontId) -> f32 {
    p.layout_no_wrap(texto.to_owned(), fonte, Color32::WHITE).size().x
}
