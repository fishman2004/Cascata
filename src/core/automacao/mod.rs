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
pub mod sons;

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
    /// Ponto com coordenada (0, 0) ainda não foi capturado.
    pub fn capturado(&self) -> bool {
        self.x != 0 || self.y != 0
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
    /// Digita o texto tecla por tecla. Com `limpar`, apaga o que já está
    /// no campo antes (Home, Shift+End, Delete).
    Digitar {
        texto: String,
        #[serde(default)]
        limpar: bool,
    },
    /// Copia o texto e cola com Ctrl+V (como a macro da 399 fazia).
    Colar { texto: String },
    /// Aperta uma tecla ou atalho ("Enter", "F10", "Alt+O", "Backspace"...).
    Tecla { tecla: String, vezes: u32 },
    /// Só espera.
    Esperar,
    /// Se aparecer uma janela (aviso, erro) com esse título/texto em até
    /// `espera_max` segundos: aperta `tecla` para fechar e, com `pular`,
    /// desiste deste pedido e vai para o próximo.
    SeJanela {
        titulo: String,
        #[serde(default)]
        texto: String,
        espera_max: f32,
        tecla: String,
        #[serde(default = "verdadeiro")]
        pular: bool,
        /// Só vale se NÃO houver uma janela aberta com este título
        /// (ex.: "TELEMARKETING" = a tela do pedido não abriu). Vazio = ignora.
        #[serde(default)]
        sem_janela: String,
    },
    /// Garante que a janela cujo título contém `titulo` está na frente
    /// (clica na barra de título dela se outra janela tiver passado por cima).
    Focar {
        titulo: String,
        /// Se a janela não estiver aberta (ex.: o F10 não abriu o pedido),
        /// pausa e chama a pessoa em vez de digitar no lugar errado.
        #[serde(default)]
        exigir: bool,
    },
}

fn verdadeiro() -> bool {
    true
}

impl Acao {
    pub fn tipo(&self) -> &'static str {
        match self {
            Acao::Clicar { .. } => "Clicar",
            Acao::Digitar { .. } => "Digitar",
            Acao::Colar { .. } => "Colar",
            Acao::Tecla { .. } => "Tecla",
            Acao::Esperar => "Esperar",
            Acao::SeJanela { .. } => "Se janela",
            Acao::Focar { .. } => "Focar janela",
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
    /// Roda quando um grupo é pulado (ex.: F5 para limpar a tela).
    AoPular,
}

pub const BLOCOS: [Bloco; 5] = [Bloco::Abertura, Bloco::Grupo, Bloco::Item, Bloco::Fechamento, Bloco::AoPular];

/// Vigia de telas: pausa a digitação quando aparece uma tela que trava o
/// WinThor (ex.: "Bloqueios do Pedido de venda") ou quando uma janela
/// desconhecida fica parada na frente. A pessoa resolve e aperta F5 (segue
/// para o próximo) ou Pause (continua de onde parou).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Vigia {
    pub ativo: bool,
    /// Telas que sempre pausam (título contém).
    pub titulos: Vec<String>,
    /// Janelas normais do sistema, que nunca pausam (título contém).
    pub conhecidas: Vec<String>,
    /// Pausa se uma janela desconhecida ficar na frente por tantos passos seguidos (0 = não vigia).
    pub passos_desconhecida: u32,
    /// Telas que o Cascata fecha sozinho, sem pausar: (título contém, tecla).
    pub fechar: Vec<(String, String)>,
}

/// Tela de impressão que o WinThor abre se o "imprimir pedido?" for confirmado.
pub const TELA_IMPRESSAO: (&str, &str) = ("Emitir Pedido de Venda", "Alt+F");

/// Pergunta "Confirma a impressão?" depois de gravar o pedido: responde Não.
/// Formato "título | texto": vale para a "Confirmação" que fala de impressão —
/// ou, como o WinThor não deixa ler o texto, para a "Confirmação" que aparece
/// depois de gravar o pedido (antes do próximo pedido abrir).
pub const CONFIRMA_IMPRESSAO: (&str, &str) = ("Confirmação | impressão", "Seta direita, Enter");

/// Separa uma regra do vigia "título | texto" em (título, texto).
pub fn separar_regra(regra: &str) -> (String, String) {
    match regra.split_once('|') {
        Some((t, x)) => (t.trim().to_string(), x.trim().to_string()),
        None => (regra.trim().to_string(), String::new()),
    }
}

impl Vigia {
    pub fn padrao_316() -> Self {
        Vigia {
            ativo: true,
            titulos: vec!["Bloqueios do Pedido".into()],
            conhecidas: vec!["Digitar Pedido de Venda".into()],
            passos_desconhecida: 4,
            fechar: vec![
                (CONFIRMA_IMPRESSAO.0.into(), CONFIRMA_IMPRESSAO.1.into()),
                (TELA_IMPRESSAO.0.into(), TELA_IMPRESSAO.1.into()),
            ],
        }
    }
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
    #[serde(default)]
    pub ao_pular: Vec<Passo>,
    #[serde(default)]
    pub vigia: Vigia,
}

impl Roteiro {
    pub fn bloco(&self, b: Bloco) -> &Vec<Passo> {
        match b {
            Bloco::Abertura => &self.abertura,
            Bloco::Grupo => &self.grupo,
            Bloco::Item => &self.item,
            Bloco::Fechamento => &self.fechamento,
            Bloco::AoPular => &self.ao_pular,
        }
    }
    pub fn bloco_mut(&mut self, b: Bloco) -> &mut Vec<Passo> {
        match b {
            Bloco::Abertura => &mut self.abertura,
            Bloco::Grupo => &mut self.grupo,
            Bloco::Item => &mut self.item,
            Bloco::Fechamento => &mut self.fechamento,
            Bloco::AoPular => &mut self.ao_pular,
        }
    }
    pub fn ponto(&self, nome: &str) -> Option<&Ponto> {
        self.pontos.iter().find(|p| p.nome == nome)
    }

    /// Problemas que impedem rodar (ponto inexistente, tecla inválida...).
    pub fn problemas(&self) -> Vec<String> {
        let mut v = Vec::new();
        for b in BLOCOS {
            for (i, p) in self.bloco(b).iter().enumerate() {
                match &p.acao {
                    Acao::Clicar { ponto, .. } => match self.ponto(ponto) {
                        None => v.push(format!("{} · passo {}: o ponto \"{ponto}\" não existe", nome_bloco(b), i + 1)),
                        Some(pt) if !pt.capturado() => v.push(format!(
                            "Capture o ponto \"{ponto}\" ({}) — em \"Pontos da tela\"",
                            pt.descricao
                        )),
                        _ => {}
                    },
                    Acao::SeJanela {
                        titulo, texto, tecla, ..
                    } => {
                        if titulo.trim().is_empty() && texto.trim().is_empty() {
                            v.push(format!(
                                "{} · passo {}: diga o título ou o texto da janela",
                                nome_bloco(b),
                                i + 1
                            ));
                        }
                        if !tecla.trim().is_empty() && Atalho::sequencia(tecla).is_err() {
                            v.push(format!("{} · passo {}: tecla \"{tecla}\" inválida", nome_bloco(b), i + 1));
                        }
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
        Bloco::AoPular => "Ao pular",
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
    /// Uma ou mais teclas separadas por vírgula: "Seta direita, Enter".
    pub fn sequencia(texto: &str) -> Result<Vec<Atalho>, String> {
        let v = texto
            .split(',')
            .filter(|s| !s.trim().is_empty())
            .map(Atalho::ler)
            .collect::<Result<Vec<_>, _>>()?;
        if v.is_empty() {
            return Err("tecla vazia".into());
        }
        Ok(v)
    }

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

/// Nome legível de uma tecla (para o registro da simulação).
pub fn nome_tecla(a: &Atalho) -> String {
    let base = match a.tecla {
        0x0D => "Enter".to_string(),
        0x09 => "Tab".to_string(),
        0x1B => "Esc".to_string(),
        0x08 => "Backspace".to_string(),
        0x2E => "Delete".to_string(),
        0x24 => "Home".to_string(),
        0x23 => "End".to_string(),
        0x25 => "Seta esquerda".to_string(),
        0x26 => "Seta acima".to_string(),
        0x27 => "Seta direita".to_string(),
        0x28 => "Seta abaixo".to_string(),
        k @ 0x70..=0x87 => format!("F{}", k - 0x70 + 1),
        k => (k as u8 as char).to_string(),
    };
    format!(
        "{}{}{}{base}",
        if a.ctrl { "Ctrl+" } else { "" },
        if a.alt { "Alt+" } else { "" },
        if a.shift { "Shift+" } else { "" }
    )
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

/// Uma janela aberta na tela (título e os textos que deu para ler dela).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Janela {
    pub titulo: String,
    pub textos: Vec<String>,
    /// Identificador da janela (para saber se é a mesma de antes).
    pub id: usize,
}

/// Minúsculas, sem acento e sem espaços, para comparar "Atenção" com "atencao"
/// e "T E L E M A R K E T I N G" com "telemarketing".
pub fn normalizar(t: &str) -> String {
    t.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            outro => outro,
        })
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
}

impl Janela {
    /// O título contém `titulo` e algum texto (ou o título) contém `texto`.
    pub fn corresponde(&self, titulo: &str, texto: &str) -> bool {
        let t = normalizar(titulo);
        let x = normalizar(texto);
        let tit = normalizar(&self.titulo);
        let ok_titulo = t.is_empty() || tit.contains(&t);
        let ok_texto = x.is_empty() || tit.contains(&x) || self.textos.iter().any(|s| normalizar(s).contains(&x));
        ok_titulo && ok_texto
    }
    pub fn resumo(&self) -> String {
        let maior = self.textos.iter().filter(|t| t.len() > 3).max_by_key(|t| t.len());
        match maior {
            Some(t) => format!("{}: {}", self.titulo, t.lines().next().unwrap_or("").trim()),
            None => self.titulo.clone(),
        }
    }
}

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
    /// A janela que está na frente agora.
    fn janela_ativa(&self) -> Option<Janela> {
        None
    }
    /// F5 apertada pela pessoa (só é consultada com a digitação pausada pelo vigia).
    fn f5_apertado(&mut self) -> bool {
        false
    }
    /// Esquece teclas que já estavam apertadas (antes de esperar a pessoa).
    fn zerar_teclas(&mut self) {}
    /// Existe alguma janela aberta com esse título?
    fn existe_janela(&self, _titulo: &str) -> bool {
        false
    }
    /// Traz para a frente a janela com esse título. None = não achou;
    /// Some(false) = já estava na frente; Some(true) = trouxe.
    fn focar(&mut self, _titulo: &str) -> Option<bool> {
        None
    }
}

#[derive(Default)]
pub struct Controle {
    pub parar: AtomicBool,
    pub pausado: AtomicBool,
    /// Grupo (base 0) em andamento — para retomar depois.
    pub grupo_atual: AtomicUsize,
    /// Resposta da tela durante uma pausa do vigia: 1 = continuar daqui, 2 = próximo.
    pub resposta: std::sync::atomic::AtomicU8,
    /// Janela desconhecida vista na frente (id) e há quantos passos.
    vigia: std::sync::Mutex<(usize, u32, Option<Instant>)>,
    /// O pedido foi gravado e a pergunta "Confirma a impressão?" ainda não veio.
    /// O texto dessas perguntas não dá para ler (é desenhado na janela), então é
    /// este momento do processo que diz que a "Confirmação" é a da impressão.
    pub esperando_pergunta: AtomicBool,
}

pub const RESPOSTA_CONTINUAR: u8 = 1;
pub const RESPOSTA_PROXIMO: u8 = 2;

#[derive(Clone, Debug)]
pub enum Evento {
    Contagem(u32),
    Grupo {
        indice: usize,
        total: usize,
        titulo: String,
    },
    GrupoConcluido,
    GrupoPulado {
        indice: usize,
        titulo: String,
        motivo: String,
    },
    /// O vigia pausou: apareceu esta tela. Espera a pessoa (F5 = próximo, Pause = continuar).
    Bloqueio {
        janela: String,
    },
    /// Ainda esperando a pessoa (toca o alarme de novo).
    Lembrete,
    Passo(String),
    Pausado(bool),
    Fim {
        concluidos: usize,
        pulados: usize,
    },
    Parado {
        motivo: String,
        concluidos: usize,
        pulados: usize,
    },
}

pub struct Execucao<'a> {
    pub roteiro: &'a Roteiro,
    pub lote: &'a Lote,
    /// Começa deste grupo (base 0) — para retomar uma digitação interrompida.
    pub inicio: usize,
    /// Multiplica todas as esperas (1.0 = como no roteiro).
    pub velocidade: f32,
    /// Para depois de tantos grupos (None = todos). Bom para testar com 1 pedido.
    pub limite: Option<usize>,
    pub controle: Arc<Controle>,
    pub eventos: Sender<Evento>,
}

enum Interrupcao {
    Parar(String),
    /// A pessoa resolveu uma tela travada e mandou seguir para o próximo grupo.
    PularGrupo(String),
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
        self.vigiar_telas(d, false)?;
        Ok(())
    }

    /// Vigia: telas que travam. Entre passos sempre confere; durante as esperas,
    /// no máximo a cada 250 ms (para não pesar).
    fn vigiar_telas(&self, d: &mut dyn Dispositivo, sempre: bool) -> Result<(), Interrupcao> {
        let vg = &self.roteiro.vigia;
        if !vg.ativo || (vg.titulos.is_empty() && vg.fechar.is_empty()) {
            return Ok(());
        }
        let vez = {
            let mut st = self.controle.vigia.lock().unwrap();
            let agora = Instant::now();
            let ok = sempre
                || st
                    .2
                    .map(|t| agora.duration_since(t) >= Duration::from_millis(250))
                    .unwrap_or(true);
            if ok {
                st.2 = Some(agora);
            }
            ok
        };
        if vez {
            // 1) telas que ele mesmo fecha (ex.: a 317 de impressão)
            for (regra, tecla) in &vg.fechar {
                let (t, texto) = separar_regra(regra);
                if t.is_empty() && texto.is_empty() {
                    continue;
                }
                // "título | texto": só a janela da frente (ex.: a pergunta de
                // impressão), conferindo o texto; só título: qualquer janela aberta
                let depois_de_gravar = self.controle.esperando_pergunta.load(Ordering::SeqCst);
                let aberta = |d: &dyn Dispositivo| {
                    if texto.is_empty() {
                        d.existe_janela(&t)
                    } else {
                        d.janela_ativa()
                            .map(|j| j.corresponde(&t, &texto) || (depois_de_gravar && j.corresponde(&t, "")))
                            .unwrap_or(false)
                    }
                };
                if !aberta(&*d) {
                    continue;
                }
                let teclas = Atalho::sequencia(tecla).map_err(Interrupcao::Parar)?;
                let mut fechou = false;
                for _ in 0..3 {
                    if texto.is_empty() {
                        d.focar(&t);
                        std::thread::sleep(Duration::from_millis(300));
                    }
                    for a in &teclas {
                        d.tecla(a);
                        std::thread::sleep(Duration::from_millis(250));
                    }
                    std::thread::sleep(Duration::from_millis(750));
                    if !aberta(&*d) {
                        fechou = true;
                        break;
                    }
                }
                if fechou {
                    if !texto.is_empty() {
                        self.controle.esperando_pergunta.store(false, Ordering::SeqCst);
                    }
                    let _ = self
                        .eventos
                        .send(Evento::Passo(format!("Tela \"{regra}\" apareceu — respondida com {tecla}")));
                } else {
                    self.esperar_pessoa(d, format!("a tela \"{t}\" não fechou com {tecla}"))?;
                }
            }
            // 2) telas que pausam e esperam a pessoa
            if let Some(t) = vg.titulos.iter().find(|t| !t.trim().is_empty() && d.existe_janela(t)) {
                self.esperar_pessoa(d, format!("apareceu a tela \"{t}\""))?;
            }
        }
        Ok(())
    }

    /// Vigia: conta há quantos passos a mesma janela desconhecida está na frente.
    fn vigiar_desconhecida(&self, d: &mut dyn Dispositivo) -> Result<(), Interrupcao> {
        let vg = &self.roteiro.vigia;
        if !vg.ativo || vg.passos_desconhecida == 0 {
            return Ok(());
        }
        let Some(j) = d.janela_ativa() else {
            let mut st = self.controle.vigia.lock().unwrap();
            st.0 = 0;
            st.1 = 0;
            return Ok(());
        };
        let conhecida = vg.conhecidas.iter().any(|c| !c.trim().is_empty() && j.corresponde(c, ""));
        let travou = {
            let mut st = self.controle.vigia.lock().unwrap();
            if conhecida {
                st.0 = 0;
                st.1 = 0;
                false
            } else {
                if st.0 == j.id {
                    st.1 += 1;
                } else {
                    st.0 = j.id;
                    st.1 = 1;
                }
                st.1 >= vg.passos_desconhecida
            }
        };
        if travou {
            {
                let mut st = self.controle.vigia.lock().unwrap();
                st.1 = 0;
            }
            let nome = if j.titulo.trim().is_empty() {
                "sem título".to_string()
            } else {
                j.titulo.clone()
            };
            self.esperar_pessoa(d, format!("a janela \"{nome}\" ficou parada na frente"))?;
        }
        Ok(())
    }

    /// Pausa e espera a pessoa: F5 = segue para o próximo grupo; Pause = continua daqui.
    fn esperar_pessoa(&self, d: &mut dyn Dispositivo, motivo: String) -> Result<(), Interrupcao> {
        let _ = self.eventos.send(Evento::Bloqueio { janela: motivo.clone() });
        self.controle.resposta.store(0, Ordering::SeqCst);
        d.zerar_teclas(); // ignora F5/Pause que já estavam apertadas antes da pausa
        let mut alarme = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(100));
            if d.emergencia() || self.controle.parar.load(Ordering::SeqCst) {
                return Err(Interrupcao::Parar(format!("parado enquanto esperava ({motivo})")));
            }
            let resp = self.controle.resposta.swap(0, Ordering::SeqCst);
            if d.f5_apertado() || resp == RESPOSTA_PROXIMO {
                let _ = self.eventos.send(Evento::Pausado(false));
                std::thread::sleep(Duration::from_millis(800));
                return Err(Interrupcao::PularGrupo(format!(
                    "pausou: {motivo} — você resolveu e mandou seguir (F5)"
                )));
            }
            if d.pause_apertado() || resp == RESPOSTA_CONTINUAR {
                let _ = self.eventos.send(Evento::Pausado(false));
                return Ok(());
            }
            if alarme.elapsed() >= Duration::from_secs(30) {
                let _ = self.eventos.send(Evento::Lembrete);
                alarme = Instant::now();
            }
            #[cfg(test)]
            if alarme.elapsed() >= Duration::from_secs(5) {
                return Err(Interrupcao::Parar("teste: ninguém respondeu".into()));
            }
        }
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

    /// Roda os passos. Devolve `Some(motivo)` se um passo "Se janela" mandou pular o grupo.
    fn rodar_bloco(&self, d: &mut dyn Dispositivo, passos: &[Passo], camadas: &[&Vars]) -> Result<Option<String>, Interrupcao> {
        let (w, h) = d.tela();
        for p in passos {
            self.checar(d)?;
            self.vigiar_telas(d, true)?;
            self.vigiar_desconhecida(d)?;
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
                Acao::Digitar { texto, limpar } => {
                    let t = expandir(texto, camadas);
                    if *limpar {
                        for k in ["Home", "Shift+End", "Delete"] {
                            if let Ok(a) = Atalho::ler(k) {
                                d.tecla(&a);
                                std::thread::sleep(Duration::from_millis(40));
                            }
                        }
                    }
                    d.digitar(&t);
                    format!("{}Digitar \"{t}\"", if *limpar { "Limpar e " } else { "" })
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
                Acao::SeJanela {
                    titulo,
                    texto,
                    espera_max,
                    tecla,
                    pular,
                    sem_janela,
                } => {
                    let limite = Instant::now() + Duration::from_secs_f32((espera_max * self.velocidade).max(0.0));
                    // esperando a mesma janela de uma regra "título | texto" do vigia
                    // (ex.: a pergunta de impressão): a partir daqui o vigia também a reconhece
                    let da_regra = self.roteiro.vigia.fechar.iter().any(|(r, _)| {
                        let (t, x) = separar_regra(r);
                        !x.is_empty() && normalizar(&t) == normalizar(titulo)
                    });
                    if da_regra {
                        self.controle.esperando_pergunta.store(true, Ordering::SeqCst);
                    }
                    let mut achou = None;
                    loop {
                        self.checar(d)?;
                        if let Some(j) = d.janela_ativa() {
                            if j.corresponde(titulo, texto) && (sem_janela.trim().is_empty() || !d.existe_janela(sem_janela)) {
                                achou = Some(j);
                                break;
                            }
                        }
                        if Instant::now() >= limite {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                    let rotulo = if texto.trim().is_empty() {
                        titulo.clone()
                    } else {
                        format!("{titulo} / {texto}")
                    };
                    match achou {
                        Some(j) => {
                            if da_regra {
                                self.controle.esperando_pergunta.store(false, Ordering::SeqCst);
                            }
                            if !tecla.trim().is_empty() {
                                let teclas = Atalho::sequencia(tecla).map_err(Interrupcao::Parar)?;
                                for (i, a) in teclas.iter().enumerate() {
                                    if i > 0 {
                                        std::thread::sleep(Duration::from_secs_f32((0.3 * self.velocidade).max(0.0)));
                                    }
                                    d.tecla(a);
                                }
                            }
                            let motivo = j.resumo();
                            let _ = self.eventos.send(Evento::Passo(format!(
                                "Apareceu a janela \"{}\" → {}{}",
                                j.titulo,
                                if tecla.trim().is_empty() {
                                    "nenhuma tecla"
                                } else {
                                    tecla.as_str()
                                },
                                if *pular { ", pulando este pedido" } else { "" }
                            )));
                            self.esperar(d, p.espera)?;
                            if *pular {
                                return Ok(Some(motivo));
                            }
                            continue;
                        }
                        None => format!("Janela \"{rotulo}\" não apareceu — segue"),
                    }
                }
                Acao::Focar { titulo, exigir } => {
                    if *exigir {
                        // dá até 4 s para a janela aparecer
                        let limite = Instant::now() + Duration::from_secs_f32((4.0 * self.velocidade).max(0.0));
                        while !d.existe_janela(titulo) && Instant::now() < limite {
                            self.checar(d)?;
                            std::thread::sleep(Duration::from_millis(150));
                        }
                        if !d.existe_janela(titulo) {
                            self.esperar_pessoa(
                                d,
                                format!("a tela do pedido (\"{titulo}\") não abriu, então o Cascata parou antes de digitar no lugar errado"),
                            )?;
                        }
                    }
                    match d.focar(titulo) {
                        Some(true) => format!("Janela \"{titulo}\" estava atrás — trazida para a frente"),
                        Some(false) => format!("Janela \"{titulo}\" já está na frente"),
                        None => format!("Janela \"{titulo}\" não encontrada — segue"),
                    }
                }
            };
            let _ = self.eventos.send(Evento::Passo(desc));
            self.esperar(d, p.espera)?;
        }
        Ok(None)
    }

    /// Roda o lote inteiro. Bloqueia — chame numa thread.
    pub fn rodar(&self, d: &mut dyn Dispositivo) {
        let mut concluidos = 0usize;
        let mut pulados = 0usize;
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
                // (um "Se janela" na abertura não tem grupo para pular: só fecha a janela)
            }
            let total = self.lote.grupos.len();
            for (gi, g) in self.lote.grupos.iter().enumerate().skip(self.inicio) {
                self.controle.grupo_atual.store(gi, Ordering::SeqCst);
                let _ = self.eventos.send(Evento::Grupo {
                    indice: gi,
                    total,
                    titulo: g.titulo.clone(),
                });
                let gv: [&Vars; 2] = [&g.vars, &self.lote.globais];
                // Some((motivo, rodar "ao pular")) = grupo pulado
                let resultado = (|| -> Result<Option<(String, bool)>, Interrupcao> {
                    if let Some(m) = self.rodar_bloco(d, &self.roteiro.grupo, &gv)? {
                        return Ok(Some((m, true)));
                    }
                    // o pedido deste cliente abriu: uma "Confirmação" daqui em diante já não é a da impressão
                    self.controle.esperando_pergunta.store(false, Ordering::SeqCst);
                    for it in &g.itens {
                        if let Some(m) = self.rodar_bloco(d, &self.roteiro.item, &[it, &g.vars, &self.lote.globais])? {
                            return Ok(Some((m, true)));
                        }
                    }
                    Ok(self.rodar_bloco(d, &self.roteiro.fechamento, &gv)?.map(|m| (m, true)))
                })();
                let pulo = match resultado {
                    Ok(p) => p,
                    // a pessoa já deixou o WinThor pronto (apertou F5): não roda o "ao pular"
                    Err(Interrupcao::PularGrupo(m)) => Some((m, false)),
                    Err(e) => return Err(e),
                };
                match pulo {
                    None => {
                        concluidos += 1;
                        let _ = self.eventos.send(Evento::GrupoConcluido);
                    }
                    Some((motivo, limpar)) => {
                        if limpar {
                            match self.rodar_bloco(d, &self.roteiro.ao_pular, &gv) {
                                Ok(_) | Err(Interrupcao::PularGrupo(_)) => {}
                                Err(e) => return Err(e),
                            }
                        }
                        pulados += 1;
                        let _ = self.eventos.send(Evento::GrupoPulado {
                            indice: gi,
                            titulo: g.titulo.clone(),
                            motivo,
                        });
                    }
                }
                if self.limite.map(|l| concluidos + pulados >= l).unwrap_or(false) {
                    break;
                }
            }
            Ok(())
        })();
        let _ = match r {
            Ok(()) => self.eventos.send(Evento::Fim { concluidos, pulados }),
            Err(Interrupcao::Parar(motivo)) | Err(Interrupcao::PularGrupo(motivo)) => self.eventos.send(Evento::Parado {
                motivo,
                concluidos,
                pulados,
            }),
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
/// Espera o "Confirma a impressão?" (o WinThor pode demorar para gravar) e
/// responde Não. Se não aparecer, segue — o vigia responde quando ela vier.
pub fn pergunta_impressao() -> Passo {
    // só o título: o texto da pergunta não dá para ler; nesta altura do
    // processo (logo depois de gravar) a "Confirmação" é a da impressão
    let (titulo, _) = separar_regra(CONFIRMA_IMPRESSAO.0);
    Passo {
        acao: Acao::SeJanela {
            titulo,
            texto: String::new(),
            espera_max: 45.0,
            tecla: CONFIRMA_IMPRESSAO.1.into(),
            pular: false,
            sem_janela: String::new(),
        },
        espera: 2.0,
        nota: "não imprimir o pedido".into(),
    }
}

fn tecla(t: &str) -> Acao {
    Acao::Tecla {
        tecla: t.into(),
        vezes: 1,
    }
}
fn digitar(t: &str) -> Acao {
    Acao::Digitar {
        texto: t.into(),
        limpar: false,
    }
}
fn digitar_limpo(t: &str) -> Acao {
    Acao::Digitar {
        texto: t.into(),
        limpar: true,
    }
}
fn colar(t: &str) -> Acao {
    Acao::Colar { texto: t.into() }
}

/// Versão do roteiro padrão da 316 (sobe quando o padrão muda; o app
/// atualiza o roteiro salvo e mantém os pontos já capturados).
pub const VERSAO_316: u32 = 8;

/// Título da janela do pedido na 316 (vem com as letras espaçadas).
const JANELA_PEDIDO: &str = "TELEMARKETING";

/// Rotina 316 — digitar pedido de bonificação (baseado na macro "Start_316").
///
/// v3: limpa o campo antes de digitar o cliente; depois do F10, se aparecer
/// um aviso "Atenção" e a tela do pedido não abrir (ex.: duplicata vencida há
/// mais de 45 dias), fecha o aviso, limpa a tela e pula o cliente; e garante
/// que a janela do pedido está na frente antes de digitar.
pub fn roteiro_316() -> Roteiro {
    let focar = |nota: &str| {
        pn(
            Acao::Focar {
                titulo: JANELA_PEDIDO.into(),
                exigir: true,
            },
            0.3,
            nota,
        )
    };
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
            p(digitar_limpo("{cliente}"), 1.0),
            p(tecla("Enter"), 2.0),
            pn(clicar("telemarketing"), 3.0, "telemarketing"),
            pn(tecla("F10"), 0.0, "inicia o pedido"),
            pn(
                Acao::SeJanela {
                    titulo: "Atenção".into(),
                    texto: String::new(),
                    espera_max: 7.0,
                    tecla: "Enter".into(),
                    pular: true,
                    sem_janela: JANELA_PEDIDO.into(),
                },
                0.0,
                "cliente bloqueado (ex.: duplicata 45 dias): o pedido não abre",
            ),
            focar("a janela do pedido tem que estar na frente"),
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
            focar(""),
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
            focar(""),
            p(Acao::Esperar, 3.0),
            pn(tecla("F2"), 5.0, "gravar"),
            p(tecla("Enter"), 2.0),
            p(tecla("Enter"), 4.0),
            p(tecla("Alt+O"), 3.0),
            pn(clicar("limite_credito"), 2.0, "aviso de limite de crédito"),
            pergunta_impressao(),
            pn(tecla("F9"), 2.0, "novo pedido"),
        ],
        ao_pular: vec![pn(tecla("F5"), 2.0, "limpa a tela para o próximo cliente")],
        vigia: Vigia::padrao_316(),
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
        ao_pular: vec![],
        vigia: Vigia::default(),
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
            limite: None,
            controle: Arc::new(Controle::default()),
            eventos: tx,
        };
        let mut d = entrada::Simulado::new(1920, 1080);
        ex.rodar(&mut d);
        let log = d.registro.join(" | ");
        assert!(
            log.starts_with("clique (632,303) | tecla Home | tecla Shift+End | tecla Delete | digitar 290693 | tecla Enter | clique (1089,614) | tecla F10 | focar TELEMARKETING"),
            "{log}"
        );
        assert!(log.contains("digitar 271055"));
        assert!(log.contains("digitar 7227"));
        assert!(log.contains("digitar A VISTA"));
        assert!(log.ends_with("tecla F9"));
        let fim = rx.try_iter().any(|e| {
            matches!(
                e,
                Evento::Fim {
                    concluidos: 1,
                    pulados: 0
                }
            )
        });
        assert!(fim);
    }

    /// Cliente bloqueado: aparece o aviso "Atenção", o Cascata dá Enter,
    /// limpa a tela (F5) e segue para o próximo cliente.
    #[test]
    fn pula_cliente_bloqueado() {
        let mut lote = Lote::default();
        for cli in ["111", "222", "333"] {
            let mut g = Grupo {
                titulo: cli.into(),
                ..Default::default()
            };
            g.vars.insert("cliente".into(), cli.into());
            let mut it = Vars::new();
            it.insert("produto".into(), "7227".into());
            g.itens.push(it);
            lote.grupos.push(g);
        }
        let mut r = roteiro_316();
        r.espera_inicial = 0.0;
        let (tx, rx) = std::sync::mpsc::channel();
        let ex = Execucao {
            roteiro: &r,
            lote: &lote,
            inicio: 0,
            velocidade: 0.0,
            limite: None,
            controle: Arc::new(Controle::default()),
            eventos: tx,
        };
        let mut d = entrada::Simulado::new(1920, 1080);
        // todo pedido abre com um aviso "Atenção" comum (não pode pular por causa dele)
        d.aviso_no_pedido(Janela {
            titulo: "Atenção".into(),
            textos: vec!["Cliente possui pedidos em aberto".into()],
            id: 0,
        });
        // o 222 não abre o pedido: aparece o aviso da duplicata
        d.bloquear(
            "222",
            Janela {
                titulo: "Atenção".into(),
                textos: vec!["OK".into(), "Venda para este cliente não pode ser realizada.".into()],
                id: 0,
            },
        );
        ex.rodar(&mut d);
        let eventos: Vec<Evento> = rx.try_iter().collect();
        let pulados: Vec<&Evento> = eventos.iter().filter(|e| matches!(e, Evento::GrupoPulado { .. })).collect();
        assert_eq!(pulados.len(), 1);
        if let Evento::GrupoPulado { titulo, motivo, .. } = pulados[0] {
            assert_eq!(titulo, "222");
            assert!(motivo.contains("não pode ser realizada"), "{motivo}");
        }
        assert!(eventos.iter().any(|e| matches!(
            e,
            Evento::Fim {
                concluidos: 2,
                pulados: 1
            }
        )));
        // depois do 222 vem Enter (fecha o aviso) e F5 (limpa), e o 333 é digitado normalmente
        let log = d.registro.join(" | ");
        let i222 = log.find("digitar 222").unwrap();
        let resto = &log[i222..];
        assert!(resto.contains("janela fechada | tecla F5"), "{resto}");
        assert!(resto.contains("digitar 333"));
        assert_eq!(log.matches("tecla F2").count(), 2);
    }

    /// Roteiro salvo por uma versão antiga (sem "limpar" e sem "ao_pular") ainda abre.
    #[test]
    fn le_roteiro_antigo() {
        let antigo = r#"{"nome":"x","pontos":[],"espera_inicial":10.0,"abertura":[],
            "grupo":[{"acao":{"Digitar":{"texto":"{cliente}"}},"espera":1.0}],"item":[],"fechamento":[]}"#;
        let r: Roteiro = serde_json::from_str(antigo).unwrap();
        assert_eq!(
            r.grupo[0].acao,
            Acao::Digitar {
                texto: "{cliente}".into(),
                limpar: false
            }
        );
        assert!(r.ao_pular.is_empty());
        let volta: Roteiro = serde_json::from_str(&serde_json::to_string(&roteiro_316()).unwrap()).unwrap();
        assert_eq!(volta, roteiro_316());
    }

    #[test]
    fn janela_corresponde() {
        let j = Janela {
            titulo: "Atenção".into(),
            textos: vec!["O cliente possui duplicata(s) vencida(s)".into()],
            id: 0,
        };
        assert!(j.corresponde("atencao", ""));
        let pedido = Janela {
            titulo: "316 - Digitar Pedido de Venda - T E L E M A R K E T I N G".into(),
            textos: vec![],
            id: 0,
        };
        assert!(pedido.corresponde("TELEMARKETING", ""));
        assert!(pedido.corresponde("digitar pedido", ""));
        assert!(j.corresponde("Atenção", "duplicata"));
        assert!(!j.corresponde("Confirmação", ""));
        assert!(!j.corresponde("Atenção", "limite de crédito"));
    }

    /// Tela de bloqueio de crédito ao gravar: o vigia pausa, a pessoa resolve e
    /// aperta F5, e o Cascata segue para o próximo cliente sem mandar o F5 dele.
    #[test]
    fn vigia_pausa_e_segue_com_f5() {
        let mut lote = Lote::default();
        for cli in ["111", "222", "333"] {
            let mut g = Grupo {
                titulo: cli.into(),
                ..Default::default()
            };
            g.vars.insert("cliente".into(), cli.into());
            let mut it = Vars::new();
            it.insert("produto".into(), "7227".into());
            g.itens.push(it);
            lote.grupos.push(g);
        }
        let mut r = roteiro_316();
        r.espera_inicial = 0.0;
        let (tx, rx) = std::sync::mpsc::channel();
        let ex = Execucao {
            roteiro: &r,
            lote: &lote,
            inicio: 0,
            velocidade: 0.0,
            limite: None,
            controle: Arc::new(Controle::default()),
            eventos: tx,
        };
        let mut d = entrada::Simulado::new(1920, 1080);
        d.travar_ao_gravar("222", "Bloqueios do Pedido de venda.");
        d.pessoa_aperta_f5 = true;
        ex.rodar(&mut d);
        let eventos: Vec<Evento> = rx.try_iter().collect();
        assert!(eventos
            .iter()
            .any(|e| matches!(e, Evento::Bloqueio { janela } if janela.contains("Bloqueios do Pedido"))));
        assert!(
            eventos.iter().any(|e| matches!(
                e,
                Evento::Fim {
                    concluidos: 2,
                    pulados: 1
                }
            )),
            "{eventos:?}"
        );
        let log = d.registro.join(" | ");
        let depois = &log[log.find("pessoa resolveu").unwrap()..];
        // o próximo passo é o cliente 333, sem o F5 do "ao pular"
        assert!(
            depois.starts_with("pessoa resolveu e apertou F5 | clique (632,303)"),
            "{depois}"
        );
        assert!(depois.contains("digitar 333"));
    }

    /// Se a tela de impressão (317) abrir, o Cascata fecha com Alt+F e segue sem pausar.
    #[test]
    fn fecha_tela_de_impressao_sozinho() {
        let mut lote = Lote::default();
        for cli in ["111", "222"] {
            let mut g = Grupo {
                titulo: cli.into(),
                ..Default::default()
            };
            g.vars.insert("cliente".into(), cli.into());
            g.itens.push(Vars::new());
            lote.grupos.push(g);
        }
        let mut r = roteiro_316();
        r.espera_inicial = 0.0;
        let (tx, rx) = std::sync::mpsc::channel();
        let ex = Execucao {
            roteiro: &r,
            lote: &lote,
            inicio: 0,
            velocidade: 0.0,
            limite: None,
            controle: Arc::new(Controle::default()),
            eventos: tx,
        };
        let mut d = entrada::Simulado::new(1920, 1080);
        d.travar_ao_gravar("111", "317 - Emitir Pedido de Venda");
        ex.rodar(&mut d);
        let eventos: Vec<Evento> = rx.try_iter().collect();
        assert!(
            !eventos.iter().any(|e| matches!(e, Evento::Bloqueio { .. })),
            "não pode pausar"
        );
        assert!(
            eventos.iter().any(|e| matches!(
                e,
                Evento::Fim {
                    concluidos: 2,
                    pulados: 0
                }
            )),
            "{eventos:?}"
        );
        assert!(d.registro.iter().any(|l| l == "tecla Alt+F"));
    }

    /// O F10 não abriu o pedido (sem aviso nenhum): o Cascata não digita na
    /// tela de selecionar cliente — pausa e espera a pessoa.
    #[test]
    fn pausa_se_o_pedido_nao_abrir() {
        let mut lote = Lote::default();
        for cli in ["111", "222", "333"] {
            let mut g = Grupo {
                titulo: cli.into(),
                ..Default::default()
            };
            g.vars.insert("cliente".into(), cli.into());
            g.vars.insert("rca".into(), "60".into());
            g.itens.push(Vars::new());
            lote.grupos.push(g);
        }
        lote.globais.insert("tv".into(), "1".into());
        let mut r = roteiro_316();
        r.espera_inicial = 0.0;
        let (tx, rx) = std::sync::mpsc::channel();
        let ex = Execucao {
            roteiro: &r,
            lote: &lote,
            inicio: 0,
            velocidade: 0.0,
            limite: None,
            controle: Arc::new(Controle::default()),
            eventos: tx,
        };
        let mut d = entrada::Simulado::new(1920, 1080);
        d.f10_falha("222");
        d.pessoa_aperta_f5 = true;
        ex.rodar(&mut d);
        let eventos: Vec<Evento> = rx.try_iter().collect();
        assert!(eventos
            .iter()
            .any(|e| matches!(e, Evento::Bloqueio { janela } if janela.contains("não abriu"))));
        assert!(
            eventos.iter().any(|e| matches!(
                e,
                Evento::Fim {
                    concluidos: 2,
                    pulados: 1
                }
            )),
            "{eventos:?}"
        );
        // depois do F10 do 222 não pode ter digitado o tipo de venda nem o RCA
        let log = d.registro.join(" | ");
        let i = log.find("digitar 222").unwrap();
        let j = log.find("pessoa resolveu").unwrap();
        assert!(
            !log[i..j].contains("digitar 1 ") && !log[i..j].contains("digitar 60"),
            "{}",
            &log[i..j]
        );
    }

    fn lote_simples(clientes: &[&str]) -> Lote {
        let mut lote = Lote::default();
        for cli in clientes {
            let mut g = Grupo {
                titulo: cli.to_string(),
                ..Default::default()
            };
            g.vars.insert("cliente".into(), cli.to_string());
            g.vars.insert("rca".into(), "60".into());
            g.itens.push(Vars::new());
            lote.grupos.push(g);
        }
        lote.globais.insert("tv".into(), "1".into());
        lote
    }

    /// "Confirma a impressão?" — na hora certa ou atrasada (o WinThor demorou
    /// para gravar): sempre responde Não e segue, sem pausar.
    #[test]
    fn nunca_imprime_o_pedido() {
        for atraso in [4, 5, 6, 7, 9] {
            let lote = lote_simples(&["111", "222", "333"]);
            let mut r = roteiro_316();
            r.espera_inicial = 0.0;
            let (tx, rx) = std::sync::mpsc::channel();
            let ex = Execucao {
                roteiro: &r,
                lote: &lote,
                inicio: 0,
                velocidade: 0.0,
                limite: None,
                controle: Arc::new(Controle::default()),
                eventos: tx,
            };
            let mut d = entrada::Simulado::new(1920, 1080);
            d.confirmacao_impressao(atraso);
            ex.rodar(&mut d);
            let eventos: Vec<Evento> = rx.try_iter().collect();
            assert_eq!(d.impressos, 0, "atraso {atraso}: imprimiu");
            // com atraso grande, a pergunta do último pedido só aparece depois do fim da lista
            let respondidas = d.registro.iter().filter(|l| *l == "não imprimiu").count();
            assert!(
                respondidas == 3 || (atraso >= 5 && respondidas == 2),
                "atraso {atraso}: {respondidas}"
            );
            assert!(
                !eventos.iter().any(|e| matches!(e, Evento::Bloqueio { .. })),
                "atraso {atraso}: {eventos:?}"
            );
            assert!(
                eventos.iter().any(|e| matches!(e, Evento::Fim { concluidos: 3, .. })),
                "atraso {atraso}: {eventos:?}"
            );
        }
    }

    /// Uma "Confirmação" que aparece ao gravar (antes da impressão) é
    /// respondida pelo próprio roteiro (Enter = Sim), nunca com Não pelo vigia.
    #[test]
    fn nao_responde_nao_na_hora_de_gravar() {
        let lote = lote_simples(&["111", "222", "333"]);
        let mut r = roteiro_316();
        r.espera_inicial = 0.0;
        let (tx, rx) = std::sync::mpsc::channel();
        let ex = Execucao {
            roteiro: &r,
            lote: &lote,
            inicio: 0,
            velocidade: 0.0,
            limite: None,
            controle: Arc::new(Controle::default()),
            eventos: tx,
        };
        let mut d = entrada::Simulado::new(1920, 1080);
        d.pergunta_ao_gravar = true;
        d.confirmacao_impressao(4);
        ex.rodar(&mut d);
        let eventos: Vec<Evento> = rx.try_iter().collect();
        assert_eq!(d.registro.iter().filter(|l| *l == "gravou").count(), 3, "{:?}", d.registro);
        assert!(!d.registro.iter().any(|l| l == "NÃO GRAVOU"));
        assert_eq!(d.impressos, 0);
        // a do último pedido pode chegar depois do fim da lista
        assert!(d.registro.iter().filter(|l| *l == "não imprimiu").count() >= 2);
        assert!(
            eventos.iter().any(|e| matches!(e, Evento::Fim { concluidos: 3, .. })),
            "{eventos:?}"
        );
    }

    #[test]
    fn sequencia_de_teclas() {
        let v = Atalho::sequencia("Seta direita, Enter").unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].tecla, 0x27);
        assert_eq!(v[1].tecla, 0x0D);
        assert!(Atalho::sequencia(" , ").is_err());
        assert_eq!(
            separar_regra("Confirmação | impressão"),
            ("Confirmação".to_string(), "impressão".to_string())
        );
    }

    #[test]
    fn limite_de_pedidos() {
        let mut lote = Lote::default();
        for cli in ["1", "2", "3"] {
            let mut g = Grupo::default();
            g.vars.insert("cliente".into(), cli.into());
            lote.grupos.push(g);
        }
        let mut r = roteiro_316();
        r.espera_inicial = 0.0;
        let (tx, rx) = std::sync::mpsc::channel();
        let ex = Execucao {
            roteiro: &r,
            lote: &lote,
            inicio: 1,
            velocidade: 0.0,
            limite: Some(1),
            controle: Arc::new(Controle::default()),
            eventos: tx,
        };
        let mut d = entrada::Simulado::new(1920, 1080);
        ex.rodar(&mut d);
        assert!(rx.try_iter().any(|e| matches!(
            e,
            Evento::Fim {
                concluidos: 1,
                pulados: 0
            }
        )));
        let log = d.registro.join(" | ");
        assert!(log.contains("digitar 2") && !log.contains("digitar 3") && !log.contains("digitar 1 "));
    }
}
