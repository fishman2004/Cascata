//! Interface do Cascata (egui/eframe).

pub mod automacao;
mod etapas;
pub mod tema;
mod widgets;

use crate::core::bases::{self, Bases, TipoBase};
use crate::core::peneira::{self, Motivo, ResultadoPeneira};
use crate::core::plano::{self, ClienteVendedor, PlanoCascata, Prioridade};
use crate::core::{divisao, Colunas, ItemMeta, Vendedor};
use egui::{vec2, Align, CornerRadius, Layout, RichText, Stroke};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;

pub const VERSAO: &str = env!("CARGO_PKG_VERSION");

/// Tudo que fica salvo entre uma abertura e outra.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub tema: usize,
    pub pasta: String,
    pub colunas: Colunas,
    pub itens: Vec<ItemMeta>,
    pub pessoas: usize,
    pub incluir_sem_vendedor: bool,
    pub so_atende_reckitt: bool,
    pub prioridade: Prioridade,
    pub ramos_fora: Vec<String>,
    pub pasta_saida: String,
    pub auto: automacao::ConfigAuto,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            tema: 0,
            pasta: pasta_padrao(),
            colunas: Colunas::default(),
            itens: vec![],
            pessoas: 2,
            incluir_sem_vendedor: false,
            so_atende_reckitt: false,
            prioridade: Prioridade::MaiorCompra,
            ramos_fora: vec![],
            pasta_saida: String::new(),
            auto: automacao::ConfigAuto::default(),
        }
    }
}

fn instalar_fontes(ctx: &egui::Context) {
    use egui::{FontData, FontDefinitions, FontFamily};
    use std::sync::Arc;
    let mut f = FontDefinitions::default();
    f.font_data.insert(
        "inter".into(),
        Arc::new(FontData::from_static(include_bytes!("../../assets/fonts/Inter-Regular.ttf"))),
    );
    f.font_data.insert(
        "inter-forte".into(),
        Arc::new(FontData::from_static(include_bytes!("../../assets/fonts/Inter-SemiBold.ttf"))),
    );
    let base = f.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut prop = vec!["inter".to_string()];
    prop.extend(base.iter().cloned());
    f.families.insert(FontFamily::Proportional, prop);
    let mut forte = vec!["inter-forte".to_string()];
    forte.extend(base);
    f.families.insert(FontFamily::Name(widgets::FORTE.into()), forte);
    ctx.set_fonts(f);
}

/// Área de trabalho\Digitação, se existir (com ou sem OneDrive).
fn pasta_padrao() -> String {
    let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) else {
        return String::new();
    };
    let home = PathBuf::from(home);
    for desk in [
        "Desktop",
        "Área de Trabalho",
        "OneDrive\\Desktop",
        "OneDrive\\Área de Trabalho",
    ] {
        for nome in ["Digitação", "Digitacao"] {
            let p = home.join(desk).join(nome);
            if p.is_dir() {
                return p.display().to_string();
            }
        }
    }
    String::new()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Etapa {
    Bases,
    Produtos,
    Vendedores,
    Ramos,
    Plano,
    /// Ferramenta opcional, fora do fluxo de 5 etapas.
    Automacao,
}

impl Etapa {
    const TODAS: [Etapa; 5] = [Etapa::Bases, Etapa::Produtos, Etapa::Vendedores, Etapa::Ramos, Etapa::Plano];
    fn indice(&self) -> usize {
        Self::TODAS.iter().position(|e| e == self).unwrap_or(Self::TODAS.len())
    }
    fn titulo(&self) -> &'static str {
        match self {
            Etapa::Bases => "Peneira de clientes",
            Etapa::Produtos => "Produtos e metas",
            Etapa::Vendedores => "Vendedores",
            Etapa::Ramos => "Ramos e divisão",
            Etapa::Plano => "Plano final",
            Etapa::Automacao => "Digitação automática",
        }
    }
    fn subtitulo(&self) -> &'static str {
        match self {
            Etapa::Bases => "Da 322 Total até a lista de clientes que podem receber bonificação",
            Etapa::Produtos => "O que vai ser digitado, quanto falta para a meta e o preço da 364",
            Etapa::Vendedores => "Quem é o vendedor de cada cliente (3315)",
            Etapa::Ramos => "Escolha os ramos e quantas pessoas vão digitar",
            Etapa::Plano => "As listas prontas, uma por digitador — vendedor nunca é dividido",
            Etapa::Automacao => "O Cascata clica e digita no WinThor por você — pedidos (316) e metas (399)",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Aba {
    Aptos,
    Removidos,
}

#[derive(Default)]
pub struct FormProduto {
    pub busca: String,
    pub codigo: i64,
    pub nome: String,
    pub categoria: String,
    pub meta: u32,
    pub qtd: u32,
    pub preco: f64,
    pub editando: Option<usize>,
    pub achado_364: Option<bool>,
}

/// O resultado das etapas 3 e 4, recalculado quando algo muda.
#[derive(Default, Clone)]
pub struct Calculo {
    pub com_vendedor: Vec<ClienteVendedor>,
    pub sem_vendedor: usize,
    pub fora_atende: usize,
    pub ramos: BTreeMap<String, usize>,
    pub selecionados: Vec<ClienteVendedor>,
    pub plano: PlanoCascata,
    pub listas: Vec<divisao::ListaDigitador>,
}

pub struct CascataApp {
    pub cfg: Config,
    pub etapa: Etapa,
    pub caminhos: HashMap<TipoBase, PathBuf>,
    pub carregando: Option<Receiver<Result<Bases, String>>>,
    pub bases: Option<Bases>,
    pub peneira: Option<ResultadoPeneira>,
    pub erro: Option<String>,
    pub aviso: Option<(String, f64)>,
    pub aba: Aba,
    pub busca: String,
    pub filtro_motivo: Option<Motivo>,
    pub busca_vendedor: String,
    pub form: FormProduto,
    pub calculo: Calculo,
    assinatura_calculo: u64,
    pub ultima_exportacao: Option<PathBuf>,
    pub mostrar_colunas: bool,
    pub mostrar_sobre: bool,
    tema_aplicado: Option<usize>,
    pub auto: automacao::EstadoAuto,
}

impl CascataApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        instalar_fontes(&cc.egui_ctx);
        let mut cfg: Config = cc
            .storage
            .and_then(|s| eframe::get_value(s, eframe::APP_KEY))
            .unwrap_or_default();
        if cfg.pasta.is_empty() {
            cfg.pasta = pasta_padrao();
        }
        cfg.pessoas = cfg.pessoas.max(1);
        let mut app = Self {
            cfg,
            etapa: Etapa::Bases,
            caminhos: HashMap::new(),
            carregando: None,
            bases: None,
            peneira: None,
            erro: None,
            aviso: None,
            aba: Aba::Aptos,
            busca: String::new(),
            filtro_motivo: None,
            busca_vendedor: String::new(),
            form: FormProduto {
                meta: 100,
                qtd: 3,
                ..Default::default()
            },
            calculo: Calculo::default(),
            assinatura_calculo: 0,
            ultima_exportacao: None,
            mostrar_colunas: false,
            mostrar_sobre: false,
            tema_aplicado: None,
            auto: automacao::EstadoAuto::default(),
        };
        app.procurar_bases();
        if app.cfg.auto.migrar() {
            app.notificar("Roteiro da 316 atualizado — capture os pontos novos em Digitação automática");
        }
        app
    }

    /// Usado por `--etapa=N` (prints e testes).
    pub fn ir_para(&mut self, n: usize) {
        self.recalcular();
        if let Some(e) = Etapa::TODAS.get(n.saturating_sub(1)) {
            self.etapa = *e;
        } else if n == 6 {
            self.etapa = Etapa::Automacao;
        }
    }

    pub fn p(&self) -> tema::Paleta {
        tema::paleta(self.cfg.tema)
    }

    pub fn procurar_bases(&mut self) {
        let pasta = PathBuf::from(self.cfg.pasta.trim());
        if pasta.is_dir() {
            let achados = bases::procurar_na_pasta(&pasta);
            for (k, v) in achados {
                self.caminhos.insert(k, v);
            }
        }
    }

    pub fn carregar(&mut self, ctx: &egui::Context) {
        let caminhos = self.caminhos.clone();
        let colunas = self.cfg.colunas.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = bases::carregar(&caminhos, &colunas);
            let _ = tx.send(r);
            ctx.request_repaint();
        });
        self.erro = None;
        self.carregando = Some(rx);
    }

    /// Carrega as bases na hora (sem thread), usado pelo atalho `--carregar`.
    pub fn carregar_agora(&mut self) {
        match bases::carregar(&self.caminhos, &self.cfg.colunas) {
            Ok(b) => self.usar_bases(b),
            Err(e) => self.erro = Some(e),
        }
    }

    pub fn usar_bases(&mut self, b: Bases) {
        self.peneira = Some(peneira::peneirar(&b));
        self.bases = Some(b);
        self.assinatura_calculo = 0;
    }

    pub fn modo_demo(&mut self) {
        let b = crate::core::demo::bases_demo();
        self.usar_bases(b);
        if self.cfg.itens.is_empty() {
            self.cfg.itens = crate::core::demo::itens_demo();
        }
        self.etapa = Etapa::Bases;
        self.notificar("Modo demonstração carregado — dados fictícios");
    }

    pub fn notificar(&mut self, t: impl Into<String>) {
        self.aviso = Some((t.into(), 0.0));
    }

    /// Recalcula etapas 3–5 só quando algo relevante mudou.
    pub fn recalcular(&mut self) {
        let (Some(b), Some(pn)) = (&self.bases, &self.peneira) else {
            self.calculo = Calculo::default();
            return;
        };
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (
            pn.aptos.len(),
            b.total.len(),
            self.cfg.incluir_sem_vendedor,
            self.cfg.so_atende_reckitt,
            self.cfg.pessoas,
        )
            .hash(&mut h);
        (self.cfg.prioridade as u8).hash(&mut h);
        self.cfg.ramos_fora.hash(&mut h);
        for it in &self.cfg.itens {
            (
                it.codigo,
                it.meta,
                it.qtd_por_pedido,
                it.preco.to_bits(),
                &it.nome,
                &it.categoria,
            )
                .hash(&mut h);
        }
        b.origem.hash(&mut h);
        let assinatura = h.finish();
        if assinatura == self.assinatura_calculo {
            return;
        }
        self.assinatura_calculo = assinatura;

        let mut c = Calculo::default();
        for cl in &pn.aptos {
            if self.cfg.so_atende_reckitt && !b.atende_reckitt.contains(&cl.codigo) {
                c.fora_atende += 1;
                continue;
            }
            match b.vendedores.get(&cl.codigo) {
                Some(v) => c.com_vendedor.push(ClienteVendedor {
                    cliente: cl.clone(),
                    vendedor: v.clone(),
                }),
                None => {
                    c.sem_vendedor += 1;
                    if self.cfg.incluir_sem_vendedor {
                        c.com_vendedor.push(ClienteVendedor {
                            cliente: cl.clone(),
                            vendedor: Vendedor::sem_vendedor(),
                        });
                    }
                }
            }
        }
        for cv in &c.com_vendedor {
            *c.ramos.entry(cv.cliente.ramo.clone()).or_default() += 1;
        }
        let fora: HashSet<&String> = self.cfg.ramos_fora.iter().collect();
        let sel: Vec<ClienteVendedor> = c
            .com_vendedor
            .iter()
            .filter(|cv| !fora.contains(&cv.cliente.ramo))
            .cloned()
            .collect();
        c.selecionados = plano::ordenar(sel, self.cfg.prioridade);
        c.plano = plano::montar(&c.selecionados, &self.cfg.itens);
        c.listas = divisao::dividir(&c.plano.pedidos, self.cfg.pessoas);
        self.calculo = c;
    }

    pub fn etapa_liberada(&self, e: Etapa) -> bool {
        match e {
            Etapa::Bases => true,
            Etapa::Produtos | Etapa::Vendedores => self.peneira.is_some(),
            Etapa::Ramos => self.peneira.is_some() && !self.cfg.itens.is_empty(),
            Etapa::Plano => self.peneira.is_some() && !self.cfg.itens.is_empty() && !self.calculo.plano.pedidos.is_empty(),
            Etapa::Automacao => true,
        }
    }
}

impl eframe::App for CascataApp {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, eframe::APP_KEY, &self.cfg);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.tema_aplicado != Some(self.cfg.tema) {
            tema::aplicar(&ctx, &self.p());
            self.tema_aplicado = Some(self.cfg.tema);
        }

        // Carregamento em segundo plano
        if let Some(rx) = &self.carregando {
            if let Ok(r) = rx.try_recv() {
                self.carregando = None;
                match r {
                    Ok(b) => {
                        let n = b.total.len();
                        self.usar_bases(b);
                        self.notificar(format!("Bases carregadas · {} clientes na 322", crate::core::milhar(n)));
                    }
                    Err(e) => self.erro = Some(e),
                }
            }
        }
        self.recalcular();
        self.processar_automacao(&ctx);
        let p = self.p();

        egui::Panel::left("menu")
            .resizable(false)
            .exact_size(250.0)
            .frame(
                egui::Frame::new()
                    .fill(p.painel)
                    .inner_margin(egui::Margin::symmetric(16, 18))
                    .stroke(Stroke::new(1.0, p.borda)),
            )
            .show(ui, |ui| self.menu_lateral(ui));

        egui::Panel::bottom("navegacao")
            .exact_size(58.0)
            .frame(
                egui::Frame::new()
                    .fill(p.painel)
                    .inner_margin(egui::Margin::symmetric(24, 12))
                    .stroke(Stroke::new(1.0, p.borda)),
            )
            .show(ui, |ui| self.navegacao(ui));

        egui::CentralPanel::no_frame()
            .frame(egui::Frame::new().fill(p.fundo).inner_margin(egui::Margin {
                left: 28,
                right: 28,
                top: 22,
                bottom: 8,
            }))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(
                            RichText::new(if self.etapa == Etapa::Automacao {
                                "FERRAMENTA OPCIONAL".to_string()
                            } else {
                                format!("ETAPA {} DE 5", self.etapa.indice() + 1)
                            })
                            .size(11.5)
                            .strong()
                            .color(p.acento)
                            .extra_letter_spacing(1.5),
                        );
                        ui.label(widgets::forte(self.etapa.titulo(), 26.0));
                        ui.label(RichText::new(self.etapa.subtitulo()).color(p.fraco));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                        if let Some(b) = &self.bases {
                            if b.origem == "demonstração" {
                                widgets::pilula(ui, "MODO DEMONSTRAÇÃO", p.aviso);
                            }
                        }
                    });
                });
                ui.add_space(14.0);
                if let Some(e) = self.erro.clone() {
                    widgets::aviso(ui, &p, p.erro, "✖", &e);
                    ui.add_space(8.0);
                }
                egui::ScrollArea::vertical()
                    .id_salt(("rolagem", self.etapa.indice()))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        match self.etapa {
                            Etapa::Bases => self.etapa_bases(ui),
                            Etapa::Produtos => self.etapa_produtos(ui),
                            Etapa::Vendedores => self.etapa_vendedores(ui),
                            Etapa::Ramos => self.etapa_ramos(ui),
                            Etapa::Plano => self.etapa_plano(ui),
                            Etapa::Automacao => self.etapa_automacao(ui),
                        }
                        ui.add_space(20.0);
                    });
            });

        self.janelas(&ctx);
        self.toast(&ctx);
    }
}

impl CascataApp {
    fn menu_lateral(&mut self, ui: &mut egui::Ui) {
        let p = self.p();
        ui.horizontal(|ui| {
            widgets::logo(ui, &p, 42.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(widgets::forte("Cascata", 22.0));
                ui.add(
                    egui::Label::new(RichText::new("automações e limpeza de listas").size(11.0).color(p.fraco))
                        .wrap_mode(egui::TextWrapMode::Extend),
                );
            });
        });
        ui.add_space(22.0);
        widgets::titulo_secao(ui, &p, "Etapas");
        ui.add_space(4.0);
        for e in Etapa::TODAS {
            let ativo = e == self.etapa;
            let liberada = self.etapa_liberada(e);
            let feito = e.indice() < self.etapa.indice() && liberada && self.etapa != Etapa::Automacao;
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), egui::Sense::click());
            let resp = resp.on_hover_cursor(if liberada {
                egui::CursorIcon::PointingHand
            } else {
                egui::CursorIcon::NotAllowed
            });
            let pt = ui.painter();
            if ativo {
                pt.rect_filled(rect, CornerRadius::same(10), tema::mistura(p.painel, p.acento, 0.14));
                pt.rect_filled(
                    egui::Rect::from_min_size(rect.min + vec2(0.0, 10.0), vec2(3.0, 24.0)),
                    CornerRadius::same(2),
                    p.acento,
                );
            } else if resp.hovered() && liberada {
                pt.rect_filled(rect, CornerRadius::same(10), p.cartao);
            }
            let centro = egui::pos2(rect.left() + 24.0, rect.center().y);
            let cor_bola = if ativo || feito { p.acento } else { p.cartao_alto };
            pt.circle_filled(centro, 13.0, cor_bola);
            let txt_bola = if feito {
                "✔".to_string()
            } else {
                (e.indice() + 1).to_string()
            };
            pt.text(
                centro,
                egui::Align2::CENTER_CENTER,
                txt_bola,
                egui::FontId::proportional(13.0),
                if ativo || feito { p.sobre_acento } else { p.fraco },
            );
            pt.text(
                egui::pos2(rect.left() + 46.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                e.titulo(),
                egui::FontId::proportional(14.5),
                if liberada { p.texto } else { p.fraco.linear_multiply(0.6) },
            );
            if resp.clicked() && liberada {
                self.etapa = e;
            }
        }

        ui.add_space(14.0);
        widgets::titulo_secao(ui, &p, "Extras");
        ui.add_space(4.0);
        {
            let ativo = self.etapa == Etapa::Automacao;
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), egui::Sense::click());
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            let pt = ui.painter();
            if ativo {
                pt.rect_filled(rect, CornerRadius::same(10), tema::mistura(p.painel, p.acento2, 0.16));
                pt.rect_filled(
                    egui::Rect::from_min_size(rect.min + vec2(0.0, 10.0), vec2(3.0, 24.0)),
                    CornerRadius::same(2),
                    p.acento2,
                );
            } else if resp.hovered() {
                pt.rect_filled(rect, CornerRadius::same(10), p.cartao);
            }
            let centro = egui::pos2(rect.left() + 24.0, rect.center().y);
            pt.circle_filled(centro, 13.0, if ativo { p.acento2 } else { p.cartao_alto });
            pt.text(
                centro,
                egui::Align2::CENTER_CENTER,
                "⌨",
                egui::FontId::proportional(13.0),
                if ativo { p.sobre_acento } else { p.fraco },
            );
            pt.text(
                egui::pos2(rect.left() + 46.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                "Digitação automática",
                egui::FontId::proportional(14.5),
                p.texto,
            );
            if self.auto.rodando.is_some() {
                pt.circle_filled(egui::pos2(rect.right() - 14.0, rect.center().y), 4.5, p.ok);
            }
            if resp.clicked() {
                self.etapa = Etapa::Automacao;
            }
        }

        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.label(
                RichText::new(format!("v{VERSAO} · feito em Rust + egui"))
                    .size(11.5)
                    .color(p.fraco),
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui
                    .button("⚙ Colunas")
                    .on_hover_text("Letras das colunas usadas em cada base")
                    .clicked()
                {
                    self.mostrar_colunas = true;
                }
                if ui.button("ℹ Sobre").clicked() {
                    self.mostrar_sobre = true;
                }
            });
            if ui
                .add_sized(vec2(ui.available_width(), 32.0), egui::Button::new("🎲  Modo demonstração"))
                .on_hover_text("Carrega bases fictícias para testar tudo sem os relatórios do ERP")
                .clicked()
            {
                self.modo_demo();
            }
            ui.add_space(6.0);
            egui::ComboBox::from_id_salt("tema")
                .width(ui.available_width())
                .selected_text(format!("🎨  Tema: {}", p.nome))
                .show_ui(ui, |ui| {
                    for (i, t) in tema::TEMAS.iter().enumerate() {
                        ui.selectable_value(&mut self.cfg.tema, i, t.nome);
                    }
                });
            widgets::titulo_secao(ui, &p, "Aparência");
        });
    }

    fn navegacao(&mut self, ui: &mut egui::Ui) {
        let p = self.p();
        let i = self.etapa.indice();
        ui.horizontal_centered(|ui| {
            if i > 0 && ui.button("←  Voltar").clicked() {
                self.etapa = Etapa::TODAS[i - 1];
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if i + 1 < Etapa::TODAS.len() {
                    let prox = Etapa::TODAS[i + 1];
                    let ok = self.etapa_liberada(prox);
                    let r = ui
                        .add_enabled_ui(ok, |ui| widgets::botao_primario(ui, &p, &format!("{}  →", prox.titulo())))
                        .inner;
                    if r.clicked() {
                        self.etapa = prox;
                    }
                    if !ok {
                        let motivo = match prox {
                            Etapa::Produtos | Etapa::Vendedores => "Carregue as bases primeiro",
                            Etapa::Ramos => "Adicione pelo menos um produto",
                            _ => "Nenhum pedido no plano — confira ramos e vendedores",
                        };
                        ui.label(RichText::new(motivo).color(p.fraco));
                    }
                }
                if self.peneira.is_some() {
                    ui.add_space(12.0);
                    let c = &self.calculo;
                    let txt = format!(
                        "{} aptos · {} produtos · {} pedidos",
                        crate::core::milhar(self.peneira.as_ref().map(|x| x.aptos.len()).unwrap_or(0)),
                        self.cfg.itens.len(),
                        crate::core::milhar(c.plano.pedidos.len())
                    );
                    ui.label(RichText::new(txt).color(p.fraco));
                }
            });
        });
    }

    fn toast(&mut self, ctx: &egui::Context) {
        let p = self.p();
        let agora = ctx.input(|i| i.time);
        if let Some((t, inicio)) = &mut self.aviso {
            if *inicio == 0.0 {
                *inicio = agora;
            }
            let idade = agora - *inicio;
            if idade > 3.5 {
                self.aviso = None;
                return;
            }
            let alfa = (1.0 - ((idade - 3.0) / 0.5).clamp(0.0, 1.0)) as f32;
            let texto = t.clone();
            egui::Area::new(egui::Id::unique("cascata-toast"))
                .anchor(egui::Align2::CENTER_BOTTOM, vec2(0.0, -76.0))
                .show(ctx, |ui| {
                    egui::Frame::new()
                        .fill(p.acento.gamma_multiply(alfa))
                        .corner_radius(CornerRadius::same(20))
                        .inner_margin(egui::Margin::symmetric(18, 9))
                        .show(ui, |ui| {
                            ui.label(RichText::new(texto).strong().color(p.sobre_acento.gamma_multiply(alfa)));
                        });
                });
            ctx.request_repaint();
        }
    }

    fn janelas(&mut self, ctx: &egui::Context) {
        let p = self.p();
        let mut aberto = self.mostrar_colunas;
        egui::Window::new("Colunas das bases")
            .open(&mut aberto)
            .collapsible(false)
            .resizable(false)
            .default_width(460.0)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("Se algum relatório do ERP mudar de layout, ajuste a letra da coluna aqui.").color(p.fraco),
                );
                ui.add_space(6.0);
                let c = &mut self.cfg.colunas;
                let mut mudou = false;
                egui::Grid::new("grade_colunas")
                    .num_columns(2)
                    .spacing(vec2(16.0, 6.0))
                    .striped(true)
                    .show(ui, |ui| {
                        let mut campo = |ui: &mut egui::Ui, rot: &str, v: &mut String| {
                            ui.label(rot);
                            if ui.add(egui::TextEdit::singleline(v).desired_width(50.0)).changed() {
                                mudou = true;
                            }
                            ui.end_row();
                        };
                        campo(ui, "322 Total · código do cliente", &mut c.total_codigo);
                        campo(ui, "322 Total · nome", &mut c.total_nome);
                        campo(ui, "322 Total · ramo", &mut c.total_ramo);
                        campo(ui, "322 Total · valor no mês", &mut c.total_valor);
                        campo(ui, "322 Rb · código do cliente", &mut c.rb_codigo);
                        campo(ui, "302 · código do cliente", &mut c.b302_codigo);
                        campo(ui, "302 · bloqueio (Sim/Não)", &mut c.b302_bloqueio);
                        campo(ui, "1219 · código do cliente", &mut c.d1219_codigo);
                        campo(ui, "query_pag · código do cliente", &mut c.qp_codigo);
                        campo(ui, "query_pag · plano de pagamento", &mut c.qp_plano);
                        campo(ui, "query_pag · descrição", &mut c.qp_descricao);
                        campo(ui, "364 · código do produto", &mut c.p364_codigo);
                        campo(ui, "364 · descrição", &mut c.p364_nome);
                        campo(ui, "3315 · atende Reckitt?", &mut c.v3315_atende);
                        campo(ui, "3315 · código do cliente", &mut c.v3315_codigo);
                        campo(ui, "3315 · código do RCA", &mut c.v3315_rca_codigo);
                        campo(ui, "3315 · nome do RCA", &mut c.v3315_rca_nome);
                    });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("Restaurar padrão").clicked() {
                        *c = Colunas::default();
                    }
                    ui.label(
                        RichText::new("O preço da 364 é sempre a última coluna com número.")
                            .size(12.0)
                            .color(p.fraco),
                    );
                });
                let _ = mudou;
            });
        self.mostrar_colunas = aberto;

        let mut aberto = self.mostrar_sobre;
        egui::Window::new("Sobre o Cascata").open(&mut aberto).collapsible(false).resizable(false).default_width(420.0).show(ctx, |ui| {
            ui.horizontal(|ui| {
                widgets::logo(ui, &p, 56.0);
                ui.vertical(|ui| {
                    ui.label(widgets::forte("Cascata", 24.0));
                    ui.label(RichText::new(format!("versão {VERSAO}")).color(p.fraco));
                });
            });
            ui.add_space(8.0);
            ui.label("Monta a lista de bonificações para bater metas de fornecedor: peneira os clientes, distribui os produtos em cascata e divide o trabalho entre quem vai digitar.");
            ui.add_space(6.0);
            ui.label(RichText::new("Feito em Rust com egui · por Kayo Ibiapino").color(p.fraco));
            ui.hyperlink_to("github.com/fishman2004/Cascata", "https://github.com/fishman2004/Cascata");
        });
        self.mostrar_sobre = aberto;
    }
}
