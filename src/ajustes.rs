//! Configurações do emulador: estrutura e persistência
//! em texto `chave=valor`.
//!
//! Escopos: global (`configuracoes.txt` no cache/dados do app)
//! e por jogo (`config-por-jogo/<hash>.txt`, sobrescreve o
//! global inteiro quando existe). O hardcore só vale por jogo.

use capixaba_frontend::color::{ColorParams, ColorProfile, UpscaleMode};
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum FiltroTextura {
    #[default]
    Nearest,
    Bilinear,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Escala {
    #[default]
    Ajustar,
    Inteira,
    Preencher,
    Esticar,
}

/// Tema da interface: claro/escuro/sistema. Vale
/// globalmente — o escopo por jogo não muda o tema.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tema {
    #[default]
    Claro,
    Escuro,
    Sistema,
}

/// Tipo do direcional touch: cruz de setinhas ou
/// analógico redondo tipo thumbstick (arrasta e inclina).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TipoDirecional {
    #[default]
    Setinhas,
    Analogico,
}

/// Skin/cor dos botões touch. Capixaba é o visual
/// padrão (A turquesa, B rosa, D-pad roxo); as outras pintam
/// todos os botões na cor escolhida, estilo capinha colorida.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SkinBotoes {
    #[default]
    Capixaba,
    Preto,
    Branco,
    Verde,
    Vermelho,
    Azul,
}

/// Moldura/skin ao redor da tela.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Moldura {
    #[default] Capixaba,
    Lavanda, Menta, Escura, Colorida, SemMoldura,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Frameskip {
    #[default]
    Desligado,
    Auto,
    Fixo(u8),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Ajustes {
    pub tema: Tema,
    // Vídeo
    pub filtro: FiltroTextura,
    pub escala: Escala,
    /// Grade LCD em % (0..=60).
    pub grade_lcd: u8,
    /// Scanlines em % (0..=60).
    pub scanlines: u8,
    /// Ghosting/persistência LCD em % (0..=80).
    pub ghosting: u8,
    pub upscale: UpscaleMode,
    pub perfil_cor: ColorProfile,
    /// Saturação/brilho/contraste em % (50..=150).
    pub saturacao: u8,
    pub brilho: u8,
    pub contraste: u8,
    /// Gamma x10 (6..=16).
    pub gamma_x10: u8,
    pub paleta_cinza: bool,
    pub moldura: Moldura,
    /// CRT em % (0..=100): curvatura simulada, brilho, vinheta e máscara RGB.
    pub crt: u8,
    // Áudio
    /// Volume em % (0..=100), aplicado nas amostras.
    pub volume: u8,
    pub mudo: bool,
    pub mono: bool,
    /// Latência alvo da fila de áudio em ms (20/50/100/150).
    pub latencia_audio_ms: u16,
    pub vibracao: bool,
    // Jogo
    /// Velocidade x10: 5, 10, 20 ou 40.
    pub velocidade_x10: u8,
    pub frameskip: Frameskip,
    pub mostrar_fps: bool,
    pub auto_carregar_estado: bool,
    /// Opacidade dos botões touch em % (40..=100).
    pub opacidade_botoes: u8,
    pub direcional: TipoDirecional,
    pub skin_botoes: SkinBotoes,
    // Estados/rewind/hardcore
    pub rewind: bool,
    /// Intervalo de captura do rewind em quadros (15/30/60).
    pub rewind_intervalo: u16,
    /// Só vale no escopo por jogo.
    pub hardcore: bool,
    /// Último slot de savestate usado (1..=8).
    pub slot: u8,
    /// Nível do sensor solar (Boktai) 0..=10; 5 = meio do medidor.
    pub nivel_solar: u8,
}

impl Default for Ajustes {
    fn default() -> Self {
        Self {
            tema: Tema::Claro,
            filtro: FiltroTextura::Nearest,
            escala: Escala::Ajustar,
            grade_lcd: 0,
            scanlines: 0,
            ghosting: 0,
            upscale: UpscaleMode::Desligado,
            perfil_cor: ColorProfile::Desligada,
            saturacao: 100,
            brilho: 100,
            contraste: 100,
            gamma_x10: 10,
            paleta_cinza: false,
            moldura: Moldura::Capixaba,
            crt: 0,
            volume: 100,
            mudo: false,
            mono: false,
            latencia_audio_ms: 50,
            vibracao: true,
            velocidade_x10: 10,
            frameskip: Frameskip::Desligado,
            mostrar_fps: true,
            auto_carregar_estado: true,
            opacidade_botoes: 100,
            direcional: TipoDirecional::Setinhas,
            skin_botoes: SkinBotoes::Capixaba,
            rewind: true,
            rewind_intervalo: 30,
            hardcore: false,
            slot: 1,
            nivel_solar: 5,
        }
    }
}

impl Ajustes {
    pub fn color_params(&self) -> ColorParams {
        ColorParams {
            profile: self.perfil_cor,
            saturation: self.saturacao,
            brightness: self.brilho,
            contrast: self.contraste,
            gamma_x10: self.gamma_x10,
        }
    }

    pub fn velocidade(&self) -> f32 {
        f32::from(self.velocidade_x10) / 10.0
    }

    pub fn para_texto(&self) -> String {
        let filtro = match self.filtro {
            FiltroTextura::Nearest => "nearest",
            FiltroTextura::Bilinear => "bilinear",
        };
        let escala = match self.escala {
            Escala::Ajustar => "ajustar",
            Escala::Inteira => "inteira",
            Escala::Preencher => "preencher",
            Escala::Esticar => "esticar",
        };
        let frameskip = match self.frameskip {
            Frameskip::Desligado => "desligado".to_string(),
            Frameskip::Auto => "auto".to_string(),
            Frameskip::Fixo(n) => n.to_string(),
        };
        let direcional = match self.direcional {
            TipoDirecional::Setinhas => "setinhas",
            TipoDirecional::Analogico => "analogico",
        };
        let skin_botoes = match self.skin_botoes {
            SkinBotoes::Capixaba => "capixaba",
            SkinBotoes::Preto => "preto",
            SkinBotoes::Branco => "branco",
            SkinBotoes::Verde => "verde",
            SkinBotoes::Vermelho => "vermelho",
            SkinBotoes::Azul => "azul",
        };
        let moldura = match self.moldura {
            Moldura::Capixaba => "capixaba", Moldura::Lavanda => "lavanda",
            Moldura::Menta => "menta", Moldura::Escura => "escura",
            Moldura::Colorida => "colorida", Moldura::SemMoldura => "sem",
        };
        let tema = match self.tema {
            Tema::Claro => "claro",
            Tema::Escuro => "escuro",
            Tema::Sistema => "sistema",
        };
        format!(
            "# configuracoes do capixaba-emu (eframe)\n\
             tema={tema}\n\
             filtro={filtro}\n\
             escala={escala}\n\
             grade_lcd={}\n\
             scanlines={}\n\
             ghosting={}\n\
             upscale={}\n\
             perfil_cor={}\n\
             saturacao={}\n\
             brilho={}\n\
             contraste={}\n\
             gamma_x10={}\n\
             paleta_cinza={}\n             moldura={moldura}\n             crt={}\n\
             volume={}\n\
             mudo={}\n\
             mono={}\n             latencia_audio_ms={}\n             vibracao={}\n\
             velocidade_x10={}\n\
             frameskip={frameskip}\n\
             mostrar_fps={}\n\
             auto_carregar_estado={}\n\
             padrao_auto_estado_v2=sim\n\
             opacidade_botoes={}\n             direcional={direcional}\n             skin_botoes={skin_botoes}\n\
             rewind={}\n\
             rewind_intervalo={}\n\
             hardcore={}\n\
             slot={}\n\
             nivel_solar={}\n",
            self.grade_lcd,
            self.scanlines,
            self.ghosting,
            self.upscale.key(),
            self.perfil_cor.key(),
            self.saturacao,
            self.brilho,
            self.contraste,
            self.gamma_x10,
            sim_nao(self.paleta_cinza),
            self.crt,
            self.volume,
            sim_nao(self.mudo),
            sim_nao(self.mono),
            self.latencia_audio_ms,
            sim_nao(self.vibracao),
            self.velocidade_x10,
            sim_nao(self.mostrar_fps),
            sim_nao(self.auto_carregar_estado),
            self.opacidade_botoes,
            sim_nao(self.rewind),
            self.rewind_intervalo,
            sim_nao(self.hardcore),
            self.slot,
            self.nivel_solar,
        )
    }

    pub fn de_texto(texto: &str) -> Self {
        let mut a = Self::default();
        // Migração 0.7.1: config antiga (sem o marcador) gravava
        // auto_carregar_estado=nao só porque era o padrão velho;
        // o padrão novo é carregar o estado mais recente ao abrir.
        let mut marcador_v2 = false;
        for linha in texto.lines() {
            let linha = linha.trim();
            if linha.is_empty() || linha.starts_with('#') {
                continue;
            }
            let Some((chave, valor)) = linha.split_once('=') else { continue };
            let (chave, valor) = (chave.trim(), valor.trim());
            let numero = |min: i64, max: i64| -> Option<u8> {
                valor.parse::<i64>().ok().map(|n| n.clamp(min, max) as u8)
            };
            match chave {
                // baixar_capas (legado): sempre automático; ignora.
                "baixar_capas" => {}
                "tema" => {
                    a.tema = match valor {
                        "escuro" => Tema::Escuro,
                        "sistema" => Tema::Sistema,
                        _ => Tema::Claro,
                    }
                }
                "filtro" => {
                    a.filtro = match valor {
                        "bilinear" => FiltroTextura::Bilinear,
                        _ => FiltroTextura::Nearest,
                    }
                }
                "escala" => {
                    a.escala = match valor {
                        "inteira" => Escala::Inteira,
                        "preencher" => Escala::Preencher,
                        "esticar" => Escala::Esticar,
                        _ => Escala::Ajustar,
                    }
                }
                "grade_lcd" => a.grade_lcd = numero(0, 60).unwrap_or(a.grade_lcd),
                "scanlines" => a.scanlines = numero(0, 60).unwrap_or(a.scanlines),
                "ghosting" => a.ghosting = numero(0, 80).unwrap_or(a.ghosting),
                "upscale" => a.upscale = UpscaleMode::parse(valor).unwrap_or_default(),
                "perfil_cor" => {
                    a.perfil_cor = ColorProfile::parse(valor).unwrap_or_default()
                }
                "saturacao" => a.saturacao = numero(50, 150).unwrap_or(a.saturacao),
                "brilho" => a.brilho = numero(50, 150).unwrap_or(a.brilho),
                "contraste" => a.contraste = numero(50, 150).unwrap_or(a.contraste),
                "gamma_x10" => a.gamma_x10 = numero(6, 16).unwrap_or(a.gamma_x10),
                "paleta_cinza" => a.paleta_cinza = ler_sim(valor, a.paleta_cinza),
                "moldura" => a.moldura = match valor {
                    "lavanda" => Moldura::Lavanda, "menta" => Moldura::Menta,
                    "escura" => Moldura::Escura, "colorida" => Moldura::Colorida,
                    "sem" => Moldura::SemMoldura, _ => Moldura::Capixaba },
                "crt" => a.crt = numero(0, 100).unwrap_or(a.crt),
                "latencia_audio_ms" => a.latencia_audio_ms = match valor {
                    "20" => 20, "100" => 100, "150" => 150, _ => 50 },
                "vibracao" => a.vibracao = ler_sim(valor, a.vibracao),
                "volume" => a.volume = numero(0, 100).unwrap_or(a.volume),
                "mudo" => a.mudo = ler_sim(valor, a.mudo),
                "mono" => a.mono = ler_sim(valor, a.mono),
                "velocidade_x10" => {
                    a.velocidade_x10 = match numero(5, 40) {
                        Some(5) => 5,
                        Some(20) => 20,
                        Some(40) => 40,
                        _ => 10,
                    }
                }
                "frameskip" => {
                    a.frameskip = match valor {
                        "auto" => Frameskip::Auto,
                        "1" => Frameskip::Fixo(1),
                        "2" => Frameskip::Fixo(2),
                        "3" => Frameskip::Fixo(3),
                        _ => Frameskip::Desligado,
                    }
                }
                "mostrar_fps" => a.mostrar_fps = ler_sim(valor, a.mostrar_fps),
                "auto_carregar_estado" => {
                    a.auto_carregar_estado = ler_sim(valor, a.auto_carregar_estado)
                }
                "opacidade_botoes" => {
                    a.opacidade_botoes = numero(40, 100).unwrap_or(a.opacidade_botoes)
                }
                "direcional" => {
                    a.direcional = match valor {
                        "analogico" => TipoDirecional::Analogico,
                        _ => TipoDirecional::Setinhas,
                    }
                }
                "skin_botoes" => {
                    a.skin_botoes = match valor {
                        "preto" => SkinBotoes::Preto,
                        "branco" => SkinBotoes::Branco,
                        "verde" => SkinBotoes::Verde,
                        "vermelho" => SkinBotoes::Vermelho,
                        "azul" => SkinBotoes::Azul,
                        _ => SkinBotoes::Capixaba,
                    }
                }
                "rewind" => a.rewind = ler_sim(valor, a.rewind),
                "rewind_intervalo" => {
                    a.rewind_intervalo = match valor {
                        "15" => 15,
                        "60" => 60,
                        "120" => 120,
                        _ => 30,
                    }
                }
                "padrao_auto_estado_v2" => marcador_v2 = true,
                "hardcore" => a.hardcore = ler_sim(valor, a.hardcore),
                "slot" => a.slot = numero(1, 8).unwrap_or(a.slot),
                "nivel_solar" => a.nivel_solar = numero(0, 10).unwrap_or(a.nivel_solar),
                _ => {}
            }
        }
        if !marcador_v2 {
            a.auto_carregar_estado = true;
        }
        a
    }

    pub fn carregar(caminho: &Path) -> Option<Self> {
        std::fs::read_to_string(caminho).ok().map(|t| Self::de_texto(&t))
    }

    /// Grava via temporário + rename (nunca deixa arquivo pela metade).
    pub fn salvar(&self, caminho: &Path) {
        if let Some(pai) = caminho.parent() {
            let _ = std::fs::create_dir_all(pai);
        }
        let tmp = caminho.with_extension("txt.tmp");
        if std::fs::write(&tmp, self.para_texto()).is_ok() {
            let _ = std::fs::rename(&tmp, caminho);
        }
    }
}

fn sim_nao(v: bool) -> &'static str {
    if v { "sim" } else { "nao" }
}

fn ler_sim(valor: &str, padrao: bool) -> bool {
    match valor.to_ascii_lowercase().as_str() {
        "sim" | "true" | "1" | "on" => true,
        "nao" | "não" | "false" | "0" | "off" => false,
        _ => padrao,
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ajustes_roundtrip_texto() {
        let mut a = Ajustes::default();
        a.filtro = FiltroTextura::Bilinear;
        a.escala = Escala::Inteira;
        a.grade_lcd = 30;
        a.volume = 55;
        a.mudo = true;
        a.velocidade_x10 = 20;
        a.frameskip = Frameskip::Auto;
        a.perfil_cor = ColorProfile::Gba;
        a.upscale = UpscaleMode::Xbr2;
        a.hardcore = true;
        a.slot = 7;
        a.tema = Tema::Escuro;
        a.direcional = TipoDirecional::Analogico;
        a.skin_botoes = SkinBotoes::Verde;
        a.moldura = Moldura::Colorida; a.crt = 65;
        a.latencia_audio_ms = 100; a.vibracao = false;
        assert_eq!(Ajustes::de_texto(&a.para_texto()), a);
        // Lixo é ignorado e valor fora da faixa é limitado.
        let b = Ajustes::de_texto("volume=999\nlinha sem igual\ngrade_lcd=-5\n");
        assert_eq!(b.volume, 100);
        assert_eq!(b.grade_lcd, 0);
        // Padrão novo: estado mais recente ao abrir, inclusive
        // migrando config antiga sem marcador.
        assert!(Ajustes::default().auto_carregar_estado);
        assert!(Ajustes::de_texto("auto_carregar_estado=nao\n").auto_carregar_estado);
        let mut c = Ajustes::default();
        c.auto_carregar_estado = false;
        assert!(!Ajustes::de_texto(&c.para_texto()).auto_carregar_estado);
    }
}
