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

/// Colunas de uma planilha de pedidos (índices a partir de 0).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Colunas316 {
    cliente: usize,
    produto: usize,
    qtd: Option<usize>,
    rca: Option<usize>,
    tv: Option<usize>,
    plano: Option<usize>,
    pedido: Option<usize>,
    nome_cliente: Option<usize>,
    linha_cabecalho: Option<usize>,
}

/// Formato fixo da macro antiga: A cliente · B RCA · C produto · D tipo de venda · E plano · F quantidade.
const FORMATO_MACRO: Colunas316 = Colunas316 {
    cliente: 0,
    produto: 2,
    qtd: Some(5),
    rca: Some(1),
    tv: Some(3),
    plano: Some(4),
    pedido: None,
    nome_cliente: None,
    linha_cabecalho: None,
};

fn chave(t: &str) -> String {
    super::normalizar(t).replace(['.', '-', '_', ':'], "")
}

/// Procura a linha de cabeçalho nas primeiras linhas (planilha exportada pelo
/// Cascata, a da macro antiga ou outra com nomes parecidos).
fn achar_cabecalho(g: &Grade) -> Option<Colunas316> {
    let achar = |l: &[Data], nomes: &[&str]| -> Option<usize> {
        l.iter().position(|d| {
            let k = chave(&texto(d));
            !k.is_empty() && nomes.iter().any(|n| k == *n)
        })
    };
    for (i, l) in g.iter().enumerate().take(20) {
        let cliente = achar(
            l,
            &[
                "codcliente",
                "codcli",
                "idcl",
                "codigocliente",
                "cliente(cod)",
                "codigodocliente",
            ],
        );
        let produto = achar(
            l,
            &[
                "codproduto",
                "codprod",
                "idprod",
                "codigoproduto",
                "codigodoproduto",
                "produto(cod)",
            ],
        );
        if let (Some(cliente), Some(produto)) = (cliente, produto) {
            return Some(Colunas316 {
                cliente,
                produto,
                qtd: achar(l, &["qtd", "qtde", "quantidade", "qt"]),
                rca: achar(l, &["codrca", "idrc", "rca", "codusur", "codigorca"]),
                tv: achar(l, &["tv", "tipovenda", "tipodevenda"]),
                plano: achar(l, &["plpag", "planopag", "plano", "planodepagamento", "codplpag"]),
                pedido: achar(l, &["pedido", "nped", "numpedido"]),
                nome_cliente: achar(l, &["cliente", "nomecliente", "razaosocial", "fantasia"]),
                linha_cabecalho: Some(i),
            });
        }
    }
    None
}

/// Planilha de pedidos pronta para digitar. Aceita:
/// - a lista que o Cascata exporta (Plano completo ou Digitador N.xlsx);
/// - a planilha da macro antiga (A = cliente · B = RCA · C = produto · D = tipo de venda · E = plano · F = quantidade);
/// - qualquer planilha com cabeçalho "Cód. cliente" e "Cód. produto" (e, se tiver, Qtd, RCA, Pedido).
///
/// Linhas seguidas do mesmo cliente (ou do mesmo nº de pedido) viram um pedido só.
pub fn planilha_316(caminho: &Path) -> Result<Lote, String> {
    let mut g = ler_aba(caminho, None)?;
    // No "Plano completo" a 1ª aba é o resumo: usa a primeira aba de digitador.
    if achar_cabecalho(&g).is_none() {
        if let Ok(mut wb) = open_workbook_auto(caminho) {
            let nomes = wb.sheet_names().to_vec();
            if let Some(n) = nomes.iter().find(|n| n.to_lowercase().starts_with("digitador")) {
                if let Ok(r) = wb.worksheet_range(n) {
                    let (l0, c0) = r.start().unwrap_or((0, 0));
                    let mut nova: Grade = (0..l0).map(|_| Vec::new()).collect();
                    for linha in r.rows() {
                        let mut v: Vec<Data> = (0..c0).map(|_| Data::Empty).collect();
                        v.extend(linha.iter().cloned());
                        nova.push(v);
                    }
                    g = nova;
                }
            }
        }
    }
    let col = achar_cabecalho(&g).unwrap_or(FORMATO_MACRO);
    let inicio = col.linha_cabecalho.map(|i| i + 1).unwrap_or(0);
    let mut lote = Lote::default();
    for l in g.iter().skip(inicio) {
        let Some(cli) = codigo(cel(l, col.cliente)) else { continue };
        let Some(prod) = codigo(cel(l, col.produto)) else { continue };
        let pedido = col.pedido.map(|c| texto(cel(l, c))).filter(|t| !t.is_empty());
        let novo = lote
            .grupos
            .last()
            .map(|gr| {
                gr.vars.get("cliente") != Some(&cli.to_string())
                    || (pedido.is_some() && gr.vars.get("pedido_planilha") != pedido.as_ref())
            })
            .unwrap_or(true);
        if novo {
            let mut v = vars(&[("cliente", cli.to_string()), ("pedido", (lote.grupos.len() + 1).to_string())]);
            if let Some(pd) = &pedido {
                v.insert("pedido_planilha".into(), pd.clone());
            }
            for (c, nome) in [(col.rca, "rca"), (col.tv, "tv"), (col.plano, "plano")] {
                if let Some(c) = c {
                    let t = texto(cel(l, c));
                    if !t.is_empty() {
                        v.insert(nome.into(), t);
                    }
                }
            }
            let nome = col.nome_cliente.map(|c| texto(cel(l, c))).unwrap_or_default();
            if !nome.is_empty() {
                v.insert("cliente_nome".into(), nome.clone());
            }
            lote.grupos.push(Grupo {
                titulo: if nome.is_empty() {
                    format!("{cli}")
                } else {
                    format!("{cli} · {nome}")
                },
                vars: v,
                itens: vec![],
            });
        }
        let q = col.qtd.and_then(|c| numero(cel(l, c))).unwrap_or(1.0);
        lote.grupos
            .last_mut()
            .unwrap()
            .itens
            .push(vars(&[("produto", prod.to_string()), ("qtd", qtd(q))]));
    }
    if lote.grupos.is_empty() {
        return Err(
            "Não achei pedidos. A planilha precisa ter um cabeçalho com \"Cód. cliente\" e \"Cód. produto\" \
             (como as listas que o Cascata exporta) ou estar no formato da macro antiga \
             (A = cliente, B = RCA, C = produto, D = tipo de venda, E = plano, F = quantidade)."
                .into(),
        );
    }
    Ok(lote)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_lista_exportada_pelo_cascata() {
        // Gera um plano de demonstração, exporta e lê de volta o arquivo do digitador 1.
        let b = crate::core::demo::bases_demo();
        let pn = crate::core::peneira::peneirar(&b);
        let itens = crate::core::demo::itens_demo();
        let aptos: Vec<crate::core::plano::ClienteVendedor> = pn
            .aptos
            .iter()
            .filter_map(|c| {
                Some(crate::core::plano::ClienteVendedor {
                    cliente: c.clone(),
                    vendedor: b.vendedores.get(&c.codigo)?.clone(),
                })
            })
            .collect();
        let plano = crate::core::plano::montar(&aptos, &itens);
        let listas = crate::core::divisao::dividir(&plano.pedidos, 2);
        let pasta = std::env::temp_dir().join(format!("cascata-teste-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let e = crate::core::exportar::Exportacao {
            itens: &itens,
            plano: &plano,
            listas: &listas,
            peneira: &pn,
            aptos: &aptos,
            ramos: &[],
        };
        let destino = crate::core::exportar::exportar(&e, &pasta).unwrap();
        // arquivo do digitador
        let lote = planilha_316(&destino.join("Digitador 1.xlsx")).unwrap();
        assert_eq!(lote.grupos.len(), listas[0].pedidos());
        let itens_lidos: usize = lote.grupos.iter().map(|g| g.itens.len()).sum();
        assert_eq!(itens_lidos, listas[0].linhas());
        assert!(lote.grupos[0].vars.contains_key("rca"));
        assert_eq!(lote.grupos[0].itens[0].get("qtd").map(|s| s.as_str()), Some("3"));
        // plano completo: pega a aba do digitador 1
        let completo = std::fs::read_dir(&destino)
            .unwrap()
            .flatten()
            .find(|f| f.file_name().to_string_lossy().starts_with("Plano completo"))
            .unwrap()
            .path();
        let lote2 = planilha_316(&completo).unwrap();
        assert_eq!(lote2.grupos.len(), listas[0].pedidos());
        let _ = std::fs::remove_dir_all(&pasta);
    }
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
