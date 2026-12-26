// Só compensa tempo realmente descartado pelo teto do emulador.
// Não usa o FPS mostrado, que oscila mesmo quando o relógio está em dia.
#[derive(Default)]
pub(super) struct Compensacao(f64);

impl Compensacao {
    pub fn atraso(&mut self, segundos: f64) {
        self.0 = (self.0 + segundos * 44100.).min(882.);
    }

    pub fn aplicar(&mut self, pcm: &mut Vec<i16>) {
        let n = pcm.len() / 2;
        let extra = (self.0 as usize).min(n / 10);
        if extra == 0 || n < 256 {
            return;
        }
        self.0 -= extra as f64;
        // Sobrepõe duas cópias defasadas no centro do bloco, mantendo
        // os extremos e o mesmo deslocamento em ambos os canais.
        let meio = n / 2;
        let fim = meio + 64;
        pcm.resize(2 * (n + extra), 0);
        pcm.copy_within(2 * fim..2 * n, 2 * (fim + extra));
        for i in (meio - 64..fim + extra).rev() {
            let peso = (i + 64 - meio) as i32;
            let total = (128 + extra) as i32;
            for j in 2 * i..2 * i + 2 {
                let a = pcm[j] as i32;
                let b = pcm[j - 2 * extra] as i32;
                pcm[j] = ((a * (total - peso) + b * peso) / total) as i16;
            }
        }
    }
}

#[cfg(any(target_os = "android", test))]
pub(super) fn enviar(
    fila: &mut Vec<i16>,
    bloco: &[i16],
    escrever: impl FnOnce(&[i16]) -> i32,
) -> bool {
    fila.extend_from_slice(bloco);
    let gravados = escrever(fila);
    if gravados < 0 {
        return false;
    }
    // Limita a sobra a um quadro de vídeo, mesmo com o dispositivo parado.
    let remover = (gravados as usize * 2)
        .min(fila.len())
        .max(fila.len().saturating_sub(1480));
    fila.drain(..remover);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ritmo_55_fps() {
        let mut c = Compensacao::default();
        let mut total = 0;
        for _ in 0..55 {
            let mut pcm = [123, -123].repeat(738);
            c.atraso(1. / 55. - 738. / 44100.);
            c.aplicar(&mut pcm);
            assert!(pcm.chunks_exact(2).all(|p| p == [123, -123]));
            total += pcm.len() / 2;
        }
        assert!((44099..=44100).contains(&total));
    }
    #[test]
    fn sem_atraso_e_pausa() {
        let mut c = Compensacao::default();
        let mut pcm: Vec<_> = (0..1476).collect();
        let orig = pcm.clone();
        c.aplicar(&mut pcm);
        assert_eq!(pcm, orig);
        c.atraso(5.);
        c.aplicar(&mut pcm);
        assert_eq!(pcm.len(), 1622);
        assert_eq!(&pcm[1620..], &orig[1474..]);
    }
    #[test]
    fn escrita_parcial() {
        let mut v = vec![];
        assert!(enviar(&mut v, &[1, 2, 3, 4], |_| 1));
        assert!(enviar(&mut v, &[5, 6], |p| {
            assert_eq!(p, [3, 4, 5, 6]);
            2
        }));
        assert!(v.is_empty());
        assert!(enviar(&mut v, &[0; 4000], |_| 0));
        assert_eq!(v.len(), 1480);
        assert!(!enviar(&mut v, &[0; 2], |_| -1));
    }
}
