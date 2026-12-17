//! Peças visuais reutilizáveis: cartões, números grandes, logo, funil e o
//! gráfico da cascata.

use super::tema::{mistura, Paleta};
use crate::core::{milhar, plano::Fase, ItemMeta};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Rect, RichText, Sense, Stroke, Ui};

pub const FORTE: &str = "forte";

/// Texto em Inter SemiBold.
pub fn forte(t: impl Into<String>, tamanho: f32) -> RichText {
    RichText::new(t.into())
        .size(tamanho)
        .family(egui::FontFamily::Name(FORTE.into()))
}

pub fn cartao<R>(ui: &mut Ui, p: &Paleta, conteudo: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(p.cartao)
        .stroke(Stroke::new(1.0, p.borda))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::same(16))
        .show(ui, conteudo)
        .inner
}

pub fn titulo_secao(ui: &mut Ui, p: &Paleta, t: &str) {
    ui.label(forte(t.to_uppercase(), 11.0).color(p.fraco).extra_letter_spacing(1.2));
}

/// Número grande com legenda embaixo.
pub fn numero(ui: &mut Ui, p: &Paleta, valor: &str, legenda: &str, cor: Color32) {
    egui::Frame::new()
        .fill(p.cartao)
        .stroke(Stroke::new(1.0, p.borda))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_min_width(150.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(forte(valor, 26.0).color(cor));
                ui.label(RichText::new(legenda).size(12.0).color(p.fraco));
            });
        });
}

pub fn botao_primario(ui: &mut Ui, p: &Paleta, texto: &str) -> egui::Response {
    ui.add(
        egui::Button::new(forte(texto, 14.5).color(p.sobre_acento))
            .fill(p.acento)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(9))
            .min_size(vec2(0.0, 34.0)),
    )
}

pub fn pilula(ui: &mut Ui, texto: &str, cor: Color32) {
    egui::Frame::new()
        .fill(cor.linear_multiply(0.16))
        .corner_radius(CornerRadius::same(20))
        .inner_margin(egui::Margin::symmetric(10, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(texto).size(12.5).color(cor));
        });
}

pub fn aviso(ui: &mut Ui, p: &Paleta, cor: Color32, icone: &str, texto: &str) {
    egui::Frame::new()
        .fill(cor.linear_multiply(0.10))
        .stroke(Stroke::new(1.0, cor.linear_multiply(0.5)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(12, 9))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(icone).color(cor).strong());
                ui.label(RichText::new(texto).color(p.texto));
            });
        });
}

/// Logo: degraus de uma cascata, cada um mais largo, com gotas.
pub fn logo(ui: &mut Ui, p: &Paleta, tamanho: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(tamanho, tamanho), Sense::hover());
    pintar_logo(ui.painter(), rect, p.acento, p.acento2, p.fundo);
}

pub fn pintar_logo(pt: &egui::Painter, rect: Rect, a: Color32, b: Color32, fundo: Color32) {
    let s = rect.width();
    pt.rect_filled(rect, CornerRadius::same((s * 0.24) as u8), mistura(fundo, a, 0.12));
    let degraus = 4;
    for i in 0..degraus {
        let t = i as f32 / (degraus - 1) as f32;
        let cor = mistura(a, b, t);
        let x0 = rect.left() + s * (0.16 + 0.12 * i as f32);
        let y0 = rect.top() + s * (0.18 + 0.17 * i as f32);
        let r = Rect::from_min_max(pos2(x0, y0), pos2(rect.right() - s * 0.14, y0 + s * 0.11));
        pt.rect_filled(r, CornerRadius::same((s * 0.05) as u8), cor);
    }
}

/// Funil horizontal da peneira.
pub fn funil(ui: &mut Ui, p: &Paleta, total: usize, passos: &[(&str, usize)], aptos: usize) {
    let largura = ui.available_width();
    let altura_linha = 30.0;
    let n = passos.len() + 2;
    let (rect, _) = ui.allocate_exact_size(vec2(largura, altura_linha * n as f32), Sense::hover());
    let pt = ui.painter_at(rect);
    let rotulo_w = 290.0_f32.min(largura * 0.42);
    let barra_x = rect.left() + rotulo_w;
    let barra_w = (rect.right() - barra_x - 70.0).max(40.0);
    let escala = |v: usize| barra_w * (v as f32 / total.max(1) as f32);
    let fonte = FontId::proportional(13.5);

    let mut restante = total;
    let linha = |i: usize, rot: &str, inicio: usize, tam: usize, cor: Color32, sinal: &str| {
        let y = rect.top() + i as f32 * altura_linha + altura_linha / 2.0;
        pt.text(pos2(rect.left(), y), Align2::LEFT_CENTER, rot, fonte.clone(), p.texto);
        let trilho = Rect::from_min_max(pos2(barra_x, y - 9.0), pos2(barra_x + barra_w, y + 9.0));
        pt.rect_filled(trilho, CornerRadius::same(5), p.cartao_alto);
        let x0 = barra_x + escala(inicio);
        let r = Rect::from_min_max(pos2(x0, y - 9.0), pos2(x0 + escala(tam).max(2.0), y + 9.0));
        pt.rect_filled(r, CornerRadius::same(5), cor);
        pt.text(
            pos2(barra_x + barra_w + 10.0, y),
            Align2::LEFT_CENTER,
            format!("{sinal}{}", milhar(tam)),
            FontId::proportional(14.0),
            if sinal == "−" { p.fraco } else { cor },
        );
    };
    linha(0, "Clientes atendidos no mês (322 Total)", 0, total, p.acento2, "");
    for (i, (rot, qtd)) in passos.iter().enumerate() {
        restante = restante.saturating_sub(*qtd);
        linha(i + 1, rot, restante, *qtd, p.erro.linear_multiply(0.75), "−");
    }
    linha(n - 1, "Clientes aptos para bonificação", 0, aptos, p.ok, "");
}

/// O gráfico da cascata: uma barra por produto, do pedido 1 até onde a
/// meta dele bate, com as fases marcadas.
pub fn grafico_cascata(ui: &mut Ui, p: &Paleta, itens: &[ItemMeta], fases: &[Fase], disponiveis: usize) {
    let total = fases.last().map(|f| f.ate).unwrap_or(0).max(1);
    let largura = ui.available_width();
    let linha_h = 34.0;
    let topo = 26.0;
    let altura = topo + linha_h * itens.len() as f32 + 34.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(largura, altura), Sense::hover());
    let pt = ui.painter_at(rect);
    let rot_w = 250.0_f32.min(largura * 0.35);
    let x0 = rect.left() + rot_w;
    let w = rect.right() - x0 - 12.0;
    let xp = |n: f32| x0 + w * (n / total as f32);

    // Fases (faixas de fundo alternadas)
    for (i, f) in fases.iter().enumerate() {
        let r = Rect::from_min_max(
            pos2(xp(f.de as f32 - 1.0), rect.top() + topo - 6.0),
            pos2(xp(f.ate as f32), rect.bottom() - 30.0),
        );
        if i % 2 == 0 {
            pt.rect_filled(r, CornerRadius::same(6), p.cartao_alto);
        }
        pt.text(
            pos2(r.center().x, rect.top() + 8.0),
            Align2::CENTER_CENTER,
            format!("Fase {}", i + 1),
            FontId::proportional(11.5),
            p.fraco,
        );
    }
    for (k, it) in itens.iter().enumerate() {
        let y = rect.top() + topo + k as f32 * linha_h + linha_h / 2.0;
        let cor = p.series[k % p.series.len()];
        let nome = if it.nome.chars().count() > 30 {
            format!("{}…", it.nome.chars().take(29).collect::<String>())
        } else {
            it.nome.clone()
        };
        pt.circle_filled(pos2(rect.left() + 6.0, y), 5.0, cor);
        pt.text(
            pos2(rect.left() + 18.0, y),
            Align2::LEFT_CENTER,
            nome,
            FontId::proportional(13.0),
            p.texto,
        );
        let fim = it.pedidos_necessarios() as f32;
        let r = Rect::from_min_max(pos2(xp(0.0), y - 10.0), pos2(xp(fim), y + 10.0));
        pt.rect_filled(r, CornerRadius::same(6), cor.linear_multiply(0.85));
        let txt = format!(
            "{} un · {} pedidos",
            milhar(it.meta as usize),
            milhar(it.pedidos_necessarios() as usize)
        );
        let galeria = pt.layout_no_wrap(txt.clone(), FontId::proportional(12.0), p.sobre_acento);
        if galeria.size().x + 16.0 < r.width() {
            pt.text(
                pos2(r.left() + 8.0, y),
                Align2::LEFT_CENTER,
                txt,
                FontId::proportional(12.0),
                Color32::from_black_alpha(220),
            );
        } else {
            pt.text(
                pos2(r.right() + 6.0, y),
                Align2::LEFT_CENTER,
                txt,
                FontId::proportional(12.0),
                p.fraco,
            );
        }
    }
    // eixo
    let ey = rect.bottom() - 22.0;
    pt.line_segment([pos2(x0, ey), pos2(x0 + w, ey)], Stroke::new(1.0, p.borda));
    let mut marcas: Vec<u32> = vec![1];
    marcas.extend(fases.iter().map(|f| f.ate));
    let mut ultimo_x = f32::MIN;
    for m in marcas {
        let x = xp(m as f32);
        if x - ultimo_x < 44.0 {
            continue;
        }
        ultimo_x = x;
        pt.line_segment([pos2(x, ey - 4.0), pos2(x, ey + 4.0)], Stroke::new(1.0, p.fraco));
        pt.text(
            pos2(x, ey + 12.0),
            Align2::CENTER_CENTER,
            milhar(m as usize),
            FontId::proportional(11.5),
            p.fraco,
        );
    }
    // limite de clientes disponíveis
    if disponiveis > 0 && (disponiveis as u32) < total {
        let x = xp(disponiveis as f32);
        pt.line_segment([pos2(x, rect.top() + topo - 8.0), pos2(x, ey)], Stroke::new(2.0, p.erro));
        pt.text(
            pos2(x - 4.0, rect.top() + topo - 12.0),
            Align2::RIGHT_BOTTOM,
            "clientes acabam aqui",
            FontId::proportional(11.5),
            p.erro,
        );
    }
    let _ = resp;
}

/// Chip de ramo: clicável, mostra se está marcado e quantos clientes tem.
pub fn chip_ramo(ui: &mut Ui, p: &Paleta, marcado: bool, nome: &str, qtd: usize, largura: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(largura, 40.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let pt = ui.painter();
    let (fundo, borda) = if marcado {
        (mistura(p.cartao, p.acento, 0.16), p.acento.linear_multiply(0.7))
    } else if resp.hovered() {
        (p.cartao_alto, p.fraco)
    } else {
        (p.cartao_alto, p.borda)
    };
    pt.rect(
        rect,
        CornerRadius::same(10),
        fundo,
        Stroke::new(1.0, borda),
        egui::StrokeKind::Inside,
    );
    let c = pos2(rect.left() + 20.0, rect.center().y);
    if marcado {
        pt.circle_filled(c, 9.0, p.acento);
        pt.text(c, Align2::CENTER_CENTER, "✔", FontId::proportional(11.0), p.sobre_acento);
    } else {
        pt.circle_stroke(c, 8.5, Stroke::new(1.5, p.fraco));
    }
    let max_txt = rect.width() - 96.0;
    let cor_txt = if marcado { p.texto } else { p.fraco };
    let largura = |t: &str| pt.layout_no_wrap(t.to_string(), FontId::proportional(14.0), cor_txt).size().x;
    let mut nome_vis = nome.to_string();
    if largura(&nome_vis) > max_txt {
        let mut chars: Vec<char> = nome.chars().collect();
        while chars.len() > 1 && largura(&format!("{}…", chars.iter().collect::<String>())) > max_txt {
            chars.pop();
        }
        nome_vis = format!("{}…", chars.iter().collect::<String>().trim_end());
    }
    pt.text(
        pos2(rect.left() + 38.0, rect.center().y),
        Align2::LEFT_CENTER,
        nome_vis,
        FontId::proportional(14.0),
        if marcado { p.texto } else { p.fraco },
    );
    pt.text(
        pos2(rect.right() - 14.0, rect.center().y),
        Align2::RIGHT_CENTER,
        milhar(qtd),
        FontId::new(14.0, egui::FontFamily::Name(FORTE.into())),
        if marcado { p.acento } else { p.fraco },
    );
    resp.on_hover_text(nome).clicked()
}
