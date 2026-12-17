//! Etapa 4 — divide os pedidos entre as pessoas que vão digitar.
//! Regra de ouro: os pedidos de um vendedor ficam todos na mesma lista.

use super::plano::Pedido;
use super::Vendedor;
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct GrupoVendedor {
    pub vendedor: Vendedor,
    /// Índices em `PlanoCascata::pedidos`.
    pub pedidos: Vec<usize>,
    pub linhas: usize,
}

#[derive(Clone, Debug, Default)]
pub struct ListaDigitador {
    pub numero: usize,
    pub grupos: Vec<GrupoVendedor>,
}

impl ListaDigitador {
    pub fn pedidos(&self) -> usize {
        self.grupos.iter().map(|g| g.pedidos.len()).sum()
    }
    pub fn linhas(&self) -> usize {
        self.grupos.iter().map(|g| g.linhas).sum()
    }
}

/// Balanceamento guloso (LPT): o vendedor com mais pedidos vai primeiro
/// para a lista mais leve. Com vendedores inteiros, é o mais justo possível.
pub fn dividir(pedidos: &[Pedido], pessoas: usize) -> Vec<ListaDigitador> {
    let pessoas = pessoas.max(1);
    let mut por_vendedor: BTreeMap<(String, String), GrupoVendedor> = BTreeMap::new();
    for (i, p) in pedidos.iter().enumerate() {
        let g = por_vendedor
            .entry((p.vendedor.codigo.clone(), p.vendedor.nome.clone()))
            .or_insert_with(|| GrupoVendedor {
                vendedor: p.vendedor.clone(),
                pedidos: vec![],
                linhas: 0,
            });
        g.pedidos.push(i);
        g.linhas += p.linhas.len();
    }
    let mut grupos: Vec<GrupoVendedor> = por_vendedor.into_values().collect();
    grupos.sort_by(|a, b| b.pedidos.len().cmp(&a.pedidos.len()).then(b.linhas.cmp(&a.linhas)));

    let mut listas: Vec<ListaDigitador> = (1..=pessoas)
        .map(|n| ListaDigitador {
            numero: n,
            grupos: vec![],
        })
        .collect();
    for g in grupos {
        let alvo = listas
            .iter_mut()
            .min_by(|a, b| {
                a.pedidos()
                    .cmp(&b.pedidos())
                    .then(a.linhas().cmp(&b.linhas()))
                    .then(a.numero.cmp(&b.numero))
            })
            .unwrap();
        alvo.grupos.push(g);
    }
    for l in &mut listas {
        l.grupos.sort_by(|a, b| a.vendedor.nome.cmp(&b.vendedor.nome));
    }
    listas
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::Cliente;

    fn ped(n: u32, vend: &str) -> Pedido {
        Pedido {
            numero: n,
            cliente: Cliente {
                codigo: n as i64,
                nome: String::new(),
                ramo: String::new(),
                posicao: 0,
                valor_mes: 0.0,
            },
            vendedor: Vendedor {
                codigo: vend.into(),
                nome: vend.into(),
            },
            linhas: vec![(0, 1)],
        }
    }

    #[test]
    fn vendedor_nunca_divide() {
        let mut ps = vec![];
        let mut n = 0;
        for (v, qtd) in [("A", 10), ("B", 7), ("C", 6), ("D", 3), ("E", 2)] {
            for _ in 0..qtd {
                n += 1;
                ps.push(ped(n, v));
            }
        }
        let l = dividir(&ps, 3);
        assert_eq!(l.len(), 3);
        let total: usize = l.iter().map(|x| x.pedidos()).sum();
        assert_eq!(total, 28);
        // cada vendedor aparece em uma lista só
        for v in ["A", "B", "C", "D", "E"] {
            let onde = l.iter().filter(|x| x.grupos.iter().any(|g| g.vendedor.codigo == v)).count();
            assert_eq!(onde, 1);
        }
        // balanceado: A(10) | B(7)+E(2)=9 | C(6)+D(3)=9
        let mut cargas: Vec<usize> = l.iter().map(|x| x.pedidos()).collect();
        cargas.sort();
        assert_eq!(cargas, vec![9, 9, 10]);
    }
}
