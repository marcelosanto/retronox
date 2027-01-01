//! Controle físico no desktop (gilrs): mesmo mapa padrão do
//! frontend SDL; qualquer controle conectado vale (jogador 1).

use std::sync::Mutex;
use std::time::{Duration, Instant};

use capixaba_emu::Input;
use gilrs::{Axis, Button, Gilrs};

/// Controle físico (gilrs). `nome(&self)` precisa bombear
/// eventos pra refletir conexão feita com o jogo no menu, por
/// isso o interior fica atrás de Mutex (trava curta, sem
/// contenção real: tudo roda na thread da UI).
pub struct Controle {
    interno: Mutex<Interno>,
}

struct Interno {
    gilrs: Option<Gilrs>,
    ultima_tentativa: Option<Instant>,
    nome: Option<String>,
}

impl Controle {
    pub fn novo() -> Self {
        let mut interno = Interno {
            gilrs: None,
            ultima_tentativa: None,
            nome: None,
        };
        interno.garantir();
        interno.bombear();
        Self {
            interno: Mutex::new(interno),
        }
    }

    /// Estado atual mapeado pro `Input` do core, juntando
    /// todos os controles conectados. Sem controle (ou sem
    /// permissão de leitura no Linux), devolve tudo solto.
    pub fn ler(&mut self) -> Input {
        let mut interno = self.travar();
        interno.bombear();
        let mut input = Input::default();
        if let Some(gilrs) = interno.gilrs.as_ref() {
            for (_id, pad) in gilrs.gamepads() {
                if !pad.is_connected() {
                    continue;
                }
                // Mapa padrão do frontend SDL (ver topo do
                // arquivo). X/Y são aliases de A/B, como lá.
                input.a |= pad.is_pressed(Button::South) || pad.is_pressed(Button::West);
                input.b |= pad.is_pressed(Button::East) || pad.is_pressed(Button::North);
                input.l |= pad.is_pressed(Button::LeftTrigger)
                    || pad.is_pressed(Button::LeftTrigger2)
                    || pad.value(Axis::LeftZ) > 0.5;
                input.r |= pad.is_pressed(Button::RightTrigger)
                    || pad.is_pressed(Button::RightTrigger2)
                    || pad.value(Axis::RightZ) > 0.5;
                input.select |= pad.is_pressed(Button::Select);
                input.start |= pad.is_pressed(Button::Start);
                input.up |= pad.is_pressed(Button::DPadUp);
                input.down |= pad.is_pressed(Button::DPadDown);
                input.left |= pad.is_pressed(Button::DPadLeft);
                input.right |= pad.is_pressed(Button::DPadRight);
                // Analógicos (os dois) como direcional. No
                // gilrs, Y pra cima é positivo (o contrário do
                // SDL). DPadX/Y cobre chapéu reportado como eixo.
                const ZONA_MORTA: f32 = 0.35;
                let (lx, ly) = (pad.value(Axis::LeftStickX), pad.value(Axis::LeftStickY));
                let (rx, ry) = (pad.value(Axis::RightStickX), pad.value(Axis::RightStickY));
                let (dx, dy) = (pad.value(Axis::DPadX), pad.value(Axis::DPadY));
                input.right |= lx > ZONA_MORTA || rx > ZONA_MORTA || dx > 0.5;
                input.left |= lx < -ZONA_MORTA || rx < -ZONA_MORTA || dx < -0.5;
                input.up |= ly > ZONA_MORTA || ry > ZONA_MORTA || dy > 0.5;
                input.down |= ly < -ZONA_MORTA || ry < -ZONA_MORTA || dy < -0.5;
            }
        }
        input
    }

    pub fn nome(&self) -> Option<String> {
        let mut interno = self.travar();
        interno.bombear();
        interno.nome.clone()
    }

    pub fn conectado(&self) -> bool {
        self.nome().is_some()
    }

    fn travar(&self) -> std::sync::MutexGuard<'_, Interno> {
        self.interno
            .lock()
            .unwrap_or_else(|envenenado| envenenado.into_inner())
    }
}

impl Interno {
    /// Cria o Gilrs se ainda não existe, com trava de 2 s
    /// entre tentativas (sem udev/permissão, `ler` é chamado
    /// a cada quadro e não pode virar laço de erro).
    fn garantir(&mut self) {
        if self.gilrs.is_some() {
            return;
        }
        if let Some(quando) = self.ultima_tentativa {
            if quando.elapsed() < Duration::from_secs(2) {
                return;
            }
        }
        self.ultima_tentativa = Some(Instant::now());
        self.gilrs = Gilrs::new().ok();
    }

    /// Drena os eventos pendentes (conexão, botões, eixos) e
    /// atualiza o nome cacheado. Limitado pra um controle
    /// maluco não travar o quadro.
    fn bombear(&mut self) {
        self.garantir();
        if let Some(gilrs) = self.gilrs.as_mut() {
            for _ in 0..256 {
                if gilrs.next_event().is_none() {
                    break;
                }
            }
            self.nome = gilrs
                .gamepads()
                .find(|(_id, pad)| pad.is_connected())
                .map(|(_id, pad)| pad.name().to_string());
        } else {
            self.nome = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controle_sem_hardware_nao_panica() {
        // Na VM de build não há controle: ler/nome têm que
        // responder solto/None (ou o nome, se houver um).
        let mut controle = Controle::novo();
        let _ = controle.ler();
        let _ = controle.nome();
    }
}
