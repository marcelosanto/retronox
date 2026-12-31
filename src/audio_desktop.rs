//! Áudio desktop via cpal: anel SPSC sem trava entre a emulação
//! (produtor) e o callback (consumidor); `escrever` nunca bloqueia.
//! Latência configurada é o alvo da fila (priming) e a deriva do
//! relógio é corrigida variando a reamostragem em até ±0,75%.
//! Formato/taxa diferentes do core são convertidos (ex.: WASAPI
//! compartilhado costuma ser 48 kHz f32).

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, FromSample, SampleFormat, SizedSample, StreamConfig, SupportedBufferSize};

const TAXA_CORE: u32 = 44_100;
/// Capacidade do anel em quadros estéreo (potência de 2):
/// ~2,97 s a 44,1 kHz, folga de sobra pra latência máxima.
const CAP_QUADROS: usize = 1 << 17;
const MASCARA: usize = CAP_QUADROS - 1;

fn quadros_de_ms(ms: u16) -> usize {
    (TAXA_CORE as usize * usize::from(ms.clamp(10, 500))) / 1000
}

/// Teto da fila: acima disso o produtor descarta e o callback
/// pula o excesso. Generoso pra rajada de fast-forward não
/// picotar o áudio normal, mas limitado pra latência não fugir.
fn teto_fila(alvo: usize) -> usize {
    (alvo * 3 + 8192).min(CAP_QUADROS - 2048)
}

/// Anel SPSC de quadros estéreo i16, sem trava. Índices
/// monotônicos (total de quadros escritos/lidos desde a
/// abertura); a posição no buffer é `índice & MASCARA`.
/// Produtor único: `Saida::escrever` (&mut). Consumidor único:
/// o callback do cpal. O produtor nunca sobrescreve quadro
/// ainda não lido porque respeita `teto_fila < CAP_QUADROS`.
struct Anel {
    buf: Box<[AtomicU32]>,
    escrita: AtomicUsize,
    leitura: AtomicUsize,
    alvo_quadros: AtomicUsize,
    /// Latência aumentou: voltar a segurar a saída até a fila
    /// atingir o novo alvo.
    reprimar: AtomicBool,
    /// Callback de erro do cpal disparou (dispositivo caiu).
    erro: AtomicBool,
}


impl Anel {
    fn novo(alvo_quadros: usize) -> Arc<Self> {
        Arc::new(Self {
            buf: (0..CAP_QUADROS)
                .map(|_| AtomicU32::new(0))
                .collect(),
            escrita: AtomicUsize::new(0),
            leitura: AtomicUsize::new(0),
            alvo_quadros: AtomicUsize::new(alvo_quadros),
            reprimar: AtomicBool::new(false),
            erro: AtomicBool::new(false),
        })
    }

    fn quadro(&self, indice: usize) -> [i16; 2] {
        let v = self.buf[indice & MASCARA].load(Ordering::Relaxed);
        [v as u16 as i16, (v >> 16) as u16 as i16]
    }

    fn gravar(&self, indice: usize, quadro: [i16; 2]) {
        let v = (quadro[0] as u16 as u32) | ((quadro[1] as u16 as u32) << 16);
        self.buf[indice & MASCARA].store(v, Ordering::Relaxed);
    }
}

struct Consumidor {
    anel: Arc<Anel>,
    canais: usize,
    passo_base: f64,
    pos: f64,
    primado: bool,
}

impl Consumidor {
    fn preencher<T: SizedSample + FromSample<i16>>(&mut self, dados: &mut [T]) {
        let silencio = T::from_sample(0i16);
        let canais = self.canais.max(1);
        let escrita = self.anel.escrita.load(Ordering::Acquire);
        let alvo = self.anel.alvo_quadros.load(Ordering::Relaxed).max(1);

        if self.anel.reprimar.swap(false, Ordering::Relaxed)
            && escrita.saturating_sub(self.pos as usize) < alvo
        {
            self.primado = false;
        }
        if !self.primado {
            if escrita.saturating_sub(self.pos as usize) < alvo {
                dados.fill(silencio);
                self.publicar_leitura(escrita);
                return;
            }
            self.primado = true;
        }
        // Excesso grande (fast-forward, latência reduzida,
        // travamento): pula direto pro alvo em vez de tocar
        // áudio velho por segundos.
        if escrita.saturating_sub(self.pos as usize) > teto_fila(alvo) {
            self.pos = escrita.saturating_sub(alvo) as f64;
        }

        // Correção de deriva: fila acima do alvo consome um
        // pouco mais rápido (e vice-versa), até ±0,75%.
        let na_fila = escrita as f64 - self.pos;
        let erro = (na_fila - alvo as f64) / alvo as f64;
        let passo = self.passo_base * (1.0 + (erro * 0.05).clamp(-0.0075, 0.0075));

        let mut resto = dados;
        while resto.len() >= canais {
            let (quadro_saida, prox) = resto.split_at_mut(canais);
            resto = prox;
            let i = self.pos.floor();
            if i < 0.0 || i as usize >= escrita {
                // Fila secou: silêncio e re-priming no próximo
                // callback (espera encher até o alvo de novo).
                quadro_saida.fill(silencio);
                resto.fill(silencio);
                self.pos = escrita as f64;
                self.primado = false;
                break;
            }
            let i = i as usize;
            let frac = (self.pos - i as f64) as f32;
            let a = self.anel.quadro(i);
            // Último quadro da fila: segura o valor (sem vizinho
            // pra interpolar ainda).
            let b = if i + 1 < escrita { self.anel.quadro(i + 1) } else { a };
            let esq = (a[0] as f32 + (b[0] as f32 - a[0] as f32) * frac) as i32;
            let dir = (a[1] as f32 + (b[1] as f32 - a[1] as f32) * frac) as i32;
            if canais == 1 {
                let mono = ((esq + dir) / 2).clamp(-32768, 32767) as i16;
                quadro_saida[0] = T::from_sample(mono);
            } else {
                quadro_saida[0] = T::from_sample(esq.clamp(-32768, 32767) as i16);
                quadro_saida[1] = T::from_sample(dir.clamp(-32768, 32767) as i16);
                for extra in &mut quadro_saida[2..] {
                    *extra = silencio;
                }
            }
            self.pos += passo;
        }
        if !resto.is_empty() {
            resto.fill(silencio);
        }
        self.publicar_leitura(escrita);
    }

    fn publicar_leitura(&self, escrita: usize) {
        let lido = (self.pos.floor().max(0.0) as usize).min(escrita);
        self.anel.leitura.store(lido, Ordering::Release);
    }
}

/// Monta e dá play num stream do formato pedido. `None` se o
/// dispositivo recusar a configuração.
fn construir<T: SizedSample + FromSample<i16>>(
    device: &cpal::Device,
    config: &StreamConfig,
    anel: Arc<Anel>,
) -> Option<cpal::Stream> {
    let mut consumidor = Consumidor {
        canais: usize::from(config.channels),
        passo_base: f64::from(TAXA_CORE) / f64::from(config.sample_rate.max(1)),
        pos: anel.leitura.load(Ordering::Acquire) as f64,
        primado: false,
        anel: anel.clone(),
    };
    let anel_erro = anel;
    let stream = device
        .build_output_stream::<T, _, _>(
            *config,
            move |dados, _info| consumidor.preencher(dados),
            move |e| {
                eprintln!("capixaba-emu: erro no áudio (cpal): {e}");
                anel_erro.erro.store(true, Ordering::Relaxed);
            },
            None,
        )
        .ok()?;
    stream.play().ok()?;
    Some(stream)
}

fn construir_formato(
    device: &cpal::Device,
    config: &StreamConfig,
    formato: SampleFormat,
    anel: Arc<Anel>,
) -> Option<cpal::Stream> {
    match formato {
        SampleFormat::I16 => construir::<i16>(device, config, anel),
        SampleFormat::F32 => construir::<f32>(device, config, anel),
        SampleFormat::I32 => construir::<i32>(device, config, anel),
        SampleFormat::U16 => construir::<u16>(device, config, anel),
        SampleFormat::F64 => construir::<f64>(device, config, anel),
        SampleFormat::I64 => construir::<i64>(device, config, anel),
        SampleFormat::U32 => construir::<u32>(device, config, anel),
        SampleFormat::I8 => construir::<i8>(device, config, anel),
        SampleFormat::U8 => construir::<u8>(device, config, anel),
        // I24/U24/DSD: raros em saída de desktop; o chamador
        // tenta a próxima configuração candidata.
        _ => None,
    }
}

/// Saída de áudio do desktop. Mesma interface da saída AAudio
/// do Android (abrir/escrever/definir_latencia).
pub struct Saida {
    _stream: Option<cpal::Stream>,
    device: cpal::Device,
    config: StreamConfig,
    formato: SampleFormat,
    anel: Arc<Anel>,
    prod_pos: usize,
    latencia_ms: u16,
    ultima_reabertura: Instant,
}

/// Última falha de abertura (ms desde a época). O chamador
/// tenta abrir de novo a cada quadro enquanto não há áudio;
/// sem trava aqui, um PC sem placa de som viraria um laço
/// apertado enumerando dispositivos 60×/s.
static ULTIMA_FALHA_MS: AtomicU64 = AtomicU64::new(0);

fn agora_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

impl Saida {
    pub fn abrir(latencia_ms: u16) -> Option<Self> {
        let agora = agora_ms();
        if agora.saturating_sub(ULTIMA_FALHA_MS.load(Ordering::Relaxed)) < 1000 {
            return None;
        }
        match Self::tentar_abrir(latencia_ms) {
            Some(saida) => Some(saida),
            None => {
                ULTIMA_FALHA_MS.store(agora, Ordering::Relaxed);
                None
            }
        }
    }

    fn tentar_abrir(latencia_ms: u16) -> Option<Self> {
        let latencia_ms = latencia_ms.clamp(10, 500);
        let host = cpal::default_host();
        let device = host.default_output_device()?;

        // Candidatas ordenadas por preferência: estéreo, taxa
        // do core, i16. A configuração padrão do dispositivo
        // entra por último como rede de segurança.
        let mut candidatas: Vec<(i32, StreamConfig, SampleFormat)> = Vec::new();
        if let Ok(configs) = device.supported_output_configs() {
            for faixa in configs {
                let taxa = TAXA_CORE.clamp(faixa.min_sample_rate(), faixa.max_sample_rate());
                let formato = faixa.sample_format();
                let mut pontos = 0;
                if faixa.channels() == 2 {
                    pontos += 8;
                } else if faixa.channels() > 2 {
                    pontos += 2;
                }
                if taxa == TAXA_CORE {
                    pontos += 4;
                }
                pontos += match formato {
                    SampleFormat::I16 => 3,
                    SampleFormat::F32 => 2,
                    SampleFormat::I32 | SampleFormat::U16 => 1,
                    _ => 0,
                };
                let buffer = match faixa.buffer_size() {
                    SupportedBufferSize::Range { min, max } => {
                        let desejado = (quadros_de_ms(latencia_ms) / 2).clamp(128, 2048) as u32;
                        BufferSize::Fixed(desejado.clamp(*min, *max))
                    }
                    SupportedBufferSize::Unknown => BufferSize::Default,
                };
                candidatas.push((
                    pontos,
                    StreamConfig {
                        channels: faixa.channels(),
                        sample_rate: taxa,
                        buffer_size: buffer,
                    },
                    formato,
                ));
            }
        }
        candidatas.sort_by(|a, b| b.0.cmp(&a.0));
        candidatas.dedup_by(|a, b| a.1.channels == b.1.channels
            && a.1.sample_rate == b.1.sample_rate
            && a.2 == b.2);
        candidatas.truncate(6);
        if let Ok(padrao) = device.default_output_config() {
            candidatas.push((-1, padrao.config(), padrao.sample_format()));
        }

        let anel = Anel::novo(quadros_de_ms(latencia_ms));
        for (_, config, formato) in candidatas {
            // Buffer fixo primeiro (latência menor/previsível);
            // se o backend recusar, o padrão dele.
            for buffer_size in [config.buffer_size, BufferSize::Default] {
                let config = StreamConfig { buffer_size, ..config };
                if let Some(stream) =
                    construir_formato(&device, &config, formato, anel.clone())
                {
                    return Some(Self {
                        _stream: Some(stream),
                        device,
                        config,
                        formato,
                        anel,
                        prod_pos: 0,
                        latencia_ms,
                        ultima_reabertura: Instant::now(),
                    });
                }
            }
        }
        None
    }

    /// Escreve amostras estéreo i16 a 44,1 kHz sem bloquear:
    /// o que passar do teto da fila é descartado (o chamador já
    /// descarta o áudio excedente do fast-forward; isto é a
    /// segunda trava).
    pub fn escrever(&mut self, amostras: &[i16]) {
        if self.anel.erro.load(Ordering::Relaxed) {
            self.tentar_reabrir();
        }
        let quadros = amostras.len() / 2;
        if quadros == 0 {
            return;
        }
        let alvo = self.anel.alvo_quadros.load(Ordering::Relaxed);
        let lido = self.anel.leitura.load(Ordering::Acquire);
        let na_fila = self.prod_pos.saturating_sub(lido);
        let espaco = teto_fila(alvo).saturating_sub(na_fila);
        let n = quadros.min(espaco);
        for i in 0..n {
            self.anel.gravar(self.prod_pos + i, [amostras[2 * i], amostras[2 * i + 1]]);
        }
        self.prod_pos += n;
        self.anel.escrita.store(self.prod_pos, Ordering::Release);
    }

    /// Ajusta a latência alvo. Chamado a cada quadro pelo
    /// chamador: sem mudança, é um no-op barato; com mudança,
    /// só atualiza o alvo do anel (sem reabrir o stream).
    pub fn definir_latencia(&mut self, latencia_ms: u16) {
        let latencia_ms = latencia_ms.clamp(10, 500);
        if latencia_ms == self.latencia_ms {
            return;
        }
        let aumentou = latencia_ms > self.latencia_ms;
        self.latencia_ms = latencia_ms;
        self.anel
            .alvo_quadros
            .store(quadros_de_ms(latencia_ms), Ordering::Relaxed);
        if aumentou {
            self.anel.reprimar.store(true, Ordering::Relaxed);
        }
    }

    /// Dispositivo caiu no meio do jogo (USB removido, troca
    /// de saída): tenta remontar o stream na mesma
    /// configuração, no máximo 1×/s, descartando o áudio velho.
    fn tentar_reabrir(&mut self) {
        if self.ultima_reabertura.elapsed() < Duration::from_secs(1) {
            return;
        }
        self.ultima_reabertura = Instant::now();
        self._stream = None;
        self.anel.leitura.store(self.prod_pos, Ordering::Release);
        self.anel.erro.store(false, Ordering::Relaxed);
        self._stream =
            construir_formato(&self.device, &self.config, self.formato, self.anel.clone());
        if self._stream.is_none() {
            // Segue tentando (com a trava de 1 s) nos próximos
            // quadros; o jogo continua sem som até voltar.
            self.anel.erro.store(true, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anel_priming_latencia_e_ordem() {
        // Alvo de 10 quadros: antes de encher, só silêncio;
        // depois toca na ordem escrita (passo 1 = mesma taxa).
        let anel = Anel::novo(10);
        let mut consumidor = Consumidor {
            anel: anel.clone(),
            canais: 2,
            passo_base: 1.0,
            pos: 0.0,
            primado: false,
        };
        let mut saida = [7i16; 8];
        consumidor.preencher(&mut saida);
        assert_eq!(saida, [0; 8], "sem priming não toca");

        for i in 0..20i16 {
            anel.gravar(i as usize, [i, -i]);
        }
        anel.escrita.store(20, Ordering::Release);
        consumidor.preencher(&mut saida);
        assert_eq!(saida, [0, 0, 1, -1, 2, -2, 3, -3]);
        assert_eq!(anel.leitura.load(Ordering::Acquire), 4);
    }

    #[test]
    fn anel_seca_e_reprima() {
        let anel = Anel::novo(4);
        for i in 0..4i16 {
            anel.gravar(i as usize, [100 + i, 100 + i]);
        }
        anel.escrita.store(4, Ordering::Release);
        let mut consumidor = Consumidor {
            anel: anel.clone(),
            canais: 2,
            passo_base: 1.0,
            pos: 0.0,
            primado: false,
        };
        let mut saida = [0i16; 12];
        consumidor.preencher(&mut saida);
        // 4 quadros de som, resto silêncio, e desprimado.
        assert_eq!(&saida[..8], &[100, 100, 101, 101, 102, 102, 103, 103]);
        assert_eq!(&saida[8..], &[0, 0, 0, 0]);
        assert!(!consumidor.primado);
    }

    #[test]
    fn reamostra_48k_e_converte_f32() {
        // Dispositivo a 48 kHz f32 (WASAPI típico): passo
        // 44100/48000, saída interpolada e normalizada.
        let anel = Anel::novo(2);
        for i in 0..8i16 {
            anel.gravar(i as usize, [i * 1000, i * 1000]);
        }
        anel.escrita.store(8, Ordering::Release);
        let mut consumidor = Consumidor {
            anel,
            canais: 2,
            passo_base: 44_100.0 / 48_000.0,
            pos: 0.0,
            primado: false,
        };
        let mut saida = [0f32; 4];
        consumidor.preencher(&mut saida);
        assert_eq!(saida[0], 0.0);
        assert!(saida[2] > 0.0 && saida[2] < 1000.0 / 32768.0, "{saida:?}");
    }

    #[test]
    fn latencia_ms_vira_quadros_com_trava() {
        assert_eq!(quadros_de_ms(50), 2205);
        assert_eq!(quadros_de_ms(0), quadros_de_ms(10));
        assert_eq!(quadros_de_ms(60_000), quadros_de_ms(500));
        assert!(teto_fila(quadros_de_ms(500)) < CAP_QUADROS);
    }

}
