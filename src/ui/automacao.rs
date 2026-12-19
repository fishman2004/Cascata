//! Tela da digitação automática (WinThor 316 e 399).

use super::etapas::escolher_arquivo;
use super::widgets::{self, cartao, titulo_secao};
use super::CascataApp;
use crate::core::automacao::{self as au, entrada, fontes, Acao, Bloco, Controle, Evento, Janela, Lote, Passo, Roteiro};
use crate::core::milhar;
use egui::{vec2, Align, Color32, Layout, RichText, Ui};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::Receiver;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum Rotina {
    #[default]
    R316,
    R399,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum Fonte316 {
    #[default]
    Plano,
    Planilha,
}

/// O que fica salvo: roteiros, pontos e preferências.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ConfigAuto {
    pub r316: Roteiro,
    pub r399: Roteiro,
    pub tv: String,
    pub plano_pag: String,
    pub rca_fixo_ativo: bool,
    pub rca_fixo: String,
    pub velocidade: f32,
    pub fonte_316: Fonte316,
    /// Versão do roteiro padrão da 316 que está salvo (0 = configuração antiga).
    #[serde(default)]
    pub versao_316: u32,
    /// Bipe a cada pedido digitado e alarme quando algo dá errado.
    #[serde(default = "sim")]
    pub sons: bool,
}

fn sim() -> bool {
    true
}

impl ConfigAuto {
    /// Atualiza um roteiro salvo antigo para o padrão novo, mantendo os pontos
    /// já capturados. Devolve true se atualizou.
    pub fn migrar(&mut self) -> bool {
        if self.versao_316 >= au::VERSAO_316 {
            return false;
        }
        if self.versao_316 == 3 {
            // da 1.3.x para cá só entrou o vigia de telas: mantém o roteiro como está
            self.r316.vigia = au::Vigia::padrao_316();
            self.versao_316 = 5; // o vigia padrão já fecha a 317
        }
        if self.versao_316 == 4 {
            // 1.4.0 → 1.4.1: o vigia passa a fechar sozinho a tela de impressão (317)
            let (t, k) = au::TELA_IMPRESSAO;
            if !self.r316.vigia.fechar.iter().any(|(x, _)| x == t) {
                self.r316.vigia.fechar.push((t.into(), k.into()));
            }
            self.versao_316 = 5;
        }
        if self.versao_316 == 5 {
            // 1.4.2: se a tela do pedido não abrir, pausa em vez de digitar no lugar errado
            for b in au::BLOCOS {
                for p in self.r316.bloco_mut(b) {
                    if let Acao::Focar { titulo, exigir } = &mut p.acao {
                        if au::normalizar(titulo).contains("telemarketing") {
                            *exigir = true;
                        }
                    }
                }
            }
            self.versao_316 = 6;
        }
        if self.versao_316 == 6 {
            // 1.4.4: a pergunta "Confirma a impressão?" é esperada e respondida Não,
            // mesmo quando o WinThor demora para gravar
            let (t, k) = au::CONFIRMA_IMPRESSAO;
            if !self.r316.vigia.fechar.iter().any(|(x, _)| x == t) {
                self.r316.vigia.fechar.insert(0, (t.into(), k.into()));
            }
            let f = &mut self.r316.fechamento;
            let eh = |p: &au::Passo, nome: &str| matches!(&p.acao, Acao::Tecla { tecla, vezes: 1 } if au::normalizar(tecla) == au::normalizar(nome));
            if let Some(i) = (0..f.len().saturating_sub(1)).find(|&i| eh(&f[i], "Seta direita") && eh(&f[i + 1], "Enter")) {
                f.splice(i..i + 2, [au::pergunta_impressao()]);
                // o tempo fixo antes da pergunta já não é necessário: o passo espera por ela
                if i > 0 && f[i - 1].espera == 16.0 {
                    f[i - 1].espera = 2.0;
                }
            }
            self.versao_316 = 7;
        }
        if self.versao_316 == 7 {
            // 1.4.5: o texto da pergunta não é legível no WinThor — o passo espera só pelo título
            for p in self.r316.fechamento.iter_mut() {
                if let Acao::SeJanela { titulo, texto, .. } = &mut p.acao {
                    if au::normalizar(titulo) == "confirmacao" && au::normalizar(texto) == "impressao" {
                        texto.clear();
                    }
                }
            }
            self.versao_316 = au::VERSAO_316;
            return true;
        }
        let antigo = self.r316.clone();
        let mut novo = au::roteiro_316();
        for pt in novo.pontos.iter_mut() {
            if let Some(a) = antigo.pontos.iter().find(|x| x.nome == pt.nome) {
                *pt = a.clone();
            }
        }
        novo.espera_inicial = antigo.espera_inicial;
        self.r316 = novo;
        self.versao_316 = au::VERSAO_316;
        true
    }
}

impl Default for ConfigAuto {
    fn default() -> Self {
        Self {
            r316: au::roteiro_316(),
            r399: au::roteiro_399(),
            tv: "1".into(),
            plano_pag: "A VISTA PEDIDO RECKIT".into(),
            rca_fixo_ativo: false,
            rca_fixo: "60".into(),
            velocidade: 1.0,
            fonte_316: Fonte316::Plano,
            versao_316: au::VERSAO_316,
            sons: true,
        }
    }
}

pub struct Rodando {
    pub rotina: Rotina,
    rx: Receiver<Evento>,
    controle: Arc<Controle>,
    pub inicio: usize,
    pub total: usize,
    pub atual: Option<(usize, String)>,
    pub concluidos: usize,
    pub pulados: Vec<(usize, String, String)>,
    /// O vigia pausou por causa desta tela (esperando a pessoa).
    pub bloqueio: Option<String>,
    pub contagem: u32,
    pub pausado: bool,
    pub passos: Vec<String>,
}

impl Rodando {
    /// Estado de exemplo para prints (`--previa-pausa`): pausado no 7º de 460.
    #[doc(hidden)]
    pub fn previa() -> Self {
        let (_tx, rx) = std::sync::mpsc::channel();
        Rodando {
            rotina: Rotina::R316,
            rx,
            controle: Arc::new(Controle::default()),
            inicio: 0,
            total: 460,
            atual: Some((6, "294375 · CLIENTE DE EXEMPLO".into())),
            concluidos: 5,
            pulados: vec![(2, "111".into(), "aviso de 45 dias".into())],
            bloqueio: Some(
                "a tela do pedido (\"TELEMARKETING\") não abriu, então o Cascata parou antes de digitar no lugar errado".into(),
            ),
            contagem: 0,
            pausado: false,
            passos: vec!["Digitar \"294375\"".into(), "Enter".into(), "F10".into()],
        }
    }
}

#[derive(Default)]
pub struct EstadoAuto {
    pub rotina: Rotina,
    /// Digitador escolhido (None = todos os pedidos do plano).
    pub lista: Option<usize>,
    pub planilha_316: Option<(PathBuf, Lote)>,
    pub planilha_399: Option<(PathBuf, Lote)>,
    pub mes: String,
    pub ano: String,
    /// Começar do grupo nº (base 1).
    pub inicio_316: usize,
    pub inicio_399: usize,
    /// (rotina, índice do ponto, instante do início da contagem)
    pub captura: Option<(Rotina, usize, f64)>,
    pub rodando: Option<Rodando>,
    pub simulacao: Vec<String>,
    pub resultado: Option<(bool, String)>,
    pub erro: Option<String>,
    /// Parar depois de N pedidos (0 = todos).
    pub limite_316: usize,
    pub limite_399: usize,
    /// Da última execução: pedidos pulados (nº, título, motivo) e os passos.
    pub ultimos_pulados: Vec<(usize, String, String)>,
    pub ultimos_passos: Vec<String>,
    /// Captura de janela: (rotina, bloco, passo, instante).
    pub captura_janela: Option<(Rotina, Bloco, usize, f64)>,
    pub janela_lida: Option<Janela>,
    /// Captura de janela para o vigia: (rotina, instante).
    pub captura_vigia: Option<(Rotina, f64)>,
    pub novo_vigia: String,
    pub nova_conhecida: String,
    pub nova_tecla_fechar: String,
}

const SEGUNDOS_CAPTURA: f64 = 5.0;

fn vars_disponiveis(r: Rotina) -> &'static str {
    match r {
        Rotina::R316 => "{cliente} {rca} {tv} {plano} {produto} {qtd} {preco} {pedido} {cliente_nome} {vendedor} {produto_nome}",
        Rotina::R399 => "{mes} {ano} {fornecedor} {fornecedor_nome} {rca} {rca_nome} {venda} {positivacao}",
    }
}

fn duracao(seg: f32) -> String {
    let s = seg.round() as i64;
    if s >= 3600 {
        format!("{} h {:02} min", s / 3600, (s % 3600) / 60)
    } else if s >= 60 {
        format!("{} min", (s + 30) / 60)
    } else {
        format!("{s} s")
    }
}

impl CascataApp {
    fn roteiro(&self, r: Rotina) -> &Roteiro {
        match r {
            Rotina::R316 => &self.cfg.auto.r316,
            Rotina::R399 => &self.cfg.auto.r399,
        }
    }
    fn roteiro_mut(&mut self, r: Rotina) -> &mut Roteiro {
        match r {
            Rotina::R316 => &mut self.cfg.auto.r316,
            Rotina::R399 => &mut self.cfg.auto.r399,
        }
    }

    /// Monta o lote da rotina com as escolhas atuais.
    fn lote(&self, r: Rotina) -> Option<Lote> {
        let a = &self.cfg.auto;
        match r {
            Rotina::R316 => {
                let mut lote = match a.fonte_316 {
                    Fonte316::Plano => {
                        if self.calculo.plano.pedidos.is_empty() {
                            return None;
                        }
                        let fixo = if a.rca_fixo_ativo { Some(a.rca_fixo.trim()) } else { None };
                        fontes::do_plano(
                            &self.calculo.plano,
                            &self.calculo.listas,
                            &self.cfg.itens,
                            self.auto.lista,
                            fixo,
                        )
                    }
                    Fonte316::Planilha => self.auto.planilha_316.as_ref()?.1.clone(),
                };
                lote.globais.insert("tv".into(), a.tv.trim().to_string());
                lote.globais.insert("plano".into(), a.plano_pag.trim().to_string());
                if a.fonte_316 == Fonte316::Planilha && a.rca_fixo_ativo {
                    for g in &mut lote.grupos {
                        g.vars.insert("rca".into(), a.rca_fixo.trim().to_string());
                    }
                }
                Some(lote)
            }
            Rotina::R399 => {
                let mut lote = self.auto.planilha_399.as_ref()?.1.clone();
                if !self.auto.mes.trim().is_empty() {
                    lote.globais.insert("mes".into(), self.auto.mes.trim().to_uppercase());
                }
                if !self.auto.ano.trim().is_empty() {
                    lote.globais.insert("ano".into(), self.auto.ano.trim().to_string());
                }
                Some(lote)
            }
        }
    }

    /// Chamado todo quadro: eventos da execução e contagem de captura.
    pub(super) fn processar_automacao(&mut self, ctx: &egui::Context) {
        // captura de ponto
        if let Some((r, i, t0)) = self.auto.captura {
            let agora = ctx.input(|x| x.time);
            if agora - t0 >= SEGUNDOS_CAPTURA {
                self.auto.captura = None;
                match entrada::posicao_mouse() {
                    Some((x, y)) => {
                        let (w, h) = entrada::tela_atual();
                        if let Some(pt) = self.roteiro_mut(r).pontos.get_mut(i) {
                            pt.x = x;
                            pt.y = y;
                            pt.ref_largura = w;
                            pt.ref_altura = h;
                            let nome = pt.nome.clone();
                            self.notificar(format!("Ponto \"{nome}\" capturado em ({x}, {y})"));
                        }
                    }
                    None => self.notificar("A captura do mouse só funciona no Windows"),
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }

        // captura de janela (para o passo "Se janela")
        if let Some((r, b, i, t0)) = self.auto.captura_janela {
            let agora = ctx.input(|x| x.time);
            if agora - t0 >= SEGUNDOS_CAPTURA {
                self.auto.captura_janela = None;
                match entrada::janela_em_foco() {
                    Some(j) => {
                        if let Some(Passo {
                            acao: Acao::SeJanela { titulo, .. },
                            ..
                        }) = self.roteiro_mut(r).bloco_mut(b).get_mut(i)
                        {
                            *titulo = j.titulo.clone();
                        }
                        self.notificar(format!("Janela capturada: \"{}\"", j.titulo));
                        self.auto.janela_lida = Some(j);
                    }
                    None => self.notificar("A captura de janela só funciona no Windows"),
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }

        // captura de janela para o vigia
        if let Some((r, t0)) = self.auto.captura_vigia {
            let agora = ctx.input(|x| x.time);
            if agora - t0 >= SEGUNDOS_CAPTURA {
                self.auto.captura_vigia = None;
                match entrada::janela_em_foco() {
                    Some(j) if !j.titulo.trim().is_empty() => {
                        let t = j.titulo.trim().trim_end_matches('.').to_string();
                        // tira o "317 - " do começo: fica só o nome da tela
                        let t = match t.split_once(" - ") {
                            Some((n, resto)) if n.chars().all(|c| c.is_ascii_digit()) => resto.trim().to_string(),
                            _ => t,
                        };
                        let _ = r;
                        self.auto.novo_vigia = t.clone();
                        self.notificar(format!("Tela \"{t}\" capturada — escolha: pausar ou fechar sozinho"));
                    }
                    Some(_) => self.notificar("Essa janela não tem título — digite um pedaço do nome dela"),
                    None => self.notificar("A captura de janela só funciona no Windows"),
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }

        // execução
        let Some(run) = &mut self.auto.rodando else { return };
        let mut fim: Option<(bool, String)> = None;
        for ev in run.rx.try_iter() {
            match ev {
                Evento::Contagem(s) => run.contagem = s,
                Evento::Grupo { indice, total, titulo } => {
                    run.atual = Some((indice, titulo));
                    run.total = total;
                }
                Evento::GrupoConcluido => run.concluidos += 1,
                Evento::GrupoPulado { indice, titulo, motivo } => {
                    run.bloqueio = None;
                    run.pulados.push((indice + 1, titulo, motivo))
                }
                Evento::Bloqueio { janela } => run.bloqueio = Some(janela),
                Evento::Lembrete => {}
                Evento::Passo(t) => {
                    run.passos.push(t);
                    if run.passos.len() > 200 {
                        run.passos.drain(0..50);
                    }
                }
                Evento::Pausado(p) => {
                    run.pausado = p;
                    if !p {
                        run.bloqueio = None;
                    }
                }
                Evento::Fim { concluidos, pulados } => {
                    let extra = if pulados > 0 {
                        format!(" {} pulado(s) — veja a lista abaixo.", milhar(pulados))
                    } else {
                        String::new()
                    };
                    fim = Some((true, format!("Pronto! {} digitado(s).{extra}", milhar(concluidos))))
                }
                Evento::Parado {
                    motivo,
                    concluidos,
                    pulados,
                } => {
                    let prox = run.inicio + concluidos + pulados + 1;
                    fim = Some((
                        false,
                        format!(
                            "Digitação interrompida: {motivo}. {} concluído(s), {} pulado(s) — para continuar, comece do nº {prox}.",
                            milhar(concluidos),
                            milhar(pulados)
                        ),
                    ))
                }
            }
        }
        if let Some((ok, msg)) = fim {
            let run = self.auto.rodando.take().unwrap();
            self.auto.ultimos_pulados = run.pulados.clone();
            self.auto.ultimos_passos = run.passos.clone();
            if !ok {
                let prox = run.inicio + run.concluidos + run.pulados.len() + 1;
                match run.rotina {
                    Rotina::R316 => self.auto.inicio_316 = prox,
                    Rotina::R399 => self.auto.inicio_399 = prox,
                }
            } else {
                match run.rotina {
                    Rotina::R316 => self.auto.inicio_316 = 1,
                    Rotina::R399 => self.auto.inicio_399 = 1,
                }
            }
            self.auto.resultado = Some((ok, msg.clone()));
            self.notificar(msg);
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }
    }

    fn iniciar(&mut self, ctx: &egui::Context, r: Rotina) {
        let Some(lote) = self.lote(r) else { return };
        let inicio = match r {
            Rotina::R316 => self.auto.inicio_316,
            Rotina::R399 => self.auto.inicio_399,
        }
        .max(1)
            - 1;
        let roteiro = self.roteiro(r).clone();
        let velocidade = self.cfg.auto.velocidade;
        let limite = match r {
            Rotina::R316 => self.auto.limite_316,
            Rotina::R399 => self.auto.limite_399,
        };
        let limite = if limite == 0 { None } else { Some(limite) };
        let controle = Arc::new(Controle::default());
        let (tx_exec, rx_exec) = std::sync::mpsc::channel::<Evento>();
        let (tx, rx) = std::sync::mpsc::channel();
        let c2 = controle.clone();
        let ctx2 = ctx.clone();
        let total = lote.grupos.len();
        let sons = self.cfg.auto.sons;
        // Repassa os eventos para a tela e toca os sons daqui, porque com o
        // Cascata minimizado a tela pode não estar sendo redesenhada.
        let ctx3 = ctx.clone();
        std::thread::spawn(move || {
            for ev in rx_exec {
                let terminou = matches!(ev, Evento::Fim { .. } | Evento::Parado { .. });
                if sons {
                    match &ev {
                        Evento::GrupoConcluido => au::sons::tocar(au::sons::Som::Ok),
                        Evento::GrupoPulado { .. } => au::sons::tocar(au::sons::Som::Alerta),
                        Evento::Bloqueio { .. } | Evento::Lembrete => au::sons::tocar(au::sons::Som::Alerta),
                        Evento::Parado { .. } => au::sons::tocar(au::sons::Som::Alerta),
                        Evento::Fim { pulados, .. } => au::sons::tocar(if *pulados > 0 {
                            au::sons::Som::Alerta
                        } else {
                            au::sons::Som::Fim
                        }),
                        _ => {}
                    }
                }
                let _ = tx.send(ev);
                ctx3.request_repaint();
                if terminou {
                    std::thread::sleep(std::time::Duration::from_millis(300));
                    entrada::restaurar_cascata();
                    break;
                }
            }
        });
        std::thread::spawn(move || {
            let tx = tx_exec;
            let ex = au::Execucao {
                roteiro: &roteiro,
                lote: &lote,
                inicio,
                velocidade,
                limite,
                controle: c2,
                eventos: tx,
            };
            #[cfg(windows)]
            let mut d = entrada::Windows::new();
            #[cfg(not(windows))]
            let mut d = entrada::Simulado::new(1920, 1080);
            ex.rodar(&mut d);
            ctx2.request_repaint();
        });
        self.auto.resultado = None;
        self.auto.rodando = Some(Rodando {
            rotina: r,
            rx,
            controle,
            inicio,
            total,
            atual: None,
            concluidos: 0,
            pulados: vec![],
            bloqueio: None,
            contagem: 0,
            pausado: false,
            passos: vec![],
        });
        // sai da frente para o WinThor aparecer
        if cfg!(windows) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
    }

    fn simular(&mut self, r: Rotina) {
        let Some(lote) = self.lote(r) else { return };
        let mut roteiro = self.roteiro(r).clone();
        roteiro.espera_inicial = 0.0;
        let (tx, _rx) = std::sync::mpsc::channel();
        let ex = au::Execucao {
            roteiro: &roteiro,
            lote: &lote,
            inicio: 0,
            velocidade: 0.0,
            limite: None,
            controle: Arc::new(Controle::default()),
            eventos: tx,
        };
        let (w, h) = entrada::tela_atual();
        let mut d = entrada::Simulado::new(w, h);
        // simula só os 2 primeiros grupos — o suficiente para conferir
        let mut curto = lote.clone();
        curto.grupos.truncate(2);
        let ex = au::Execucao { lote: &curto, ..ex };
        ex.rodar(&mut d);
        self.auto.simulacao = d.registro;
    }

    // =======================================================================

    pub(super) fn etapa_automacao(&mut self, ui: &mut Ui) {
        let p = self.p();
        let ctx = ui.ctx().clone();

        if let Some(run) = &self.auto.rodando {
            self.painel_rodando(ui, run.rotina);
            return;
        }

        ui.horizontal(|ui| {
            for (r, t) in [
                (Rotina::R316, "Pedidos de bonificação · rotina 316"),
                (Rotina::R399, "Metas por fornecedor · rotina 399"),
            ] {
                let sel = self.auto.rotina == r;
                let b = egui::Button::new(widgets::forte(t, 14.0).color(if sel { p.sobre_acento } else { p.texto }))
                    .fill(if sel { p.acento2 } else { p.cartao_alto })
                    .corner_radius(egui::CornerRadius::same(9))
                    .min_size(vec2(0.0, 36.0));
                if ui.add(b).clicked() {
                    self.auto.rotina = r;
                    self.auto.simulacao.clear();
                }
            }
            if cfg!(windows) {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .button("📥 Importar")
                        .on_hover_text("Carrega roteiros, pontos e opções salvos em outro PC")
                        .clicked()
                    {
                        self.importar_config();
                    }
                    if ui
                        .button("📤 Exportar configuração")
                        .on_hover_text("Salva roteiros, pontos e opções num arquivo para levar para outro PC")
                        .clicked()
                    {
                        self.exportar_config();
                    }
                });
            }
        });
        ui.add_space(10.0);
        widgets::aviso(
            ui,
            &p,
            p.aviso,
            "⚠",
            "Enquanto roda, o Cascata controla o mouse e o teclado. Para parar na hora: aperte F12 ou leve o mouse ao canto superior esquerdo da tela. A tecla Pause pausa e continua.",
        );
        if let Some((ok, msg)) = self.auto.resultado.clone() {
            ui.add_space(6.0);
            widgets::aviso(ui, &p, if ok { p.ok } else { p.aviso }, if ok { "✔" } else { "■" }, &msg);
        }
        if let Some(e) = self.auto.erro.clone() {
            ui.add_space(6.0);
            widgets::aviso(ui, &p, p.erro, "✖", &e);
        }
        if !self.auto.ultimos_pulados.is_empty() || !self.auto.ultimos_passos.is_empty() {
            ui.add_space(6.0);
            self.ultima_execucao(ui);
        }
        ui.add_space(10.0);

        let r = self.auto.rotina;
        match r {
            Rotina::R316 => self.dados_316(ui),
            Rotina::R399 => self.dados_399(ui),
        }
        ui.add_space(10.0);
        self.pontos(ui, r);
        ui.add_space(10.0);
        self.editor(ui, r);
        ui.add_space(10.0);
        self.vigia(ui, r);
        ui.add_space(10.0);
        self.executar(ui, &ctx, r);
    }

    fn dados_316(&mut self, ui: &mut Ui) {
        let p = self.p();
        cartao(ui, &p, |ui| {
            ui.set_width(ui.available_width());
            titulo_secao(ui, &p, "1 · O que digitar");
            ui.horizontal(|ui| {
                ui.radio_value(&mut self.cfg.auto.fonte_316, Fonte316::Plano, "Plano montado no Cascata");
                ui.radio_value(
                    &mut self.cfg.auto.fonte_316,
                    Fonte316::Planilha,
                    "Planilha pronta (já separada)",
                );
            });
            ui.add_space(4.0);
            match self.cfg.auto.fonte_316 {
                Fonte316::Plano => {
                    if self.calculo.plano.pedidos.is_empty() {
                        ui.label(
                            RichText::new("Ainda não há plano montado nesta sessão. Faça as etapas 1 a 4 — ou, se a lista já está pronta, escolha \"Planilha pronta\" acima.")
                                .color(p.aviso),
                        );
                    } else {
                        ui.horizontal(|ui| {
                            ui.label("Lista:");
                            let txt = match self.auto.lista {
                                None => format!("Todos os pedidos ({})", milhar(self.calculo.plano.pedidos.len())),
                                Some(n) => {
                                    let q = self
                                        .calculo
                                        .listas
                                        .iter()
                                        .find(|l| l.numero == n)
                                        .map(|l| l.pedidos())
                                        .unwrap_or(0);
                                    format!("Digitador {n} ({} pedidos)", milhar(q))
                                }
                            };
                            egui::ComboBox::from_id_salt("lista_auto")
                                .width(260.0)
                                .selected_text(txt)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut self.auto.lista, None, "Todos os pedidos");
                                    for l in &self.calculo.listas {
                                        ui.selectable_value(
                                            &mut self.auto.lista,
                                            Some(l.numero),
                                            format!("Digitador {} ({} pedidos)", l.numero, milhar(l.pedidos())),
                                        );
                                    }
                                });
                            ui.label(RichText::new("cada pessoa roda a lista dela no próprio PC").color(p.fraco));
                        });
                    }
                }
                Fonte316::Planilha => {
                    ui.horizontal(|ui| {
                        if cfg!(windows) && ui.button("📂  Escolher planilha…").clicked() {
                            if let Some(f) = escolher_arquivo(&self.cfg.pasta) {
                                match fontes::planilha_316(&f) {
                                    Ok(l) => {
                                        self.auto.planilha_316 = Some((f, l));
                                        self.auto.erro = None;
                                    }
                                    Err(e) => self.auto.erro = Some(e),
                                }
                            }
                        }
                        match &self.auto.planilha_316 {
                            Some((f, l)) => {
                                ui.label(RichText::new(f.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()).color(p.acento));
                                ui.label(RichText::new(format!("· {} pedidos", milhar(l.grupos.len()))).color(p.fraco));
                            }
                            None => {
                                ui.label(RichText::new("Aceita a lista que o Cascata exporta (Digitador N.xlsx) ou a planilha da macro antiga (A cliente · B RCA · C produto · D tipo de venda · E plano · F quantidade)").color(p.fraco));
                            }
                        }
                    });
                }
            }
            ui.add_space(6.0);
            egui::Grid::new("vars316")
                .num_columns(2)
                .spacing(vec2(14.0, 8.0))
                .show(ui, |ui| {
                    ui.label("Tipo de venda");
                    ui.add(egui::TextEdit::singleline(&mut self.cfg.auto.tv).desired_width(80.0));
                    ui.end_row();
                    ui.label("Plano de pagamento");
                    ui.add(egui::TextEdit::singleline(&mut self.cfg.auto.plano_pag).desired_width(280.0));
                    ui.end_row();
                    ui.label("RCA do pedido");
                    ui.horizontal(|ui| {
                        let rotulo_rca = if self.cfg.auto.fonte_316 == Fonte316::Planilha {
                            "o RCA da planilha"
                        } else {
                            "vendedor de cada cliente"
                        };
                        ui.radio_value(&mut self.cfg.auto.rca_fixo_ativo, false, rotulo_rca);
                        ui.radio_value(&mut self.cfg.auto.rca_fixo_ativo, true, "sempre o código");
                        ui.add_enabled(
                            self.cfg.auto.rca_fixo_ativo,
                            egui::TextEdit::singleline(&mut self.cfg.auto.rca_fixo).desired_width(70.0),
                        );
                    });
                    ui.end_row();
                });
            if self.cfg.auto.fonte_316 == Fonte316::Planilha {
                ui.label(
                    RichText::new("Na planilha, tipo de venda, plano e RCA de cada linha têm prioridade sobre estes campos.")
                        .size(12.5)
                        .color(p.fraco),
                );
            }
            if let Some(l) = self.lote(Rotina::R316) {
                ui.add_space(6.0);
                self.previa(ui, &l, &["Pedido", "Cliente", "RCA", "Itens"], |g| {
                    let itens: Vec<String> = g
                        .itens
                        .iter()
                        .map(|i| {
                            format!(
                                "{} ×{}",
                                i.get("produto").cloned().unwrap_or_default(),
                                i.get("qtd").cloned().unwrap_or_default()
                            )
                        })
                        .collect();
                    vec![
                        g.vars.get("pedido").cloned().unwrap_or_default(),
                        g.titulo.clone(),
                        g.vars.get("rca").cloned().unwrap_or_default(),
                        itens.join(" · "),
                    ]
                });
            }
        });
    }

    fn dados_399(&mut self, ui: &mut Ui) {
        let p = self.p();
        cartao(ui, &p, |ui| {
            ui.set_width(ui.available_width());
            titulo_secao(ui, &p, "1 · O que cadastrar");
            ui.horizontal(|ui| {
                if cfg!(windows) && ui.button("📂  Escolher planilha (aba PLAY)…").clicked() {
                    if let Some(f) = escolher_arquivo(&self.cfg.pasta) {
                        match fontes::planilha_399(&f) {
                            Ok(l) => {
                                self.auto.mes = l.globais.get("mes").cloned().unwrap_or_default();
                                self.auto.ano = l.globais.get("ano").cloned().unwrap_or_default();
                                self.auto.planilha_399 = Some((f, l));
                                self.auto.erro = None;
                            }
                            Err(e) => self.auto.erro = Some(e),
                        }
                    }
                }
                match &self.auto.planilha_399 {
                    Some((f, l)) => {
                        let rcas: usize = l.grupos.iter().map(|g| g.itens.len()).sum();
                        ui.label(RichText::new(f.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()).color(p.acento));
                        ui.label(RichText::new(format!("· {} fornecedores · {} linhas de RCA", l.grupos.len(), milhar(rcas))).color(p.fraco));
                    }
                    None => {
                        ui.label(RichText::new("Mesma planilha da macro: B2 = mês, C2 = ano, linha 4 = fornecedores, a partir da linha 7 os RCAs").color(p.fraco));
                    }
                }
            });
            if self.auto.planilha_399.is_some() {
                ui.horizontal(|ui| {
                    ui.label("Mês (3 letras)");
                    ui.add(egui::TextEdit::singleline(&mut self.auto.mes).desired_width(60.0));
                    ui.label("Ano");
                    ui.add(egui::TextEdit::singleline(&mut self.auto.ano).desired_width(70.0));
                });
            }
            if let Some(l) = self.lote(Rotina::R399) {
                ui.add_space(6.0);
                self.previa(ui, &l, &["Fornecedor", "RCAs", "Venda prevista", "Positivação"], |g| {
                    let venda: i64 = g.itens.iter().filter_map(|i| i.get("venda")?.parse::<i64>().ok()).sum();
                    let pos: i64 = g.itens.iter().filter_map(|i| i.get("positivacao")?.parse::<i64>().ok()).sum();
                    vec![
                        g.titulo.clone(),
                        g.itens.len().to_string(),
                        format!("R$ {}", crate::core::brl(venda as f64)),
                        milhar(pos.max(0) as usize),
                    ]
                });
            }
        });
    }

    fn previa(&self, ui: &mut Ui, l: &Lote, cab: &[&str], linha: impl Fn(&au::Grupo) -> Vec<String>) {
        let p = self.p();
        egui::CollapsingHeader::new(RichText::new(format!("Prévia ({} grupos)", milhar(l.grupos.len()))).color(p.fraco))
            .id_salt(("previa", cab[0]))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(220.0)
                    .id_salt(("prev_scroll", cab[0]))
                    .show(ui, |ui| {
                        egui::Grid::new(("prev", cab[0]))
                            .striped(true)
                            .num_columns(cab.len())
                            .spacing(vec2(16.0, 4.0))
                            .show(ui, |ui| {
                                for c in cab {
                                    ui.label(RichText::new(*c).strong().color(p.fraco));
                                }
                                ui.end_row();
                                for g in l.grupos.iter().take(300) {
                                    for v in linha(g) {
                                        ui.label(v);
                                    }
                                    ui.end_row();
                                }
                            });
                    });
            });
    }

    fn pontos(&mut self, ui: &mut Ui, r: Rotina) {
        let p = self.p();
        let (w, h) = entrada::tela_atual();
        let agora = ui.ctx().input(|x| x.time);
        cartao(ui, &p, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                titulo_secao(ui, &p, "2 · Pontos da tela");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(format!("tela atual: {w} × {h}")).size(12.5).color(p.fraco));
                });
            });
            ui.label(
                RichText::new(format!(
                    "Abra o WinThor na tela certa, clique em \"Capturar\" e deixe o mouse parado em cima do campo por {SEGUNDOS_CAPTURA:.0} segundos. Pontos capturados em outra resolução são reescalados sozinhos."
                ))
                .size(12.5)
                .color(p.fraco),
            );
            ui.add_space(4.0);
            let mut capturar = None;
            let captura = self.auto.captura;
            egui::Grid::new(("pontos", r as u8))
                .num_columns(5)
                .striped(true)
                .spacing(vec2(14.0, 6.0))
                .show(ui, |ui| {
                    for t in ["Ponto", "O que é", "X", "Y", ""] {
                        ui.label(RichText::new(t).strong().color(p.fraco));
                    }
                    ui.end_row();
                    let rot = self.roteiro_mut(r);
                    for (i, pt) in rot.pontos.iter_mut().enumerate() {
                        ui.label(RichText::new(&pt.nome).monospace());
                        ui.label(&pt.descricao);
                        ui.add(egui::DragValue::new(&mut pt.x).range(0..=10000));
                        ui.add(egui::DragValue::new(&mut pt.y).range(0..=10000));
                        ui.horizontal(|ui| {
                            match captura {
                                Some((cr, ci, t0)) if cr == r && ci == i => {
                                    let falta = (SEGUNDOS_CAPTURA - (agora - t0)).max(0.0).ceil();
                                    ui.label(RichText::new(format!("posicione o mouse… {falta:.0}")).color(p.aviso));
                                }
                                _ => {
                                    if ui.add_enabled(captura.is_none(), egui::Button::new("📍 Capturar")).clicked() {
                                        capturar = Some(i);
                                    }
                                }
                            }
                            if !pt.capturado() {
                                ui.label(RichText::new("ainda não capturado").size(12.0).color(p.erro));
                            } else if pt.ref_largura != w || pt.ref_altura != h {
                                ui.label(
                                    RichText::new(format!("medido em {}×{}", pt.ref_largura, pt.ref_altura))
                                        .size(11.5)
                                        .color(p.fraco),
                                );
                            }
                        });
                        ui.end_row();
                    }
                });
            if let Some(i) = capturar {
                let t = ui.ctx().input(|x| x.time);
                self.auto.captura = Some((r, i, t));
            }
        });
    }

    fn editor(&mut self, ui: &mut Ui, r: Rotina) {
        let p = self.p();
        cartao(ui, &p, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                titulo_secao(ui, &p, "3 · Roteiro");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button("restaurar o roteiro original").clicked() {
                        let pontos = self.roteiro(r).pontos.clone();
                        let novo = match r {
                            Rotina::R316 => au::roteiro_316(),
                            Rotina::R399 => au::roteiro_399(),
                        };
                        *self.roteiro_mut(r) = Roteiro { pontos, ..novo };
                        self.notificar("Roteiro restaurado (os pontos capturados foram mantidos)");
                    }
                });
            });
            ui.label(
                RichText::new(
                    "Já vem igual à macro de VBA. Só mexa se o WinThor mudar. Variáveis: ".to_string() + vars_disponiveis(r),
                )
                .size(12.5)
                .color(p.fraco),
            );
            let nomes_pontos: Vec<String> = self.roteiro(r).pontos.iter().map(|x| x.nome.clone()).collect();
            for b in au::BLOCOS {
                let rotulo = match (r, b) {
                    (_, Bloco::Abertura) => "Abertura — uma vez, no começo",
                    (Rotina::R316, Bloco::Grupo) => "Cabeçalho — para cada pedido (cliente)",
                    (Rotina::R399, Bloco::Grupo) => "Cabeçalho — para cada fornecedor",
                    (Rotina::R316, Bloco::Item) => "Item — para cada produto do pedido",
                    (Rotina::R399, Bloco::Item) => "Item — para cada RCA",
                    (Rotina::R316, Bloco::Fechamento) => "Fechamento — grava o pedido",
                    (Rotina::R399, Bloco::Fechamento) => "Fechamento — depois de cada fornecedor",
                    (Rotina::R316, Bloco::AoPular) => "Se um pedido for pulado — deixa o WinThor pronto para o próximo",
                    (Rotina::R399, Bloco::AoPular) => "Se um fornecedor for pulado",
                };
                let n = self.roteiro(r).bloco(b).len();
                egui::CollapsingHeader::new(RichText::new(format!("{rotulo}  ·  {n} passo(s)")).strong())
                    .id_salt(("bloco", r as u8, b as u8))
                    .default_open(b == Bloco::Grupo && std::env::var_os("CASCATA_ABRIR_ROTEIRO").is_some())
                    .show(ui, |ui| {
                        self.editor_bloco(ui, r, b, &nomes_pontos);
                    });
            }
        });
    }

    fn editor_bloco(&mut self, ui: &mut Ui, r: Rotina, b: Bloco, pontos: &[String]) {
        let p = self.p();
        let agora = ui.ctx().input(|x| x.time);
        let captura = self.auto.captura_janela;
        let janela_lida = self.auto.janela_lida.clone();
        let mut pedir_captura: Option<usize> = None;
        let mut usar_texto: Option<(usize, String)> = None;
        let passos = self.roteiro_mut(r).bloco_mut(b);
        let mut mover: Option<(usize, i32)> = None;
        let mut remover = None;
        egui::Grid::new(("grade_passos", r as u8, b as u8))
            .num_columns(6)
            .spacing(vec2(8.0, 6.0))
            .show(ui, |ui| {
                for (i, ps) in passos.iter_mut().enumerate() {
                    {
                        ui.label(RichText::new(format!("{:>2}", i + 1)).monospace().color(p.fraco));
                        let mut tipo = ps.acao.tipo();
                        egui::ComboBox::from_id_salt(("tipo", r as u8, b as u8, i))
                            .width(92.0)
                            .selected_text(tipo)
                            .show_ui(ui, |ui| {
                                for t in ["Clicar", "Digitar", "Colar", "Tecla", "Esperar", "Se janela", "Focar janela"] {
                                    ui.selectable_value(&mut tipo, t, t);
                                }
                            });
                        if tipo != ps.acao.tipo() {
                            ps.acao = match tipo {
                                "Clicar" => Acao::Clicar {
                                    ponto: pontos.first().cloned().unwrap_or_default(),
                                    duplo: false,
                                    direito: false,
                                },
                                "Digitar" => Acao::Digitar {
                                    texto: String::new(),
                                    limpar: true,
                                },
                                "Focar janela" => Acao::Focar {
                                    titulo: "TELEMARKETING".into(),
                                    exigir: true,
                                },
                                "Se janela" => Acao::SeJanela {
                                    titulo: "Atenção".into(),
                                    texto: String::new(),
                                    espera_max: 3.0,
                                    tecla: "Enter".into(),
                                    pular: true,
                                    sem_janela: String::new(),
                                },
                                "Colar" => Acao::Colar { texto: String::new() },
                                "Tecla" => Acao::Tecla {
                                    tecla: "Enter".into(),
                                    vezes: 1,
                                },
                                _ => Acao::Esperar,
                            };
                        }
                        ui.horizontal(|ui| match &mut ps.acao {
                            Acao::Clicar { ponto, duplo, .. } => {
                                egui::ComboBox::from_id_salt(("ponto", r as u8, b as u8, i))
                                    .width(170.0)
                                    .selected_text(ponto.as_str())
                                    .show_ui(ui, |ui| {
                                        for n in pontos {
                                            ui.selectable_value(ponto, n.clone(), n);
                                        }
                                    });
                                ui.checkbox(duplo, "duplo");
                            }
                            Acao::Digitar { texto, limpar } => {
                                ui.add(
                                    egui::TextEdit::singleline(texto)
                                        .desired_width(180.0)
                                        .hint_text("{variavel} ou texto"),
                                );
                                ui.checkbox(limpar, "limpar antes")
                                    .on_hover_text("Apaga o que já estiver no campo (Home, Shift+End, Delete) antes de digitar");
                            }
                            Acao::Colar { texto } => {
                                ui.add(
                                    egui::TextEdit::singleline(texto)
                                        .desired_width(220.0)
                                        .hint_text("{variavel} ou texto"),
                                );
                            }
                            Acao::SeJanela { titulo, texto, .. } => {
                                ui.label(RichText::new("título contém").color(p.fraco));
                                ui.add(egui::TextEdit::singleline(titulo).desired_width(110.0));
                                ui.label(RichText::new("e o texto").color(p.fraco));
                                ui.add(egui::TextEdit::singleline(texto).desired_width(130.0).hint_text("(opcional)"));
                                match captura {
                                    Some((cr, cb, ci, t0)) if cr == r && cb == b && ci == i => {
                                        let falta = (SEGUNDOS_CAPTURA - (agora - t0)).max(0.0).ceil();
                                        ui.label(RichText::new(format!("deixe a janela na frente… {falta:.0}")).color(p.aviso));
                                    }
                                    _ => {
                                        if ui
                                            .add_enabled(captura.is_none(), egui::Button::new("🔍 Capturar janela"))
                                            .on_hover_text(
                                                "Deixe o aviso aberto no WinThor: em 5 s o Cascata lê o título e os textos dele",
                                            )
                                            .clicked()
                                        {
                                            pedir_captura = Some(i);
                                        }
                                    }
                                }
                            }
                            Acao::Tecla { tecla, vezes } => {
                                ui.add(egui::TextEdit::singleline(tecla).desired_width(110.0));
                                egui::ComboBox::from_id_salt(("tecla", r as u8, b as u8, i))
                                    .width(24.0)
                                    .selected_text("")
                                    .show_ui(ui, |ui| {
                                        for t in au::TECLAS_COMUNS {
                                            if ui.selectable_label(tecla == t, t).clicked() {
                                                *tecla = t.to_string();
                                            }
                                        }
                                    });
                                ui.label("×");
                                ui.add(egui::DragValue::new(vezes).range(1..=99));
                                if au::Atalho::ler(tecla).is_err() {
                                    ui.label(RichText::new("tecla inválida").color(p.erro));
                                }
                            }
                            Acao::Esperar => {
                                ui.label(RichText::new("só espera").color(p.fraco));
                            }
                            Acao::Focar { titulo, exigir } => {
                                ui.label(RichText::new("trazer para a frente a janela com").color(p.fraco));
                                ui.add(egui::TextEdit::singleline(titulo).desired_width(140.0));
                                ui.checkbox(exigir, "pausa se não abrir")
                                    .on_hover_text("Se essa janela não estiver aberta, o Cascata pausa e chama você em vez de digitar no lugar errado");
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("depois espera").color(p.fraco));
                            ui.add(
                                egui::DragValue::new(&mut ps.espera)
                                    .range(0.0..=120.0)
                                    .speed(0.1)
                                    .fixed_decimals(1)
                                    .suffix(" s"),
                            );
                        });
                        ui.add_sized(vec2(160.0, 26.0), egui::TextEdit::singleline(&mut ps.nota).hint_text("nota"));
                        ui.horizontal(|ui| {
                            if ui.small_button("↑").on_hover_text("subir").clicked() {
                                mover = Some((i, -1));
                            }
                            if ui.small_button("↓").on_hover_text("descer").clicked() {
                                mover = Some((i, 1));
                            }
                            if ui.small_button("🗑").on_hover_text("remover").clicked() {
                                remover = Some(i);
                            }
                        });
                        ui.end_row();
                        // O "Se janela" tem mais opções: cada linha vira uma fileira da grade
                        // (assim a altura fica certa e nada fica por cima do passo seguinte).
                        if let Acao::SeJanela {
                            titulo,
                            espera_max,
                            tecla,
                            pular,
                            sem_janela,
                            ..
                        } = &mut ps.acao
                        {
                            ui.label("");
                            ui.label("");
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("procurar por até").color(p.fraco));
                                ui.add(
                                    egui::DragValue::new(espera_max)
                                        .range(0.2..=60.0)
                                        .speed(0.1)
                                        .fixed_decimals(1)
                                        .suffix(" s"),
                                );
                                ui.label(RichText::new("se aparecer, aperta").color(p.fraco));
                                ui.add(egui::TextEdit::singleline(tecla).desired_width(60.0));
                                ui.checkbox(pular, "e pula o pedido");
                            });
                            ui.end_row();
                            ui.label("");
                            ui.label("");
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("só se não estiver aberta a janela").color(p.fraco));
                                ui.add(
                                    egui::TextEdit::singleline(sem_janela)
                                        .desired_width(130.0)
                                        .hint_text("(opcional)"),
                                );
                            });
                            ui.end_row();
                            if let Some(j) = &janela_lida {
                                if j.titulo == *titulo && !j.textos.is_empty() {
                                    ui.label("");
                                    ui.label("");
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(RichText::new("textos lidos:").size(12.0).color(p.fraco));
                                        for t in j.textos.iter().filter(|t| t.chars().count() > 3).take(6) {
                                            let curto: String = t.chars().take(48).collect();
                                            if ui.small_button(&curto).on_hover_text("usar como texto a procurar").clicked() {
                                                usar_texto = Some((i, curto));
                                            }
                                        }
                                    });
                                    ui.end_row();
                                }
                            }
                        }
                    }
                }
            });
        if let Some((i, txt)) = usar_texto {
            if let Some(Passo {
                acao: Acao::SeJanela { texto, .. },
                ..
            }) = passos.get_mut(i)
            {
                *texto = txt;
            }
        }
        if let Some((i, d)) = mover {
            let j = i as i32 + d;
            if j >= 0 && (j as usize) < passos.len() {
                passos.swap(i, j as usize);
            }
        }
        if let Some(i) = remover {
            passos.remove(i);
        }
        if ui.button("+ passo").clicked() {
            passos.push(Passo {
                acao: Acao::Tecla {
                    tecla: "Enter".into(),
                    vezes: 1,
                },
                espera: 1.0,
                nota: String::new(),
            });
        }
        if let Some(i) = pedir_captura {
            self.auto.captura_janela = Some((r, b, i, agora));
            self.auto.janela_lida = None;
        }
    }

    fn executar(&mut self, ui: &mut Ui, ctx: &egui::Context, r: Rotina) {
        let p = self.p();
        let lote = self.lote(r);
        let problemas = self.roteiro(r).problemas();
        cartao(ui, &p, |ui| {
            ui.set_width(ui.available_width());
            titulo_secao(ui, &p, "4 · Rodar");
            egui::Grid::new(("exec", r as u8))
                .num_columns(2)
                .spacing(vec2(14.0, 8.0))
                .show(ui, |ui| {
                    ui.label("Tempo para trocar para o WinThor");
                    ui.add(
                        egui::DragValue::new(&mut self.roteiro_mut(r).espera_inicial)
                            .range(3.0..=120.0)
                            .suffix(" s"),
                    );
                    ui.end_row();
                    ui.label("Sons");
                    ui.horizontal(|ui| {
                        ui.checkbox(
                            &mut self.cfg.auto.sons,
                            "bipe a cada pedido digitado e alarme se algo der errado",
                        );
                        if ui.small_button("▶ ouvir pedido ok").clicked() {
                            au::sons::tocar(au::sons::Som::Ok);
                        }
                        if ui.small_button("▶ ouvir alarme").clicked() {
                            au::sons::tocar(au::sons::Som::Alerta);
                        }
                        if ui.small_button("▶ ouvir fim").clicked() {
                            au::sons::tocar(au::sons::Som::Fim);
                        }
                    });
                    ui.end_row();
                    ui.label("Ritmo");
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::Slider::new(&mut self.cfg.auto.velocidade, 0.3..=2.0)
                                .step_by(0.1)
                                .custom_formatter(|v, _| format!("esperas × {v:.1}")),
                        );
                        ui.label(RichText::new("menos que 1 = mais rápido. Se o WinThor estiver lento, aumente.").color(p.fraco));
                    });
                    ui.end_row();
                    let total = lote.as_ref().map(|l| l.grupos.len()).unwrap_or(0);
                    ui.label(if r == Rotina::R316 {
                        "Começar do pedido nº"
                    } else {
                        "Começar do fornecedor nº"
                    });
                    ui.horizontal(|ui| {
                        let ini = match r {
                            Rotina::R316 => &mut self.auto.inicio_316,
                            Rotina::R399 => &mut self.auto.inicio_399,
                        };
                        if *ini == 0 {
                            *ini = 1;
                        }
                        ui.add(egui::DragValue::new(ini).range(1..=total.max(1)));
                        ui.label(RichText::new(format!("de {}", milhar(total))).color(p.fraco));
                    });
                    ui.end_row();
                    ui.label("Parar depois de");
                    ui.horizontal(|ui| {
                        let lim = match r {
                            Rotina::R316 => &mut self.auto.limite_316,
                            Rotina::R399 => &mut self.auto.limite_399,
                        };
                        ui.add(egui::DragValue::new(lim).range(0..=total.max(1)).custom_formatter(|v, _| {
                            if v == 0.0 {
                                "todos".into()
                            } else {
                                format!("{v:.0}")
                            }
                        }));
                        ui.label(
                            RichText::new(if r == Rotina::R316 {
                                "pedido(s) — use 1 para testar o roteiro"
                            } else {
                                "fornecedor(es)"
                            })
                            .color(p.fraco),
                        );
                    });
                    ui.end_row();
                });
            if let Some(l) = &lote {
                let est = self.roteiro(r).duracao_estimada(l, self.cfg.auto.velocidade);
                ui.label(RichText::new(format!("Tempo estimado: {}", duracao(est))).color(p.fraco));
            }
            for pr in &problemas {
                widgets::aviso(ui, &p, p.erro, "✖", pr);
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let pode = lote.as_ref().map(|l| !l.grupos.is_empty()).unwrap_or(false) && problemas.is_empty();
                let r1 = ui
                    .add_enabled_ui(pode && cfg!(windows), |ui| {
                        widgets::botao_primario(ui, &p, "▶  Iniciar digitação")
                    })
                    .inner;
                if r1.clicked() {
                    self.iniciar(ctx, r);
                }
                if ui
                    .add_enabled(pode, egui::Button::new("Simular (sem mexer no mouse)"))
                    .clicked()
                {
                    self.simular(r);
                }
                if !pode {
                    ui.label(RichText::new("Escolha os dados acima para liberar.").color(p.fraco));
                } else if !cfg!(windows) {
                    ui.label(RichText::new("A digitação de verdade só roda no Windows.").color(p.fraco));
                }
            });
            if !self.auto.simulacao.is_empty() {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!(
                        "Simulação dos 2 primeiros grupos · {} ações",
                        self.auto.simulacao.len()
                    ))
                    .strong(),
                );
                egui::ScrollArea::vertical().max_height(220.0).id_salt("sim").show(ui, |ui| {
                    for (i, l) in self.auto.simulacao.iter().enumerate() {
                        ui.label(RichText::new(format!("{:>3}  {l}", i + 1)).monospace().size(12.5));
                    }
                });
            }
        });
    }

    fn vigia(&mut self, ui: &mut Ui, r: Rotina) {
        let p = self.p();
        let agora = ui.ctx().input(|x| x.time);
        let captura = self.auto.captura_vigia;
        let mut pedir_captura = false;
        let mut novo = std::mem::take(&mut self.auto.novo_vigia);
        let mut nova_conhecida = std::mem::take(&mut self.auto.nova_conhecida);
        let mut tecla_fechar = std::mem::take(&mut self.auto.nova_tecla_fechar);
        if tecla_fechar.trim().is_empty() {
            tecla_fechar = "Alt+F".into();
        }
        let vg = &mut self.roteiro_mut(r).vigia;
        cartao(ui, &p, |ui| {
            ui.set_width(ui.available_width());
            titulo_secao(ui, &p, "Vigia de telas");
            ui.checkbox(
                &mut vg.ativo,
                "Pausar a digitação quando aparecer uma tela que trava o WinThor",
            );
            ui.label(
                RichText::new(
                    "Quando pausar, o Cascata toca o alarme (de novo a cada 30 s). Resolva no WinThor, deixe na tela de selecionar cliente e aperte F5: ele segue para o próximo cliente e marca este na lista para conferir. Se preferir continuar de onde parou, aperte Pause.",
                )
                .size(12.5)
                .color(p.fraco),
            );
            ui.add_enabled_ui(vg.ativo, |ui| {
                ui.add_space(4.0);
                ui.label(RichText::new("Telas que pausam (o título contém):").strong());
                let mut remover = None;
                ui.horizontal_wrapped(|ui| {
                    for (i, t) in vg.titulos.iter().enumerate() {
                        widgets::pilula(ui, t, p.aviso);
                        if ui.small_button("🗑").on_hover_text("tirar da lista").clicked() {
                            remover = Some(i);
                        }
                        ui.add_space(6.0);
                    }
                });
                if let Some(i) = remover {
                    vg.titulos.remove(i);
                }
                ui.add_space(4.0);
                ui.label(RichText::new("Telas que o Cascata fecha sozinho, sem pausar:").strong());
                let mut tirar = None;
                ui.horizontal_wrapped(|ui| {
                    for (i, (t, k)) in vg.fechar.iter().enumerate() {
                        widgets::pilula(ui, &format!("{t}  →  {k}"), p.acento2);
                        if ui.small_button("🗑").on_hover_text("tirar da lista").clicked() {
                            tirar = Some(i);
                        }
                        ui.add_space(6.0);
                    }
                    if vg.fechar.is_empty() {
                        ui.label(RichText::new("nenhuma").color(p.fraco));
                    }
                });
                if let Some(i) = tirar {
                    vg.fechar.remove(i);
                }
                ui.add_space(4.0);
                ui.label(RichText::new("Nova tela:").color(p.fraco));
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut novo)
                            .hint_text("título (ex.: Bloqueios do Pedido)")
                            .desired_width(220.0),
                    )
                    .on_hover_text("Para conferir também o texto da janela: \"título | texto\" (ex.: Confirmação | impressão)");
                    if ui.button("+ pausar nela").clicked() && !novo.trim().is_empty() {
                        vg.titulos.push(novo.trim().to_string());
                        novo.clear();
                    }
                    ui.label(RichText::new("ou").color(p.fraco));
                    if ui.button("+ fechar sozinho com").clicked()
                        && !novo.trim().is_empty()
                        && au::Atalho::sequencia(&tecla_fechar).is_ok()
                    {
                        vg.fechar.push((novo.trim().to_string(), tecla_fechar.trim().to_string()));
                        novo.clear();
                    }
                    ui.add(egui::TextEdit::singleline(&mut tecla_fechar).desired_width(60.0))
                        .on_hover_text("Tecla que fecha a tela: Alt + a letra sublinhada do botão Fechar, Esc... Várias teclas separadas por vírgula: Seta direita, Enter");
                    match captura {
                        Some((cr, t0)) if cr == r => {
                            let falta = (SEGUNDOS_CAPTURA - (agora - t0)).max(0.0).ceil();
                            ui.label(RichText::new(format!("deixe a tela na frente… {falta:.0}")).color(p.aviso));
                        }
                        _ => {
                            if ui
                                .button("🔍 Capturar tela")
                                .on_hover_text("Abra a tela no WinThor: em 5 s o Cascata lê o título dela e adiciona à lista")
                                .clicked()
                            {
                                pedir_captura = true;
                            }
                        }
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label("Pausar também se uma janela desconhecida ficar na frente por");
                    ui.add(egui::DragValue::new(&mut vg.passos_desconhecida).range(0..=50));
                    ui.label(RichText::new("passos seguidos (0 = não)").color(p.fraco));
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Janelas normais, que nunca pausam:").color(p.fraco));
                    let mut tirar = None;
                    for (i, t) in vg.conhecidas.iter().enumerate() {
                        widgets::pilula(ui, t, p.ok);
                        if ui.small_button("🗑").clicked() {
                            tirar = Some(i);
                        }
                    }
                    if let Some(i) = tirar {
                        vg.conhecidas.remove(i);
                    }
                    ui.add(
                        egui::TextEdit::singleline(&mut nova_conhecida)
                            .hint_text("título contém…")
                            .desired_width(150.0),
                    );
                    if ui.small_button("+").clicked() && !nova_conhecida.trim().is_empty() {
                        vg.conhecidas.push(nova_conhecida.trim().to_string());
                        nova_conhecida.clear();
                    }
                });
            });
        });
        self.auto.novo_vigia = novo;
        self.auto.nova_conhecida = nova_conhecida;
        self.auto.nova_tecla_fechar = tecla_fechar;
        if pedir_captura {
            self.auto.captura_vigia = Some((r, agora));
        }
    }

    fn exportar_config(&mut self) {
        let Some(arq) = salvar_json(&self.cfg.pasta) else { return };
        match serde_json::to_string_pretty(&self.cfg.auto) {
            Ok(txt) => match std::fs::write(&arq, txt) {
                Ok(()) => self.notificar(format!("Configuração salva em {}", arq.display())),
                Err(e) => self.auto.erro = Some(format!("Não consegui salvar {}: {e}", arq.display())),
            },
            Err(e) => self.auto.erro = Some(e.to_string()),
        }
    }

    fn importar_config(&mut self) {
        let Some(arq) = abrir_json(&self.cfg.pasta) else { return };
        let lido = std::fs::read_to_string(&arq).map_err(|e| e.to_string()).and_then(|t| {
            serde_json::from_str::<ConfigAuto>(&t).map_err(|e| format!("o arquivo não é uma configuração do Cascata ({e})"))
        });
        match lido {
            Ok(mut c) => {
                c.migrar();
                let (w, h) = entrada::tela_atual();
                let outra = c
                    .r316
                    .pontos
                    .iter()
                    .chain(c.r399.pontos.iter())
                    .any(|p| p.capturado() && (p.ref_largura != w || p.ref_altura != h));
                self.cfg.auto = c;
                self.auto.erro = None;
                self.notificar(if outra {
                    "Configuração importada — os pontos foram medidos em outra resolução: confira e recapture"
                } else {
                    "Configuração importada"
                });
            }
            Err(e) => self.auto.erro = Some(format!("Não consegui importar: {e}")),
        }
    }

    /// Pedidos pulados e os passos da última execução (para achar onde desandou).
    fn ultima_execucao(&mut self, ui: &mut Ui) {
        let p = self.p();
        let pulados = self.auto.ultimos_pulados.clone();
        let passos = self.auto.ultimos_passos.clone();
        cartao(ui, &p, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                titulo_secao(ui, &p, "Última execução");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button("limpar").clicked() {
                        self.auto.ultimos_pulados.clear();
                        self.auto.ultimos_passos.clear();
                    }
                });
            });
            if !pulados.is_empty() {
                ui.horizontal(|ui| {
                    ui.label(widgets::forte(format!("{} pedido(s) pulado(s)", pulados.len()), 15.0).color(p.aviso));
                    if ui.button("📋 Copiar lista").clicked() {
                        let txt: Vec<String> = pulados.iter().map(|(n, t, m)| format!("{n}\t{t}\t{m}")).collect();
                        ui.ctx().copy_text(txt.join("\n"));
                        self.notificar("Lista de pulados copiada — cole no Excel");
                    }
                });
                egui::Grid::new("pulados")
                    .striped(true)
                    .num_columns(3)
                    .spacing(vec2(16.0, 4.0))
                    .show(ui, |ui| {
                        for (n, t, m) in pulados.iter().take(200) {
                            ui.label(RichText::new(format!("nº {n}")).color(p.fraco));
                            ui.label(t);
                            ui.label(RichText::new(m).color(p.fraco));
                            ui.end_row();
                        }
                    });
            }
            if !passos.is_empty() {
                egui::CollapsingHeader::new(RichText::new(format!("Últimos {} passos executados", passos.len())).color(p.fraco))
                    .id_salt("ultimos_passos")
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("Se algo desandou, o último passo da lista é onde o Cascata estava. Use \"Copiar passos\" para me mandar.")
                                .size(12.5)
                                .color(p.fraco),
                        );
                        if ui.small_button("📋 Copiar passos").clicked() {
                            ui.ctx().copy_text(passos.join("\n"));
                        }
                        egui::ScrollArea::vertical().max_height(240.0).stick_to_bottom(true).id_salt("ult_passos").show(ui, |ui| {
                            for l in &passos {
                                ui.label(RichText::new(l).monospace().size(12.5));
                            }
                        });
                    });
            }
        });
    }

    fn painel_rodando(&mut self, ui: &mut Ui, r: Rotina) {
        let p = self.p();
        let Some(run) = &self.auto.rodando else { return };
        let total = run.total.max(1);
        let feitos = run.inicio + run.concluidos + run.pulados.len();
        cartao(ui, &p, |ui| {
            ui.set_width(ui.available_width());
            titulo_secao(
                ui,
                &p,
                if r == Rotina::R316 {
                    "Digitando pedidos · 316"
                } else {
                    "Cadastrando metas · 399"
                },
            );
            if let Some(b) = &run.bloqueio {
                widgets::aviso(
                    ui,
                    &p,
                    p.aviso,
                    "⏸",
                    &format!(
                        "Pausado: {b}. Resolva no WinThor e deixe na tela de selecionar cliente. Depois aperte F5 para seguir para o próximo cliente, ou Pause para continuar de onde parou."
                    ),
                );
                ui.horizontal(|ui| {
                    if widgets::botao_primario(ui, &p, "⏭  Próximo cliente (F5)").clicked() {
                        run.controle.resposta.store(au::RESPOSTA_PROXIMO, Ordering::SeqCst);
                    }
                    if ui.button("▶ Continuar daqui (Pause)").clicked() {
                        run.controle.resposta.store(au::RESPOSTA_CONTINUAR, Ordering::SeqCst);
                    }
                });
                ui.add_space(6.0);
            }
            if run.contagem > 0 {
                ui.label(widgets::forte(format!("Começa em {} s — abra o WinThor agora", run.contagem), 24.0).color(p.aviso));
            } else if run.pausado {
                ui.label(widgets::forte("Pausado — aperte Pause para continuar", 22.0).color(p.aviso));
            } else if let Some((i, t)) = &run.atual {
                ui.label(widgets::forte(format!("{} de {} · {t}", i + 1, milhar(total)), 22.0));
            }
            if !run.pulados.is_empty() {
                ui.label(RichText::new(format!("{} pulado(s) até agora", run.pulados.len())).color(p.aviso));
            }
            ui.add_space(6.0);
            // texto fora da barra: com poucos concluídos o preenchimento é só uma
            // bolinha e o texto ficava em cima dela, ilegível
            ui.label(RichText::new(format!("{} de {} concluídos", milhar(feitos), milhar(total))).color(p.fraco));
            ui.add(
                egui::ProgressBar::new(feitos as f32 / total as f32)
                    .desired_height(8.0)
                    .fill(p.acento),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if widgets::botao_primario(ui, &p, "■  Parar").clicked() {
                    run.controle.parar.store(true, Ordering::SeqCst);
                }
                let pausado = run.controle.pausado.load(Ordering::SeqCst);
                if ui.button(if pausado { "▶ Continuar" } else { "⏸ Pausar" }).clicked() {
                    run.controle.pausado.store(!pausado, Ordering::SeqCst);
                }
                ui.label(
                    RichText::new("ou F12 / mouse no canto superior esquerdo para parar · Pause para pausar").color(p.fraco),
                );
            });
            ui.add_space(6.0);
            egui::ScrollArea::vertical()
                .max_height(260.0)
                .stick_to_bottom(true)
                .id_salt("passos")
                .show(ui, |ui| {
                    for l in &run.passos {
                        ui.label(RichText::new(l).monospace().size(12.5).color(Color32::from_gray(170)));
                    }
                });
        });
    }
}

#[cfg(windows)]
fn salvar_json(pasta: &str) -> Option<PathBuf> {
    let mut d = rfd::FileDialog::new()
        .add_filter("Configuração do Cascata", &["json"])
        .set_file_name("Cascata - digitacao automatica.json");
    if std::path::Path::new(pasta).is_dir() {
        d = d.set_directory(pasta);
    }
    d.save_file()
}
#[cfg(not(windows))]
fn salvar_json(_pasta: &str) -> Option<PathBuf> {
    None
}
#[cfg(windows)]
fn abrir_json(pasta: &str) -> Option<PathBuf> {
    let mut d = rfd::FileDialog::new().add_filter("Configuração do Cascata", &["json"]);
    if std::path::Path::new(pasta).is_dir() {
        d = d.set_directory(pasta);
    }
    d.pick_file()
}
#[cfg(not(windows))]
fn abrir_json(_pasta: &str) -> Option<PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Configuração salva na 1.3.x (roteiro v3): ganha o vigia, a 317 e o
    /// "pausa se não abrir", sem perder os passos nem os pontos.
    #[test]
    fn migra_da_versao_3() {
        let mut c = ConfigAuto::default();
        c.versao_316 = 3;
        c.r316.vigia = au::Vigia::default();
        for b in au::BLOCOS {
            for p in c.r316.bloco_mut(b) {
                if let Acao::Focar { exigir, .. } = &mut p.acao {
                    *exigir = false;
                }
            }
        }
        c.r316.pontos[0].x = 777;
        c.r316.grupo[0].espera = 9.0; // ajuste feito pelo usuário
        assert!(c.migrar());
        assert_eq!(c.versao_316, au::VERSAO_316);
        assert_eq!(c.r316.pontos[0].x, 777);
        assert_eq!(c.r316.grupo[0].espera, 9.0);
        assert!(c.r316.vigia.ativo);
        assert!(c.r316.vigia.fechar.iter().any(|(t, _)| t == au::TELA_IMPRESSAO.0));
        assert!(c.r316.vigia.fechar.iter().any(|(t, _)| t == au::CONFIRMA_IMPRESSAO.0));
        let focos: Vec<bool> = au::BLOCOS
            .iter()
            .flat_map(|b| c.r316.bloco(*b).iter())
            .filter_map(|p| match &p.acao {
                Acao::Focar { exigir, .. } => Some(*exigir),
                _ => None,
            })
            .collect();
        assert!(!focos.is_empty() && focos.iter().all(|e| *e));
        assert!(!c.migrar());
    }

    /// Roteiro da 1.4.3 (v6), com o Seta direita + Enter "no escuro" no fechamento.
    #[test]
    fn migra_da_versao_6() {
        let mut c = ConfigAuto::default();
        c.versao_316 = 6;
        c.r316.vigia.fechar.retain(|(t, _)| t != au::CONFIRMA_IMPRESSAO.0);
        let i = c
            .r316
            .fechamento
            .iter()
            .position(|p| matches!(p.acao, Acao::SeJanela { .. }))
            .unwrap();
        c.r316.fechamento[i - 1].espera = 16.0;
        let tecla = |t: &str| au::Passo {
            acao: Acao::Tecla {
                tecla: t.into(),
                vezes: 1,
            },
            espera: 2.0,
            nota: String::new(),
        };
        c.r316.fechamento.splice(i..i + 1, [tecla("Seta direita"), tecla("Enter")]);
        let n = c.r316.fechamento.len();
        assert!(c.migrar());
        assert_eq!(c.r316.fechamento.len(), n - 1);
        assert!(
            matches!(&c.r316.fechamento[i].acao, Acao::SeJanela { titulo, texto, .. } if titulo == "Confirmação" && texto.is_empty())
        );
        assert_eq!(c.r316.fechamento[i - 1].espera, 2.0);
        assert_eq!(c.r316.vigia.fechar[0].0, au::CONFIRMA_IMPRESSAO.0);
        assert_eq!(
            c.r316,
            {
                let mut d = ConfigAuto::default();
                d.versao_316 = au::VERSAO_316;
                d
            }
            .r316
        );
    }
}
