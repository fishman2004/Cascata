//! Núcleo do Cascata: leitura das bases, peneira de clientes, plano em
//! cascata, divisão entre digitadores e exportação para Excel.
//!
//! Nada aqui depende da interface — dá para testar tudo pela linha de comando.

pub mod automacao;
pub mod bases;
pub mod demo;
pub mod divisao;
pub mod exportar;
pub mod peneira;
pub mod plano;

use serde::{Deserialize, Serialize};

/// Um cliente da 322 - Total (lista de partida).
#[derive(Clone, Debug)]
pub struct Cliente {
    pub codigo: i64,
    pub nome: String,
    pub ramo: String,
    /// Posição na 322 (1 = quem mais comprou no mês).
    pub posicao: usize,
    pub valor_mes: f64,
}

/// Vendedor (RCA) de um cliente, vindo da 3315.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Vendedor {
    pub codigo: String,
    pub nome: String,
}

impl Vendedor {
    pub fn sem_vendedor() -> Self {
        Vendedor {
            codigo: "—".into(),
            nome: "SEM VENDEDOR NA 3315".into(),
        }
    }
    pub fn rotulo(&self) -> String {
        format!("{} · {}", self.codigo, self.nome.trim())
    }
}

/// Produto da 364 com o preço já resolvido.
#[derive(Clone, Debug)]
pub struct ProdutoBase {
    pub nome: String,
    pub preco: f64,
}

/// Produto que entra no plano (preenchido na etapa 2).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ItemMeta {
    pub codigo: i64,
    pub nome: String,
    pub categoria: String,
    /// Meta = quantos CLIENTES precisam receber o produto (1 pedido por cliente).
    pub meta: u32,
    /// Quantas unidades vão em cada pedido (padrão: 3).
    pub qtd_por_pedido: u32,
    pub preco: f64,
}

impl ItemMeta {
    /// Quantos pedidos (clientes) este item precisa: a própria meta.
    pub fn pedidos_necessarios(&self) -> u32 {
        self.meta
    }

    /// Unidades enviadas no total se a meta bater.
    pub fn unidades_total(&self) -> u64 {
        self.meta as u64 * self.qtd_por_pedido.max(1) as u64
    }
}

/// As letras de coluna de cada base. Ficam editáveis na tela de configurações
/// para o caso de algum relatório do ERP mudar de layout.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Colunas {
    pub total_codigo: String,
    pub total_nome: String,
    pub total_ramo: String,
    pub total_valor: String,
    pub rb_codigo: String,
    pub b302_codigo: String,
    pub b302_bloqueio: String,
    pub d1219_codigo: String,
    pub qp_codigo: String,
    pub qp_plano: String,
    pub qp_descricao: String,
    pub p364_codigo: String,
    pub p364_nome: String,
    pub v3315_atende: String,
    pub v3315_codigo: String,
    pub v3315_rca_codigo: String,
    pub v3315_rca_nome: String,
}

impl Default for Colunas {
    fn default() -> Self {
        Self {
            total_codigo: "B".into(),
            total_nome: "C".into(),
            total_ramo: "D".into(),
            total_valor: "F".into(),
            rb_codigo: "B".into(),
            b302_codigo: "A".into(),
            b302_bloqueio: "O".into(),
            d1219_codigo: "C".into(),
            qp_codigo: "A".into(),
            qp_plano: "B".into(),
            qp_descricao: "C".into(),
            p364_codigo: "A".into(),
            p364_nome: "B".into(),
            v3315_atende: "A".into(),
            v3315_codigo: "B".into(),
            v3315_rca_codigo: "D".into(),
            v3315_rca_nome: "E".into(),
        }
    }
}

/// Converte "A" -> 0, "O" -> 14, "AB" -> 27.
pub fn coluna_idx(letra: &str) -> usize {
    let mut n = 0usize;
    for c in letra.trim().to_ascii_uppercase().chars().filter(|c| c.is_ascii_alphabetic()) {
        n = n * 26 + (c as usize - 'A' as usize + 1);
    }
    n.saturating_sub(1)
}

/// Formata número no padrão brasileiro: 1234.5 -> "1.234,50".
pub fn brl(v: f64) -> String {
    let neg = v < 0.0;
    let cents = (v.abs() * 100.0).round() as i64;
    let int = cents / 100;
    let frac = cents % 100;
    let s = int.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    format!("{}{},{:02}", if neg { "-" } else { "" }, out, frac)
}

/// Inteiro com separador de milhar: 3696 -> "3.696".
pub fn milhar(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn letras() {
        assert_eq!(coluna_idx("A"), 0);
        assert_eq!(coluna_idx("o"), 14);
        assert_eq!(coluna_idx("AB"), 27);
    }
    #[test]
    fn dinheiro() {
        assert_eq!(brl(1234.5), "1.234,50");
        assert_eq!(brl(0.0), "0,00");
        assert_eq!(milhar(3696), "3.696");
    }
}
