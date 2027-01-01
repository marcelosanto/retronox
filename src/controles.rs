//! Controles touch/teclado: layout, editor, atalhos e desenho.

use crate::sessao::gravar_save;
use crate::app::{App, PainelJogo};
use crate::ajustes::{Ajustes, Moldura, SkinBotoes, TipoDirecional};
use crate::desenho::{cores_moldura, gradiente_vertical, textura_corpo};
use crate::tema::{TURQUESA, TURQUESA_ESCURO, ROSA_B, pal, texto_que_cabe, rgb};
use capixaba_emu::Input;
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Botao {
    Dpad,
    A,
    B,
    L,
    R,
    Start,
    Select,
}

impl Botao {
    pub(crate) const TODOS: [Botao; 7] = [
        Botao::A, Botao::B, Botao::L, Botao::R,
        Botao::Start, Botao::Select, Botao::Dpad,
    ];
    pub(crate) fn nome(self) -> &'static str {
        match self {
            Botao::Dpad => "D-pad",
            Botao::A => "Botão A",
            Botao::B => "Botão B",
            Botao::L => "Botão L",
            Botao::R => "Botão R",
            Botao::Start => "Start",
            Botao::Select => "Select",
        }
    }
    pub(crate) fn chave(self) -> &'static str {
        match self {
            Botao::Dpad => "dpad",
            Botao::A => "a",
            Botao::B => "b",
            Botao::L => "l",
            Botao::R => "r",
            Botao::Start => "start",
            Botao::Select => "select",
        }
    }
    pub(crate) fn de_chave(c: &str) -> Option<Self> {
        Botao::TODOS.iter().copied().find(|b| b.chave() == c)
    }
}

/// Posição normalizada (0..1 da tela) + escala do botão.
/// Só guardamos o que o usuário mexeu; o resto é o padrão
/// recalculado pro tamanho da tela.
#[derive(Clone, Copy)]
pub(crate) struct PosBotao {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) escala: f32,
}

/// Perfil = overrides de um (orientação, sistema).
pub(crate) type Perfil = HashMap<Botao, PosBotao>;

pub(crate) fn carregar_layouts(cache_dir: &Path) -> HashMap<(bool, String), Perfil> {
    let mut mapa: HashMap<(bool, String), Perfil> = HashMap::new();
    let Ok(texto) = std::fs::read_to_string(cache_dir.join("layout-controles.txt")) else {
        return mapa;
    };
    for linha in texto.lines() {
        let c: Vec<&str> = linha.split_whitespace().collect();
        if c.len() != 6 {
            continue;
        }
        let paisagem = match c[0] {
            "paisagem" => true,
            "retrato" => false,
            _ => continue,
        };
        let (Some(botao), Ok(x), Ok(y), Ok(escala)) = (
            Botao::de_chave(c[2]),
            c[3].parse::<f32>(),
            c[4].parse::<f32>(),
            c[5].parse::<f32>(),
        ) else {
            continue;
        };
        mapa.entry((paisagem, c[1].to_string())).or_default().insert(
            botao,
            PosBotao {
                x: x.clamp(0.0, 1.0),
                y: y.clamp(0.0, 1.0),
                escala: escala.clamp(0.6, 1.8),
            },
        );
    }
    mapa
}

pub(crate) fn salvar_layouts(cache_dir: &Path, mapa: &HashMap<(bool, String), Perfil>) {
    let mut texto = String::from("# layout dos controles touch (orientacao sistema botao x y escala)\n");
    let mut chaves: Vec<_> = mapa.keys().collect();
    chaves.sort();
    for (paisagem, sistema) in chaves {
        let perfil = &mapa[&(*paisagem, sistema.clone())];
        for botao in Botao::TODOS {
            if let Some(pos) = perfil.get(&botao) {
                texto.push_str(&format!(
                    "{} {} {} {:.4} {:.4} {:.3}\n",
                    if *paisagem { "paisagem" } else { "retrato" },
                    sistema,
                    botao.chave(),
                    pos.x,
                    pos.y,
                    pos.escala
                ));
            }
        }
    }
    let _ = std::fs::create_dir_all(cache_dir);
    let _ = capixaba_frontend::write_atomic(
        &cache_dir.join("layout-controles.txt"),
        texto.as_bytes(),
    );
}

impl App {
    /// Atalhos Select+... (iguais ao SDL/R36S, adaptados ao
    /// touch/teclado): Select+R salva e Select+L carrega o
    /// slot atual, Select+Start abre o menu, Select+B pausa,
    /// Select+↑/↓ troca o slot e Select+←/→ a velocidade.
    /// Dispara na borda (segurar não repete) e consome o
    /// combo: o jogo não recebe Select nem o botão parceiro.
    /// Devolve o input que sobra pro jogo.
    pub(crate) fn processar_atalhos(&mut self, input: Input) -> Input {
        let antes = self.combo_anterior;
        self.combo_anterior = input;
        if !input.select || self.sessao.is_none() {
            return input;
        }
        // Borda do par: apertou o parceiro com Select segurado
        // ou apertou Select com o parceiro já segurado.
        let borda = |agora: bool, era: bool| agora && !(antes.select && era);
        let slot = self.cfg().slot.clamp(1, 8);
        if borda(input.r, antes.r) {
            self.salvar_estado(slot);
        } else if borda(input.l, antes.l) {
            self.carregar_estado(slot);
        } else if borda(input.start, antes.start) {
            self.painel_jogo = Some(PainelJogo::Menu);
            self.confirmacao = None;
        } else if borda(input.b, antes.b) {
            if let Some(s) = self.sessao.as_mut() {
                s.pausado = !s.pausado;
                s.ultimo = Instant::now();
                s.acumulado = Duration::ZERO;
                let pausado = s.pausado;
                if pausado {
                    gravar_save(s, true);
                }
                self.avisar(if pausado { "Pausado (Select+B)" } else { "Continuando" });
            }
        } else if borda(input.up, antes.up) || borda(input.down, antes.down) {
            let novo = if input.up {
                if slot >= 8 { 1 } else { slot + 1 }
            } else if slot <= 1 { 8 } else { slot - 1 };
            self.definir_slot(novo);
            self.avisar(format!("Slot {novo} (Select+↑/↓)"));
        } else if borda(input.right, antes.right) || borda(input.left, antes.left) {
            let valores = [5u8, 10, 20, 40];
            let atual = valores.iter().position(|&v| v == self.cfg().velocidade_x10).unwrap_or(1);
            let novo = if input.right {
                (atual + 1).min(valores.len() - 1)
            } else {
                atual.saturating_sub(1)
            };
            let hardcore = self.sessao.as_ref().map(|s| s.hardcore).unwrap_or(false);
            if hardcore && valores[novo] < 10 {
                self.avisar("Hardcore: câmera lenta bloqueada");
            } else {
                self.definir_velocidade(valores[novo]);
                self.avisar(format!("Velocidade {}× (Select+←/→)",
                    f32::from(valores[novo]) / 10.0));
            }
        }
        // Combo consumido enquanto Select estiver com parceiro.
        let mut resto = input;
        if input.r || input.l || input.start || input.b
            || input.up || input.down || input.left || input.right {
            resto.select = false;
            resto.r = false;
            resto.l = false;
            resto.start = false;
            resto.b = false;
            resto.up = false;
            resto.down = false;
            resto.left = false;
            resto.right = false;
        }
        resto
    }

    pub(crate) fn definir_slot(&mut self, slot: u8) {
        if self.cfg_jogo.is_some() {
            if let Some(cfg) = self.cfg_jogo.as_mut() { cfg.slot = slot; }
            self.salvar_cfg_jogo();
        } else {
            self.cfg_global.slot = slot;
            self.salvar_cfg_global();
        }
    }

    pub(crate) fn definir_velocidade(&mut self, velocidade_x10: u8) {
        if self.cfg_jogo.is_some() {
            if let Some(cfg) = self.cfg_jogo.as_mut() {
                cfg.velocidade_x10 = velocidade_x10;
            }
            self.salvar_cfg_jogo();
        } else {
            self.cfg_global.velocidade_x10 = velocidade_x10;
            self.salvar_cfg_global();
        }
    }

    pub(crate) fn ler_input(&mut self, ctx: &egui::Context, layout: &Layout) -> Input {
        let mut input = if self.mostrar_touch() {
            let mut pontos: Vec<Pos2> = self.toques.values().copied().collect();
            ctx.input(|i| {
                if i.pointer.primary_down() {
                    if let Some(pos) = i.pointer.interact_pos() {
                        pontos.push(pos);
                    }
                }
            });
            let dentro = |r: Rect| pontos.iter().any(|pos| r.contains(*pos));
            // Analógico: vetor do dedo dentro do círculo vira
            // direção (com diagonal e zona morta); setinhas usam
            // os retângulos da cruz como antes.
            let analogico = if self.cfg().direcional == TipoDirecional::Analogico {
                vetor_analogico(&pontos, layout)
            } else {
                None
            };
            let (up, down, left, right) = match analogico {
                Some(v) => (v.y < -0.35, v.y > 0.35, v.x < -0.35, v.x > 0.35),
                None if self.cfg().direcional == TipoDirecional::Analogico => {
                    (false, false, false, false)
                }
                None => (
                    dentro(layout.cima),
                    dentro(layout.baixo),
                    dentro(layout.esquerda),
                    dentro(layout.direita),
                ),
            };
            Input {
                a: dentro(layout.a),
                b: dentro(layout.b),
                l: dentro(layout.l),
                r: dentro(layout.r),
                start: dentro(layout.start),
                select: dentro(layout.select),
                up,
                down,
                left,
                right,
            }
        } else {
            Input::default()
        };
        // Teclado remapeável (PC) + Shift=Select sempre.
        let teclas = self.teclas;
        ctx.input(|i| {
            input.up |= i.key_down(teclas[0]);
            input.down |= i.key_down(teclas[1]);
            input.left |= i.key_down(teclas[2]);
            input.right |= i.key_down(teclas[3]);
            input.a |= i.key_down(teclas[4]);
            input.b |= i.key_down(teclas[5]);
            input.l |= i.key_down(teclas[6]);
            input.r |= i.key_down(teclas[7]);
            input.start |= i.key_down(teclas[8]);
            input.select |= i.key_down(teclas[9]) || i.modifiers.shift;
        });
        #[cfg(target_os = "android")]
        {
            let pad = crate::saf::ler_controle();
            input.up |= pad & (1 << 0) != 0;
            input.down |= pad & (1 << 1) != 0;
            input.left |= pad & (1 << 2) != 0;
            input.right |= pad & (1 << 3) != 0;
            input.a |= pad & (1 << 4) != 0;
            input.b |= pad & (1 << 5) != 0;
            input.l |= pad & (1 << 6) != 0;
            input.r |= pad & (1 << 7) != 0;
            input.start |= pad & (1 << 8) != 0;
            input.select |= pad & (1 << 9) != 0;
        }
        #[cfg(not(target_os = "android"))]
        {
            let pad = self.controle.ler();
            input.a |= pad.a; input.b |= pad.b; input.l |= pad.l; input.r |= pad.r;
            input.start |= pad.start; input.select |= pad.select;
            input.up |= pad.up; input.down |= pad.down;
            input.left |= pad.left; input.right |= pad.right;
        }
        input
    }

    /// Editor de layout: arrastar botões, slider/pinch de
    /// tamanho, perfis por orientação+sistema, restaurar
    /// padrão. Jogo congelado e sem input enquanto edita.
    pub(crate) fn editor_layout(&mut self, ui: &mut egui::Ui, area: Rect, layout: &Layout, paisagem: bool, sistema: &'static str) {
        let p = ui.painter().clone();
        let painel = Rect::from_min_max(
            Pos2::new(area.left() + 12.0, area.bottom() - 140.0),
            Pos2::new(area.right() - 12.0, area.bottom() - 12.0),
        );
        let mut pontos: Vec<(u64, Pos2)> =
            self.toques.iter().map(|(k, v)| (*k, *v)).collect();
        ui.ctx().input(|i| {
            if i.pointer.primary_down() {
                if let Some(pos) = i.pointer.interact_pos() {
                    pontos.push((u64::MAX, pos));
                }
            }
        });
        let chave = (paisagem, sistema.to_string());
        // Arrastar: dedo novo sobre um botão começa; segue o
        // mesmo dedo; soltou, persiste.
        match self.arrasto {
            None => {
                for (id, pos) in &pontos {
                    if self.pontos_anteriores.contains(id) || painel.contains(*pos) {
                        continue;
                    }
                    if let Some(botao) = Botao::TODOS
                        .iter()
                        .copied()
                        .find(|b| layout.rect_botao(*b).expand(12.0).contains(*pos))
                    {
                        self.selecionado = Some(botao);
                        self.arrasto = Some((*id, botao, layout.centro_botao(botao) - *pos));
                        break;
                    }
                }
            }
            Some((id, botao, desloc)) => {
                match pontos.iter().find(|(pid, _)| *pid == id) {
                    Some((_, pos)) => {
                        let centro = *pos + desloc;
                        let perfil = self.layouts.entry(chave.clone()).or_default();
                        let escala = perfil.get(&botao).map(|p| p.escala).unwrap_or(1.0);
                        perfil.insert(botao, PosBotao {
                            x: ((centro.x - area.left()) / area.width()).clamp(0.03, 0.97),
                            y: ((centro.y - area.top()) / area.height()).clamp(0.03, 0.97),
                            escala,
                        });
                    }
                    None => {
                        self.arrasto = None;
                        salvar_layouts(&self.cache_dir, &self.layouts);
                    }
                }
            }
        }
        self.pontos_anteriores = pontos.iter().map(|(id, _)| *id).collect();
        if let (Some(botao), Some(mt)) = (self.selecionado, ui.ctx().input(|i| i.multi_touch())) {
            if (mt.zoom_delta - 1.0).abs() > f32::EPSILON {
                let centro = layout.centro_botao(botao);
                let perfil = self.layouts.entry(chave.clone()).or_default();
                let atual = perfil.get(&botao).copied().unwrap_or(PosBotao {
                    x: (centro.x - area.left()) / area.width(),
                    y: (centro.y - area.top()) / area.height(),
                    escala: 1.0,
                });
                perfil.insert(botao, PosBotao {
                    escala: (atual.escala * mt.zoom_delta).clamp(0.6, 1.8),
                    ..atual
                });
            }
        }
        for botao in Botao::TODOS {
            let r = layout.rect_botao(botao).expand(6.0);
            let sel = self.selecionado == Some(botao);
            p.rect_stroke(
                r,
                14.0,
                Stroke::new(if sel { 3.0 } else { 1.5_f32 },
                    if sel { pal().verde_texto } else { Color32::from_rgba_unmultiplied(120, 100, 190, 110) }),
                StrokeKind::Outside,
            );
            if sel {
                p.text(
                    Pos2::new(r.center().x, r.top() - 12.0),
                    Align2::CENTER_CENTER,
                    botao.nome(),
                    FontId::proportional(13.0),
                    pal().verde_escuro,
                );
            }
        }
        p.rect_filled(painel.translate(Vec2::new(0.0, 4.0)), 18.0,
            Color32::from_rgba_unmultiplied(120, 100, 190, 70));
        p.rect_filled(painel, 18.0, pal().card);
        p.rect_stroke(painel, 18.0, Stroke::new(1.0_f32, pal().lavanda_clara), StrokeKind::Inside);
        p.text(
            Pos2::new(painel.left() + 16.0, painel.top() + 20.0),
            Align2::LEFT_CENTER,
            texto_que_cabe(&p,
                &format!("Editar botões  •  {}  •  {}",
                    if paisagem { "Paisagem" } else { "Retrato" }, sistema),
                FontId::proportional(16.0), painel.width() - 32.0),
            FontId::proportional(16.0),
            pal().titulo,
        );
        p.text(
            Pos2::new(painel.left() + 16.0, painel.top() + 42.0),
            Align2::LEFT_CENTER,
            texto_que_cabe(&p,
                "Arraste um botão pra mover. Pinch ou slider muda o tamanho.",
                FontId::proportional(12.5), painel.width() - 32.0),
            FontId::proportional(12.5),
            pal().fraco,
        );
        if let Some(botao) = self.selecionado {
            let centro = layout.centro_botao(botao);
            let mut escala = self
                .layouts
                .get(&chave)
                .and_then(|perfil| perfil.get(&botao))
                .map(|pos| pos.escala)
                .unwrap_or(1.0);
            let slider_rect = Rect::from_min_size(
                Pos2::new(painel.left() + 16.0, painel.top() + 58.0),
                Vec2::new(painel.width() - 32.0, 32.0),
            );
            let mut mudou = false;
            ui.scope_builder(egui::UiBuilder::new().max_rect(slider_rect), |ui| {
                ui.horizontal(|ui| {
                    ui.label(format!("{}:", botao.nome()));
                    if ui.add(egui::Slider::new(&mut escala, 0.6..=1.8).text("tamanho")).changed() {
                        mudou = true;
                    }
                });
            });
            if mudou {
                let perfil = self.layouts.entry(chave.clone()).or_default();
                let atual = perfil.get(&botao).copied().unwrap_or(PosBotao {
                    x: (centro.x - area.left()) / area.width(),
                    y: (centro.y - area.top()) / area.height(),
                    escala: 1.0,
                });
                perfil.insert(botao, PosBotao { escala, ..atual });
                salvar_layouts(&self.cache_dir, &self.layouts);
            }
        } else {
            p.text(
                Pos2::new(painel.left() + 16.0, painel.top() + 74.0),
                Align2::LEFT_CENTER,
                "Toque num botão pra selecionar.",
                FontId::proportional(13.0),
                pal().fraco,
            );
        }
        let restaurar = Rect::from_min_size(
            Pos2::new(painel.left() + 16.0, painel.bottom() - 44.0),
            Vec2::new(150.0, 34.0),
        );
        let concluir = Rect::from_min_size(
            Pos2::new(painel.right() - 126.0, painel.bottom() - 44.0),
            Vec2::new(110.0, 34.0),
        );
        let resp_restaurar = ui.interact(restaurar, egui::Id::new("editor-restaurar"), Sense::click());
        let resp_concluir = ui.interact(concluir, egui::Id::new("editor-concluir"), Sense::click());
        p.rect_filled(restaurar, 17.0, pal().rosa_suave);
        p.text(restaurar.center(), Align2::CENTER_CENTER, "Restaurar padrão", FontId::proportional(13.0), pal().perigo);
        gradiente_vertical(&p, concluir, 17.0, pal().verde_claro, pal().verde_escuro);
        p.text(concluir.center(), Align2::CENTER_CENTER, "Concluir", FontId::proportional(14.0), Color32::WHITE);
        if resp_restaurar.clicked() {
            self.layouts.remove(&chave);
            self.selecionado = None;
            self.arrasto = None;
            salvar_layouts(&self.cache_dir, &self.layouts);
        }
        if resp_concluir.clicked() {
            self.editando = false;
            self.arrasto = None;
            salvar_layouts(&self.cache_dir, &self.layouts);
        }
    }
}

pub(crate) struct Layout {
    pub(crate) corpo: Rect,
    /// Área de apresentação dos modos de escala. No retrato é
    /// maior que a tela 3:2 da moldura: sem isso, num jogo GBA
    /// (240x160 = 3:2) ajustar/preencher/esticar davam o mesmo
    /// retângulo e os modos pareciam mortos.
    pub(crate) area_tela: Rect,
    pub(crate) l: Rect,
    pub(crate) r: Rect,
    pub(crate) cima: Rect,
    pub(crate) baixo: Rect,
    pub(crate) esquerda: Rect,
    pub(crate) direita: Rect,
    pub(crate) dpad_centro: Pos2,
    pub(crate) dpad_braco: f32,
    pub(crate) a: Rect,
    pub(crate) b: Rect,
    pub(crate) a_centro: Pos2,
    pub(crate) b_centro: Pos2,
    pub(crate) ab_raio: f32,
    pub(crate) a_raio: f32,
    pub(crate) b_raio: f32,
    pub(crate) start: Rect,
    pub(crate) select: Rect,
}

impl Layout {
    pub(crate) fn calcular(area: Rect, paisagem: bool) -> Self {
        if paisagem {
            // Paisagem: tela grande no centro, controles nas laterais.
            let corpo = Rect::from_min_max(
                Pos2::new(area.left() + 10.0, area.top() + 60.0),
                Pos2::new(area.right() - 10.0, area.bottom() - 10.0),
            );
            let lado = corpo.width() * 0.20;
            let moldura = Rect::from_min_max(
                Pos2::new(corpo.left() + lado, corpo.top() + 8.0),
                Pos2::new(corpo.right() - lado, corpo.bottom() - 8.0),
            );
            let tela = moldura.shrink(12.0);
            let cy = corpo.center().y;
            let dpad_centro = Pos2::new(corpo.left() + lado * 0.52, cy);
            let braco = (lado * 0.36).min(64.0);
            let esp = braco * 0.62;
            let ab_centro = Pos2::new(corpo.right() - lado * 0.52, cy);
            let raio = (lado * 0.20).min(38.0);
            let a_centro = ab_centro + Vec2::new(raio * 1.15, -raio * 0.75);
            let b_centro = ab_centro + Vec2::new(-raio * 1.15, raio * 0.75);
            Self {
                corpo,
                area_tela: tela,
                l: Rect::from_min_size(Pos2::new(corpo.left() + 16.0, corpo.top() + 12.0), Vec2::new(76.0, 30.0)),
                r: Rect::from_min_size(Pos2::new(corpo.right() - 92.0, corpo.top() + 12.0), Vec2::new(76.0, 30.0)),
                cima: Rect::from_center_size(dpad_centro + Vec2::new(0.0, -braco * 0.62), Vec2::new(esp, braco * 0.76)),
                baixo: Rect::from_center_size(dpad_centro + Vec2::new(0.0, braco * 0.62), Vec2::new(esp, braco * 0.76)),
                esquerda: Rect::from_center_size(dpad_centro + Vec2::new(-braco * 0.62, 0.0), Vec2::new(braco * 0.76, esp)),
                direita: Rect::from_center_size(dpad_centro + Vec2::new(braco * 0.62, 0.0), Vec2::new(braco * 0.76, esp)),
                dpad_centro,
                dpad_braco: braco,
                a: Rect::from_center_size(a_centro, Vec2::splat(raio * 2.2)),
                b: Rect::from_center_size(b_centro, Vec2::splat(raio * 2.2)),
                a_centro,
                b_centro,
                ab_raio: raio,
                a_raio: raio,
                b_raio: raio,
                select: Rect::from_center_size(Pos2::new(corpo.left() + lado * 0.52, corpo.bottom() - 26.0), Vec2::new(72.0, 24.0)),
                start: Rect::from_center_size(Pos2::new(corpo.right() - lado * 0.52, corpo.bottom() - 26.0), Vec2::new(72.0, 24.0)),
            }
        } else {
            // Retrato: corpo Game Boy, tela logo
            // acima dos controles.
            let corpo = Rect::from_min_max(
                Pos2::new(area.left() + 16.0, area.top() + 64.0),
                Pos2::new(area.right() - 16.0, area.bottom() - 12.0),
            );
            let largura_tela = corpo.width() - 56.0;
            let altura_tela = largura_tela * 2.0 / 3.0;
            let moldura = Rect::from_min_size(
                Pos2::new(corpo.center().x - (largura_tela + 24.0) / 2.0, corpo.top() + 104.0),
                Vec2::new(largura_tela + 24.0, altura_tela + 34.0),
            );
            let cy = moldura.bottom() + (corpo.bottom() - moldura.bottom()) * 0.42;
            let dpad_centro = Pos2::new(corpo.left() + corpo.width() * 0.26, cy);
            let braco = corpo.width() * 0.17;
            let esp = braco * 0.62;
            let ab_centro = Pos2::new(corpo.left() + corpo.width() * 0.74, cy);
            let raio = corpo.width() * 0.085;
            let a_centro = ab_centro + Vec2::new(raio * 1.15, -raio * 0.75);
            let b_centro = ab_centro + Vec2::new(-raio * 1.15, raio * 0.75);
            let sy = corpo.bottom() - 64.0;
            // Área de apresentação: largura quase total do corpo e
            // altura até acima dos controles (proporção ~0,88 da
            // largura). É ela que os modos de escala ocupam:
            // ajustar encaixa, preencher corta, esticar distorce,
            // inteira usa múltiplo inteiro — todos visíveis.
            let area_largura = corpo.width() - 28.0;
            let area_topo = moldura.top() + 12.0;
            let area_altura = (area_largura * 0.88)
                .min((cy - braco - 34.0 - area_topo).max(altura_tela));
            let area_tela = Rect::from_min_size(
                Pos2::new(corpo.center().x - area_largura / 2.0, area_topo),
                Vec2::new(area_largura, area_altura),
            );
            Self {
                corpo,
                area_tela,
                l: Rect::from_min_size(Pos2::new(corpo.left() + 26.0, corpo.top() + 16.0), Vec2::new(86.0, 30.0)),
                r: Rect::from_min_size(Pos2::new(corpo.right() - 112.0, corpo.top() + 16.0), Vec2::new(86.0, 30.0)),
                cima: Rect::from_center_size(dpad_centro + Vec2::new(0.0, -braco * 0.62), Vec2::new(esp, braco * 0.76)),
                baixo: Rect::from_center_size(dpad_centro + Vec2::new(0.0, braco * 0.62), Vec2::new(esp, braco * 0.76)),
                esquerda: Rect::from_center_size(dpad_centro + Vec2::new(-braco * 0.62, 0.0), Vec2::new(braco * 0.76, esp)),
                direita: Rect::from_center_size(dpad_centro + Vec2::new(braco * 0.62, 0.0), Vec2::new(braco * 0.76, esp)),
                dpad_centro,
                dpad_braco: braco,
                a: Rect::from_center_size(a_centro, Vec2::splat(raio * 2.2)),
                b: Rect::from_center_size(b_centro, Vec2::splat(raio * 2.2)),
                a_centro,
                b_centro,
                ab_raio: raio,
                a_raio: raio,
                b_raio: raio,
                select: Rect::from_center_size(Pos2::new(corpo.center().x - 52.0, sy), Vec2::new(64.0, 22.0)),
                start: Rect::from_center_size(Pos2::new(corpo.center().x + 52.0, sy), Vec2::new(64.0, 22.0)),
            }
        }
    }
}

impl Layout {
    /// Desktop: tela grande central, sem botões touch.
    pub(crate) fn calcular_desktop(area: Rect) -> Self {
        let corpo = Rect::from_min_max(
            Pos2::new(area.left() + 18.0, area.top() + 64.0),
            Pos2::new(area.right() - 18.0, area.bottom() - 18.0));
        let moldura = corpo.shrink(10.0);
        let tela = moldura.shrink(14.0);
        let fora = Rect::from_min_size(Pos2::new(-500.0, -500.0), Vec2::splat(10.0));
        Self { corpo, area_tela: tela,
            l: fora, r: fora, cima: fora, baixo: fora, esquerda: fora, direita: fora,
            dpad_centro: Pos2::new(-500.0, -500.0), dpad_braco: 40.0,
            a: fora, b: fora, a_centro: Pos2::new(-500.0, -500.0),
            b_centro: Pos2::new(-500.0, -500.0), ab_raio: 30.0, a_raio: 30.0, b_raio: 30.0,
            start: fora, select: fora }
    }

    /// Aplica os overrides do perfil (posições/escalas que o
    /// usuário mexeu no editor) sobre o layout padrão.
    pub(crate) fn aplicar(&mut self, area: Rect, perfil: &Perfil) {
        for (botao, pos) in perfil {
            let centro = Pos2::new(
                area.left() + pos.x * area.width(),
                area.top() + pos.y * area.height(),
            );
            let e = pos.escala;
            match botao {
                Botao::Dpad => {
                    self.dpad_centro = centro;
                    self.dpad_braco *= e;
                    let braco = self.dpad_braco;
                    let esp = braco * 0.62;
                    self.cima = Rect::from_center_size(centro + Vec2::new(0.0, -braco * 0.62), Vec2::new(esp, braco * 0.76));
                    self.baixo = Rect::from_center_size(centro + Vec2::new(0.0, braco * 0.62), Vec2::new(esp, braco * 0.76));
                    self.esquerda = Rect::from_center_size(centro + Vec2::new(-braco * 0.62, 0.0), Vec2::new(braco * 0.76, esp));
                    self.direita = Rect::from_center_size(centro + Vec2::new(braco * 0.62, 0.0), Vec2::new(braco * 0.76, esp));
                }
                Botao::A => {
                    self.a_centro = centro;
                    self.a_raio = self.ab_raio * e;
                    self.a = Rect::from_center_size(centro, Vec2::splat(self.a_raio * 2.2));
                }
                Botao::B => {
                    self.b_centro = centro;
                    self.b_raio = self.ab_raio * e;
                    self.b = Rect::from_center_size(centro, Vec2::splat(self.b_raio * 2.2));
                }
                Botao::L => self.l = Rect::from_center_size(centro, self.l.size() * e),
                Botao::R => self.r = Rect::from_center_size(centro, self.r.size() * e),
                Botao::Start => self.start = Rect::from_center_size(centro, self.start.size() * e),
                Botao::Select => self.select = Rect::from_center_size(centro, self.select.size() * e),
            }
        }
    }

    pub(crate) fn rect_botao(&self, botao: Botao) -> Rect {
        match botao {
            Botao::Dpad => Rect::from_center_size(self.dpad_centro, Vec2::splat(self.dpad_braco * 2.0)),
            Botao::A => self.a,
            Botao::B => self.b,
            Botao::L => self.l,
            Botao::R => self.r,
            Botao::Start => self.start,
            Botao::Select => self.select,
        }
    }

    pub(crate) fn centro_botao(&self, botao: Botao) -> Pos2 {
        self.rect_botao(botao).center()
    }
}


pub(crate) const TECLAS_PADRAO: [egui::Key; 10] = [egui::Key::ArrowUp, egui::Key::ArrowDown,
    egui::Key::ArrowLeft, egui::Key::ArrowRight, egui::Key::X, egui::Key::Z,
    egui::Key::Q, egui::Key::W, egui::Key::Enter, egui::Key::Space];
pub(crate) fn carregar_teclas(cache: &Path) -> [egui::Key; 10] {
    let mut teclas = TECLAS_PADRAO;
    if let Ok(texto) = std::fs::read_to_string(cache.join("teclas.txt")) {
        for (i, nome) in texto.lines().take(10).enumerate() {
            if let Some(k) = egui::Key::from_name(nome.trim()) { teclas[i] = k; }
        }
    }
    teclas
}
pub(crate) fn salvar_teclas(cache: &Path, teclas: &[egui::Key; 10]) {
    let texto: Vec<String> = teclas.iter().map(|k| k.name().to_string()).collect();
    let _ = std::fs::create_dir_all(cache);
    let _ = capixaba_frontend::write_atomic(&cache.join("teclas.txt"), texto.join("\n").as_bytes());
}

pub(crate) fn desenhar_corpo(p: &egui::Painter, layout: &Layout, paisagem: bool, tela: Rect, moldura_tipo: Moldura) {
    let corpo = layout.corpo;
    p.rect_filled(corpo.translate(Vec2::new(0.0, 10.0)), 36.0,
        Color32::from_rgba_unmultiplied(120, 100, 190, 70));
    let (ctopo, cbase, cframe) = cores_moldura(moldura_tipo);
    if moldura_tipo != Moldura::SemMoldura {
        gradiente_vertical(p, corpo, 36.0, ctopo, cbase);
        if moldura_tipo == Moldura::Colorida {
            for (i, cor) in [rgb(239,68,68), rgb(245,183,49), rgb(62,207,155), rgb(56,189,248)].iter().enumerate() {
                let y = corpo.top() + 18.0 + i as f32 * 7.0;
                p.line_segment([Pos2::new(corpo.left()+24.0,y), Pos2::new(corpo.right()-24.0,y)], Stroke::new(3.0_f32,*cor));
            }
        }
    }
    textura_corpo(p, corpo);
    p.rect_stroke(corpo, 36.0, Stroke::new(1.5_f32, pal().lavanda_clara), StrokeKind::Inside);
    // Moldura acompanha a tela final do modo de escala, pra
    // preencher/esticar não vazarem pra fora do card branco.
    let moldura = Rect::from_min_max(
        Pos2::new(tela.left() - 12.0, tela.top() - 12.0),
        Pos2::new(tela.right() + 12.0, tela.bottom() + 24.0),
    );
    p.rect_filled(moldura.translate(Vec2::new(0.0, 4.0)), 18.0,
        Color32::from_rgba_unmultiplied(120, 100, 190, 60));
    p.rect_filled(moldura, 18.0, if moldura_tipo == Moldura::SemMoldura { Color32::from_rgb(24,22,38) } else { cframe });
    // Miolo escuro atrás da tela, pra contraste do jogo.
    p.rect_filled(tela.expand(5.0), 10.0, Color32::from_rgb(30, 26, 48));
    p.circle_filled(Pos2::new(moldura.left() + 22.0, moldura.bottom() - 11.0), 3.5, pal().verde);
    p.text(
        Pos2::new(moldura.center().x, moldura.bottom() - 11.0),
        Align2::CENTER_CENTER,
        "RETRONOX",
        FontId::proportional(11.0),
        pal().fraco,
    );
    if !paisagem {
        p.text(
            Pos2::new(corpo.center().x, corpo.top() + 72.0),
            Align2::CENTER_CENTER,
            "RetroNox",
            FontId::proportional(22.0),
            pal().titulo,
        );
        for i in 0..5 {
            let x = corpo.right() - 34.0 - i as f32 * 11.0;
            p.line_segment(
                [Pos2::new(x, corpo.bottom() - 40.0), Pos2::new(x - 12.0, corpo.bottom() - 22.0)],
                Stroke::new(3.5_f32, pal().lavanda),
            );
        }
    }
}

/// Vetor do analógico touch: dedo dentro do círculo do
/// direcional, normalizado pelo raio (comprimento até 1).
/// Fora da zona morta de 0,28 o vetor vale; dentro, é centro.
pub(crate) fn vetor_analogico(pontos: &[Pos2], layout: &Layout) -> Option<Vec2> {
    let raio = layout.dpad_braco * 1.18;
    pontos.iter().find_map(|pos| {
        let d = *pos - layout.dpad_centro;
        if d.length() <= raio {
            let v = d / layout.dpad_braco;
            let v = if v.length() > 1.0 { v.normalized() } else { v };
            Some(if v.length() < 0.28 { Vec2::ZERO } else { v })
        } else {
            None
        }
    })
}

/// Cores da skin (principal, escura, texto). None = Capixaba,
/// que mantém A turquesa / B rosa / D-pad roxo / pílulas claras.
pub(crate) fn cores_skin(skin: SkinBotoes) -> Option<(Color32, Color32, Color32)> {
    match skin {
        SkinBotoes::Capixaba => None,
        SkinBotoes::Preto => Some((rgb(52, 52, 58), rgb(18, 18, 22), Color32::WHITE)),
        SkinBotoes::Branco => Some((rgb(245, 245, 248), rgb(198, 200, 210), rgb(43, 34, 74))),
        SkinBotoes::Verde => Some((rgb(34, 197, 94), rgb(21, 128, 61), Color32::WHITE)),
        SkinBotoes::Vermelho => Some((rgb(239, 68, 68), rgb(185, 28, 28), Color32::WHITE)),
        SkinBotoes::Azul => Some((rgb(37, 99, 235), rgb(30, 64, 175), Color32::WHITE)),
    }
}

pub(crate) fn desenhar_controles(
    p: &egui::Painter,
    layout: &Layout,
    input: &Input,
    cfg: &Ajustes,
    analogico: Option<Vec2>,
) {
    // Opacidade dos botões: desenha numa camada com alfa global.
    let mut p_opaco = p.clone();
    p_opaco.set_opacity(f32::from(cfg.opacidade_botoes.clamp(40, 100)) / 100.0);
    let p = &p_opaco;
    let skin = cores_skin(cfg.skin_botoes);
    pilula(p, layout.l, "L", input.l, skin);
    pilula(p, layout.r, "R", input.r, skin);
    pilula(p, layout.select, "SELECT", input.select, skin);
    pilula(p, layout.start, "START", input.start, skin);
    if cfg.direcional == TipoDirecional::Analogico {
        desenhar_analogico(p, layout, analogico.unwrap_or(Vec2::ZERO), skin);
        let (cor_a, esc_a) = skin.map(|(c, e, _)| (c, e)).unwrap_or((TURQUESA, TURQUESA_ESCURO));
        let (cor_b, esc_b) = skin.map(|(c, e, _)| (c, e)).unwrap_or((ROSA_B, pal().perigo));
        redondo(p, layout.a_centro, layout.a_raio, "A", cor_a, esc_a, input.a);
        redondo(p, layout.b_centro, layout.b_raio, "B", cor_b, esc_b, input.b);
        return;
    }
    // D-pad em cruz
    let centro = layout.dpad_centro;
    let braco = layout.dpad_braco;
    let esp = braco * 0.62;
    let vertical = Rect::from_center_size(centro, Vec2::new(esp, braco * 2.0));
    let horizontal = Rect::from_center_size(centro, Vec2::new(braco * 2.0, esp));
    for r in [vertical, horizontal] {
        p.rect_filled(r.translate(Vec2::new(0.0, 5.0)), 10.0,
            Color32::from_rgba_unmultiplied(61, 43, 107, 70));
    }
    for r in [vertical, horizontal] {
        let (topo, base) = skin
            .map(|(c, e, _)| (c, e))
            .unwrap_or((pal().roxo_medio, pal().roxo_fundo));
        gradiente_vertical(p, r, 10.0, topo, base);
    }
    for (rect, apertado) in [
        (layout.cima, input.up),
        (layout.baixo, input.down),
        (layout.esquerda, input.left),
        (layout.direita, input.right),
    ] {
        if apertado {
            p.rect_filled(rect, 8.0, Color32::from_white_alpha(48));
        }
    }
    p.circle_filled(centro, esp * 0.30, pal().lavanda);
    let seta = Color32::from_white_alpha(150);
    let tri = |c: Pos2, dir: Vec2| {
        let perp = Vec2::new(-dir.y, dir.x);
        p.add(egui::Shape::convex_polygon(
            vec![c + dir * 7.0, c - dir * 5.0 + perp * 6.0, c - dir * 5.0 - perp * 6.0],
            seta,
            Stroke::NONE,
        ));
    };
    tri(centro + Vec2::new(0.0, -braco * 0.72), Vec2::new(0.0, -1.0));
    tri(centro + Vec2::new(0.0, braco * 0.72), Vec2::new(0.0, 1.0));
    tri(centro + Vec2::new(-braco * 0.72, 0.0), Vec2::new(-1.0, 0.0));
    tri(centro + Vec2::new(braco * 0.72, 0.0), Vec2::new(1.0, 0.0));
    let (cor_a, esc_a) = skin.map(|(c, e, _)| (c, e)).unwrap_or((TURQUESA, TURQUESA_ESCURO));
    let (cor_b, esc_b) = skin.map(|(c, e, _)| (c, e)).unwrap_or((ROSA_B, pal().perigo));
    redondo(p, layout.a_centro, layout.a_raio, "A", cor_a, esc_a, input.a);
    redondo(p, layout.b_centro, layout.b_raio, "B", cor_b, esc_b, input.b);
}

/// Analógico redondo tipo thumbstick: base côncava, anel e
/// chapéu que inclina pro lado do dedo (com pontinhos de grip).
pub(crate) fn desenhar_analogico(
    p: &egui::Painter,
    layout: &Layout,
    vetor: Vec2,
    skin: Option<(Color32, Color32, Color32)>,
) {
    let centro = layout.dpad_centro;
    let braco = layout.dpad_braco;
    let (cor, escura, _) = skin.unwrap_or((pal().roxo_medio, pal().roxo_fundo, Color32::WHITE));
    // Base: sombra, prato escuro e anel interno.
    p.circle_filled(centro + Vec2::new(0.0, 6.0), braco * 1.02,
        Color32::from_rgba_unmultiplied(61, 43, 107, 80));
    p.circle_filled(centro, braco * 1.02, escura);
    p.circle_filled(centro, braco * 0.94, cor);
    p.circle_filled(centro, braco * 0.80, escura);
    p.circle_stroke(centro, braco * 0.80, Stroke::new(2.0_f32,
        Color32::from_white_alpha(70)));
    // Haste + chapéu inclinado.
    let chapeu = centro + vetor * braco * 0.42;
    p.line_segment([centro, chapeu], Stroke::new(braco * 0.34, escura));
    let raio = braco * 0.58;
    p.circle_filled(chapeu + Vec2::new(0.0, 5.0), raio, Color32::from_black_alpha(80));
    p.circle_filled(chapeu, raio, escura);
    p.circle_filled(chapeu + Vec2::new(0.0, -raio * 0.12), raio * 0.92, cor);
    // Topo côncavo + grip.
    p.circle_filled(chapeu + Vec2::new(0.0, -raio * 0.10), raio * 0.62, escura);
    p.circle_filled(chapeu + Vec2::new(0.0, -raio * 0.14), raio * 0.56, cor);
    for i in 0..8 {
        let ang = i as f32 / 8.0 * std::f32::consts::TAU;
        let pos = chapeu + Vec2::new(ang.cos(), ang.sin()) * raio * 0.78
            + Vec2::new(0.0, -raio * 0.10);
        p.circle_filled(pos, 2.4, Color32::from_white_alpha(110));
    }
    p.circle_filled(chapeu + Vec2::new(-raio * 0.34, -raio * 0.46), raio * 0.24,
        Color32::from_white_alpha(80));
}

pub(crate) fn pilula(
    p: &egui::Painter,
    rect: Rect,
    rotulo: &str,
    apertado: bool,
    skin: Option<(Color32, Color32, Color32)>,
) {
    let r = if apertado { rect.translate(Vec2::new(0.0, 2.0)) } else { rect };
    if !apertado {
        p.rect_filled(rect.translate(Vec2::new(0.0, 3.0)), rect.height() / 2.0,
            Color32::from_rgba_unmultiplied(120, 100, 190, 55));
    }
    let (fundo, texto) = match skin {
        Some((cor, escura, texto)) => (if apertado { escura } else { cor }, texto),
        None => (
            if apertado { pal().menta } else { pal().card },
            if apertado { Color32::from_rgb(43, 34, 74) } else { pal().titulo },
        ),
    };
    p.rect_filled(r, r.height() / 2.0, fundo);
    p.rect_stroke(r, r.height() / 2.0, Stroke::new(1.0_f32, pal().lavanda_clara), StrokeKind::Inside);
    p.text(r.center(), Align2::CENTER_CENTER, rotulo, FontId::proportional(12.0), texto);
}

pub(crate) fn redondo(p: &egui::Painter, centro: Pos2, raio: f32, rotulo: &str, cor: Color32, cor_escura: Color32, apertado: bool) {
    let c = if apertado { centro + Vec2::new(0.0, 3.0) } else { centro };
    if !apertado {
        p.circle_filled(centro + Vec2::new(0.0, 5.0), raio, Color32::from_black_alpha(70));
    }
    p.circle_filled(c, raio, cor_escura);
    p.circle_filled(c + Vec2::new(0.0, -raio * 0.14), raio * 0.92, cor);
    p.circle_filled(c + Vec2::new(-raio * 0.32, -raio * 0.42), raio * 0.30, Color32::from_white_alpha(70));
    p.text(c, Align2::CENTER_CENTER, rotulo, FontId::proportional(raio * 0.85), Color32::WHITE);
}
