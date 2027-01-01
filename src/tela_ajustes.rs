//! Tela de ajustes (global e dentro do jogo) e prévia de vídeo.

use crate::{PainelJogo, Confirmacao, App, salvar_layouts, util};
use crate::ajustes::{Ajustes, Escala, FiltroTextura, Frameskip, Moldura, SkinBotoes, Tema, TipoDirecional};
use crate::desenho::{folha, cabecalho_folha, interruptor, chips, cores_moldura, desenhar_crt, encaixar, imagem_exemplo, gradiente_vertical};
use crate::tema::{pal, texto_que_cabe};
use capixaba_frontend::color::{apply_ghosting, filter_pixels, upscale2x, ColorLut};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

impl App {
    /// Ajustes dentro do jogo (folha sobre a tela, jogo congelado).
    pub(crate) fn painel_ajustes_jogo(&mut self, ui: &mut egui::Ui, area: Rect) {
        let p = ui.painter().clone();
        let card = folha(&p, area, 560.0);
        if cabecalho_folha(ui, &p, card, "Ajustes do emulador", "") {
            self.painel_jogo = Some(PainelJogo::Menu);
            return;
        }
        let conteudo = Rect::from_min_max(
            Pos2::new(card.left(), card.top() + 56.0), card.max);
        self.conteudo_ajustes(ui, conteudo, true);
    }

    /// Aba Ajustes da home: mesmo conteúdo, escopo global.
    pub(crate) fn tela_ajustes(&mut self, ui: &mut egui::Ui, area: Rect) {
        let conteudo = Rect::from_min_max(
            Pos2::new(area.left(), area.top() + 64.0), area.max);
        self.conteudo_ajustes(ui, conteudo, false);
    }

    /// Tela de configurações completa (concepção 2): vídeo,
    /// áudio, jogo, estados/rewind, cheats, biblioteca,
    /// controles e sistema.
    pub(crate) fn conteudo_ajustes(&mut self, ui: &mut egui::Ui, area: Rect, no_jogo: bool) {
        #[derive(Clone, Copy)]
        enum Acao {
            EscolherPasta,
            #[cfg(target_os = "android")]
            NavegarPastas,
            EditarBotoes,
            RestaurarLayout,
            AbrirEstados,
            AbrirCheats,
            Hardcore(bool),
            ApagarConfigJogo,
            RestaurarPadrao,
            Privacidade,
            ExportarBackup,
            ImportarBackup,
            #[cfg(not(target_os="android"))]
            RemapearTecla(usize),
            Aviso(&'static str),
        }
        enum Linha {
            Chips {
                rotulo: &'static str,
                desc: &'static str,
                opcoes: &'static [&'static str],
                ativo: usize,
                id: &'static str,
                aplicar: fn(&mut Ajustes, usize),
            },
            Interruptor {
                rotulo: &'static str,
                desc: &'static str,
                ligado: bool,
                id: &'static str,
                aplicar: fn(&mut Ajustes, bool),
            },
            Slider {
                rotulo: &'static str,
                desc: &'static str,
                min: f32,
                max: f32,
                valor: f32,
                texto_valor: String,
                id: &'static str,
                aplicar: fn(&mut Ajustes, f32),
            },
            Acao {
                rotulo: &'static str,
                desc: String,
                acao: Acao,
            },
            Hardcore { ligado: bool },
            Info { rotulo: &'static str, desc: String },
        }

        let p = ui.painter().clone();
        let margem = 20.0;
        let largura = (area.width() - margem * 2.0).min(620.0);
        let esquerda = area.center().x - largura / 2.0;
        let escopo_jogo = no_jogo && self.escopo_jogo && self.sessao.is_some();
        let mut cfg = if escopo_jogo {
            self.cfg_jogo.unwrap_or(self.cfg_global)
        } else {
            self.cfg_global
        };
        let antes = cfg;
        let hardcore_atual = self.sessao.as_ref().map(|s| s.hardcore).unwrap_or(false);
        let tem_config_jogo = self.cfg_jogo.is_some();

        // Cabeçalho + escopo.
        let mut y = area.top() + 26.0;
        if !no_jogo {
            p.text(Pos2::new(esquerda, y), Align2::LEFT_CENTER,
                "Ajustes", FontId::proportional(26.0), pal().titulo);
            y += 30.0;
            let galley = p.layout(
                "Vale pra todos os jogos. Dentro de um jogo, dá pra ajustar só pra ele."
                    .into(), FontId::proportional(12.5), pal().fraco, largura);
            let gh = galley.size().y;
            p.galley(Pos2::new(esquerda, y - 8.0), galley, pal().fraco);
            y += gh + 6.0;
        } else {
            let chips_rect = Rect::from_min_size(
                Pos2::new(esquerda, y - 18.0), Vec2::new(largura.min(320.0), 38.0));
            if let Some(i) = chips(ui, &p, chips_rect, &["Global", "Este jogo"],
                if self.escopo_jogo { 1 } else { 0 }, "ajustes-escopo") {
                self.escopo_jogo = i == 1;
                return; // redesenha já no escopo novo
            }
            p.text(Pos2::new(esquerda, y + 34.0), Align2::LEFT_CENTER,
                if escopo_jogo {
                    if tem_config_jogo {
                        "Estes ajustes valem só pra este jogo."
                    } else {
                        "Ao mexer, este jogo ganha ajustes próprios."
                    }
                } else if tem_config_jogo {
                    "Global — mas este jogo tem ajustes próprios por cima."
                } else {
                    "Estes ajustes valem pra todos os jogos."
                },
                FontId::proportional(12.5), pal().fraco);
            y += 56.0;
        }

        let secoes: Vec<(&str, &str, Vec<Linha>)> = vec![
            ("◐", "Aparência", vec![
                Linha::Chips { rotulo: "Tema", desc: "Claro, escuro ou o do sistema",
                    opcoes: &["Claro", "Escuro", "Sistema"],
                    ativo: match self.cfg_global.tema {
                        Tema::Claro => 0, Tema::Escuro => 1, Tema::Sistema => 2 },
                    id: "cfg-tema",
                    aplicar: |c, i| c.tema = [Tema::Claro, Tema::Escuro, Tema::Sistema][i] },
            ]),
            ("▶", "Vídeo", vec![
                Linha::Chips { rotulo: "Filtro da textura", desc: "Pixel nítido ou suavizado",
                    opcoes: &["Nearest", "Bilinear"],
                    ativo: match cfg.filtro { FiltroTextura::Nearest => 0, FiltroTextura::Bilinear => 1 },
                    id: "cfg-filtro",
                    aplicar: |c, i| c.filtro = if i == 1 { FiltroTextura::Bilinear } else { FiltroTextura::Nearest } },
                Linha::Chips { rotulo: "Escala da tela", desc: "Como a imagem ocupa a moldura",
                    opcoes: &["Ajustar", "Inteira", "Preencher", "Esticar"],
                    ativo: match cfg.escala { Escala::Ajustar => 0, Escala::Inteira => 1, Escala::Preencher => 2, Escala::Esticar => 3 },
                    id: "cfg-escala",
                    aplicar: |c, i| c.escala = [Escala::Ajustar, Escala::Inteira, Escala::Preencher, Escala::Esticar][i] },
                Linha::Slider { rotulo: "Grade LCD", desc: "Grade do painel original",
                    min: 0.0, max: 60.0, valor: f32::from(cfg.grade_lcd),
                    texto_valor: format!("{}%", cfg.grade_lcd), id: "cfg-grade",
                    aplicar: |c, v| c.grade_lcd = v.round() as u8 },
                Linha::Slider { rotulo: "Scanlines", desc: "Linhas horizontais escuras",
                    min: 0.0, max: 60.0, valor: f32::from(cfg.scanlines),
                    texto_valor: format!("{}%", cfg.scanlines), id: "cfg-scan",
                    aplicar: |c, v| c.scanlines = v.round() as u8 },
                Linha::Slider { rotulo: "Ghosting LCD", desc: "Persistência do quadro",
                    min: 0.0, max: 80.0, valor: f32::from(cfg.ghosting),
                    texto_valor: format!("{}%", cfg.ghosting), id: "cfg-ghost",
                    aplicar: |c, v| c.ghosting = v.round() as u8 },
                Linha::Chips { rotulo: "Correção de cor", desc: "Perfil do LCD original",
                    opcoes: &["Desligada", "GBA", "GBC"],
                    ativo: match cfg.perfil_cor {
                        capixaba_frontend::color::ColorProfile::Desligada => 0,
                        capixaba_frontend::color::ColorProfile::Gba => 1,
                        capixaba_frontend::color::ColorProfile::Gbc => 2,
                    },
                    id: "cfg-perfil-cor",
                    aplicar: |c, i| c.perfil_cor = [
                        capixaba_frontend::color::ColorProfile::Desligada,
                        capixaba_frontend::color::ColorProfile::Gba,
                        capixaba_frontend::color::ColorProfile::Gbc][i] },
                Linha::Slider { rotulo: "Saturação", desc: "Intensidade das cores",
                    min: 50.0, max: 150.0, valor: f32::from(cfg.saturacao),
                    texto_valor: format!("{}%", cfg.saturacao), id: "cfg-sat",
                    aplicar: |c, v| c.saturacao = v.round() as u8 },
                Linha::Slider { rotulo: "Brilho", desc: "",
                    min: 50.0, max: 150.0, valor: f32::from(cfg.brilho),
                    texto_valor: format!("{}%", cfg.brilho), id: "cfg-brilho",
                    aplicar: |c, v| c.brilho = v.round() as u8 },
                Linha::Slider { rotulo: "Contraste", desc: "",
                    min: 50.0, max: 150.0, valor: f32::from(cfg.contraste),
                    texto_valor: format!("{}%", cfg.contraste), id: "cfg-contraste",
                    aplicar: |c, v| c.contraste = v.round() as u8 },
                Linha::Slider { rotulo: "Gamma", desc: "Meios-tons claros/escuros",
                    min: 6.0, max: 16.0, valor: f32::from(cfg.gamma_x10),
                    texto_valor: format!("{:.1}", f32::from(cfg.gamma_x10) / 10.0),
                    id: "cfg-gamma",
                    aplicar: |c, v| c.gamma_x10 = v.round() as u8 },
                Linha::Chips { rotulo: "Upscale 2x", desc: "Suaviza as bordas",
                    opcoes: &["Desligado", "xBR 2x", "hq2x"],
                    ativo: match cfg.upscale {
                        capixaba_frontend::color::UpscaleMode::Desligado => 0,
                        capixaba_frontend::color::UpscaleMode::Xbr2 => 1,
                        capixaba_frontend::color::UpscaleMode::Hqx2 => 2,
                    },
                    id: "cfg-upscale",
                    aplicar: |c, i| c.upscale = [
                        capixaba_frontend::color::UpscaleMode::Desligado,
                        capixaba_frontend::color::UpscaleMode::Xbr2,
                        capixaba_frontend::color::UpscaleMode::Hqx2][i] },
                Linha::Interruptor { rotulo: "Paleta cinza", desc: "Preto e branco estilo GB",
                    ligado: cfg.paleta_cinza, id: "cfg-cinza",
                    aplicar: |c, v| c.paleta_cinza = v },
                Linha::Chips { rotulo: "Moldura / skin", desc: "Arte ao redor da tela do jogo",
                    opcoes: &["Capixaba", "Lavanda", "Menta", "Escura", "Colorida", "Sem"],
                    ativo: match cfg.moldura { Moldura::Capixaba=>0, Moldura::Lavanda=>1, Moldura::Menta=>2, Moldura::Escura=>3, Moldura::Colorida=>4, Moldura::SemMoldura=>5 },
                    id: "cfg-moldura",
                    aplicar: |c,i| c.moldura=[Moldura::Capixaba,Moldura::Lavanda,Moldura::Menta,Moldura::Escura,Moldura::Colorida,Moldura::SemMoldura][i] },
                Linha::Slider { rotulo: "Shader CRT", desc: "Curvatura, brilho, vinheta e máscara RGB",
                    min:0.0,max:100.0,valor:f32::from(cfg.crt),
                    texto_valor:format!("{}%",cfg.crt),id:"cfg-crt",
                    aplicar:|c,v| c.crt=v.round() as u8 },
            ]),
            ("♪", "Áudio", vec![
                Linha::Slider { rotulo: "Volume", desc: "Direto nas amostras",
                    min: 0.0, max: 100.0, valor: f32::from(cfg.volume),
                    texto_valor: format!("{}%", cfg.volume), id: "cfg-volume",
                    aplicar: |c, v| c.volume = v.round() as u8 },
                Linha::Interruptor { rotulo: "Mudo", desc: "Silencia sem mexer no volume",
                    ligado: cfg.mudo, id: "cfg-mudo",
                    aplicar: |c, v| c.mudo = v },
                Linha::Interruptor { rotulo: "Mono", desc: "Mistura esquerdo/direito",
                    ligado: cfg.mono, id: "cfg-mono",
                    aplicar: |c, v| c.mono = v },
                Linha::Chips { rotulo: "Latência do áudio", desc: "Tamanho da fila de som",
                    opcoes:&["20 ms","50 ms","100 ms","150 ms"],
                    ativo: match cfg.latencia_audio_ms {20=>0,100=>2,150=>3,_=>1},
                    id:"cfg-latencia", aplicar:|c,i| c.latencia_audio_ms=[20,50,100,150][i] },
                Linha::Interruptor { rotulo: "Vibração nos botões", desc: "Toque tátil ao apertar (Android)",
                    ligado:cfg.vibracao,id:"cfg-vibracao",aplicar:|c,v| c.vibracao=v },
            ]),
            ("🎮", "Jogo", vec![
                Linha::Chips { rotulo: "Velocidade", desc: if hardcore_atual {
                        "Hardcore bloqueia a câmera lenta"
                    } else {
                        "Câmera lenta ou aceleração"
                    },
                    opcoes: &["0,5×", "1×", "2×", "4×"],
                    ativo: [5u8, 10, 20, 40].iter().position(|&v| v == cfg.velocidade_x10).unwrap_or(1),
                    id: "cfg-velocidade",
                    aplicar: |c, i| c.velocidade_x10 = [5u8, 10, 20, 40][i] },
                Linha::Chips { rotulo: "Frameskip", desc: "Pula render pra manter o ritmo",
                    opcoes: &["Desligado", "Auto", "1", "2"],
                    ativo: match cfg.frameskip {
                        Frameskip::Desligado => 0, Frameskip::Auto => 1,
                        Frameskip::Fixo(1) => 2, Frameskip::Fixo(_) => 3,
                    },
                    id: "cfg-frameskip",
                    aplicar: |c, i| c.frameskip = [Frameskip::Desligado, Frameskip::Auto,
                        Frameskip::Fixo(1), Frameskip::Fixo(2)][i] },
                Linha::Interruptor { rotulo: "Mostrar FPS", desc: "Ritmo na barra do jogo",
                    ligado: cfg.mostrar_fps, id: "cfg-fps",
                    aplicar: |c, v| c.mostrar_fps = v },
                Linha::Interruptor { rotulo: "Carregar estado ao abrir",
                    desc: "Estado mais recente entra sozinho",
                    ligado: cfg.auto_carregar_estado, id: "cfg-autoload",
                    aplicar: |c, v| c.auto_carregar_estado = v },
                Linha::Slider { rotulo: "Sensor solar (Boktai)", desc: "Luz do cartucho: 0 escuro, 10 sol forte",
                    min: 0.0, max: 10.0, valor: f32::from(cfg.nivel_solar),
                    texto_valor: if cfg.nivel_solar == 0 { "Escuro".into() } else { format!("{}/10", cfg.nivel_solar) },
                    id: "cfg-solar",
                    aplicar: |c, v| c.nivel_solar = v.round() as u8 },
                Linha::Slider { rotulo: "Opacidade dos botões", desc: "Botões mais discretos",
                    min: 40.0, max: 100.0, valor: f32::from(cfg.opacidade_botoes),
                    texto_valor: format!("{}%", cfg.opacidade_botoes), id: "cfg-opacidade",
                    aplicar: |c, v| c.opacidade_botoes = v.round() as u8 },
            ]),
            ("💾", "Estados e rewind", {
                let mut linhas = Vec::new();
                if no_jogo {
                    linhas.push(Linha::Acao { rotulo: "Savestates",
                        desc: "8 slots com foto e data".into(), acao: Acao::AbrirEstados });
                } else {
                    linhas.push(Linha::Info { rotulo: "Savestates",
                        desc: "Abra um jogo e toque em Menu › Savestates".into() });
                }
                linhas.push(Linha::Interruptor { rotulo: "Rewind",
                    desc: "Estados em memória p/ voltar",
                    ligado: cfg.rewind, id: "cfg-rewind",
                    aplicar: |c, v| c.rewind = v });
                linhas.push(Linha::Chips { rotulo: "Intervalo do rewind",
                    desc: "Quadros entre cada captura",
                    opcoes: &["15", "30", "60"],
                    ativo: match cfg.rewind_intervalo { 15 => 0, 60 => 2, _ => 1 },
                    id: "cfg-rewind-intervalo",
                    aplicar: |c, i| c.rewind_intervalo = [15u16, 30, 60][i] });
                if no_jogo {
                    linhas.push(Linha::Hardcore { ligado: hardcore_atual });
                } else {
                    linhas.push(Linha::Info { rotulo: "Modo hardcore",
                        desc: "Liga dentro do jogo, só pra ele (reinicia)".into() });
                }
                linhas
            }),
            ("★", "Cheats", {
                let mut linhas = Vec::new();
                if no_jogo {
                    let (total, ligados) = match self.sessao.as_ref() {
                        Some(s) => (s.cheats.len(), s.cheats.iter().filter(|c| c.on).count()),
                        None => (0, 0),
                    };
                    linhas.push(Linha::Acao { rotulo: "Cheats deste jogo",
                        desc: if total == 0 {
                            "Nenhum encontrado — dá pra adicionar código".into()
                        } else {
                            format!("{ligados} de {total} ligados")
                        },
                        acao: Acao::AbrirCheats });
                } else {
                    linhas.push(Linha::Info { rotulo: "Cheats",
                        desc: "Abra um jogo e toque em Menu › Cheats".into() });
                }
                linhas.push(Linha::Info { rotulo: "De onde vêm",
                    desc: ".cht/.cheats ao lado do jogo ou banco".into() });
                linhas
            }),
            ("☰", "Biblioteca", vec![
                Linha::Info { rotulo: "Pasta de jogos",
                    desc: format!("{}  •  {} jogos", self.nome_pasta_atual(), self.roms.len()) },
                Linha::Acao { rotulo: "Escolher pasta de jogos",
                    desc: if cfg!(target_os="android") { "Seletor de pastas do Android".into() } else { "Abrir o seletor de pastas do sistema".into() }, acao: Acao::EscolherPasta },
                #[cfg(target_os = "android")]
                Linha::Acao { rotulo: "Pasta local do aplicativo",
                    desc: "Alternativa sem o seletor do sistema".into(),
                    acao: Acao::NavegarPastas },
            ]),
            ("✚", "Controles", { let linhas_controle = vec![
                Linha::Chips { rotulo: "Direcional", desc: "Cruz de setinhas ou analógico redondo",
                    opcoes: &["Setinhas", "Analógico"],
                    ativo: match cfg.direcional {
                        TipoDirecional::Setinhas => 0, TipoDirecional::Analogico => 1 },
                    id: "cfg-direcional",
                    aplicar: |c, i| c.direcional = if i == 1 {
                        TipoDirecional::Analogico
                    } else {
                        TipoDirecional::Setinhas
                    } },
                Linha::Chips { rotulo: "Skin dos botões", desc: "Cor dos botões touch",
                    opcoes: &["Capixaba", "Preto", "Branco", "Verde", "Vermelho", "Azul"],
                    ativo: match cfg.skin_botoes {
                        SkinBotoes::Capixaba => 0, SkinBotoes::Preto => 1,
                        SkinBotoes::Branco => 2, SkinBotoes::Verde => 3,
                        SkinBotoes::Vermelho => 4, SkinBotoes::Azul => 5 },
                    id: "cfg-skin-botoes",
                    aplicar: |c, i| c.skin_botoes = [
                        SkinBotoes::Capixaba, SkinBotoes::Preto, SkinBotoes::Branco,
                        SkinBotoes::Verde, SkinBotoes::Vermelho, SkinBotoes::Azul][i] },
                Linha::Acao { rotulo: "Editar botões",
                    desc: "Arrastar e redimensionar".into(),
                    acao: Acao::EditarBotoes },
                Linha::Acao { rotulo: "Restaurar layout padrão",
                    desc: "Apaga os perfis de botões salvos".into(),
                    acao: Acao::RestaurarLayout },
                Linha::Info { rotulo: "Atalhos Select+...",
                    desc: "R salva · L carrega · Start menu · B pausa".into() },
                Linha::Info { rotulo: "Atalhos Select+setas",
                    desc: "↑/↓ troca o slot · ←/→ a velocidade".into() },
                Linha::Info { rotulo: "Teclado (PC)",
                    desc: "Setas, Z/X, Q/W, Enter, Shift=Select, F5/F8 estado".into() },
            ];
            #[cfg(not(target_os="android"))]
            let mut linhas_controle = linhas_controle;
            #[cfg(not(target_os="android"))]
            {
                let nome_controle = self.controle.nome();
                linhas_controle.push(Linha::Info { rotulo:"Controle físico",
                    desc: nome_controle.unwrap_or_else(|| "Nenhum conectado (USB/Bluetooth)".into()) });
                for (i, nome) in ["Tecla Cima","Tecla Baixo","Tecla Esquerda","Tecla Direita","Tecla A","Tecla B","Tecla L","Tecla R","Tecla Start","Tecla Select"].iter().enumerate() {
                    linhas_controle.push(Linha::Acao { rotulo: nome,
                        desc: if self.remapeando==Some(i) { "Pressione a nova tecla… (Esc cancela)".into() } else { format!("{:?} — toque pra remapear", self.teclas[i]) },
                        acao: Acao::RemapearTecla(i) });
                }
            }
            linhas_controle }),
            ("⚙", "Sistema", {
                let mut linhas = vec![
                    Linha::Info { rotulo: "RetroNox",
                        desc: format!("Versão {} • GB/GBC/GBA, save com backup", capixaba_emu::VERSION) },
                    Linha::Acao { rotulo: "Política de privacidade",
                        desc: "Dados locais, capas e contato".into(), acao: Acao::Privacidade },
                    Linha::Info { rotulo: "Onde ficam os ajustes",
                        desc: "No app: configuracoes.txt e config-por-jogo/".into() },
                    Linha::Acao { rotulo: "Restaurar configurações padrão",
                        desc: "Vídeo, áudio e jogo voltam ao padrão".into(),
                        acao: Acao::RestaurarPadrao },
                ];
                if no_jogo && tem_config_jogo {
                    linhas.push(Linha::Acao { rotulo: "Apagar ajustes deste jogo",
                        desc: "Volta a usar as configurações globais".into(),
                        acao: Acao::ApagarConfigJogo });
                }
                linhas.push(Linha::Acao { rotulo: "Exportar backup",
                    desc: "Dados internos em ZIP. Saves externos ficam na pasta dos jogos".into(), acao: Acao::ExportarBackup });
                linhas.push(Linha::Acao { rotulo: "Importar backup",
                    desc: "Restaura ajustes, favoritos, layout e estados de um ZIP".into(), acao: Acao::ImportarBackup });
                linhas
            }),
        ];

        let altura_linha = 56.0;
        let altura_de = |linha: &Linha| match linha {
            Linha::Chips { .. } => 90.0,
            _ => altura_linha,
        };
        let altura_secao = |linhas: &[Linha]| {
            54.0 + linhas.iter().map(&altura_de).sum::<f32>() + 10.0
        };
        // Prévia de vídeo FIXA no topo, fora da rolagem: mexe
        // nos filtros/escala lá embaixo e vê o resultado sem
        // precisar subir a tela de volta. Só as seções rolam.
        let altura_previa = (area.height() * 0.30).clamp(150.0, 204.0);
        let previa = self.preparar_previa(ui.ctx(), &cfg, largura, altura_previa);
        {
            let card = Rect::from_min_size(
                Pos2::new(esquerda, y), Vec2::new(largura, altura_previa));
            p.rect_filled(card.translate(Vec2::new(0.0, 4.0)), 20.0,
                Color32::from_black_alpha(24));
            p.rect_filled(card, 20.0, pal().card);
            p.rect_stroke(card, 20.0, Stroke::new(1.0_f32, pal().lavanda_clara),
                StrokeKind::Inside);
            p.text(Pos2::new(card.left() + 18.0, card.top() + 22.0),
                Align2::LEFT_CENTER, "Prévia de vídeo",
                FontId::proportional(15.0), pal().texto);
            p.text(Pos2::new(card.right() - 18.0, card.top() + 22.0),
                Align2::RIGHT_CENTER,
                texto_que_cabe(&p, &previa.3, FontId::proportional(11.5),
                    card.width() * 0.55),
                FontId::proportional(11.5), pal().fraco);
            let area_img = Rect::from_min_size(
                Pos2::new(card.left() + 14.0, card.top() + 40.0),
                Vec2::new(card.width() - 28.0, altura_previa - 54.0));
            let (mtopo, mbase, _) = cores_moldura(cfg.moldura);
            gradiente_vertical(&p, area_img, 12.0, mtopo, mbase);
            let tela = previa.2.translate(card.min.to_vec2());
            p.image(previa.0, tela, previa.4, Color32::WHITE);
            if let Some(overlay) = previa.1 {
                p.image(overlay, tela,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE);
            }
            if cfg.crt > 0 { desenhar_crt(&p, tela, cfg.crt); }
            p.rect_stroke(area_img, 12.0, Stroke::new(1.0_f32, pal().divisor),
                StrokeKind::Inside);
        }
        let altura_total: f32 =
            secoes.iter().map(|(_, _, l)| altura_secao(l) + 16.0).sum();
        let scroll_rect = Rect::from_min_max(
            Pos2::new(area.left(), y + altura_previa + 16.0),
            Pos2::new(area.right(), area.bottom()));
        let mut acoes: Vec<Acao> = Vec::new();
        ui.scope_builder(egui::UiBuilder::new().max_rect(scroll_rect), |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let (rect_total, _) = ui.allocate_exact_size(
                    Vec2::new(area.width(), altura_total), Sense::hover());
                let p = ui.painter().clone();
                let mut cy = rect_total.top();
                for (icone, titulo, linhas) in &secoes {
                    let card = Rect::from_min_size(
                        Pos2::new(esquerda, cy), Vec2::new(largura, altura_secao(linhas)));
                    p.rect_filled(card.translate(Vec2::new(0.0, 4.0)), 20.0,
                        Color32::from_black_alpha(24));
                    p.rect_filled(card, 20.0, pal().card);
                    p.rect_stroke(card, 20.0, Stroke::new(1.0_f32, pal().lavanda_clara),
                        StrokeKind::Inside);
                    let c = Pos2::new(card.left() + 34.0, card.top() + 30.0);
                    p.circle_filled(c, 16.0, pal().lavanda_clara);
                    p.text(c, Align2::CENTER_CENTER, *icone,
                        FontId::proportional(15.0), pal().titulo);
                    p.text(Pos2::new(card.left() + 60.0, card.top() + 30.0),
                        Align2::LEFT_CENTER, *titulo,
                        FontId::proportional(16.0), pal().texto);
                    let mut ry = card.top() + 54.0;
                    for linha in linhas {
                        let r = Rect::from_min_size(
                            Pos2::new(card.left() + 18.0, ry),
                            Vec2::new(card.width() - 36.0, altura_de(linha)));
                        if ry > card.top() + 54.0 {
                            p.line_segment(
                                [Pos2::new(r.left(), ry), Pos2::new(r.right(), ry)],
                                Stroke::new(1.0_f32, pal().divisor));
                        }
                        let (rotulo, desc): (&str, &str) = match linha {
                            Linha::Chips { rotulo, desc, .. } => (rotulo, desc),
                            Linha::Interruptor { rotulo, desc, .. } => (rotulo, desc),
                            Linha::Slider { rotulo, desc, .. } => (rotulo, desc),
                            Linha::Acao { rotulo, desc, .. } => (rotulo, desc),
                            Linha::Hardcore { .. } => (
                                "Modo hardcore",
                                "Sem load/cheats/rewind (reinicia)"),
                            Linha::Info { rotulo, desc } => (rotulo, desc),
                        };
                        let cor_rotulo = pal().texto;
                        // Controle à direita; rótulo ocupa o resto.
                        let largura_controle = match linha {
                            Linha::Chips { .. } => 0.0,
                            Linha::Slider { .. } => (r.width() * 0.44).min(280.0),
                            Linha::Interruptor { .. } | Linha::Hardcore { .. } => 52.0,
                            _ => 24.0,
                        };
                        let texto_largura = r.width() - largura_controle - 16.0;
                        let eh_chips = matches!(linha, Linha::Chips { .. });
                        let rotulo_y = if eh_chips { r.top() + 17.0 } else { r.center().y - 9.0 };
                        p.text(Pos2::new(r.left(), rotulo_y),
                            Align2::LEFT_CENTER,
                            texto_que_cabe(&p, rotulo, FontId::proportional(14.0),
                                texto_largura),
                            FontId::proportional(14.0), cor_rotulo);
                        if !desc.is_empty() {
                            p.text(Pos2::new(r.left(), rotulo_y + 20.0),
                                Align2::LEFT_CENTER,
                                texto_que_cabe(&p, desc, FontId::proportional(11.5),
                                    texto_largura),
                                FontId::proportional(11.5), pal().fraco);
                        }
                        match linha {
                            Linha::Chips { opcoes, ativo, id, aplicar, .. } => {
                                let cr = Rect::from_min_size(
                                    Pos2::new(r.left(), r.bottom() - 44.0),
                                    Vec2::new(r.width(), 36.0));
                                if let Some(i) = chips(ui, &p, cr, opcoes, *ativo, id) {
                                    if *id == "cfg-velocidade" && hardcore_atual && i == 0 {
                                        acoes.push(Acao::Aviso(
                                            "Hardcore: câmera lenta bloqueada"));
                                    } else {
                                        aplicar(&mut cfg, i);
                                    }
                                }
                            }
                            Linha::Interruptor { ligado, id, aplicar, .. } => {
                                let sw = Rect::from_min_size(
                                    Pos2::new(r.right() - 52.0, r.center().y - 14.0),
                                    Vec2::new(52.0, 28.0));
                                if interruptor(ui, &p, sw, *ligado,
                                    egui::Id::new(*id)) {
                                    aplicar(&mut cfg, !ligado);
                                }
                            }
                            Linha::Slider { min, max, valor, texto_valor, id, aplicar, .. } => {
                                let mut v = *valor;
                                let sr = Rect::from_min_size(
                                    Pos2::new(r.right() - largura_controle, r.center().y - 16.0),
                                    Vec2::new(largura_controle - 52.0, 32.0));
                                let mut mudou = false;
                                ui.scope_builder(
                                    egui::UiBuilder::new().max_rect(sr), |ui| {
                                        ui.visuals_mut().widgets.inactive.bg_fill =
                                            pal().lavanda_clara;
                                        ui.visuals_mut().widgets.hovered.bg_fill = pal().lavanda;
                                        ui.visuals_mut().widgets.active.bg_fill =
                                            pal().verde_escuro;
                                        ui.visuals_mut().selection.bg_fill = pal().verde;
                                        let resp = ui.add_sized(sr.size(),
                                            egui::Slider::new(&mut v, *min..=*max)
                                                .show_value(false));
                                        mudou = resp.changed();
                                        let _ = id;
                                    });
                                if mudou {
                                    aplicar(&mut cfg, v);
                                }
                                p.text(Pos2::new(r.right(), r.center().y),
                                    Align2::RIGHT_CENTER, texto_valor,
                                    FontId::proportional(13.0), pal().titulo);
                            }
                            Linha::Acao { acao, .. } => {
                                let resp = ui.interact(r,
                                    egui::Id::new(("ajuste-acao", rotulo)), Sense::click());
                                p.text(Pos2::new(r.right() - 4.0, r.center().y),
                                    Align2::RIGHT_CENTER, "›",
                                    FontId::proportional(22.0), pal().lavanda);
                                if resp.clicked() {
                                    acoes.push(*acao);
                                }
                            }
                            Linha::Hardcore { ligado } => {
                                let sw = Rect::from_min_size(
                                    Pos2::new(r.right() - 52.0, r.center().y - 14.0),
                                    Vec2::new(52.0, 28.0));
                                if interruptor(ui, &p, sw, *ligado,
                                    egui::Id::new("cfg-hardcore")) {
                                    acoes.push(Acao::Hardcore(!ligado));
                                }
                            }
                            Linha::Info { .. } => {}
                        }
                        ry += altura_de(linha);
                    }
                    cy += altura_secao(linhas) + 16.0;
                }
            });
        });

        // Persiste se algo mudou (no escopo certo).
        if cfg != antes {
            if escopo_jogo {
                self.cfg_jogo = Some(cfg);
                self.salvar_cfg_jogo();
            } else {
                self.cfg_global = cfg;
                self.salvar_cfg_global();
            }
            // Tema vale pro app inteiro, mesmo mexendo no
            // escopo "este jogo".
            if cfg.tema != antes.tema {
                self.cfg_global.tema = cfg.tema;
                self.salvar_cfg_global();
            }
        }
        for acao in acoes {
            match acao {
                Acao::EscolherPasta => self.selecionar_pasta(),
                #[cfg(target_os = "android")]
                Acao::NavegarPastas => {
                    self.painel_jogo = None;
                    self.escolhendo_pasta = true;
                    self.pasta_atual = self.roms_dir.clone();
                    self.pasta_cache = None;
                    self.erro_pasta.clear();
                }
                Acao::EditarBotoes => {
                    if self.sessao.is_some() {
                        self.painel_jogo = None;
                        self.editando = true;
                    } else {
                        match self.ultimo_jogado() {
                            Some((rom, _)) => {
                                self.abrir(&rom);
                                self.editando = true;
                            }
                            None => {
                                self.mensagem =
                                    "Abra um jogo primeiro: o editor abre sobre a tela dele."
                                        .into();
                            }
                        }
                    }
                }
                Acao::RestaurarLayout => {
                    self.layouts.clear();
                    salvar_layouts(&self.cache_dir, &self.layouts);
                    if self.sessao.is_some() {
                        self.avisar("Layout dos botões restaurado");
                    } else {
                        self.mensagem = "Layout dos botões restaurado.".into();
                    }
                }
                Acao::AbrirEstados => {
                    self.recarregar_slots();
                    self.painel_jogo = Some(PainelJogo::Estados);
                }
                Acao::AbrirCheats => self.painel_jogo = Some(PainelJogo::Cheats),
                Acao::Hardcore(ligar) => {
                    self.confirmacao = Some(Confirmacao::Hardcore(ligar));
                }
                Acao::ApagarConfigJogo => {
                    self.confirmacao = Some(Confirmacao::ApagarConfigJogo);
                }
                Acao::RestaurarPadrao => {
                    self.escopo_jogo = escopo_jogo;
                    self.confirmacao = Some(Confirmacao::RestaurarPadrao);
                }
                Acao::Privacidade => self.privacidade = true,
                Acao::ExportarBackup => {
                    #[cfg(not(target_os = "android"))]
                    let destino = rfd::FileDialog::new()
                        .set_title("Exportar backup")
                        .set_file_name("backup-retronox.zip")
                        .add_filter("ZIP", &["zip"])
                        .save_file();
                    #[cfg(target_os = "android")]
                    let destino = Some(self.cache_dir.join("backup-capixaba.zip"));
                    if let Some(destino) = destino {
                        let msg = match util::exportar_backup(&self.cache_dir, &destino) {
                            Ok(n) => format!("Backup exportado ({n} arquivos): {}", destino.display()),
                            Err(e) => format!("Backup falhou: {e}"),
                        };
                        if self.sessao.is_some() { self.avisar(msg); } else { self.mensagem = msg; }
                    }
                }
                Acao::ImportarBackup => {
                    #[cfg(not(target_os = "android"))]
                    let origem = rfd::FileDialog::new()
                        .set_title("Importar backup")
                        .add_filter("ZIP", &["zip"])
                        .pick_file();
                    #[cfg(target_os = "android")]
                    let origem = Some(self.cache_dir.join("backup-capixaba.zip"));
                    if let Some(origem) = origem {
                        let msg = match util::importar_backup(&origem, &self.cache_dir) {
                            Ok(n) => {
                                if let Some(cfg) = crate::ajustes::Ajustes::carregar(&self.caminho_cfg_global()) {
                                    self.cfg_global = cfg;
                                }
                                self.layouts = crate::controles::carregar_layouts(&self.cache_dir);
                                self.teclas = crate::controles::carregar_teclas(&self.cache_dir);
                                format!("Backup restaurado ({n} arquivos)")
                            }
                            Err(e) => format!("Importação falhou: {e}"),
                        };
                        if self.sessao.is_some() { self.avisar(msg); } else { self.mensagem = msg; }
                    }
                }
                #[cfg(not(target_os="android"))]
                Acao::RemapearTecla(i) => { self.remapeando = Some(i); }
                Acao::Aviso(texto) => {
                    if self.sessao.is_some() {
                        self.avisar(texto);
                    } else {
                        self.mensagem = texto.into();
                    }
                }
            }
        }
    }

    /// Prévia de vídeo: frame do jogo atual (ou imagem de
    /// exemplo fora do jogo) com o pipeline inteiro aplicado —
    /// LUT/gray/ghosting/upscale na textura, nearest/bilinear
    /// nas opções, grade/scanlines como overlay e o modo de
    /// escala no retângulo/uv. Reconstrói só quando algo muda.
    /// Devolve (textura, overlay, tela relativa ao card, rótulo, uv).
    pub(crate) fn preparar_previa(
        &mut self,
        ctx: &egui::Context,
        cfg: &Ajustes,
        largura_card: f32,
        altura_card: f32,
    ) -> (egui::TextureId, Option<egui::TextureId>, Rect, String, Rect) {
        let (w, h, fonte, rotulo_fonte) = match self.sessao.as_ref() {
            Some(s) => (
                s.sys.width(),
                s.sys.height(),
                s.sys.framebuffer().to_vec(),
                s.nome.clone(),
            ),
            None => {
                let (w, h, px) = imagem_exemplo();
                (w, h, px, "imagem de exemplo".to_string())
            }
        };
        let area_img = Rect::from_min_size(
            Pos2::new(14.0, 40.0),
            Vec2::new(largura_card - 28.0, altura_card - 54.0));
        let proporcao = w as f32 / h as f32;
        let uv_cheio = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        let (tela, uv) = match cfg.escala {
            Escala::Ajustar => (encaixar(area_img, proporcao), uv_cheio),
            Escala::Esticar => (area_img, uv_cheio),
            Escala::Preencher => {
                let alvo = area_img.width() / area_img.height();
                let uv = if proporcao > alvo {
                    let visivel = alvo / proporcao;
                    Rect::from_min_max(
                        Pos2::new((1.0 - visivel) / 2.0, 0.0),
                        Pos2::new((1.0 + visivel) / 2.0, 1.0))
                } else {
                    let visivel = proporcao / alvo;
                    Rect::from_min_max(
                        Pos2::new(0.0, (1.0 - visivel) / 2.0),
                        Pos2::new(1.0, (1.0 + visivel) / 2.0))
                };
                (area_img, uv)
            }
            Escala::Inteira => {
                let ppp = ctx.pixels_per_point().max(1.0);
                let escala = ((area_img.width() * ppp / w as f32)
                    .min(area_img.height() * ppp / h as f32))
                .floor()
                .max(1.0)
                    / ppp;
                (Rect::from_center_size(
                    area_img.center(),
                    Vec2::new(w as f32 * escala, h as f32 * escala)), uv_cheio)
            }
        };
        let escala_nome = match cfg.escala {
            Escala::Ajustar => "ajustar",
            Escala::Inteira => "inteira",
            Escala::Preencher => "preencher",
            Escala::Esticar => "esticar",
        };
        let chave = format!(
            "{rotulo_fonte}|{w}x{h}|{:?}|{:?}|{}|{}|{}|{:?}|{:?}|{}|{}|{}|{}|{}|{}|{:?}|{:.0}x{:.0}",
            cfg.filtro, cfg.escala, cfg.grade_lcd, cfg.scanlines, cfg.ghosting,
            cfg.upscale, cfg.perfil_cor, cfg.saturacao, cfg.brilho,
            cfg.contraste, cfg.gamma_x10, cfg.paleta_cinza, cfg.crt, cfg.moldura,
            tela.width(), tela.height());
        if chave != self.previa_chave || self.previa_textura.is_none() {
            self.previa_chave = chave;
            // Pipeline igual ao da tela do jogo.
            let params = cfg.color_params();
            let lut = params.active().then(|| ColorLut::build(&params));
            let mut px: Vec<u32> = fonte.iter().map(|&px| {
                let px = match &lut { Some(l) => l.map(px), None => px };
                if cfg.paleta_cinza {
                    let luma = (0.299 * f32::from((px >> 16) as u8)
                        + 0.587 * f32::from((px >> 8) as u8)
                        + 0.114 * f32::from(px as u8)) as u32;
                    (luma << 16) | (luma << 8) | luma
                } else {
                    px
                }
            }).collect();
            if cfg.ghosting > 0 {
                // Sem quadro anterior (prévia parada): mistura
                // com a imagem deslocada, que é o rastro que o
                // ghosting deixa em movimento.
                let mut prev = vec![0u32; px.len()];
                for y in 0..h {
                    for x in 0..w {
                        let sx = x.saturating_sub(7);
                        prev[y * w + x] = px[y * w + sx];
                    }
                }
                apply_ghosting(&mut px, &mut prev, cfg.ghosting);
            }
            let (fonte2, fw, fh): (Vec<u32>, usize, usize) =
                if cfg.upscale != capixaba_frontend::color::UpscaleMode::Desligado {
                    let mut dst = Vec::new();
                    upscale2x(&px, w, h, cfg.upscale, &mut dst);
                    (dst, w * 2, h * 2)
                } else {
                    (px, w, h)
                };
            let pixels: Vec<Color32> = fonte2.iter()
                .map(|&px| Color32::from_rgb((px >> 16) as u8, (px >> 8) as u8, px as u8))
                .collect();
            let opcoes = match cfg.filtro {
                FiltroTextura::Nearest => egui::TextureOptions::NEAREST,
                FiltroTextura::Bilinear => egui::TextureOptions::LINEAR,
            };
            let imagem = egui::ColorImage::new([fw, fh], pixels);
            match &mut self.previa_textura {
                Some(tex) => tex.set(imagem, opcoes),
                None => {
                    self.previa_textura =
                        Some(ctx.load_texture("previa-video", imagem, opcoes));
                }
            }
            // Overlay grade LCD/scanlines no tamanho da tela.
            if cfg.grade_lcd > 0 || cfg.scanlines > 0 {
                let ppp = ctx.pixels_per_point().max(1.0);
                let dst_w = (tela.width() * ppp).round().max(1.0) as usize;
                let dst_h = (tela.height() * ppp).round().max(1.0) as usize;
                let filtro = filter_pixels(dst_w, dst_h, w, h,
                    cfg.grade_lcd, cfg.scanlines);
                let pixels: Vec<Color32> = filtro.iter()
                    .map(|&v| Color32::from_rgba_unmultiplied(0, 0, 0, (v >> 24) as u8))
                    .collect();
                let img = egui::ColorImage::new([dst_w, dst_h], pixels);
                match &mut self.previa_overlay {
                    Some(tex) => tex.set(img, egui::TextureOptions::NEAREST),
                    None => {
                        self.previa_overlay = Some(ctx.load_texture(
                            "previa-filtro", img, egui::TextureOptions::NEAREST));
                    }
                }
            } else {
                self.previa_overlay = None;
            }
        }
        (
            self.previa_textura
                .as_ref()
                .map(|t| t.id())
                .unwrap_or_default(),
            self.previa_overlay.as_ref().map(|t| t.id()),
            tela,
            format!("{rotulo_fonte}  •  {escala_nome}"),
            uv,
        )
    }
}
