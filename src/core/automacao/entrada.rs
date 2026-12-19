//! Mouse e teclado de verdade (Windows) e um dispositivo simulado.

use super::{nome_tecla, Atalho, Dispositivo, Janela};

/// Não toca em nada: só anota o que faria. Usado no "Simular" e nos testes.
pub struct Simulado {
    pub largura: i32,
    pub altura: i32,
    pub registro: Vec<String>,
    /// Texto digitado que faz aparecer uma janela (para testar o "Se janela").
    bloqueios: Vec<(String, Janela)>,
    /// Cliente digitado que está bloqueado: no F10 aparece esta janela e o pedido não abre.
    pendente: Option<Janela>,
    janela: Option<Janela>,
    /// Aviso comum que aparece junto com a tela do pedido (fecha com qualquer tecla).
    aviso_pedido: Option<Janela>,
    /// Títulos das janelas abertas.
    abertas: Vec<String>,
    /// Cliente que, ao gravar (F2), abre uma tela que trava (ex.: bloqueio de crédito).
    trava_ao_gravar: Option<(String, String)>,
    ultimo_digitado: Vec<String>,
    /// A "pessoa" aperta F5 quando a digitação pausar.
    pub pessoa_aperta_f5: bool,
    /// Cliente cujo F10 não abre o pedido (e não mostra aviso nenhum).
    f10_falha: Option<String>,
    pedido_falhou: bool,
    /// Depois do F2, o "Confirma a impressão?" aparece só após tantas ações.
    conf_atraso: Option<u32>,
    conf_contador: Option<u32>,
    conf_aberta: bool,
    conf_seta: bool,
    /// Pedidos que foram impressos (Sim na pergunta de impressão).
    pub impressos: u32,
    /// Ao gravar (F2) aparece antes uma "Confirmação" de gravar (Enter = Sim).
    pub pergunta_ao_gravar: bool,
    gravar_aberta: bool,
}

impl Simulado {
    pub fn new(largura: i32, altura: i32) -> Self {
        Simulado {
            largura,
            altura,
            registro: vec![],
            bloqueios: vec![],
            pendente: None,
            janela: None,
            aviso_pedido: None,
            abertas: vec!["316 - Digitar Pedido de Venda".into()],
            trava_ao_gravar: None,
            ultimo_digitado: vec![],
            pessoa_aperta_f5: false,
            f10_falha: None,
            pedido_falhou: false,
            conf_atraso: None,
            conf_contador: None,
            conf_aberta: false,
            conf_seta: false,
            impressos: 0,
            pergunta_ao_gravar: false,
            gravar_aberta: false,
        }
    }
    /// Quando `texto` (o cliente) for digitado, no F10 a janela `j` aparece no
    /// lugar da tela do pedido e fica na frente até a próxima tecla.
    #[allow(dead_code)]
    pub fn bloquear(&mut self, texto: &str, j: Janela) {
        self.bloqueios.push((texto.to_string(), j));
    }
    /// Ao gravar (F2) o pedido do `cliente`, abre a tela `titulo` (que trava).
    #[allow(dead_code)]
    pub fn travar_ao_gravar(&mut self, cliente: &str, titulo: &str) {
        self.trava_ao_gravar = Some((cliente.to_string(), titulo.to_string()));
    }
    /// No F10 do `cliente`, a tela do pedido simplesmente não abre.
    #[allow(dead_code)]
    pub fn f10_falha(&mut self, cliente: &str) {
        self.f10_falha = Some(cliente.to_string());
    }
    /// Depois de gravar (F2), a pergunta "Confirma a impressão?" aparece só
    /// depois de mais `atraso` ações (simula o WinThor demorando para gravar).
    #[allow(dead_code)]
    pub fn confirmacao_impressao(&mut self, atraso: u32) {
        self.conf_atraso = Some(atraso.max(1));
    }
    /// Conta uma ação; abre a pergunta de impressão quando chega a hora.
    fn contar_acao(&mut self) {
        match self.conf_contador {
            Some(n) if n <= 1 => {
                self.conf_contador = None;
                self.conf_aberta = true;
                self.conf_seta = false;
                self.abertas.push("Confirmação".into());
            }
            Some(n) => self.conf_contador = Some(n - 1),
            None => {}
        }
    }
    /// Aviso comum que aparece junto com a tela do pedido em todo F10.
    #[allow(dead_code)]
    pub fn aviso_no_pedido(&mut self, j: Janela) {
        self.aviso_pedido = Some(j);
    }
}

impl Dispositivo for Simulado {
    fn tela(&self) -> (i32, i32) {
        (self.largura, self.altura)
    }
    fn clicar(&mut self, x: i32, y: i32, duplo: bool, _direito: bool) {
        self.registro
            .push(format!("{} ({x},{y})", if duplo { "clique duplo" } else { "clique" }));
        if self.conf_aberta {
            self.registro.push("perdido (pergunta de impressão na frente)".into());
            return;
        }
        self.contar_acao();
    }
    fn digitar(&mut self, texto: &str) {
        self.registro.push(format!("digitar {texto}"));
        if self.conf_aberta {
            self.registro.push("perdido (pergunta de impressão na frente)".into());
            return;
        }
        self.contar_acao();
        self.ultimo_digitado.push(texto.to_string());
        if let Some((_, j)) = self.bloqueios.iter().find(|(t, _)| t == texto) {
            self.pendente = Some(j.clone());
        }
    }
    fn colar(&mut self, texto: &str) {
        self.registro.push(format!("colar {texto}"));
    }
    fn tecla(&mut self, a: &Atalho) {
        self.registro.push(format!("tecla {}", nome_tecla(a)));
        if self.gravar_aberta {
            // "Confirmação" de gravar — foco começa no Sim
            if a.tecla == 0x27 {
                self.conf_seta = true;
            } else if a.tecla == 0x0D {
                self.gravar_aberta = false;
                self.abertas.retain(|t| t != "Confirmação");
                if self.conf_seta {
                    self.registro.push("NÃO GRAVOU".into());
                } else {
                    self.registro.push("gravou".into());
                    self.conf_contador = self.conf_atraso;
                }
                self.conf_seta = false;
            }
            return;
        }
        if self.conf_aberta {
            // pergunta "Confirma a impressão?" — foco começa no Sim
            if a.tecla == 0x27 {
                self.conf_seta = true;
            } else if a.tecla == 0x0D {
                self.conf_aberta = false;
                self.abertas.retain(|t| t != "Confirmação");
                if self.conf_seta {
                    self.registro.push("não imprimiu".into());
                } else {
                    self.impressos += 1;
                    self.registro.push("IMPRIMIU".into());
                }
            } else {
                self.registro.push("perdido (pergunta de impressão na frente)".into());
            }
            return;
        }
        if a.tecla == 0x71 && self.pergunta_ao_gravar {
            self.gravar_aberta = true;
            self.conf_seta = false;
            self.abertas.push("Confirmação".into());
        } else if a.tecla == 0x71 {
            self.conf_contador = self.conf_atraso;
        } else {
            self.contar_acao();
        }
        if self.janela.take().is_some() {
            self.registro.push("janela fechada".into());
        } else if a.tecla == 0x79 {
            // F10: abre o pedido, ou mostra o aviso de bloqueio
            let falha = self
                .f10_falha
                .as_ref()
                .map(|c| self.ultimo_digitado.last() == Some(c))
                .unwrap_or(false);
            match self.pendente.take() {
                Some(j) => self.janela = Some(j),
                None if falha => self.pedido_falhou = true,
                None => {
                    self.abertas
                        .push("316 - Digitar Pedido de Venda - T E L E M A R K E T I N G".into());
                    self.janela = self.aviso_pedido.clone();
                }
            }
        } else if a.tecla == 0x78 {
            // F9: fecha o pedido
            self.abertas.retain(|t| !t.contains("T E L E"));
        } else if a.alt && a.tecla == b'F' as u16 {
            // Alt+F = botão Fechar da 317
            self.abertas.retain(|t| !t.contains("Emitir Pedido"));
        } else if a.tecla == 0x71 {
            // F2: grava — pode abrir uma tela que trava
            if let Some((cli, tit)) = &self.trava_ao_gravar {
                if self.ultimo_digitado.iter().any(|t| t == cli) && !self.abertas.contains(tit) {
                    self.abertas.push(tit.clone());
                }
            }
        }
    }
    fn janela_ativa(&self) -> Option<Janela> {
        // como no WinThor: a mensagem é desenhada na janela, só os botões são legíveis
        if self.conf_aberta || self.gravar_aberta {
            return Some(Janela {
                titulo: "Confirmação".into(),
                textos: vec!["&Sim".into(), "&Não".into()],
                id: if self.conf_aberta { 77 } else { 78 },
            });
        }
        self.janela.clone()
    }
    fn focar(&mut self, titulo: &str) -> Option<bool> {
        self.registro.push(format!("focar {titulo}"));
        Some(false)
    }
    fn existe_janela(&self, titulo: &str) -> bool {
        let t = super::normalizar(titulo);
        self.abertas.iter().any(|a| super::normalizar(a).contains(&t))
    }
    fn f5_apertado(&mut self) -> bool {
        // a pessoa resolve a tela, fecha o pedido e aperta F5
        let travada = self
            .trava_ao_gravar
            .as_ref()
            .map(|(_, t)| self.abertas.contains(t))
            .unwrap_or(false);
        if self.pessoa_aperta_f5 && self.pedido_falhou {
            self.pedido_falhou = false;
            self.registro.push("pessoa resolveu e apertou F5".into());
            return true;
        }
        if self.pessoa_aperta_f5 && travada {
            let t = self.trava_ao_gravar.as_ref().unwrap().1.clone();
            self.abertas.retain(|a| *a != t && !a.contains("T E L E"));
            self.ultimo_digitado.clear();
            self.registro.push("pessoa resolveu e apertou F5".into());
            return true;
        }
        false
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

/// A janela que está na frente agora: título e os textos que deu para ler
/// (botões e mensagens de janelas padrão do Windows).
pub fn janela_em_foco() -> Option<Janela> {
    #[cfg(windows)]
    {
        return win::janela_em_foco();
    }
    #[allow(unreachable_code)]
    None
}

/// Traz a janela do próprio Cascata de volta (ao terminar a digitação).
pub fn restaurar_cascata() {
    #[cfg(windows)]
    win::restaurar_proprio();
}

#[cfg(windows)]
pub use win::Windows;

#[cfg(windows)]
mod win {
    use super::super::{Atalho, Dispositivo, Janela, VK_F12, VK_PAUSE};
    use std::time::Duration;
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    use windows_sys::Win32::System::Ole::CF_UNICODETEXT;
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, SendInput, VkKeyScanW, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
        KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
        MOUSEINPUT,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumChildWindows, EnumWindows, GetCursorPos, GetForegroundWindow, GetWindowRect, GetWindowTextW,
        GetWindowThreadProcessId, IsIconic, IsWindowVisible, SendMessageTimeoutW, SetCursorPos, SetForegroundWindow, ShowWindow,
        SMTO_ABORTIFHUNG, SW_RESTORE, WM_GETTEXT,
    };

    const VK_CONTROL: u16 = 0x11;
    const VK_MENU: u16 = 0x12;
    const VK_SHIFT: u16 = 0x10;

    pub struct Windows {
        pause_antes: bool,
        f5_antes: bool,
    }

    impl Windows {
        pub fn new() -> Self {
            // limpa o estado "apertada desde a última consulta"
            unsafe {
                GetAsyncKeyState(VK_F12 as i32);
                GetAsyncKeyState(VK_PAUSE as i32);
            }
            Windows {
                pause_antes: false,
                f5_antes: false,
            }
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

        fn janela_ativa(&self) -> Option<Janela> {
            janela_em_foco()
        }

        fn existe_janela(&self, titulo: &str) -> bool {
            let alvo = super::super::normalizar(titulo);
            janelas_visiveis()
                .iter()
                .any(|(_, t, _)| super::super::normalizar(t).contains(&alvo))
        }

        fn focar(&mut self, titulo: &str) -> Option<bool> {
            let alvo = super::super::normalizar(titulo);
            let h = janelas_visiveis()
                .into_iter()
                .find(|(_, t, _)| super::super::normalizar(t).contains(&alvo))
                .map(|(h, _, _)| h)?;
            if unsafe { GetForegroundWindow() } == h {
                return Some(false);
            }
            // Clicar na barra de título é o jeito mais confiável de trazer a
            // janela para a frente sem mandar tecla nenhuma para ela.
            let mut r = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            unsafe {
                if IsIconic(h) != 0 {
                    ShowWindow(h, SW_RESTORE);
                    std::thread::sleep(Duration::from_millis(200));
                }
                GetWindowRect(h, &mut r);
            }
            let (x, y) = ((r.left + r.right) / 2, r.top + 12);
            let mut antes = POINT { x: 0, y: 0 };
            unsafe {
                GetCursorPos(&mut antes);
            }
            self.clicar(x, y, false, false);
            std::thread::sleep(Duration::from_millis(150));
            unsafe {
                if GetForegroundWindow() != h {
                    SetForegroundWindow(h);
                }
                SetCursorPos(antes.x, antes.y);
            }
            Some(true)
        }

        fn zerar_teclas(&mut self) {
            unsafe {
                GetAsyncKeyState(0x74);
                GetAsyncKeyState(VK_PAUSE as i32);
                self.f5_antes = GetAsyncKeyState(0x74) as u16 & 0x8000 != 0;
                self.pause_antes = GetAsyncKeyState(VK_PAUSE as i32) as u16 & 0x8000 != 0;
            }
        }

        fn f5_apertado(&mut self) -> bool {
            let agora = unsafe { GetAsyncKeyState(0x74) } as u16 & 0x8000 != 0;
            let borda = agora && !self.f5_antes;
            self.f5_antes = agora;
            borda
        }

        fn pause_apertado(&mut self) -> bool {
            let agora = unsafe { GetAsyncKeyState(VK_PAUSE as i32) } as u16 & 0x8000 != 0;
            let borda = agora && !self.pause_antes;
            self.pause_antes = agora;
            borda
        }
    }

    /// Texto de uma janela/controle, inclusive de outro programa (com limite de tempo).
    fn texto_de(h: HWND) -> String {
        let mut buf = [0u16; 512];
        let mut res: usize = 0;
        let ok = unsafe {
            SendMessageTimeoutW(
                h,
                WM_GETTEXT,
                buf.len(),
                buf.as_mut_ptr() as LPARAM,
                SMTO_ABORTIFHUNG,
                200,
                &mut res,
            )
        };
        let n = if ok != 0 && res > 0 {
            res.min(buf.len())
        } else {
            unsafe { GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32) }.max(0) as usize
        };
        String::from_utf16_lossy(&buf[..n]).trim().to_string()
    }

    unsafe extern "system" fn coletar(h: HWND, l: LPARAM) -> windows_sys::core::BOOL {
        let v = unsafe { &mut *(l as *mut Vec<String>) };
        let t = texto_de(h);
        if !t.is_empty() && v.len() < 40 {
            v.push(t);
        }
        1
    }

    pub fn janela_em_foco() -> Option<Janela> {
        let h = unsafe { GetForegroundWindow() };
        if h.is_null() {
            return None;
        }
        let titulo = texto_de(h);
        let mut textos: Vec<String> = Vec::new();
        unsafe {
            EnumChildWindows(h, Some(coletar), &mut textos as *mut Vec<String> as LPARAM);
        }
        Some(Janela {
            titulo,
            textos,
            id: h as usize,
        })
    }

    unsafe extern "system" fn juntar(h: HWND, l: LPARAM) -> windows_sys::core::BOOL {
        let v = unsafe { &mut *(l as *mut Vec<HWND>) };
        v.push(h);
        1
    }

    /// Janelas principais visíveis: (handle, título, processo).
    fn janelas_visiveis() -> Vec<(HWND, String, u32)> {
        let mut hs: Vec<HWND> = Vec::new();
        unsafe {
            EnumWindows(Some(juntar), &mut hs as *mut Vec<HWND> as LPARAM);
        }
        hs.into_iter()
            .filter(|h| unsafe { IsWindowVisible(*h) } != 0)
            .filter_map(|h| {
                let mut buf = [0u16; 512];
                let n = unsafe { GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32) }.max(0) as usize;
                if n == 0 {
                    return None;
                }
                let mut pid = 0u32;
                unsafe {
                    GetWindowThreadProcessId(h, &mut pid);
                }
                Some((h, String::from_utf16_lossy(&buf[..n]), pid))
            })
            .collect()
    }

    pub fn restaurar_proprio() {
        let eu = unsafe { GetCurrentProcessId() };
        if let Some((h, _, _)) = janelas_visiveis()
            .into_iter()
            .find(|(_, t, pid)| *pid == eu && t.starts_with("Cascata"))
        {
            unsafe {
                ShowWindow(h, SW_RESTORE);
                SetForegroundWindow(h);
            }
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
