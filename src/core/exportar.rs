//! Exporta o plano final para Excel: um arquivo completo (resumo + uma aba
//! por digitador + clientes aptos + removidos) e um arquivo por digitador.

use super::divisao::ListaDigitador;
use super::peneira::ResultadoPeneira;
use super::plano::{ClienteVendedor, PlanoCascata};
use super::ItemMeta;
use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Workbook, Worksheet, XlsxError};
use std::path::{Path, PathBuf};

pub struct Exportacao<'a> {
    pub itens: &'a [ItemMeta],
    pub plano: &'a PlanoCascata,
    pub listas: &'a [ListaDigitador],
    pub peneira: &'a ResultadoPeneira,
    pub aptos: &'a [ClienteVendedor],
    pub ramos: &'a [String],
}

struct Estilos {
    titulo: Format,
    sub: Format,
    cab: Format,
    txt: Format,
    num: Format,
    din: Format,
    din_b: Format,
    num_b: Format,
    txt_b: Format,
    check: Format,
    sep: Format,
}

fn estilos() -> Estilos {
    let borda = Color::RGB(0xD5DCE6);
    let base = Format::new().set_border(FormatBorder::Thin).set_border_color(borda);
    Estilos {
        titulo: Format::new()
            .set_bold()
            .set_font_size(16)
            .set_font_color(Color::RGB(0x0E7490)),
        sub: Format::new().set_italic().set_font_color(Color::RGB(0x64748B)),
        cab: Format::new()
            .set_bold()
            .set_font_color(Color::White)
            .set_background_color(Color::RGB(0x0E7490))
            .set_border(FormatBorder::Thin)
            .set_border_color(Color::RGB(0x0B5C72))
            .set_align(FormatAlign::Center)
            .set_align(FormatAlign::VerticalCenter)
            .set_text_wrap(),
        txt: base.clone(),
        num: base.clone().set_num_format("0").set_align(FormatAlign::Center),
        din: base.clone().set_num_format("R$ #,##0.00"),
        din_b: base
            .clone()
            .set_num_format("R$ #,##0.00")
            .set_bold()
            .set_background_color(Color::RGB(0xE0F2F1)),
        num_b: base
            .clone()
            .set_num_format("#,##0")
            .set_bold()
            .set_background_color(Color::RGB(0xE0F2F1)),
        txt_b: base.clone().set_bold().set_background_color(Color::RGB(0xE0F2F1)),
        check: base.clone().set_align(FormatAlign::Center),
        sep: Format::new()
            .set_bold()
            .set_font_color(Color::RGB(0x0B5C72))
            .set_background_color(Color::RGB(0xCFFAFE))
            .set_border(FormatBorder::Thin)
            .set_border_color(borda),
    }
}

const COLS_DIGITADOR: [(&str, f64); 13] = [
    ("Pedido", 8.0),
    ("Cód. RCA", 9.0),
    ("Vendedor", 34.0),
    ("Cód. cliente", 11.0),
    ("Cliente", 38.0),
    ("Ramo", 20.0),
    ("Cód. produto", 11.0),
    ("Produto", 40.0),
    ("Categoria", 14.0),
    ("Qtd", 6.0),
    ("Preço un.", 11.0),
    ("Total", 12.0),
    ("Digitado", 9.0),
];

fn aba_digitador(ws: &mut Worksheet, e: &Exportacao, lista: &ListaDigitador, est: &Estilos) -> Result<(), XlsxError> {
    ws.set_name(format!("Digitador {}", lista.numero))?;
    ws.set_tab_color(Color::RGB(0x14B8A6));
    ws.write_string_with_format(0, 0, format!("Digitador {} — bonificações", lista.numero), &est.titulo)?;
    let valor: f64 = lista
        .grupos
        .iter()
        .flat_map(|g| g.pedidos.iter())
        .map(|i| e.plano.pedidos[*i].valor(e.itens))
        .sum();
    ws.write_string_with_format(
        1,
        0,
        format!(
            "{} vendedor(es) · {} pedidos · {} linhas de item · R$ {}",
            lista.grupos.len(),
            lista.pedidos(),
            lista.linhas(),
            super::brl(valor)
        ),
        &est.sub,
    )?;
    let cab = 3;
    for (c, (t, w)) in COLS_DIGITADOR.iter().enumerate() {
        ws.write_string_with_format(cab, c as u16, *t, &est.cab)?;
        ws.set_column_width(c as u16, *w)?;
    }
    ws.set_row_height(cab, 22)?;
    let mut r = cab + 1;
    for g in &lista.grupos {
        let n_ped = g.pedidos.len();
        let v: f64 = g.pedidos.iter().map(|i| e.plano.pedidos[*i].valor(e.itens)).sum();
        ws.merge_range(
            r,
            0,
            r,
            (COLS_DIGITADOR.len() - 1) as u16,
            &format!("▸ {} — {} pedido(s) · R$ {}", g.vendedor.rotulo(), n_ped, super::brl(v)),
            &est.sep,
        )?;
        r += 1;
        for &ip in &g.pedidos {
            let p = &e.plano.pedidos[ip];
            for (k, q) in &p.linhas {
                let it = &e.itens[*k];
                ws.write_number_with_format(r, 0, p.numero as f64, &est.num)?;
                ws.write_string_with_format(r, 1, &p.vendedor.codigo, &est.txt)?;
                ws.write_string_with_format(r, 2, p.vendedor.nome.trim(), &est.txt)?;
                ws.write_number_with_format(r, 3, p.cliente.codigo as f64, &est.num)?;
                ws.write_string_with_format(r, 4, &p.cliente.nome, &est.txt)?;
                ws.write_string_with_format(r, 5, &p.cliente.ramo, &est.txt)?;
                ws.write_number_with_format(r, 6, it.codigo as f64, &est.num)?;
                ws.write_string_with_format(r, 7, &it.nome, &est.txt)?;
                ws.write_string_with_format(r, 8, &it.categoria, &est.txt)?;
                ws.write_number_with_format(r, 9, *q as f64, &est.num)?;
                ws.write_number_with_format(r, 10, it.preco, &est.din)?;
                ws.write_number_with_format(r, 11, it.preco * *q as f64, &est.din)?;
                ws.write_string_with_format(r, 12, "☐", &est.check)?;
                r += 1;
            }
        }
    }
    ws.set_freeze_panes(cab + 1, 0)?;
    ws.set_landscape();
    Ok(())
}

fn aba_resumo(ws: &mut Worksheet, e: &Exportacao, est: &Estilos) -> Result<(), XlsxError> {
    ws.set_name("Resumo")?;
    ws.set_tab_color(Color::RGB(0x0E7490));
    ws.write_string_with_format(0, 0, "Cascata — plano de bonificações", &est.titulo)?;
    ws.write_string_with_format(
        1,
        0,
        format!("Gerado em {}", chrono::Local::now().format("%d/%m/%Y às %H:%M")),
        &est.sub,
    )?;
    for (c, w) in [12.0, 44.0, 16.0, 14.0, 11.0, 11.0, 10.0, 11.0, 12.0, 14.0]
        .iter()
        .enumerate()
    {
        ws.set_column_width(c as u16, *w)?;
    }

    // Metas
    let mut r = 3;
    ws.write_string_with_format(r, 0, "Metas por produto", &est.sep)?;
    r += 1;
    for (c, t) in [
        "Cód. produto",
        "Produto",
        "Categoria",
        "Meta (clientes)",
        "Atendidos",
        "Faltaram",
        "Un/pedido",
        "Unidades",
        "Preço un.",
        "Valor enviado",
    ]
    .iter()
    .enumerate()
    {
        ws.write_string_with_format(r, c as u16, *t, &est.cab)?;
    }
    r += 1;
    let mut tot = 0.0;
    for (k, it) in e.itens.iter().enumerate() {
        let env = e.plano.enviado.get(k).copied().unwrap_or(0);
        let falt = e.plano.faltando.get(k).copied().unwrap_or(0);
        ws.write_number_with_format(r, 0, it.codigo as f64, &est.num)?;
        ws.write_string_with_format(r, 1, &it.nome, &est.txt)?;
        ws.write_string_with_format(r, 2, &it.categoria, &est.txt)?;
        ws.write_number_with_format(r, 3, it.meta as f64, &est.num)?;
        ws.write_number_with_format(r, 4, env as f64, &est.num)?;
        ws.write_number_with_format(r, 5, falt as f64, &est.num)?;
        let q = it.qtd_por_pedido.max(1) as f64;
        ws.write_number_with_format(r, 6, q, &est.num)?;
        ws.write_number_with_format(r, 7, env as f64 * q, &est.num)?;
        ws.write_number_with_format(r, 8, it.preco, &est.din)?;
        ws.write_number_with_format(r, 9, it.preco * env as f64 * q, &est.din)?;
        tot += it.preco * env as f64 * q;
        r += 1;
    }
    ws.write_string_with_format(r, 8, "Total", &est.txt_b)?;
    ws.write_number_with_format(r, 9, tot, &est.din_b)?;
    r += 2;

    // Digitadores
    ws.write_string_with_format(r, 0, "Divisão por digitador", &est.sep)?;
    r += 1;
    for (c, t) in ["Digitador", "Vendedores", "Pedidos", "Linhas", "Valor"].iter().enumerate() {
        ws.write_string_with_format(r, c as u16, *t, &est.cab)?;
    }
    r += 1;
    for l in e.listas {
        let v: f64 = l
            .grupos
            .iter()
            .flat_map(|g| g.pedidos.iter())
            .map(|i| e.plano.pedidos[*i].valor(e.itens))
            .sum();
        let nomes: Vec<String> = l.grupos.iter().map(|g| g.vendedor.nome.trim().to_string()).collect();
        ws.write_string_with_format(r, 0, format!("Digitador {}", l.numero), &est.txt)?;
        ws.write_string_with_format(r, 1, nomes.join(", "), &est.txt)?;
        ws.write_number_with_format(r, 2, l.pedidos() as f64, &est.num)?;
        ws.write_number_with_format(r, 3, l.linhas() as f64, &est.num)?;
        ws.write_number_with_format(r, 4, v, &est.din)?;
        r += 1;
    }
    r += 1;

    // Funil
    use super::peneira::Motivo;
    ws.write_string_with_format(r, 0, "Peneira de clientes", &est.sep)?;
    r += 1;
    ws.write_string_with_format(r, 0, "Clientes na 322 Total", &est.txt)?;
    ws.write_number_with_format(r, 2, e.peneira.total as f64, &est.num)?;
    r += 1;
    for m in Motivo::ORDEM {
        ws.write_string_with_format(r, 0, format!("− {}", m.texto()), &est.txt)?;
        ws.write_number_with_format(r, 2, e.peneira.removidos_por(m) as f64, &est.num)?;
        r += 1;
    }
    ws.write_string_with_format(r, 0, "= Clientes aptos", &est.txt_b)?;
    ws.write_number_with_format(r, 2, e.peneira.aptos.len() as f64, &est.num_b)?;
    r += 1;
    ws.write_string_with_format(r, 0, "Ramos escolhidos", &est.txt)?;
    ws.write_string_with_format(r, 1, e.ramos.join(", "), &est.txt)?;
    r += 1;
    ws.write_string_with_format(r, 0, "Pedidos no plano", &est.txt_b)?;
    ws.write_number_with_format(r, 2, e.plano.pedidos.len() as f64, &est.num_b)?;
    Ok(())
}

fn aba_aptos(ws: &mut Worksheet, e: &Exportacao, est: &Estilos) -> Result<(), XlsxError> {
    ws.set_name("Clientes aptos")?;
    let cols = [
        ("Posição 322", 10.0),
        ("Cód. cliente", 11.0),
        ("Cliente", 40.0),
        ("Ramo", 22.0),
        ("Cód. RCA", 9.0),
        ("Vendedor", 36.0),
        ("No plano?", 10.0),
    ];
    for (c, (t, w)) in cols.iter().enumerate() {
        ws.write_string_with_format(0, c as u16, *t, &est.cab)?;
        ws.set_column_width(c as u16, *w)?;
    }
    let no_plano: std::collections::HashSet<i64> = e.plano.pedidos.iter().map(|p| p.cliente.codigo).collect();
    for (i, cv) in e.aptos.iter().enumerate() {
        let r = i as u32 + 1;
        ws.write_number_with_format(r, 0, cv.cliente.posicao as f64, &est.num)?;
        ws.write_number_with_format(r, 1, cv.cliente.codigo as f64, &est.num)?;
        ws.write_string_with_format(r, 2, &cv.cliente.nome, &est.txt)?;
        ws.write_string_with_format(r, 3, &cv.cliente.ramo, &est.txt)?;
        ws.write_string_with_format(r, 4, &cv.vendedor.codigo, &est.txt)?;
        ws.write_string_with_format(r, 5, cv.vendedor.nome.trim(), &est.txt)?;
        ws.write_string_with_format(
            r,
            6,
            if no_plano.contains(&cv.cliente.codigo) { "Sim" } else { "" },
            &est.check,
        )?;
    }
    ws.autofilter(0, 0, e.aptos.len().max(1) as u32, (cols.len() - 1) as u16)?;
    ws.set_freeze_panes(1, 0)?;
    Ok(())
}

fn aba_removidos(ws: &mut Worksheet, e: &Exportacao, est: &Estilos) -> Result<(), XlsxError> {
    ws.set_name("Removidos")?;
    let cols = [
        ("Cód. cliente", 11.0),
        ("Cliente", 40.0),
        ("Ramo", 22.0),
        ("Motivo", 38.0),
        ("Detalhe", 60.0),
    ];
    for (c, (t, w)) in cols.iter().enumerate() {
        ws.write_string_with_format(0, c as u16, *t, &est.cab)?;
        ws.set_column_width(c as u16, *w)?;
    }
    for (i, rm) in e.peneira.removidos.iter().enumerate() {
        let r = i as u32 + 1;
        ws.write_number_with_format(r, 0, rm.cliente.codigo as f64, &est.num)?;
        ws.write_string_with_format(r, 1, &rm.cliente.nome, &est.txt)?;
        ws.write_string_with_format(r, 2, &rm.cliente.ramo, &est.txt)?;
        ws.write_string_with_format(r, 3, rm.motivo.texto(), &est.txt)?;
        ws.write_string_with_format(r, 4, &rm.detalhe, &est.txt)?;
    }
    ws.autofilter(0, 0, e.peneira.removidos.len().max(1) as u32, (cols.len() - 1) as u16)?;
    ws.set_freeze_panes(1, 0)?;
    Ok(())
}

/// Grava tudo em `pasta/Cascata AAAA-MM-DD HHhMM/`. Devolve a pasta criada.
pub fn exportar(e: &Exportacao, pasta: &Path) -> Result<PathBuf, String> {
    let carimbo = chrono::Local::now().format("%Y-%m-%d %Hh%M").to_string();
    let destino = pasta.join(format!("Cascata {carimbo}"));
    std::fs::create_dir_all(&destino).map_err(|err| format!("Não consegui criar a pasta {}: {err}", destino.display()))?;
    let est = estilos();
    let falha = |err: XlsxError| format!("Erro ao gravar o Excel: {err}");

    let mut wb = Workbook::new();
    let mut ws = Worksheet::new();
    aba_resumo(&mut ws, e, &est).map_err(falha)?;
    wb.push_worksheet(ws);
    for l in e.listas {
        let mut ws = Worksheet::new();
        aba_digitador(&mut ws, e, l, &est).map_err(falha)?;
        wb.push_worksheet(ws);
    }
    let mut ws = Worksheet::new();
    aba_aptos(&mut ws, e, &est).map_err(falha)?;
    wb.push_worksheet(ws);
    let mut ws = Worksheet::new();
    aba_removidos(&mut ws, e, &est).map_err(falha)?;
    wb.push_worksheet(ws);
    let completo = destino.join(format!("Plano completo {carimbo}.xlsx"));
    wb.save(&completo).map_err(|err| arquivo_aberto(err, &completo))?;

    for l in e.listas {
        let mut wb = Workbook::new();
        let mut ws = Worksheet::new();
        aba_digitador(&mut ws, e, l, &est).map_err(falha)?;
        wb.push_worksheet(ws);
        let arq = destino.join(format!("Digitador {}.xlsx", l.numero));
        wb.save(&arq).map_err(|err| arquivo_aberto(err, &arq))?;
    }
    Ok(destino)
}

fn arquivo_aberto(err: XlsxError, p: &Path) -> String {
    format!(
        "Não consegui salvar {} ({err}). Se o arquivo estiver aberto no Excel, feche e tente de novo.",
        p.display()
    )
}
