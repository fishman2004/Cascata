//! As cinco telas do Cascata.

use super::widgets::{self, cartao, titulo_secao};
use super::{Aba, CascataApp};
use crate::core::bases::TipoBase;
use crate::core::peneira::Motivo;
use crate::core::{brl, milhar, plano, ItemMeta};
use egui::{vec2, Align, Layout, RichText, Ui};
use egui_extras::{Column, TableBuilder};
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------
// Diálogos do Windows

#[cfg(windows)]
pub(super) fn escolher_pasta(inicial: &str) -> Option<PathBuf> {
    let mut d = rfd::FileDialog::new();
    if Path::new(inicial).is_dir() {
        d = d.set_directory(inicial);
    }
    d.pick_folder()
}
#[cfg(not(windows))]
pub(super) fn escolher_pasta(_inicial: &str) -> Option<PathBuf> {
    None
}

#[cfg(windows)]
pub(super) fn escolher_arquivo(inicial: &str) -> Option<PathBuf> {
    let mut d = rfd::FileDialog::new().add_filter("Excel", &["xls", "xlsx", "xlsm"]);
    if Path::new(inicial).is_dir() {
        d = d.set_directory(inicial);
    }
    d.pick_file()
}
#[cfg(not(windows))]
pub(super) fn escolher_arquivo(_inicial: &str) -> Option<PathBuf> {
    None
}

fn abrir_no_explorer(p: &Path) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(p).spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(p).spawn();
    }
}

fn nome_arquivo(p: &Path) -> String {
    p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
}

fn contem(hay: &str, agulha: &str) -> bool {
    agulha.is_empty() || hay.to_lowercase().contains(&agulha.to_lowercase())
}

impl CascataApp {
    // =======================================================================
    // 1 · Bases e peneira

    pub(super) fn etapa_bases(&mut self, ui: &mut Ui) {
        let p = self.p();
        let ctx = ui.ctx().clone();

        cartao(ui, &p, |ui| {
            ui.set_width(ui.available_width());
            titulo_secao(ui, &p, "Pasta das bases");
            ui.horizontal(|ui| {
                let r = ui.add(
                    egui::TextEdit::singleline(&mut self.cfg.pasta)
                        .hint_text("C:\\Users\\voce\\Desktop\\Digitação")
                        .desired_width((ui.available_width() - 330.0).max(200.0)),
                );
                if r.lost_focus() {
                    self.procurar_bases();
                }
                if cfg!(windows) && ui.button("📂  Escolher…").clicked() {
                    if let Some(d) = escolher_pasta(&self.cfg.pasta) {
                        self.cfg.pasta = d.display().to_string();
                        self.caminhos.clear();
                        self.procurar_bases();
                    }
                }
                if ui.button("🔍  Procurar de novo").clicked() {
                    self.caminhos.clear();
                    self.procurar_bases();
                }
            });
            ui.add_space(10.0);

            let largura = ui.available_width();
            let colunas = if largura > 900.0 { 3 } else { 2 };
            let w = (largura - 12.0 * (colunas as f32 - 1.0)) / colunas as f32;
            let mut trocar: Option<TipoBase> = None;
            for linha in TipoBase::TODAS.chunks(colunas) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    for t in linha {
                        let achado = self.caminhos.get(t).cloned();
                        let demo = self.bases.as_ref().map(|b| b.origem == "demonstração").unwrap_or(false);
                        egui::Frame::new()
                            .fill(p.cartao_alto)
                            .corner_radius(egui::CornerRadius::same(10))
                            .inner_margin(egui::Margin::symmetric(12, 10))
                            .stroke(egui::Stroke::new(
                                1.0,
                                if achado.is_some() || demo {
                                    p.borda
                                } else {
                                    p.erro.linear_multiply(0.6)
                                },
                            ))
                            .show(ui, |ui| {
                                ui.vertical(|ui| {
                                    ui.set_width(w - 26.0);
                                    ui.horizontal(|ui| {
                                        let (ic, cor) = if achado.is_some() {
                                            ("✔", p.ok)
                                        } else if demo {
                                            ("✔", p.acento2)
                                        } else {
                                            ("✖", p.erro)
                                        };
                                        ui.label(RichText::new(ic).color(cor).strong());
                                        ui.label(widgets::forte(t.titulo(), 14.0));
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if cfg!(windows) && ui.small_button("trocar").clicked() {
                                                trocar = Some(*t);
                                            }
                                        });
                                    });
                                    ui.label(RichText::new(t.papel()).size(12.0).color(p.fraco));
                                    let arq = match (&achado, demo) {
                                        (Some(a), _) => nome_arquivo(a),
                                        (None, true) => "dados fictícios · modo demonstração".into(),
                                        (None, false) => "não encontrada na pasta".into(),
                                    };
                                    ui.add(egui::Label::new(RichText::new(arq).size(12.0).color(p.acento)).truncate());
                                })
                            });
                    }
                });
                ui.add_space(4.0);
            }
            if let Some(t) = trocar {
                if let Some(f) = escolher_arquivo(&self.cfg.pasta) {
                    self.caminhos.insert(t, f);
                }
            }

            ui.add_space(8.0);
            let faltam = TipoBase::TODAS.iter().filter(|t| !self.caminhos.contains_key(t)).count();
            ui.horizontal(|ui| {
                let pode = faltam == 0 && self.carregando.is_none();
                let txt = if self.peneira.is_some() && self.bases.as_ref().map(|b| b.origem != "demonstração").unwrap_or(false)
                {
                    "↻  Recarregar e peneirar"
                } else {
                    "▶  Carregar e peneirar"
                };
                if ui
                    .add_enabled_ui(pode, |ui| widgets::botao_primario(ui, &p, txt))
                    .inner
                    .clicked()
                {
                    self.carregar(&ctx);
                }
                if self.carregando.is_some() {
                    ui.spinner();
                    ui.label(RichText::new("Lendo as planilhas…").color(p.fraco));
                } else if faltam > 0 && self.bases.as_ref().map(|b| b.origem == "demonstração").unwrap_or(false) {
                    ui.label(
                        RichText::new(
                            "Usando bases fictícias. Para trabalhar de verdade, aponte a pasta com os relatórios do ERP.",
                        )
                        .color(p.fraco),
                    );
                } else if faltam > 0 {
                    ui.label(
                        RichText::new(format!(
                            "Faltam {faltam} base(s). Confira a pasta ou use \"trocar\" — ou teste no Modo demonstração."
                        ))
                        .color(p.aviso),
                    );
                }
            });
        });

        let (Some(pn), Some(b)) = (self.peneira.clone(), self.bases.as_ref()) else {
            return;
        };
        let avisos = b.avisos.clone();
        ui.add_space(14.0);

        ui.horizontal(|ui| {
            widgets::numero(ui, &p, &milhar(pn.total), "clientes na 322 Total", p.acento2);
            widgets::numero(ui, &p, &milhar(pn.removidos.len()), "removidos pela peneira", p.erro);
            widgets::numero(ui, &p, &milhar(pn.aptos.len()), "aptos para bonificação", p.ok);
        });
        ui.add_space(10.0);
        cartao(ui, &p, |ui| {
            ui.set_width(ui.available_width());
            titulo_secao(ui, &p, "O funil");
            ui.add_space(4.0);
            let passos: Vec<(&str, usize)> = Motivo::ORDEM.iter().map(|m| (m.texto(), pn.removidos_por(*m))).collect();
            widgets::funil(ui, &p, pn.total, &passos, pn.aptos.len());
        });
        for a in avisos {
            ui.add_space(6.0);
            widgets::aviso(ui, &p, p.acento2, "ℹ", &a);
        }
        ui.add_space(10.0);

        cartao(ui, &p, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.aba, Aba::Aptos, format!("Aptos ({})", milhar(pn.aptos.len())));
                ui.selectable_value(
                    &mut self.aba,
                    Aba::Removidos,
                    format!("Removidos ({})", milhar(pn.removidos.len())),
                );
                ui.add_space(12.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.busca)
                        .hint_text("🔍 buscar código, nome ou ramo")
                        .desired_width(260.0),
                );
                if self.aba == Aba::Removidos {
                    egui::ComboBox::from_id_salt("motivo")
                        .selected_text(self.filtro_motivo.map(|m| m.curto()).unwrap_or("todos os motivos"))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.filtro_motivo, None, "todos os motivos");
                            for m in Motivo::ORDEM {
                                ui.selectable_value(&mut self.filtro_motivo, Some(m), m.texto());
                            }
                        });
                }
            });
            ui.add_space(6.0);
            let busca = self.busca.trim().to_string();
            match self.aba {
                Aba::Aptos => {
                    let linhas: Vec<&crate::core::Cliente> = pn
                        .aptos
                        .iter()
                        .filter(|c| contem(&format!("{} {} {}", c.codigo, c.nome, c.ramo), &busca))
                        .collect();
                    TableBuilder::new(ui)
                        .id_salt("t_aptos")
                        .striped(true)
                        .max_scroll_height(380.0)
                        .column(Column::exact(70.0))
                        .column(Column::exact(90.0))
                        .column(Column::remainder().at_least(220.0).clip(true))
                        .column(Column::exact(200.0))
                        .column(Column::exact(120.0))
                        .header(24.0, |mut h| {
                            for t in ["Posição", "Código", "Cliente", "Ramo", "Compra no mês"] {
                                h.col(|ui| {
                                    ui.label(RichText::new(t).strong().color(p.fraco));
                                });
                            }
                        })
                        .body(|body| {
                            body.rows(24.0, linhas.len(), |mut row| {
                                let c = linhas[row.index()];
                                row.col(|ui| {
                                    ui.label(RichText::new(format!("{}º", c.posicao)).color(p.fraco));
                                });
                                row.col(|ui| {
                                    ui.label(c.codigo.to_string());
                                });
                                row.col(|ui| {
                                    ui.label(&c.nome);
                                });
                                row.col(|ui| {
                                    ui.label(RichText::new(&c.ramo).color(p.fraco));
                                });
                                row.col(|ui| {
                                    ui.label(format!("R$ {}", brl(c.valor_mes)));
                                });
                            });
                        });
                }
                Aba::Removidos => {
                    let linhas: Vec<&crate::core::peneira::Removido> = pn
                        .removidos
                        .iter()
                        .filter(|r| self.filtro_motivo.map(|m| m == r.motivo).unwrap_or(true))
                        .filter(|r| contem(&format!("{} {} {}", r.cliente.codigo, r.cliente.nome, r.cliente.ramo), &busca))
                        .collect();
                    TableBuilder::new(ui)
                        .id_salt("t_removidos")
                        .striped(true)
                        .max_scroll_height(380.0)
                        .column(Column::exact(90.0))
                        .column(Column::remainder().at_least(200.0).clip(true))
                        .column(Column::exact(110.0))
                        .column(Column::exact(300.0).clip(true))
                        .header(24.0, |mut h| {
                            for t in ["Código", "Cliente", "Saiu por", "Detalhe"] {
                                h.col(|ui| {
                                    ui.label(RichText::new(t).strong().color(p.fraco));
                                });
                            }
                        })
                        .body(|body| {
                            body.rows(24.0, linhas.len(), |mut row| {
                                let r = linhas[row.index()];
                                row.col(|ui| {
                                    ui.label(r.cliente.codigo.to_string());
                                });
                                row.col(|ui| {
                                    ui.label(&r.cliente.nome);
                                });
                                row.col(|ui| {
                                    widgets::pilula(ui, r.motivo.curto(), p.erro);
                                });
                                row.col(|ui| {
                                    ui.label(RichText::new(&r.detalhe).size(12.5).color(p.fraco))
                                        .on_hover_text(r.motivo.texto());
                                });
                            });
                        });
                }
            }
        });
    }

    // =======================================================================
    // 2 · Produtos

    pub(super) fn etapa_produtos(&mut self, ui: &mut Ui) {
        let p = self.p();
        let precos = self.bases.as_ref().map(|b| b.precos.clone()).unwrap_or_default();

        cartao(ui, &p, |ui| {
            ui.set_width(ui.available_width());
            titulo_secao(
                ui,
                &p,
                if self.form.editando.is_some() {
                    "Editando produto"
                } else {
                    "Adicionar produto"
                },
            );
            ui.add_space(4.0);
            egui::Grid::new("form_prod")
                .num_columns(2)
                .spacing(vec2(14.0, 8.0))
                .show(ui, |ui| {
                    ui.label("Código ou busca");
                    ui.horizontal(|ui| {
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut self.form.busca)
                                .hint_text("ex.: 7227 ou \"vanish pink\"")
                                .desired_width(260.0),
                        );
                        if r.changed() {
                            let t = self.form.busca.trim();
                            if let Ok(cod) = t.parse::<i64>() {
                                self.selecionar_produto(cod, &precos);
                            } else {
                                self.form.achado_364 = None;
                            }
                        }
                        match self.form.achado_364 {
                            Some(true) => widgets::pilula(ui, &format!("✔ na 364 · R$ {}", brl(self.form.preco)), p.ok),
                            Some(false) => widgets::pilula(ui, "não está na 364 — informe o preço", p.aviso),
                            None => {}
                        }
                    });
                    ui.end_row();

                    // sugestões por texto
                    let t = self.form.busca.trim().to_lowercase();
                    if t.len() >= 2 && t.parse::<i64>().is_err() {
                        ui.label("");
                        ui.vertical(|ui| {
                            let termos: Vec<&str> = t.split_whitespace().collect();
                            let mut achados: Vec<(&i64, &crate::core::ProdutoBase)> = precos
                                .iter()
                                .filter(|(_, pb)| {
                                    let n = pb.nome.to_lowercase();
                                    termos.iter().all(|x| n.contains(x))
                                })
                                .collect();
                            achados.sort_by(|a, b| a.1.nome.cmp(&b.1.nome));
                            if achados.is_empty() {
                                ui.label(RichText::new("Nada na 364 com esse nome.").color(p.fraco));
                            }
                            let mut escolhido = None;
                            for (cod, pb) in achados.iter().take(8) {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(format!("{cod} · {} · R$ {}", pb.nome, brl(pb.preco))).size(13.0),
                                        )
                                        .frame(false),
                                    )
                                    .clicked()
                                {
                                    escolhido = Some(**cod);
                                }
                            }
                            if achados.len() > 8 {
                                ui.label(
                                    RichText::new(format!("+{} resultados — refine a busca", achados.len() - 8))
                                        .size(12.0)
                                        .color(p.fraco),
                                );
                            }
                            if let Some(cod) = escolhido {
                                self.form.busca = cod.to_string();
                                self.selecionar_produto(cod, &precos);
                            }
                        });
                        ui.end_row();
                    }

                    ui.label("Nome");
                    ui.add(egui::TextEdit::singleline(&mut self.form.nome).desired_width(420.0));
                    ui.end_row();
                    ui.label("Categoria");
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.form.categoria)
                                .desired_width(180.0)
                                .hint_text("ex.: VANISH"),
                        );
                        let mut cats: Vec<String> = self.cfg.itens.iter().map(|i| i.categoria.clone()).collect();
                        cats.sort();
                        cats.dedup();
                        for c in cats.into_iter().take(6) {
                            if ui.small_button(&c).clicked() {
                                self.form.categoria = c;
                            }
                        }
                    });
                    ui.end_row();
                    ui.label("Meta (clientes)");
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::DragValue::new(&mut self.form.meta)
                                .range(1..=1_000_000)
                                .speed(1.0)
                                .suffix(" clientes"),
                        );
                        ui.label(RichText::new("quantos clientes precisam receber este produto").color(p.fraco));
                    });
                    ui.end_row();
                    ui.label("Unidades por pedido");
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::DragValue::new(&mut self.form.qtd)
                                .range(1..=10_000)
                                .speed(0.1)
                                .suffix(" un"),
                        );
                        let un = self.form.meta as usize * self.form.qtd.max(1) as usize;
                        ui.label(
                            RichText::new(format!(
                                "→ {} pedidos com {} un = {} un no total (padrão: 3)",
                                milhar(self.form.meta as usize),
                                self.form.qtd.max(1),
                                milhar(un)
                            ))
                            .color(p.fraco),
                        );
                    });
                    ui.end_row();
                    ui.label("Preço unitário");
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::DragValue::new(&mut self.form.preco)
                                .range(0.0..=100_000.0)
                                .speed(0.05)
                                .prefix("R$ ")
                                .custom_formatter(|v, _| brl(v))
                                .custom_parser(|t| {
                                    t.trim()
                                        .replace("R$", "")
                                        .replace('.', "")
                                        .replace(',', ".")
                                        .trim()
                                        .parse()
                                        .ok()
                                }),
                        );
                        ui.label(RichText::new("vem da 364 (última coluna com número)").color(p.fraco));
                    });
                    ui.end_row();
                });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let valido = self.form.codigo > 0 && !self.form.nome.trim().is_empty() && self.form.meta > 0;
                let txt = if self.form.editando.is_some() {
                    "✔  Salvar alteração"
                } else {
                    "+  Adicionar ao plano"
                };
                if ui
                    .add_enabled_ui(valido, |ui| widgets::botao_primario(ui, &p, txt))
                    .inner
                    .clicked()
                {
                    let item = ItemMeta {
                        codigo: self.form.codigo,
                        nome: self.form.nome.trim().to_string(),
                        categoria: {
                            let c = self.form.categoria.trim().to_uppercase();
                            if c.is_empty() {
                                "SEM CATEGORIA".into()
                            } else {
                                c
                            }
                        },
                        meta: self.form.meta,
                        qtd_por_pedido: self.form.qtd.max(1),
                        preco: self.form.preco,
                    };
                    match self.form.editando.take() {
                        Some(i) if i < self.cfg.itens.len() => self.cfg.itens[i] = item,
                        _ => {
                            if let Some(i) = self.cfg.itens.iter().position(|x| x.codigo == item.codigo) {
                                self.cfg.itens[i] = item;
                                self.notificar("Produto já estava na lista — atualizei");
                            } else {
                                self.cfg.itens.push(item);
                            }
                        }
                    }
                    self.limpar_form();
                }
                if self.form.editando.is_some() && ui.button("Cancelar").clicked() {
                    self.limpar_form();
                }
            });
        });

        ui.add_space(12.0);
        if self.cfg.itens.is_empty() {
            widgets::aviso(
                ui,
                &p,
                p.acento2,
                "ℹ",
                "Nenhum produto ainda. Digite o código (ou parte do nome) e o preço vem sozinho da 364.",
            );
            return;
        }

        // Lista de produtos
        let mut remover = None;
        let mut editar = None;
        cartao(ui, &p, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                titulo_secao(ui, &p, "Produtos do plano");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button("limpar tudo").clicked() {
                        self.cfg.itens.clear();
                    }
                });
            });
            egui::Grid::new("lista_itens")
                .num_columns(9)
                .striped(true)
                .spacing(vec2(14.0, 6.0))
                .show(ui, |ui| {
                    for t in [
                        "",
                        "Código",
                        "Produto",
                        "Categoria",
                        "Meta (clientes)",
                        "Un/pedido",
                        "Unidades",
                        "Preço un.",
                        "",
                    ] {
                        ui.label(RichText::new(t).strong().color(p.fraco));
                    }
                    ui.end_row();
                    for (k, it) in self.cfg.itens.iter().enumerate() {
                        let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), egui::Sense::hover());
                        ui.painter().circle_filled(r.center(), 5.0, p.series[k % p.series.len()]);
                        ui.label(it.codigo.to_string());
                        ui.label(&it.nome);
                        ui.label(RichText::new(&it.categoria).color(p.fraco));
                        ui.label(milhar(it.meta as usize));
                        ui.label(it.qtd_por_pedido.to_string());
                        ui.label(milhar(it.unidades_total() as usize));
                        ui.label(format!("R$ {}", brl(it.preco)));
                        ui.horizontal(|ui| {
                            if ui.small_button("✏").on_hover_text("Editar").clicked() {
                                editar = Some(k);
                            }
                            if ui.small_button("🗑").on_hover_text("Remover").clicked() {
                                remover = Some(k);
                            }
                        });
                        ui.end_row();
                    }
                });
        });
        if let Some(k) = remover {
            self.cfg.itens.remove(k);
            self.limpar_form();
        }
        if let Some(k) = editar {
            let it = self.cfg.itens[k].clone();
            self.form.busca = it.codigo.to_string();
            self.form.codigo = it.codigo;
            self.form.nome = it.nome;
            self.form.categoria = it.categoria;
            self.form.meta = it.meta;
            self.form.qtd = it.qtd_por_pedido;
            self.form.preco = it.preco;
            self.form.achado_364 = Some(precos.contains_key(&it.codigo));
            self.form.editando = Some(k);
        }
        if self.cfg.itens.is_empty() {
            return;
        }

        // A cascata
        let fases = plano::fases(&self.cfg.itens);
        let necessarios = plano::pedidos_necessarios(&self.cfg.itens) as usize;
        let disponiveis = self.calculo.com_vendedor.len();
        let valor: f64 = self.cfg.itens.iter().map(|i| i.preco * i.unidades_total() as f64).sum();
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            widgets::numero(ui, &p, &milhar(necessarios), "pedidos (= clientes) necessários", p.acento);
            widgets::numero(
                ui,
                &p,
                &milhar(disponiveis),
                "clientes aptos com vendedor",
                if disponiveis >= necessarios { p.ok } else { p.erro },
            );
            widgets::numero(ui, &p, &format!("R$ {}", brl(valor)), "valor total bonificado", p.acento2);
        });
        ui.add_space(10.0);
        cartao(ui, &p, |ui| {
            ui.set_width(ui.available_width());
            titulo_secao(ui, &p, "A cascata");
            ui.label(
                RichText::new("A meta é de clientes: cada produto entra em todos os pedidos até atingir a meta de clientes; aí ele sai e os outros seguem.")
                    .color(p.fraco),
            );
            ui.add_space(8.0);
            widgets::grafico_cascata(ui, &p, &self.cfg.itens, &fases, disponiveis);
            ui.add_space(6.0);
            for (i, f) in fases.iter().enumerate() {
                let nomes: Vec<String> = f.itens.iter().map(|k| self.cfg.itens[*k].categoria.clone()).collect();
                let mut nomes_unicos = nomes.clone();
                nomes_unicos.dedup();
                ui.horizontal_wrapped(|ui| {
                    widgets::pilula(ui, &format!("Fase {}", i + 1), p.acento);
                    ui.label(RichText::new(format!("pedidos {} a {}", milhar(f.de as usize), milhar(f.ate as usize))).strong());
                    ui.label(RichText::new(format!("({} pedidos) →", milhar(f.pedidos() as usize))).color(p.fraco));
                    let produtos: Vec<String> = f
                        .itens
                        .iter()
                        .map(|k| {
                            let it = &self.cfg.itens[*k];
                            format!("{} ×{}", it.nome, it.qtd_por_pedido)
                        })
                        .collect();
                    ui.label(produtos.join("  +  "));
                });
            }
        });
        if disponiveis < necessarios && disponiveis > 0 {
            ui.add_space(8.0);
            widgets::aviso(
                ui,
                &p,
                p.erro,
                "⚠",
                &format!(
                    "Faltam clientes: o plano precisa de {} pedidos e só há {} clientes aptos com vendedor. Marque mais ramos, inclua clientes sem vendedor ou revise a peneira.",
                    milhar(necessarios),
                    milhar(disponiveis)
                ),
            );
        }
    }

    fn selecionar_produto(&mut self, cod: i64, precos: &std::collections::HashMap<i64, crate::core::ProdutoBase>) {
        self.form.codigo = cod;
        match precos.get(&cod) {
            Some(pb) => {
                self.form.nome = pb.nome.clone();
                self.form.preco = pb.preco;
                if self.form.categoria.trim().is_empty() || self.form.editando.is_none() {
                    self.form.categoria = pb.nome.split_whitespace().next().unwrap_or("").to_string();
                }
                self.form.achado_364 = Some(true);
            }
            None => {
                self.form.achado_364 = Some(false);
            }
        }
    }

    fn limpar_form(&mut self) {
        self.form = super::FormProduto {
            meta: 100,
            qtd: 3,
            ..Default::default()
        };
    }

    // =======================================================================
    // 3 · Vendedores

    pub(super) fn etapa_vendedores(&mut self, ui: &mut Ui) {
        let p = self.p();
        let c = self.calculo.clone();
        let total_aptos = self.peneira.as_ref().map(|x| x.aptos.len()).unwrap_or(0);

        ui.horizontal(|ui| {
            widgets::numero(ui, &p, &milhar(total_aptos), "clientes aptos", p.acento2);
            widgets::numero(ui, &p, &milhar(c.com_vendedor.len()), "seguem com vendedor", p.ok);
            widgets::numero(
                ui,
                &p,
                &milhar(c.sem_vendedor),
                "sem vendedor na 3315",
                if c.sem_vendedor > 0 { p.aviso } else { p.fraco },
            );
        });
        ui.add_space(10.0);
        cartao(ui, &p, |ui| {
            ui.set_width(ui.available_width());
            titulo_secao(ui, &p, "Regras");
            ui.checkbox(
                &mut self.cfg.incluir_sem_vendedor,
                "Incluir clientes que não aparecem na 3315 (vão para o grupo \"SEM VENDEDOR\")",
            );
            ui.label(
                RichText::new("Normalmente são redes, farmácias e contas de outro canal. Por padrão ficam de fora: sem RCA não dá para digitar o pedido.")
                    .size(12.5)
                    .color(p.fraco),
            );
            ui.add_space(4.0);
            ui.checkbox(
                &mut self.cfg.so_atende_reckitt,
                "Só clientes com \"Atende Reckitt? = S\" na 3315",
            );
            if self.cfg.so_atende_reckitt {
                ui.label(
                    RichText::new(format!("{} cliente(s) saíram por essa regra.", milhar(c.fora_atende)))
                        .size(12.5)
                        .color(p.fraco),
                );
            }
        });
        ui.add_space(10.0);

        // vendedores
        let mut por_vend: std::collections::BTreeMap<(String, String), (usize, usize)> = std::collections::BTreeMap::new();
        for cv in &c.com_vendedor {
            por_vend
                .entry((cv.vendedor.nome.trim().to_string(), cv.vendedor.codigo.clone()))
                .or_default()
                .0 += 1;
        }
        for pd in &c.plano.pedidos {
            if let Some(v) = por_vend.get_mut(&(pd.vendedor.nome.trim().to_string(), pd.vendedor.codigo.clone())) {
                v.1 += 1;
            }
        }
        cartao(ui, &p, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                titulo_secao(ui, &p, &format!("{} vendedores", por_vend.len()));
                ui.add_space(10.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.busca_vendedor)
                        .hint_text("🔍 buscar vendedor")
                        .desired_width(220.0),
                );
            });
            let maior = por_vend.values().map(|v| v.0).max().unwrap_or(1).max(1);
            let busca = self.busca_vendedor.trim().to_string();
            let linhas: Vec<(&(String, String), &(usize, usize))> = por_vend
                .iter()
                .filter(|(k, _)| contem(&format!("{} {}", k.0, k.1), &busca))
                .collect();
            TableBuilder::new(ui)
                .id_salt("t_vend")
                .striped(true)
                .max_scroll_height(420.0)
                .column(Column::exact(80.0))
                .column(Column::remainder().at_least(240.0).clip(true))
                .column(Column::exact(110.0))
                .column(Column::exact(110.0))
                .column(Column::exact(220.0))
                .header(24.0, |mut h| {
                    for t in ["Cód. RCA", "Vendedor", "Clientes aptos", "No plano atual", ""] {
                        h.col(|ui| {
                            ui.label(RichText::new(t).strong().color(p.fraco));
                        });
                    }
                })
                .body(|body| {
                    body.rows(26.0, linhas.len(), |mut row| {
                        let ((nome, cod), (n, no_plano)) = linhas[row.index()];
                        row.col(|ui| {
                            ui.label(cod);
                        });
                        row.col(|ui| {
                            ui.label(nome);
                        });
                        row.col(|ui| {
                            ui.label(milhar(*n));
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(milhar(*no_plano)).color(if *no_plano > 0 { p.acento } else { p.fraco }));
                        });
                        row.col(|ui| {
                            let (r, _) = ui.allocate_exact_size(vec2(200.0, 10.0), egui::Sense::hover());
                            ui.painter().rect_filled(r, 4, p.cartao_alto);
                            let w = 200.0 * (*n as f32 / maior as f32);
                            ui.painter().rect_filled(
                                egui::Rect::from_min_size(r.min, vec2(w, 10.0)),
                                4,
                                p.acento.linear_multiply(0.8),
                            );
                        });
                    });
                });
        });
    }

    // =======================================================================
    // 4 · Ramos e divisão

    pub(super) fn etapa_ramos(&mut self, ui: &mut Ui) {
        let p = self.p();
        let c = self.calculo.clone();
        cartao(ui, &p, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                titulo_secao(ui, &p, &format!("Ramos na lista ({})", c.ramos.len()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button("desmarcar todos").clicked() {
                        self.cfg.ramos_fora = c.ramos.keys().cloned().collect();
                    }
                    if ui.small_button("marcar todos").clicked() {
                        self.cfg.ramos_fora.clear();
                    }
                });
            });
            ui.add_space(4.0);
            let mut ramos: Vec<(&String, &usize)> = c.ramos.iter().collect();
            ramos.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
            let largura = ui.available_width();
            let por_linha = ((largura / 290.0).floor() as usize).max(1);
            let w = largura / por_linha as f32 - 8.0;
            for linha in ramos.chunks(por_linha) {
                ui.horizontal(|ui| {
                    for (ramo, n) in linha {
                        let marcado = !self.cfg.ramos_fora.contains(ramo);
                        if widgets::chip_ramo(ui, &p, marcado, ramo, **n, w) {
                            if marcado {
                                self.cfg.ramos_fora.push((*ramo).clone());
                            } else {
                                self.cfg.ramos_fora.retain(|x| x != *ramo);
                            }
                        }
                    }
                });
            }
        });
        ui.add_space(10.0);
        cartao(ui, &p, |ui| {
            ui.set_width(ui.available_width());
            titulo_secao(ui, &p, "Divisão do trabalho");
            egui::Grid::new("div")
                .num_columns(2)
                .spacing(vec2(14.0, 10.0))
                .show(ui, |ui| {
                    ui.label("Quantas pessoas vão digitar?");
                    ui.horizontal(|ui| {
                        if ui.button("−").clicked() && self.cfg.pessoas > 1 {
                            self.cfg.pessoas -= 1;
                        }
                        ui.add(egui::DragValue::new(&mut self.cfg.pessoas).range(1..=50).speed(0.1));
                        if ui.button("+").clicked() && self.cfg.pessoas < 50 {
                            self.cfg.pessoas += 1;
                        }
                        ui.label(RichText::new("os pedidos de um vendedor nunca são divididos entre listas").color(p.fraco));
                    });
                    ui.end_row();
                    ui.label("Quem recebe primeiro?");
                    egui::ComboBox::from_id_salt("prioridade")
                        .width(420.0)
                        .selected_text(self.cfg.prioridade.texto())
                        .show_ui(ui, |ui| {
                            for pr in plano::Prioridade::TODAS {
                                ui.selectable_value(&mut self.cfg.prioridade, pr, pr.texto());
                            }
                        });
                    ui.end_row();
                });
        });
        ui.add_space(10.0);
        let necessarios = plano::pedidos_necessarios(&self.cfg.itens) as usize;
        ui.horizontal(|ui| {
            widgets::numero(
                ui,
                &p,
                &milhar(c.selecionados.len()),
                "clientes nos ramos marcados",
                p.acento2,
            );
            widgets::numero(
                ui,
                &p,
                &milhar(c.plano.pedidos.len()),
                &format!("pedidos no plano (precisa {})", milhar(necessarios)),
                p.acento,
            );
            let vend: std::collections::HashSet<&str> = c.plano.pedidos.iter().map(|x| x.vendedor.codigo.as_str()).collect();
            widgets::numero(ui, &p, &milhar(vend.len()), "vendedores envolvidos", p.ok);
        });
        ui.add_space(8.0);
        if c.plano.metas_batidas() {
            widgets::aviso(ui, &p, p.ok, "✔", "Todas as metas batem com os clientes selecionados.");
        } else {
            let falta: Vec<String> = self
                .cfg
                .itens
                .iter()
                .zip(c.plano.faltando.iter())
                .filter(|(_, f)| **f > 0)
                .map(|(it, f)| format!("{} ({} clientes)", it.nome, milhar(*f as usize)))
                .collect();
            widgets::aviso(
                ui,
                &p,
                p.erro,
                "⚠",
                &format!("Não há clientes suficientes nos ramos marcados. Fica faltando: {}. Marque mais ramos ou inclua clientes sem vendedor na etapa 3.", falta.join(", ")),
            );
        }
        if self.cfg.pessoas > 1 {
            let vend: std::collections::HashSet<&str> = c.plano.pedidos.iter().map(|x| x.vendedor.codigo.as_str()).collect();
            if vend.len() < self.cfg.pessoas && !vend.is_empty() {
                ui.add_space(6.0);
                widgets::aviso(
                    ui,
                    &p,
                    p.aviso,
                    "ℹ",
                    &format!(
                        "Só há {} vendedor(es) no plano, então algumas listas vão ficar vazias.",
                        vend.len()
                    ),
                );
            }
        }
    }

    // =======================================================================
    // 5 · Plano final

    pub(super) fn etapa_plano(&mut self, ui: &mut Ui) {
        let p = self.p();
        let c = self.calculo.clone();
        let itens = self.cfg.itens.clone();

        cartao(ui, &p, |ui| {
            ui.set_width(ui.available_width());
            titulo_secao(ui, &p, "Metas");
            ui.horizontal_wrapped(|ui| {
                for (k, it) in itens.iter().enumerate() {
                    let env = c.plano.enviado.get(k).copied().unwrap_or(0);
                    let cor = if env >= it.meta { p.ok } else { p.erro };
                    widgets::pilula(
                        ui,
                        &format!(
                            "{} · {} / {} clientes · {} un",
                            it.categoria,
                            milhar(env as usize),
                            milhar(it.meta as usize),
                            milhar(env as usize * it.qtd_por_pedido.max(1) as usize)
                        ),
                        cor,
                    );
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let pode = !c.plano.pedidos.is_empty();
                if ui
                    .add_enabled_ui(pode, |ui| widgets::botao_primario(ui, &p, "⬇  Exportar para Excel"))
                    .inner
                    .clicked()
                {
                    self.exportar(&c);
                }
                if cfg!(windows) && ui.button("📂 Salvar em outra pasta…").clicked() {
                    if let Some(d) = escolher_pasta(&self.cfg.pasta) {
                        self.cfg.pasta_saida = d.display().to_string();
                        self.exportar(&c);
                    }
                }
                if let Some(d) = self.ultima_exportacao.clone() {
                    if ui.button("Abrir pasta exportada").clicked() {
                        abrir_no_explorer(&d);
                    }
                }
                if ui
                    .button("⌨  Digitar no WinThor automaticamente")
                    .on_hover_text("Abre a digitação automática (rotina 316) com este plano")
                    .clicked()
                {
                    self.cfg.auto.fonte_316 = super::automacao::Fonte316::Plano;
                    self.auto.rotina = super::automacao::Rotina::R316;
                    self.etapa = super::Etapa::Automacao;
                }
            });
            ui.label(
                RichText::new("Gera o Plano completo (resumo + uma aba por digitador + clientes aptos + removidos) e um arquivo separado para cada digitador.")
                    .size(12.5)
                    .color(p.fraco),
            );
        });
        ui.add_space(12.0);

        let largura = ui.available_width();
        let por_linha = ((largura / 340.0).floor() as usize).clamp(1, 4);
        let w = largura / por_linha as f32 - 12.0;
        for linha in c.listas.chunks(por_linha) {
            ui.horizontal_top(|ui| {
                for l in linha {
                    let valor: f64 = l
                        .grupos
                        .iter()
                        .flat_map(|g| g.pedidos.iter())
                        .map(|i| c.plano.pedidos[*i].valor(&itens))
                        .sum();
                    egui::Frame::new()
                        .fill(p.cartao)
                        .stroke(egui::Stroke::new(1.0, p.borda))
                        .corner_radius(egui::CornerRadius::same(12))
                        .inner_margin(egui::Margin::same(14))
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(w - 30.0);
                                ui.horizontal(|ui| {
                                    ui.label(widgets::forte(format!("Digitador {}", l.numero), 18.0));
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        widgets::pilula(ui, &format!("{} pedidos", milhar(l.pedidos())), p.acento);
                                    });
                                });
                                ui.label(
                                    RichText::new(format!(
                                        "{} vendedores · {} linhas · R$ {}",
                                        l.grupos.len(),
                                        milhar(l.linhas()),
                                        brl(valor)
                                    ))
                                    .color(p.fraco),
                                );
                                ui.add_space(4.0);
                                for g in &l.grupos {
                                    ui.horizontal(|ui| {
                                        ui.add(egui::Label::new(RichText::new(g.vendedor.nome.trim()).size(13.0)).truncate());
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            ui.label(RichText::new(milhar(g.pedidos.len())).size(13.0).color(p.acento));
                                        });
                                    });
                                }
                            })
                        });
                }
            });
            ui.add_space(10.0);
        }

        ui.add_space(6.0);
        for l in &c.listas {
            egui::CollapsingHeader::new(RichText::new(format!("Pedidos do digitador {}", l.numero)).strong())
                .id_salt(("ped", l.numero))
                .show(ui, |ui| {
                    let mut linhas: Vec<(&crate::core::plano::Pedido, usize, u32)> = vec![];
                    for g in &l.grupos {
                        for &ip in &g.pedidos {
                            let pd = &c.plano.pedidos[ip];
                            for (k, q) in &pd.linhas {
                                linhas.push((pd, *k, *q));
                            }
                        }
                    }
                    TableBuilder::new(ui)
                        .id_salt(("tp", l.numero))
                        .striped(true)
                        .max_scroll_height(360.0)
                        .column(Column::exact(60.0))
                        .column(Column::exact(200.0).clip(true))
                        .column(Column::exact(80.0))
                        .column(Column::remainder().at_least(180.0).clip(true))
                        .column(Column::exact(260.0).clip(true))
                        .column(Column::exact(50.0))
                        .header(24.0, |mut h| {
                            for t in ["Pedido", "Vendedor", "Cliente", "Nome", "Produto", "Qtd"] {
                                h.col(|ui| {
                                    ui.label(RichText::new(t).strong().color(p.fraco));
                                });
                            }
                        })
                        .body(|body| {
                            body.rows(22.0, linhas.len(), |mut row| {
                                let (pd, k, q) = linhas[row.index()];
                                row.col(|ui| {
                                    ui.label(RichText::new(format!("#{}", pd.numero)).color(p.fraco));
                                });
                                row.col(|ui| {
                                    ui.label(pd.vendedor.nome.trim());
                                });
                                row.col(|ui| {
                                    ui.label(pd.cliente.codigo.to_string());
                                });
                                row.col(|ui| {
                                    ui.label(&pd.cliente.nome);
                                });
                                row.col(|ui| {
                                    ui.label(&itens[k].nome);
                                });
                                row.col(|ui| {
                                    ui.label(q.to_string());
                                });
                            });
                        });
                });
        }
    }

    fn exportar(&mut self, c: &super::Calculo) {
        let Some(pn) = &self.peneira else { return };
        let pasta = if !self.cfg.pasta_saida.trim().is_empty() && Path::new(self.cfg.pasta_saida.trim()).is_dir() {
            PathBuf::from(self.cfg.pasta_saida.trim())
        } else if Path::new(self.cfg.pasta.trim()).is_dir() {
            PathBuf::from(self.cfg.pasta.trim())
        } else {
            std::env::temp_dir()
        };
        let ramos: Vec<String> = c.ramos.keys().filter(|r| !self.cfg.ramos_fora.contains(r)).cloned().collect();
        let e = crate::core::exportar::Exportacao {
            itens: &self.cfg.itens,
            plano: &c.plano,
            listas: &c.listas,
            peneira: pn,
            aptos: &c.com_vendedor,
            ramos: &ramos,
        };
        match crate::core::exportar::exportar(&e, &pasta) {
            Ok(d) => {
                self.erro = None;
                self.notificar(format!("Exportado ✔  {}", d.display()));
                abrir_no_explorer(&d);
                self.ultima_exportacao = Some(d);
            }
            Err(err) => self.erro = Some(err),
        }
    }
}
