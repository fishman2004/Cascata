//! Digitação automática: roteiros de cliques e teclas que preenchem o
//! WinThor sozinhos, no lugar das macros de VBA.
//!
//! Um roteiro tem quatro blocos, que se encaixam em qualquer rotina:
//!
//! ```text
//! abertura            (uma vez)              399: mês, ano, gerar manualmente
//! para cada GRUPO:    cabeçalho              316: o pedido (cliente)   · 399: o fornecedor
//!     para cada ITEM: item                   316: cada produto         · 399: cada RCA
//!     fechamento                             316: gravar o pedido
//! ```
//!
//! Os textos dos passos aceitam variáveis entre chaves, como `{cliente}`.

pub mod entrada;
pub mod fontes;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Um ponto da tela capturado com o mouse.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Ponto {
    pub nome: String,
    pub descricao: String,
    pub x: i32,
    pub y: i32,
    /// Resolução da tela quando o ponto foi capturado (para reescalar).
    pub ref_largura: i32,
    pub ref_altura: i32,
}

impl Ponto {
    fn novo(nome: &str, descricao: &str, x: i32, y: i32) -> Self {
        Ponto {
            nome: nome.into(),
            descricao: descricao.into(),
            x,
            y,
            ref_largura: 1920,
            ref_altura: 1080,
        }
    }
    /// Converte para a resolução atual, como o VBA fazia (x / 1920 * largura).
    pub fn na_tela(&self, largura: i32, altura: i32) -> (i32, i32) {
        if self.ref_largura <= 0 || self.ref_altura <= 0 || largura <= 0 || altura <= 0 {
            return (self.x, self.y);
        }
        (
            (self.x as f64 * largura as f64 / self.ref_largura as f64).round() as i32,
            (self.y as f64 * altura as f64 / self.ref_altura as f64).round() as i32,
        )
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Acao {
    /// Clique no ponto com esse nome.
    Clicar { ponto: String, duplo: bool, direito: bool },
    /// Digita o texto tecla por tecla.
    Digitar { texto: String },
    /// Copia o texto e cola com Ctrl+V (como a macro da 399 fazia).
    Colar { texto: String },
    /// Aperta uma tecla ou atalho ("Enter", "F10", "Alt+O", "Backspace"...).
    Tecla { tecla: String, vezes: u32 },
    /// Só espera.
    Esperar,
}

impl Acao {
    pub fn tipo(&self) -> &'static str {
        match self {
            Acao::Clicar { .. } => "Clicar",
            Acao::Digitar { .. } => "Digitar",
            Acao::Colar { .. } => "Colar",
            Acao::Tecla { .. } => "Tecla",
            Acao::Esperar => "Esperar",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Passo {
    pub acao: Acao,
    /// Segundos de espera depois do passo.
    pub espera: f32,
    #[serde(default)]
    pub nota: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Bloco {
    Abertura,
    Grupo,
    Item,
    Fechamento,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Roteiro {
    pub nome: String,
    pub pontos: Vec<Ponto>,
    /// Segundos para você trocar para o WinThor antes de começar.
    pub espera_inicial: f32,
    pub abertura: Vec<Passo>,
    pub grupo: Vec<Passo>,
    pub item: Vec<Passo>,
    pub fechamento: Vec<Passo>,
}

impl Roteiro {
    pub fn bloco(&self, b: Bloco) -> &Vec<Passo> {
        match b {
            Bloco::Abertura => &self.abertura,
            Bloco::Grupo => &self.grupo,
            Bloco::Item => &self.item,
            Bloco::Fechamento => &self.fechamento,
        }
    }
    pub fn bloco_mut(&mut self, b: Bloco) -> &mut Vec<Passo> {
        match b {
            Bloco::Abertura => &mut self.abertura,
            Bloco::Grupo => &mut self.grupo,
            Bloco::Item => &mut self.item,
            Bloco::Fechamento => &mut self.fechamento,
        }
    }
    pub fn ponto(&self, nome: &str) -> Option<&Ponto> {
        self.pontos.iter().find(|p| p.nome == nome)
    }

    /// Problemas que impedem rodar (ponto inexistente, tecla inválida...).
    pub fn problemas(&self) -> Vec<String> {
        let mut v = Vec::new();
        for b in [Bloco::Abertura, Bloco::Grupo, Bloco::Item, Bloco::Fechamento] {
            for (i, p) in self.bloco(b).iter().enumerate() {
                match &p.acao {
                    Acao::Clicar { ponto, .. } if self.ponto(ponto).is_none() => {
                        v.push(format!("{} · passo {}: o ponto \"{ponto}\" não existe", nome_bloco(b), i + 1))
                    }
                    Acao::Tecla { tecla, .. } => {
                        if let Err(e) = Atalho::ler(tecla) {
                            v.push(format!("{} · passo {}: {e}", nome_bloco(b), i + 1));
                        } else if Atalho::ler(tecla)
                            .map(|a| a.tecla == VK_F12 || a.tecla == VK_PAUSE)
                            .unwrap_or(false)
                        {
                            v.push(format!(
                                "{} · passo {}: F12 e Pause são reservadas para parar/pausar a digitação",
                                nome_bloco(b),
                                i + 1
                            ));
                        }
                    }
                    _ => {}
                }
            }
        }
        v
    }

    /// Tempo estimado (s) para um lote, sem contar a digitação dos textos.
    pub fn duracao_estimada(&self, lote: &Lote, velocidade: f32) -> f32 {
        let soma = |v: &Vec<Passo>| v.iter().map(|p| p.espera).sum::<f32>();
        let itens: usize = lote.grupos.iter().map(|g| g.itens.len()).sum();
        (self.espera_inicial
            + (soma(&self.abertura)
                + soma(&self.grupo) * lote.grupos.len() as f32
                + soma(&self.item) * itens as f32
                + soma(&self.fechamento) * lote.grupos.len() as f32)
                * velocidade)
            .max(0.0)
    }
}

pub fn nome_bloco(b: Bloco) -> &'static str {
    match b {
        Bloco::Abertura => "Abertura",
        Bloco::Grupo => "Cabeçalho",
        Bloco::Item => "Item",
        Bloco::Fechamento => "Fechamento",
    }
}

// ---------------------------------------------------------------------------
// Teclas

pub const VK_F12: u16 = 0x7B;
pub const VK_PAUSE: u16 = 0x13;

#[derive(Clone, Debug, PartialEq)]
pub struct Atalho {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub tecla: u16,
}

impl Atalho {
    /// "Enter", "F10", "Alt+O", "Ctrl+V", "Shift+Tab", "Seta abaixo"...
    pub fn ler(texto: &str) -> Result<Atalho, String> {
        let mut a = Atalho {
            ctrl: false,
            alt: false,
            shift: false,
            tecla: 0,
        };
        let partes: Vec<String> = texto
            .split('+')
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
        if partes.is_empty() {
            return Err("tecla vazia".into());
        }
        for (i, p) in partes.iter().enumerate() {
            let ultima = i == partes.len() - 1;
            match p.as_str() {
                "ctrl" | "control" if !ultima => a.ctrl = true,
                "alt" if !ultima => a.alt = true,
                "shift" if !ultima => a.shift = true,
                _ if ultima => a.tecla = vk(p).ok_or_else(|| format!("não conheço a tecla \"{texto}\""))?,
                _ => return Err(format!("não conheço o modificador \"{p}\"")),
            }
        }
        Ok(a)
    }
}

fn vk(nome: &str) -> Option<u16> {
    let n = nome.trim();
    Some(match n {
        "enter" | "return" => 0x0D,
        "tab" => 0x09,
        "esc" | "escape" => 0x1B,
        "backspace" | "bksp" | "apagar" => 0x08,
        "delete" | "del" => 0x2E,
        "insert" | "ins" => 0x2D,
        "espaço" | "espaco" | "space" => 0x20,
        "up" | "cima" | "seta acima" | "seta cima" => 0x26,
        "down" | "baixo" | "seta abaixo" | "seta baixo" => 0x28,
        "left" | "esquerda" | "seta esquerda" => 0x25,
        "right" | "direita" | "seta direita" => 0x27,
        "home" | "início" | "inicio" => 0x24,
        "end" | "fim" => 0x23,
        "pageup" | "pgup" => 0x21,
        "pagedown" | "pgdn" => 0x22,
        "pause" => VK_PAUSE,
        _ => {
            if let Some(f) = n.strip_prefix('f') {
                if let Ok(k) = f.parse::<u16>() {
                    if (1..=24).contains(&k) {
                        return Some(0x70 + k - 1);
                    }
                }
            }
            let c: Vec<char> = n.chars().collect();
            if c.len() == 1 && (c[0].is_ascii_alphanumeric()) {
                return Some(c[0].to_ascii_uppercase() as u16);
            }
            return None;
        }
    })
}

/// Teclas mais usadas, para o menu do editor.
pub const TECLAS_COMUNS: [&str; 16] = [
    "Enter",
    "Tab",
    "Esc",
    "Backspace",
    "Seta abaixo",
    "Seta acima",
    "Seta direita",
    "Seta esquerda",
    "F2",
    "F5",
    "F9",
    "F10",
    "Alt+O",
    "Ctrl+V",
    "Ctrl+A",
    "Shift+Tab",
];

// ---------------------------------------------------------------------------
// Dados

pub type Vars = BTreeMap<String, String>;

#[derive(Clone, Debug, Default)]
pub struct Grupo {
    /// Rótulo para a tela de progresso (ex.: "290693 · MERCADINHO X").
    pub titulo: String,
    pub vars: Vars,
    pub itens: Vec<Vars>,
}

#[derive(Clone, Debug, Default)]
pub struct Lote {
    pub globais: Vars,
    pub grupos: Vec<Grupo>,
}

/// Troca `{nome}` pelo valor (procura no item, depois no grupo, depois nas globais).
pub fn expandir(texto: &str, camadas: &[&Vars]) -> String {
    let mut out = String::new();
    let mut resto = texto;
    while let Some(i) = resto.find('{') {
        out.push_str(&resto[..i]);
        let depois = &resto[i + 1..];
        match depois.find('}') {
            Some(j) => {
                let nome = depois[..j].trim();
                match camadas.iter().find_map(|c| c.get(nome)) {
                    Some(v) => out.push_str(v),
                    None => {
                        out.push('{');
                        out.push_str(&depois[..=j]);
                    }
                }
                resto = &depois[j + 1..];
            }
            None => {
                out.push_str(&resto[i..]);
                resto = "";
            }
        }
    }
    out.push_str(resto);
    out
}

// ---------------------------------------------------------------------------
// Execução

/// Quem de fato move o mouse e aperta teclas (Windows) ou só descreve (simulação).
pub trait Dispositivo: Send {
    fn tela(&self) -> (i32, i32);
    fn clicar(&mut self, x: i32, y: i32, duplo: bool, direito: bool);
    fn digitar(&mut self, texto: &str);
    fn colar(&mut self, texto: &str);
    fn tecla(&mut self, a: &Atalho);
    /// F12 apertada ou mouse no canto superior esquerdo.
    fn emergencia(&self) -> bool {
        false
    }
    /// Pause apertada (alterna pausar/continuar).
    fn pause_apertado(&mut self) -> bool {
        false
    }
}

#[derive(Default)]
pub struct Controle {
    pub parar: AtomicBool,
    pub pausado: AtomicBool,
    /// Grupo (base 0) em andamento — para retomar depois.
    pub grupo_atual: AtomicUsize,
}

#[derive(Clone, Debug)]
pub enum Evento {
    Contagem(u32),
    Grupo { indice: usize, total: usize, titulo: String },
    GrupoConcluido,
    Passo(String),
    Pausado(bool),
    Fim { concluidos: usize },
    Parado { motivo: String, concluidos: usize },
}

pub struct Execucao<'a> {
    pub roteiro: &'a Roteiro,
    pub lote: &'a Lote,
    /// Começa deste grupo (base 0) — para retomar uma digitação interrompida.
    pub inicio: usize,
    /// Multiplica todas as esperas (1.0 = como no roteiro).
    pub velocidade: f32,
    /// Roda só a abertura se começar do primeiro grupo.
    pub controle: Arc<Controle>,
    pub eventos: Sender<Evento>,
}

enum Interrupcao {
    Parar(String),
}

impl Execucao<'_> {
    fn checar(&self, d: &mut dyn Dispositivo) -> Result<(), Interrupcao> {
        if d.emergencia() {
            return Err(Interrupcao::Parar("parada de emergência (F12 ou mouse no canto)".into()));
        }
        if self.controle.parar.load(Ordering::SeqCst) {
            return Err(Interrupcao::Parar("parado pelo botão".into()));
        }
        if d.pause_apertado() {
            let novo = !self.controle.pausado.load(Ordering::SeqCst);
            self.controle.pausado.store(novo, Ordering::SeqCst);
            let _ = self.eventos.send(Evento::Pausado(novo));
        }
        while self.controle.pausado.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(80));
            if d.emergencia() || self.controle.parar.load(Ordering::SeqCst) {
                return Err(Interrupcao::Parar("parado durante a pausa".into()));
            }
            if d.pause_apertado() {
                self.controle.pausado.store(false, Ordering::SeqCst);
                let _ = self.eventos.send(Evento::Pausado(false));
            }
        }
        Ok(())
    }

    fn esperar(&self, d: &mut dyn Dispositivo, segundos: f32) -> Result<(), Interrupcao> {
        let alvo = Instant::now() + Duration::from_secs_f32((segundos * self.velocidade).max(0.0));
        loop {
            self.checar(d)?;
            let agora = Instant::now();
            if agora >= alvo {
                return Ok(());
            }
            std::thread::sleep((alvo - agora).min(Duration::from_millis(50)));
        }
    }

    fn rodar_bloco(&self, d: &mut dyn Dispositivo, passos: &[Passo], camadas: &[&Vars]) -> Result<(), Interrupcao> {
        let (w, h) = d.tela();
        for p in passos {
            self.checar(d)?;
            let desc = match &p.acao {
                Acao::Clicar { ponto, duplo, direito } => {
                    let pt = self
                        .roteiro
                        .ponto(ponto)
                        .ok_or_else(|| Interrupcao::Parar(format!("ponto \"{ponto}\" não existe")))?;
                    let (x, y) = pt.na_tela(w, h);
                    d.clicar(x, y, *duplo, *direito);
                    format!("{} em {} ({x}, {y})", if *duplo { "Clique duplo" } else { "Clique" }, pt.nome)
                }
                Acao::Digitar { texto } => {
                    let t = expandir(texto, camadas);
                    d.digitar(&t);
                    format!("Digitar \"{t}\"")
                }
                Acao::Colar { texto } => {
                    let t = expandir(texto, camadas);
                    d.colar(&t);
                    format!("Colar \"{t}\"")
                }
                Acao::Tecla { tecla, vezes } => {
                    let a = Atalho::ler(tecla).map_err(Interrupcao::Parar)?;
                    for i in 0..(*vezes).max(1) {
                        if i > 0 {
                            std::thread::sleep(Duration::from_millis(40));
                        }
                        d.tecla(&a);
                    }
                    if *vezes > 1 {
                        format!("{tecla} ×{vezes}")
                    } else {
                        tecla.clone()
                    }
                }
                Acao::Esperar => format!("Esperar {:.1} s", p.espera * self.velocidade),
            };
            let _ = self.eventos.send(Evento::Passo(desc));
            self.esperar(d, p.espera)?;
        }
        Ok(())
    }

    /// Roda o lote inteiro. Bloqueia — chame numa thread.
    pub fn rodar(&self, d: &mut dyn Dispositivo) {
        let mut concluidos = 0usize;
        let r = (|| -> Result<(), Interrupcao> {
            let n = self.roteiro.espera_inicial.max(0.0).ceil() as u32;
            for s in (1..=n).rev() {
                let _ = self.eventos.send(Evento::Contagem(s));
                let alvo = Instant::now() + Duration::from_secs(1);
                while Instant::now() < alvo {
                    self.checar(d)?;
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
            let _ = self.eventos.send(Evento::Contagem(0));
            let vazio = Vars::new();
            if self.inicio == 0 {
                self.rodar_bloco(d, &self.roteiro.abertura, &[&self.lote.globais, &vazio])?;
            }
            let total = self.lote.grupos.len();
            for (gi, g) in self.lote.grupos.iter().enumerate().skip(self.inicio) {
                self.controle.grupo_atual.store(gi, Ordering::SeqCst);
                let _ = self.eventos.send(Evento::Grupo {
                    indice: gi,
                    total,
                    titulo: g.titulo.clone(),
                });
                self.rodar_bloco(d, &self.roteiro.grupo, &[&g.vars, &self.lote.globais])?;
                for it in &g.itens {
                    self.rodar_bloco(d, &self.roteiro.item, &[it, &g.vars, &self.lote.globais])?;
                }
                self.rodar_bloco(d, &self.roteiro.fechamento, &[&g.vars, &self.lote.globais])?;
                concluidos += 1;
                let _ = self.eventos.send(Evento::GrupoConcluido);
            }
            Ok(())
        })();
        let _ = match r {
            Ok(()) => self.eventos.send(Evento::Fim { concluidos }),
            Err(Interrupcao::Parar(motivo)) => self.eventos.send(Evento::Parado { motivo, concluidos }),
        };
    }
}

// ---------------------------------------------------------------------------
// Roteiros prontos, copiados das macros de VBA

fn p(acao: Acao, espera: f32) -> Passo {
    Passo {
        acao,
        espera,
        nota: String::new(),
    }
}
fn pn(acao: Acao, espera: f32, nota: &str) -> Passo {
    Passo {
        acao,
        espera,
        nota: nota.into(),
    }
}
fn clicar(ponto: &str) -> Acao {
    Acao::Clicar {
        ponto: ponto.into(),
        duplo: false,
        direito: false,
    }
}
fn tecla(t: &str) -> Acao {
    Acao::Tecla {
        tecla: t.into(),
        vezes: 1,
    }
}
fn digitar(t: &str) -> Acao {
    Acao::Digitar { texto: t.into() }
}
fn colar(t: &str) -> Acao {
    Acao::Colar { texto: t.into() }
}

/// Rotina 316 — digitar pedido de bonificação (macro "Start_316").
pub fn roteiro_316() -> Roteiro {
    Roteiro {
        nome: "WinThor 316 · Digitar pedido".into(),
        pontos: vec![
            Ponto::novo("cliente", "Campo do código do cliente", 632, 303),
            Ponto::novo("telemarketing", "Opção Telemarketing", 1089, 614),
            Ponto::novo("limite_credito", "OK do aviso \"limite de crédito excedido\"", 1177, 715),
        ],
        espera_inicial: 10.0,
        abertura: vec![],
        grupo: vec![
            pn(clicar("cliente"), 1.0, "campo do cliente"),
            p(digitar("{cliente}"), 1.0),
            p(tecla("Enter"), 2.0),
            pn(clicar("telemarketing"), 3.0, "telemarketing"),
            p(tecla("F10"), 7.0),
            p(tecla("Alt+O"), 1.0),
            p(tecla("Enter"), 1.0),
            pn(digitar("{tv}"), 1.0, "tipo de venda"),
            p(tecla("Enter"), 1.0),
            p(tecla("Enter"), 0.0),
            pn(digitar("{plano}"), 1.0, "plano de pagamento"),
            p(tecla("Enter"), 1.0),
            p(tecla("Enter"), 1.0),
            pn(digitar("{rca}"), 2.0, "RCA"),
            p(tecla("Enter"), 1.0),
            p(tecla("Enter"), 1.0),
            p(tecla("F5"), 2.0),
            pn(tecla("F5"), 2.0, "vai para os itens"),
        ],
        item: vec![
            p(Acao::Esperar, 1.0),
            pn(digitar("{produto}"), 1.0, "código do produto"),
            p(tecla("Enter"), 1.0),
            pn(digitar("{qtd}"), 1.0, "quantidade"),
            p(tecla("Enter"), 1.0),
            p(tecla("Enter"), 1.0),
            p(tecla("Enter"), 1.0),
            p(tecla("Enter"), 1.0),
            p(tecla("Enter"), 3.0),
            p(tecla("Alt+O"), 1.0),
        ],
        fechamento: vec![
            p(Acao::Esperar, 3.0),
            pn(tecla("F2"), 5.0, "gravar"),
            p(tecla("Enter"), 2.0),
            p(tecla("Enter"), 4.0),
            p(tecla("Alt+O"), 3.0),
            pn(clicar("limite_credito"), 16.0, "aviso de limite de crédito"),
            p(tecla("Seta direita"), 2.0),
            p(tecla("Enter"), 2.0),
            pn(tecla("F9"), 2.0, "novo pedido"),
        ],
    }
}

/// Rotina 399 — cadastrar metas por fornecedor (macro "Cadastrar_meta_fornecedor").
pub fn roteiro_399() -> Roteiro {
    Roteiro {
        nome: "WinThor 399 · Metas por fornecedor".into(),
        pontos: vec![
            Ponto::novo("por_fornecedor", "Opção \"Por fornecedor\"", 979, 315),
            Ponto::novo("mes", "Campo Mês", 876, 587),
            Ponto::novo("ano", "Campo Ano", 942, 584),
            Ponto::novo("gerar_manualmente", "Botão \"Gerar manualmente\"", 1060, 718),
            Ponto::novo("fornecedor", "Campo Fornec.", 807, 503),
            Ponto::novo("rca", "Campo RCA", 803, 422),
            Ponto::novo("processar", "Botão Processar", 1118, 767),
            Ponto::novo("venda_prev", "Célula Vl. Venda Prev.", 1047, 567),
            Ponto::novo("positivacao_prev", "Célula Vl. Positivação Prev.", 1228, 570),
        ],
        espera_inicial: 20.0,
        abertura: vec![
            p(clicar("por_fornecedor"), 1.0),
            p(clicar("mes"), 1.0),
            p(digitar("{mes}"), 1.0),
            p(
                Acao::Clicar {
                    ponto: "ano".into(),
                    duplo: true,
                    direito: false,
                },
                1.0,
            ),
            p(digitar("{ano}"), 1.0),
            p(tecla("Enter"), 1.0),
            p(clicar("gerar_manualmente"), 1.0),
        ],
        grupo: vec![
            p(clicar("fornecedor"), 1.0),
            p(
                Acao::Tecla {
                    tecla: "Backspace".into(),
                    vezes: 15,
                },
                1.0,
            ),
            pn(colar("{fornecedor}"), 2.0, "código do fornecedor"),
        ],
        item: vec![
            p(clicar("rca"), 1.0),
            p(
                Acao::Tecla {
                    tecla: "Backspace".into(),
                    vezes: 15,
                },
                1.0,
            ),
            p(colar("{rca}"), 2.0),
            p(clicar("processar"), 1.0),
            p(clicar("venda_prev"), 1.0),
            pn(colar("{venda}"), 1.0, "venda prevista"),
            p(tecla("Seta abaixo"), 1.0),
            p(clicar("positivacao_prev"), 1.0),
            pn(colar("{positivacao}"), 1.0, "positivação prevista"),
            p(tecla("Seta abaixo"), 1.0),
            p(tecla("Tab"), 1.0),
            pn(tecla("Enter"), 1.0, "confirma o RCA"),
        ],
        fechamento: vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn teclas() {
        assert_eq!(Atalho::ler("Enter").unwrap().tecla, 0x0D);
        let a = Atalho::ler("Alt+O").unwrap();
        assert!(a.alt && a.tecla == b'O' as u16);
        assert_eq!(Atalho::ler("F10").unwrap().tecla, 0x79);
        assert_eq!(Atalho::ler("seta abaixo").unwrap().tecla, 0x28);
        assert!(Atalho::ler("Xpto").is_err());
    }

    #[test]
    fn variaveis() {
        let mut a = Vars::new();
        a.insert("cliente".into(), "290693".into());
        let mut b = Vars::new();
        b.insert("tv".into(), "1".into());
        assert_eq!(expandir("{cliente}-{tv}-{x}", &[&a, &b]), "290693-1-{x}");
    }

    #[test]
    fn escala() {
        let pt = Ponto::novo("a", "", 632, 303);
        assert_eq!(pt.na_tela(1920, 1080), (632, 303));
        assert_eq!(pt.na_tela(1366, 768), (450, 215));
    }

    #[test]
    fn roteiros_padrao_validos() {
        assert!(roteiro_316().problemas().is_empty());
        assert!(roteiro_399().problemas().is_empty());
    }

    /// Simula a 316 e confere a ordem das ações.
    #[test]
    fn simula_316() {
        let mut lote = Lote::default();
        lote.globais.insert("tv".into(), "1".into());
        lote.globais.insert("plano".into(), "A VISTA".into());
        let mut g = Grupo {
            titulo: "c1".into(),
            ..Default::default()
        };
        g.vars.insert("cliente".into(), "290693".into());
        g.vars.insert("rca".into(), "60".into());
        for (cod, q) in [("271055", "3"), ("7227", "1")] {
            let mut it = Vars::new();
            it.insert("produto".into(), cod.into());
            it.insert("qtd".into(), q.into());
            g.itens.push(it);
        }
        lote.grupos.push(g);
        let mut r = roteiro_316();
        r.espera_inicial = 0.0;
        let (tx, rx) = std::sync::mpsc::channel();
        let ex = Execucao {
            roteiro: &r,
            lote: &lote,
            inicio: 0,
            velocidade: 0.0,
            controle: Arc::new(Controle::default()),
            eventos: tx,
        };
        let mut d = entrada::Simulado::new(1920, 1080);
        ex.rodar(&mut d);
        let log = d.registro.join(" | ");
        assert!(log.starts_with("clique (632,303) | digitar 290693 | tecla Enter"));
        assert!(log.contains("digitar 271055"));
        assert!(log.contains("digitar 7227"));
        assert!(log.contains("digitar A VISTA"));
        assert!(log.ends_with("tecla F9"));
        let fim = rx.try_iter().any(|e| matches!(e, Evento::Fim { concluidos: 1 }));
        assert!(fim);
    }
}
