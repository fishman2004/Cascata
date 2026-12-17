//! Etapa 2 — o plano em cascata.
//!
//! Exemplo: meta de 158 Vanish e 400 Veja (1 un. por pedido).
//! Pedidos 1–158 levam Vanish + Veja; a meta de Vanish bate, então os
//! pedidos 159–400 levam só Veja. Cada item sai do pedido quando bate a meta.

use super::{Cliente, ItemMeta, Vendedor};

/// Uma faixa da cascata: do pedido `de` ao `ate`, vão os itens listados.
#[derive(Clone, Debug, PartialEq)]
pub struct Fase {
    pub de: u32,
    pub ate: u32,
    pub itens: Vec<usize>,
}

impl Fase {
    pub fn pedidos(&self) -> u32 {
        self.ate - self.de + 1
    }
}

/// As fases, calculadas só a partir dos itens (antes de saber os clientes).
/// Considera pedidos "cheios"; a última unidade de cada item pode sair
/// num pedido menor quando a meta não é múltipla da quantidade por pedido.
pub fn fases(itens: &[ItemMeta]) -> Vec<Fase> {
    let mut cortes: Vec<u32> = itens.iter().map(|i| i.pedidos_necessarios()).filter(|n| *n > 0).collect();
    cortes.sort_unstable();
    cortes.dedup();
    let mut out = Vec::new();
    let mut inicio = 1;
    for c in cortes {
        let ativos: Vec<usize> = itens
            .iter()
            .enumerate()
            .filter(|(_, i)| i.pedidos_necessarios() >= c)
            .map(|(k, _)| k)
            .collect();
        out.push(Fase {
            de: inicio,
            ate: c,
            itens: ativos,
        });
        inicio = c + 1;
    }
    out
}

pub fn pedidos_necessarios(itens: &[ItemMeta]) -> u32 {
    itens.iter().map(|i| i.pedidos_necessarios()).max().unwrap_or(0)
}

/// Em que ordem os clientes recebem os pedidos.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
pub enum Prioridade {
    /// Ordem da 322: quem mais comprou no mês vem primeiro.
    #[default]
    MaiorCompra,
    /// Quem menos comprou no mês vem primeiro.
    MenorCompra,
    /// Um cliente de cada vendedor por vez (espalha entre a equipe).
    Rodizio,
}

impl Prioridade {
    pub const TODAS: [Prioridade; 3] = [Prioridade::MaiorCompra, Prioridade::MenorCompra, Prioridade::Rodizio];
    pub fn texto(&self) -> &'static str {
        match self {
            Prioridade::MaiorCompra => "Quem mais comprou no mês primeiro (ordem da 322)",
            Prioridade::MenorCompra => "Quem menos comprou no mês primeiro",
            Prioridade::Rodizio => "Rodízio entre vendedores (espalha os pedidos)",
        }
    }
}

/// Ordena os clientes conforme a prioridade escolhida.
pub fn ordenar(mut v: Vec<ClienteVendedor>, p: Prioridade) -> Vec<ClienteVendedor> {
    v.sort_by_key(|c| c.cliente.posicao);
    match p {
        Prioridade::MaiorCompra => v,
        Prioridade::MenorCompra => {
            v.reverse();
            v
        }
        Prioridade::Rodizio => {
            let mut filas: Vec<(String, std::collections::VecDeque<ClienteVendedor>)> = Vec::new();
            for c in v {
                match filas.iter_mut().find(|(k, _)| *k == c.vendedor.codigo) {
                    Some((_, f)) => f.push_back(c),
                    None => filas.push((c.vendedor.codigo.clone(), std::collections::VecDeque::from([c]))),
                }
            }
            let mut out = Vec::new();
            loop {
                let mut algum = false;
                for (_, f) in filas.iter_mut() {
                    if let Some(c) = f.pop_front() {
                        out.push(c);
                        algum = true;
                    }
                }
                if !algum {
                    break;
                }
            }
            out
        }
    }
}

#[derive(Clone, Debug)]
pub struct ClienteVendedor {
    pub cliente: Cliente,
    pub vendedor: Vendedor,
}

#[derive(Clone, Debug)]
pub struct Pedido {
    pub numero: u32,
    pub cliente: Cliente,
    pub vendedor: Vendedor,
    /// (índice do item em `itens`, quantidade)
    pub linhas: Vec<(usize, u32)>,
}

impl Pedido {
    pub fn valor(&self, itens: &[ItemMeta]) -> f64 {
        self.linhas.iter().map(|(i, q)| itens[*i].preco * *q as f64).sum()
    }
}

#[derive(Clone, Debug, Default)]
pub struct PlanoCascata {
    pub pedidos: Vec<Pedido>,
    /// Quanto faltou de cada item (0 = meta batida).
    pub faltando: Vec<u32>,
    pub enviado: Vec<u32>,
}

impl PlanoCascata {
    pub fn metas_batidas(&self) -> bool {
        self.faltando.iter().all(|f| *f == 0)
    }
}

/// Monta os pedidos em cascata, cliente a cliente, na ordem recebida.
/// Para assim que todas as metas batem.
pub fn montar(clientes: &[ClienteVendedor], itens: &[ItemMeta]) -> PlanoCascata {
    let mut faltando: Vec<u32> = itens.iter().map(|i| i.meta).collect();
    let mut enviado = vec![0u32; itens.len()];
    let mut pedidos = Vec::new();
    for cv in clientes {
        if faltando.iter().all(|f| *f == 0) {
            break;
        }
        let mut linhas = Vec::new();
        for (k, it) in itens.iter().enumerate() {
            if faltando[k] == 0 {
                continue;
            }
            let q = it.qtd_por_pedido.max(1).min(faltando[k]);
            faltando[k] -= q;
            enviado[k] += q;
            linhas.push((k, q));
        }
        pedidos.push(Pedido {
            numero: pedidos.len() as u32 + 1,
            cliente: cv.cliente.clone(),
            vendedor: cv.vendedor.clone(),
            linhas,
        });
    }
    PlanoCascata {
        pedidos,
        faltando,
        enviado,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(cod: i64, meta: u32, q: u32) -> ItemMeta {
        ItemMeta {
            codigo: cod,
            nome: format!("P{cod}"),
            categoria: "X".into(),
            meta,
            qtd_por_pedido: q,
            preco: 1.0,
        }
    }

    fn clientes(n: usize) -> Vec<ClienteVendedor> {
        (0..n)
            .map(|i| ClienteVendedor {
                cliente: Cliente {
                    codigo: i as i64,
                    nome: String::new(),
                    ramo: "R".into(),
                    posicao: i + 1,
                    valor_mes: 0.0,
                },
                vendedor: Vendedor::default(),
            })
            .collect()
    }

    #[test]
    fn exemplo_vanish_veja() {
        let itens = vec![item(1, 158, 1), item(2, 400, 1)];
        let f = fases(&itens);
        assert_eq!(f.len(), 2);
        assert_eq!((f[0].de, f[0].ate, f[0].itens.clone()), (1, 158, vec![0, 1]));
        assert_eq!((f[1].de, f[1].ate, f[1].itens.clone()), (159, 400, vec![1]));

        let p = montar(&clientes(1000), &itens);
        assert_eq!(p.pedidos.len(), 400);
        assert!(p.metas_batidas());
        assert_eq!(p.pedidos[157].linhas.len(), 2);
        assert_eq!(p.pedidos[158].linhas, vec![(1, 1)]);
        assert_eq!(p.enviado, vec![158, 400]);
    }

    #[test]
    fn qtd_por_pedido_e_sobra() {
        let itens = vec![item(1, 10, 3)];
        let p = montar(&clientes(50), &itens);
        assert_eq!(p.pedidos.len(), 4);
        assert_eq!(p.pedidos[3].linhas, vec![(0, 1)]);
    }

    #[test]
    fn faltam_clientes() {
        let itens = vec![item(1, 10, 1)];
        let p = montar(&clientes(6), &itens);
        assert_eq!(p.faltando, vec![4]);
        assert!(!p.metas_batidas());
    }
}
