//! Etapa 1 — a peneira: da 322 Total até a lista de clientes aptos.

use super::bases::{plano_neutro, Bases};
use super::Cliente;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Motivo {
    JaAtendidoRb,
    Bloqueado302,
    Duplicata1219,
    QueryPag,
}

impl Motivo {
    pub const ORDEM: [Motivo; 4] = [
        Motivo::JaAtendidoRb,
        Motivo::Bloqueado302,
        Motivo::Duplicata1219,
        Motivo::QueryPag,
    ];

    pub fn texto(&self) -> &'static str {
        match self {
            Motivo::JaAtendidoRb => "Já atendido com Reckitt core (322 Rb)",
            Motivo::Bloqueado302 => "Bloqueado no cadastro (302, coluna O)",
            Motivo::Duplicata1219 => "Duplicata vencida (1219)",
            Motivo::QueryPag => "Consta na query_pag",
        }
    }
    pub fn curto(&self) -> &'static str {
        match self {
            Motivo::JaAtendidoRb => "322 Rb",
            Motivo::Bloqueado302 => "302",
            Motivo::Duplicata1219 => "1219",
            Motivo::QueryPag => "query_pag",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Removido {
    pub cliente: Cliente,
    pub motivo: Motivo,
    pub detalhe: String,
}

#[derive(Clone, Debug, Default)]
pub struct ResultadoPeneira {
    pub total: usize,
    pub aptos: Vec<Cliente>,
    pub removidos: Vec<Removido>,
}

impl ResultadoPeneira {
    pub fn removidos_por(&self, m: Motivo) -> usize {
        self.removidos.iter().filter(|r| r.motivo == m).count()
    }
}

/// Aplica as regras na ordem pedida. Cada cliente sai pelo PRIMEIRO motivo
/// que pegar, assim o funil soma certinho.
pub fn peneirar(b: &Bases) -> ResultadoPeneira {
    let mut r = ResultadoPeneira {
        total: b.total.len(),
        ..Default::default()
    };
    for c in &b.total {
        let (motivo, detalhe) = if b.rb.contains(&c.codigo) {
            (Some(Motivo::JaAtendidoRb), String::new())
        } else if b.bloqueados_302.contains(&c.codigo) {
            (Some(Motivo::Bloqueado302), "Bloqueio = Sim".to_string())
        } else if b.duplicatas_1219.contains(&c.codigo) {
            (Some(Motivo::Duplicata1219), String::new())
        } else if let Some(planos) = b.query_pag.get(&c.codigo) {
            let ativos: Vec<String> = planos
                .iter()
                .filter(|(p, _)| !plano_neutro(p))
                .map(|(p, d)| if d.is_empty() { p.clone() } else { format!("{p} {d}") })
                .collect();
            if ativos.is_empty() {
                (None, String::new())
            } else {
                let mut det = ativos.iter().take(3).cloned().collect::<Vec<_>>().join(" · ");
                if ativos.len() > 3 {
                    det.push_str(&format!(" (+{})", ativos.len() - 3));
                }
                (Some(Motivo::QueryPag), det)
            }
        } else {
            (None, String::new())
        };
        match motivo {
            Some(m) => r.removidos.push(Removido {
                cliente: c.clone(),
                motivo: m,
                detalhe,
            }),
            None => r.aptos.push(c.clone()),
        }
    }
    r
}
