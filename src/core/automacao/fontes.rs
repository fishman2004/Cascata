//! De onde vêm os dados da digitação automática.

use super::{Grupo, Lote, Vars};
use crate::core::bases::{cel, codigo, numero, texto, Grade};
use crate::core::divisao::ListaDigitador;
use crate::core::plano::PlanoCascata;
use crate::core::ItemMeta;
use calamine::{open_workbook_auto, Data, Reader};
use std::path::Path;

fn vars(pares: &[(&str, String)]) -> Vars {
    pares.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
}

/// Quantidade sem ",0" (3.0 → "3").
fn qtd(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{}", v as i64)
    } else {
        format!("{v}").replace('.', ",")
    }
}

/// Rotina 316 a partir do plano do Cascata. `lista` = None pega todos os pedidos.
/// `rca_fixo` = Some("60") usa sempre esse RCA em vez do vendedor do cliente.
pub fn do_plano(
    plano: &PlanoCascata,
    listas: &[ListaDigitador],
    itens: &[ItemMeta],
    lista: Option<usize>,
    rca_fixo: Option<&str>,
) -> Lote {
    let mut ordem: Vec<usize> = Vec::new();
    for l in listas {
        if lista.map(|n| n == l.numero).unwrap_or(true) {
            for g in &l.grupos {
                ordem.extend(g.pedidos.iter().copied());
            }
        }
    }
    let mut lote = Lote::default();
    for ip in ordem {
        let pd = &plano.pedidos[ip];
        let rca = rca_fixo.map(|s| s.to_string()).unwrap_or_else(|| pd.vendedor.codigo.clone());
        let mut g = Grupo {
            titulo: format!("{} · {}", pd.cliente.codigo, pd.cliente.nome),
            vars: vars(&[
                ("cliente", pd.cliente.codigo.to_string()),
                ("cliente_nome", pd.cliente.nome.clone()),
                ("rca", rca),
                ("vendedor", pd.vendedor.nome.trim().to_string()),
                ("pedido", pd.numero.to_string()),
            ]),
            itens: vec![],
        };
        for (k, q) in &pd.linhas {
            let it = &itens[*k];
            g.itens.push(vars(&[
                ("produto", it.codigo.to_string()),
                ("produto_nome", it.nome.clone()),
                ("qtd", q.to_string()),
                ("preco", format!("{:.2}", it.preco).replace('.', ",")),
            ]));
        }
        lote.grupos.push(g);
    }
    lote
}

fn ler_aba(caminho: &Path, preferida: Option<&str>) -> Result<Grade, String> {
    let mut wb = open_workbook_auto(caminho).map_err(|e| format!("Não consegui abrir a planilha: {e}"))?;
    let nomes = wb.sheet_names().to_vec();
    let nome = preferida
        .and_then(|p| nomes.iter().find(|n| n.eq_ignore_ascii_case(p)).cloned())
        .or_else(|| nomes.first().cloned())
        .ok_or("A planilha não tem abas.")?;
    let range = wb
        .worksheet_range(&nome)
        .map_err(|e| format!("Erro lendo a aba {nome}: {e}"))?;
    let (l0, c0) = range.start().unwrap_or((0, 0));
    let mut g: Grade = (0..l0).map(|_| Vec::new()).collect();
    for linha in range.rows() {
        let mut v: Vec<Data> = (0..c0).map(|_| Data::Empty).collect();
        v.extend(linha.iter().cloned());
        g.push(v);
    }
    Ok(g)
}

/// Planilha no formato antigo da macro 316:
/// A = ID cliente · B = RCA · C = produto · D = tipo de venda · E = plano de pagamento · F = quantidade.
/// Linhas seguidas do mesmo cliente viram um pedido só.
pub fn planilha_316(caminho: &Path) -> Result<Lote, String> {
    let g = ler_aba(caminho, None)?;
    let mut lote = Lote::default();
    for l in &g {
        let Some(cli) = codigo(cel(l, 0)) else { continue };
        let Some(prod) = codigo(cel(l, 2)) else { continue };
        let novo = lote
            .grupos
            .last()
            .map(|gr| gr.vars.get("cliente") != Some(&cli.to_string()))
            .unwrap_or(true);
        if novo {
            let mut v = vars(&[("cliente", cli.to_string()), ("pedido", (lote.grupos.len() + 1).to_string())]);
            for (col, nome) in [(1, "rca"), (3, "tv"), (4, "plano")] {
                let t = texto(cel(l, col));
                if !t.is_empty() {
                    v.insert(nome.into(), t);
                }
            }
            lote.grupos.push(Grupo {
                titulo: format!("{cli}"),
                vars: v,
                itens: vec![],
            });
        }
        let q = numero(cel(l, 5)).unwrap_or(1.0);
        lote.grupos
            .last_mut()
            .unwrap()
            .itens
            .push(vars(&[("produto", prod.to_string()), ("qtd", qtd(q))]));
    }
    if lote.grupos.is_empty() {
        return Err("Não achei pedidos: a coluna A precisa ter o código do cliente e a C o código do produto.".into());
    }
    Ok(lote)
}

/// Planilha "PLAY" da macro 399:
/// B2 = mês (3 letras) · C2 = ano · linha 4 a partir de F = código de cada fornecedor (de 2 em 2 colunas) ·
/// a partir da linha 7: D = RCA, e em cada par de colunas do fornecedor: venda prevista e positivação prevista.
pub fn planilha_399(caminho: &Path) -> Result<Lote, String> {
    let g = ler_aba(caminho, Some("PLAY"))?;
    let linha = |i: usize| -> &[Data] { g.get(i).map(|v| v.as_slice()).unwrap_or(&[]) };
    let mut lote = Lote::default();
    lote.globais.insert("mes".into(), texto(cel(linha(1), 1)).to_uppercase());
    lote.globais.insert("ano".into(), texto(cel(linha(1), 2)));

    let mut col = 5;
    while let Some(forn) = codigo(cel(linha(3), col)) {
        if forn == 0 {
            break;
        }
        let nome = texto(cel(linha(3), col + 1));
        let mut gr = Grupo {
            titulo: if nome.is_empty() {
                forn.to_string()
            } else {
                format!("{forn} · {nome}")
            },
            vars: vars(&[("fornecedor", forn.to_string()), ("fornecedor_nome", nome)]),
            itens: vec![],
        };
        let mut r = 6;
        while let Some(rca) = codigo(cel(linha(r), 3)) {
            if rca == 0 {
                break;
            }
            let venda = numero(cel(linha(r), col)).unwrap_or(0.0);
            let pos = numero(cel(linha(r), col + 1)).unwrap_or(0.0);
            gr.itens.push(vars(&[
                ("rca", rca.to_string()),
                ("rca_nome", texto(cel(linha(r), 4))),
                ("venda", format!("{}", venda.round() as i64)),
                ("positivacao", format!("{}", pos.round() as i64)),
            ]));
            r += 1;
        }
        lote.grupos.push(gr);
        col += 2;
    }
    if lote.grupos.is_empty() {
        return Err("Não achei fornecedores na linha 4 (a partir da coluna F) da aba PLAY.".into());
    }
    Ok(lote)
}
