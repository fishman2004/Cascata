//! Modo linha de comando (útil para testes e automação):
//!   cascata --cli <pasta-das-bases> [pessoas] [cod:meta:qtd ...]
//!   cascata --cli --demo

use crate::core::{self, bases, divisao, peneira, plano, ItemMeta};
use std::path::PathBuf;

pub fn rodar(args: &[String]) -> Result<(), String> {
    let demo = args.iter().any(|a| a == "--demo");
    let col = core::Colunas::default();
    let b = if demo {
        core::demo::bases_demo()
    } else {
        let pasta = PathBuf::from(args.first().ok_or("informe a pasta das bases")?);
        let achados = bases::procurar_na_pasta(&pasta);
        for t in bases::TipoBase::TODAS {
            println!(
                "{:<34} {}",
                t.titulo(),
                achados
                    .get(&t)
                    .map(|p| p.display().to_string())
                    .unwrap_or("NÃO ENCONTRADA".into())
            );
        }
        bases::carregar(&achados, &col)?
    };
    for a in &b.avisos {
        println!("aviso: {a}");
    }
    let r = peneira::peneirar(&b);
    println!("\nPeneira: {} na 322 Total", r.total);
    for m in peneira::Motivo::ORDEM {
        println!("  − {:<40} {}", m.texto(), r.removidos_por(m));
    }
    println!("  = aptos {}", r.aptos.len());

    let pessoas: usize = args
        .iter()
        .filter(|a| !a.starts_with("--"))
        .nth(if demo { 0 } else { 1 })
        .and_then(|s| s.parse().ok())
        .unwrap_or(2);
    let mut itens: Vec<ItemMeta> = args
        .iter()
        .filter(|a| a.matches(':').count() == 2)
        .filter_map(|a| {
            let p: Vec<&str> = a.split(':').collect();
            let cod: i64 = p[0].parse().ok()?;
            let base = b.precos.get(&cod);
            Some(ItemMeta {
                codigo: cod,
                nome: base.map(|x| x.nome.clone()).unwrap_or_default(),
                categoria: base
                    .map(|x| x.nome.split_whitespace().next().unwrap_or("").to_string())
                    .unwrap_or_default(),
                meta: p[1].parse().ok()?,
                qtd_por_pedido: p[2].parse().ok()?,
                preco: base.map(|x| x.preco).unwrap_or(0.0),
            })
        })
        .collect();
    if itens.is_empty() {
        itens = core::demo::itens_demo();
    }
    for f in plano::fases(&itens) {
        let nomes: Vec<&str> = f.itens.iter().map(|i| itens[*i].nome.as_str()).collect();
        println!("Fase pedidos {}–{}: {}", f.de, f.ate, nomes.join(" + "));
    }
    // Igual ao app: cliente sem vendedor na 3315 fica de fora.
    let sem = r.aptos.iter().filter(|c| !b.vendedores.contains_key(&c.codigo)).count();
    let aptos: Vec<plano::ClienteVendedor> = r
        .aptos
        .iter()
        .filter_map(|c| {
            Some(plano::ClienteVendedor {
                cliente: c.clone(),
                vendedor: b.vendedores.get(&c.codigo)?.clone(),
            })
        })
        .collect();
    println!("Aptos sem vendedor na 3315 (ficam de fora): {sem}");
    let p = plano::montar(&aptos, &itens);
    println!(
        "Pedidos: {} · metas batidas: {} · faltando {:?}",
        p.pedidos.len(),
        p.metas_batidas(),
        p.faltando
    );
    let listas = divisao::dividir(&p.pedidos, pessoas);
    for l in &listas {
        println!(
            "Digitador {}: {} vendedores, {} pedidos, {} linhas",
            l.numero,
            l.grupos.len(),
            l.pedidos(),
            l.linhas()
        );
    }
    if let Some(saida) = std::env::var_os("CASCATA_SAIDA") {
        let ramos: Vec<String> = vec!["todos".into()];
        let e = core::exportar::Exportacao {
            itens: &itens,
            plano: &p,
            listas: &listas,
            peneira: &r,
            aptos: &aptos,
            ramos: &ramos,
        };
        let d = core::exportar::exportar(&e, &PathBuf::from(saida))?;
        println!("Exportado em {}", d.display());
    }
    Ok(())
}
