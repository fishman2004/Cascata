//! Mouse e teclado de verdade (Windows) e um dispositivo simulado.

use super::{Atalho, Dispositivo};

/// Não toca em nada: só anota o que faria. Usado no "Simular" e nos testes.
pub struct Simulado {
    pub largura: i32,
    pub altura: i32,
    pub registro: Vec<String>,
}

impl Simulado {
    pub fn new(largura: i32, altura: i32) -> Self {
        Simulado {
            largura,
            altura,
            registro: vec![],
        }
    }
}

impl Dispositivo for Simulado {
    fn tela(&self) -> (i32, i32) {
        (self.largura, self.altura)
    }
    fn clicar(&mut self, x: i32, y: i32, duplo: bool, _direito: bool) {
        self.registro
            .push(format!("{} ({x},{y})", if duplo { "clique duplo" } else { "clique" }));
    }
    fn digitar(&mut self, texto: &str) {
        self.registro.push(format!("digitar {texto}"));
    }
    fn colar(&mut self, texto: &str) {
        self.registro.push(format!("colar {texto}"));
    }
    fn tecla(&mut self, a: &Atalho) {
        let nome = match a.tecla {
            0x0D => "Enter".to_string(),
            0x09 => "Tab".to_string(),
            0x08 => "Backspace".to_string(),
            0x27 => "Seta direita".to_string(),
            0x28 => "Seta abaixo".to_string(),
            k @ 0x70..=0x87 => format!("F{}", k - 0x70 + 1),
            k => (k as u8 as char).to_string(),
        };
        let mods = format!(
            "{}{}{}",
            if a.ctrl { "Ctrl+" } else { "" },
            if a.alt { "Alt+" } else { "" },
            if a.shift { "Shift+" } else { "" }
        );
        self.registro.push(format!("tecla {mods}{nome}"));
    }
}

/// Tamanho da tela principal.
pub fn tela_atual() -> (i32, i32) {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
        return (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
    }
    #[allow(unreachable_code)]
    (1920, 1080)
}

/// Posição atual do mouse (para capturar pontos).
pub fn posicao_mouse() -> Option<(i32, i32)> {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Foundation::POINT;
        use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
        let mut p = POINT { x: 0, y: 0 };
        if GetCursorPos(&mut p) != 0 {
            return Some((p.x, p.y));
        }
        return None;
    }
    #[allow(unreachable_code)]
    None
}

#[cfg(windows)]
pub use win::Windows;

#[cfg(windows)]
mod win {
    use super::super::{Atalho, Dispositivo, VK_F12, VK_PAUSE};
    use std::time::Duration;
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    use windows_sys::Win32::System::Ole::CF_UNICODETEXT;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, SendInput, VkKeyScanW, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
        KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
        MOUSEINPUT,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos};

    const VK_CONTROL: u16 = 0x11;
    const VK_MENU: u16 = 0x12;
    const VK_SHIFT: u16 = 0x10;

    pub struct Windows {
        pause_antes: bool,
    }

    impl Windows {
        pub fn new() -> Self {
            // limpa o estado "apertada desde a última consulta"
            unsafe {
                GetAsyncKeyState(VK_F12 as i32);
                GetAsyncKeyState(VK_PAUSE as i32);
            }
            Windows { pause_antes: false }
        }
    }

    fn enviar(entradas: &[INPUT]) {
        unsafe {
            SendInput(entradas.len() as u32, entradas.as_ptr(), std::mem::size_of::<INPUT>() as i32);
        }
    }

    fn tecla_input(vk: u16, scan: u16, flags: u32) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: scan,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    fn mouse_input(flags: u32) -> INPUT {
        INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: 0,
                    dy: 0,
                    mouseData: 0,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    fn estendida(vk: u16) -> bool {
        matches!(vk, 0x21..=0x28 | 0x2D | 0x2E)
    }

    impl Dispositivo for Windows {
        fn tela(&self) -> (i32, i32) {
            super::tela_atual()
        }

        fn clicar(&mut self, x: i32, y: i32, duplo: bool, direito: bool) {
            unsafe {
                SetCursorPos(x, y);
            }
            std::thread::sleep(Duration::from_millis(60));
            let (d, u) = if direito {
                (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP)
            } else {
                (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP)
            };
            enviar(&[mouse_input(d), mouse_input(u)]);
            if duplo {
                std::thread::sleep(Duration::from_millis(70));
                enviar(&[mouse_input(d), mouse_input(u)]);
            }
        }

        fn digitar(&mut self, texto: &str) {
            for u in texto.encode_utf16() {
                // Como o SendKeys do VBA: tecla de verdade quando existe no teclado
                // (números, letras, espaço); senão manda o caractere Unicode.
                let k = unsafe { VkKeyScanW(u) };
                let vk = (k as u16) & 0xFF;
                let estado = ((k as u16) >> 8) & 0xFF;
                if k != -1 && estado & !1 == 0 {
                    let shift = estado & 1 != 0;
                    let mut v = Vec::new();
                    if shift {
                        v.push(tecla_input(VK_SHIFT, 0, 0));
                    }
                    v.push(tecla_input(vk, 0, 0));
                    v.push(tecla_input(vk, 0, KEYEVENTF_KEYUP));
                    if shift {
                        v.push(tecla_input(VK_SHIFT, 0, KEYEVENTF_KEYUP));
                    }
                    enviar(&v);
                } else {
                    enviar(&[
                        tecla_input(0, u, KEYEVENTF_UNICODE),
                        tecla_input(0, u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP),
                    ]);
                }
                std::thread::sleep(Duration::from_millis(25));
            }
        }

        fn colar(&mut self, texto: &str) {
            copiar(texto);
            std::thread::sleep(Duration::from_millis(80));
            self.tecla(&Atalho {
                ctrl: true,
                alt: false,
                shift: false,
                tecla: b'V' as u16,
            });
        }

        fn tecla(&mut self, a: &Atalho) {
            let mut v = Vec::new();
            let mods: Vec<u16> = [(a.ctrl, VK_CONTROL), (a.alt, VK_MENU), (a.shift, VK_SHIFT)]
                .iter()
                .filter(|(on, _)| *on)
                .map(|(_, k)| *k)
                .collect();
            for m in &mods {
                v.push(tecla_input(*m, 0, 0));
            }
            let ext = if estendida(a.tecla) { KEYEVENTF_EXTENDEDKEY } else { 0 };
            v.push(tecla_input(a.tecla, 0, ext));
            v.push(tecla_input(a.tecla, 0, ext | KEYEVENTF_KEYUP));
            for m in mods.iter().rev() {
                v.push(tecla_input(*m, 0, KEYEVENTF_KEYUP));
            }
            enviar(&v);
        }

        fn emergencia(&self) -> bool {
            let f12 = unsafe { GetAsyncKeyState(VK_F12 as i32) } as u16 & 0x8000 != 0;
            let mut p = POINT { x: 99, y: 99 };
            let canto = unsafe { GetCursorPos(&mut p) } != 0 && p.x <= 2 && p.y <= 2;
            f12 || canto
        }

        fn pause_apertado(&mut self) -> bool {
            let agora = unsafe { GetAsyncKeyState(VK_PAUSE as i32) } as u16 & 0x8000 != 0;
            let borda = agora && !self.pause_antes;
            self.pause_antes = agora;
            borda
        }
    }

    /// Põe o texto na área de transferência.
    pub fn copiar(texto: &str) {
        let dados: Vec<u16> = texto.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            for _ in 0..10 {
                if OpenClipboard(std::ptr::null_mut()) != 0 {
                    break;
                }
                std::thread::sleep(Duration::from_millis(30));
            }
            EmptyClipboard();
            let h = GlobalAlloc(GMEM_MOVEABLE, dados.len() * 2);
            if !h.is_null() {
                let ptr = GlobalLock(h) as *mut u16;
                if !ptr.is_null() {
                    std::ptr::copy_nonoverlapping(dados.as_ptr(), ptr, dados.len());
                    GlobalUnlock(h);
                    SetClipboardData(CF_UNICODETEXT as u32, h as _);
                }
            }
            CloseClipboard();
        }
    }
}
