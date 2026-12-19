//! Sons de aviso da digitação automática: um "plim" a cada pedido digitado e
//! um alarme quando um pedido é pulado ou a digitação para.
//!
//! Os sons são gerados na hora (ondas senoidais num WAV em memória), então
//! não dependem dos sons do Windows estarem ligados.

use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Som {
    /// Mais um pedido digitado.
    Ok,
    /// Pedido pulado ou digitação parada no meio.
    Alerta,
    /// Terminou tudo.
    Fim,
}

const TAXA: u32 = 22_050;

/// (frequência Hz, duração ms) — 0 Hz = silêncio.
fn notas(s: Som) -> &'static [(f32, u32)] {
    match s {
        Som::Ok => &[(988.0, 90), (0.0, 25), (1319.0, 140)],
        Som::Alerta => &[
            (440.0, 230),
            (0.0, 70),
            (330.0, 230),
            (0.0, 70),
            (440.0, 230),
            (0.0, 70),
            (330.0, 330),
        ],
        Som::Fim => &[(784.0, 120), (988.0, 120), (1175.0, 120), (1568.0, 320)],
    }
}

/// WAV mono 16 bits com envelope suave (sem estalos).
pub fn wav(s: Som) -> Vec<u8> {
    let mut amostras: Vec<i16> = Vec::new();
    for &(freq, ms) in notas(s) {
        let n = (TAXA as u64 * ms as u64 / 1000) as usize;
        let ataque = (TAXA as usize / 200).min(n / 2).max(1);
        for i in 0..n {
            if freq <= 0.0 {
                amostras.push(0);
                continue;
            }
            let t = i as f32 / TAXA as f32;
            let env = (i.min(n - 1 - i) as f32 / ataque as f32).min(1.0);
            let onda = (2.0 * std::f32::consts::PI * freq * t).sin() * 0.8 + (4.0 * std::f32::consts::PI * freq * t).sin() * 0.2;
            amostras.push((onda * env * 0.55 * i16::MAX as f32) as i16);
        }
    }
    let dados = amostras.len() as u32 * 2;
    let mut v = Vec::with_capacity(44 + dados as usize);
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + dados).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes()); // PCM
    v.extend_from_slice(&1u16.to_le_bytes()); // mono
    v.extend_from_slice(&TAXA.to_le_bytes());
    v.extend_from_slice(&(TAXA * 2).to_le_bytes());
    v.extend_from_slice(&2u16.to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&dados.to_le_bytes());
    for a in amostras {
        v.extend_from_slice(&a.to_le_bytes());
    }
    v
}

static OK: OnceLock<Vec<u8>> = OnceLock::new();
static ALERTA: OnceLock<Vec<u8>> = OnceLock::new();
static FIM: OnceLock<Vec<u8>> = OnceLock::new();

/// Toca o som sem travar quem chamou (o buffer fica vivo enquanto o programa roda).
pub fn tocar(s: Som) {
    let buf = match s {
        Som::Ok => OK.get_or_init(|| wav(Som::Ok)),
        Som::Alerta => ALERTA.get_or_init(|| wav(Som::Alerta)),
        Som::Fim => FIM.get_or_init(|| wav(Som::Fim)),
    };
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
        PlaySoundW(
            buf.as_ptr() as *const u16,
            std::ptr::null_mut(),
            SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
        );
    }
    #[cfg(not(windows))]
    let _ = buf;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wav_valido() {
        let w = wav(Som::Alerta);
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(&w[8..12], b"WAVE");
        let dados = u32::from_le_bytes([w[40], w[41], w[42], w[43]]) as usize;
        assert_eq!(w.len(), 44 + dados);
        assert!(dados > TAXA as usize); // mais de 0,5 s de alarme
    }
}
