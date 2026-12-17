//! Leitura das 7 bases (xls ou xlsx) exportadas do ERP.

use super::{coluna_idx, Cliente, Colunas, ProdutoBase, Vendedor};
use calamine::{open_workbook_auto, Data, Reader};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TipoBase {
    Total,
    Rb,
    Bloqueio302,
    Duplicatas1219,
    QueryPag,
    Precos364,
    Vendedores3315,
}

impl TipoBase {
    pub const TODAS: [TipoBase; 7] = [
        TipoBase::Total,
        TipoBase::Rb,
        TipoBase::Bloqueio302,
        TipoBase::Duplicatas1219,
        TipoBase::QueryPag,
        TipoBase::Precos364,
        TipoBase::Vendedores3315,
    ];

    pub fn titulo(&self) -> &'static str {
        match self {
            TipoBase::Total => "322 · Total",
            TipoBase::Rb => "322 · Rb (Reckitt core)",
            TipoBase::Bloqueio302 => "302 · Cadastro / bloqueio",
            TipoBase::Duplicatas1219 => "1219 · Duplicatas 45 dias",
            TipoBase::QueryPag => "query_pag · Planos de pagamento",
            TipoBase::Precos364 => "364 · Preços Reckitt",
            TipoBase::Vendedores3315 => "3315 · Tabela B (vendedores)",
        }
    }

    pub fn papel(&self) -> &'static str {
        match self {
            TipoBase::Total => "Todos os clientes atendidos no mês — a lista de partida",
            TipoBase::Rb => "Já compraram Reckitt core → saem da lista",
            TipoBase::Bloqueio302 => "Coluna O = Sim → cliente bloqueado, sai",
            TipoBase::Duplicatas1219 => "Duplicata vencida → sai",
            TipoBase::QueryPag => "Qualquer plano ≠ 0 → sai (0 ou vazio fica)",
            TipoBase::Precos364 => "Preço unitário = última coluna com número",
            TipoBase::Vendedores3315 => "Vendedor (RCA) de cada cliente",
        }
    }

    /// Reconhece a base pelo nome do arquivo (ex.: "322 - Total.xlsx").
    pub fn detectar(nome_arquivo: &str) -> Option<TipoBase> {
        let n = nome_arquivo.to_lowercase();
        if n.starts_with("~$") || !(n.ends_with(".xls") || n.ends_with(".xlsx") || n.ends_with(".xlsm")) {
            return None;
        }
        if n.contains("query") && n.contains("pag") {
            return Some(TipoBase::QueryPag);
        }
        let prefixo: String = n.chars().take_while(|c| c.is_ascii_digit()).collect();
        match prefixo.as_str() {
            "322" => {
                let resto = n.trim_start_matches(|c: char| c.is_ascii_digit());
                if resto.contains("total") {
                    Some(TipoBase::Total)
                } else if resto.contains("rb") || resto.contains("reckitt") || resto.contains("core") {
                    Some(TipoBase::Rb)
                } else {
                    None
                }
            }
            "302" => Some(TipoBase::Bloqueio302),
            "1219" => Some(TipoBase::Duplicatas1219),
            "364" => Some(TipoBase::Precos364),
            "3315" => Some(TipoBase::Vendedores3315),
            _ => None,
        }
    }
}

/// Procura as bases numa pasta e devolve o caminho de cada uma encontrada.
pub fn procurar_na_pasta(pasta: &Path) -> HashMap<TipoBase, PathBuf> {
    let mut achados: HashMap<TipoBase, (PathBuf, std::time::SystemTime)> = HashMap::new();
    if let Ok(entradas) = std::fs::read_dir(pasta) {
        for e in entradas.flatten() {
            let nome = e.file_name().to_string_lossy().to_string();
            if let Some(tipo) = TipoBase::detectar(&nome) {
                let data = e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
                // Se houver duas versões da mesma base, fica a mais recente.
                let trocar = achados.get(&tipo).map(|(_, d)| data > *d).unwrap_or(true);
                if trocar {
                    achados.insert(tipo, (e.path(), data));
                }
            }
        }
    }
    achados.into_iter().map(|(k, (p, _))| (k, p)).collect()
}

// ---------------------------------------------------------------------------
// Células

pub type Grade = Vec<Vec<Data>>;

/// Lê a primeira aba da planilha, respeitando a coluna/linha real de cada
/// célula (o calamine corta colunas vazias à esquerda; aqui elas voltam).
pub fn ler_grade(caminho: &Path) -> Result<Grade, String> {
    let mut wb = open_workbook_auto(caminho).map_err(|e| format!("Não consegui abrir {}: {e}", nome(caminho)))?;
    let range = wb
        .worksheet_range_at(0)
        .ok_or_else(|| format!("{} não tem nenhuma aba", nome(caminho)))?
        .map_err(|e| format!("Erro lendo {}: {e}", nome(caminho)))?;
    let (lin0, col0) = range.start().unwrap_or((0, 0));
    let mut grade: Grade = Vec::with_capacity(range.height() + lin0 as usize);
    for _ in 0..lin0 {
        grade.push(Vec::new());
    }
    for linha in range.rows() {
        let mut v = Vec::with_capacity(linha.len() + col0 as usize);
        for _ in 0..col0 {
            v.push(Data::Empty);
        }
        v.extend(linha.iter().cloned());
        grade.push(v);
    }
    Ok(grade)
}

fn nome(p: &Path) -> String {
    p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
}

pub fn cel(linha: &[Data], col: usize) -> &Data {
    linha.get(col).unwrap_or(&Data::Empty)
}

/// Código numérico (cliente/produto). Aceita 290327, 290327.0 e "290327".
/// Linhas de cabeçalho ("Código", "CODCLI") viram None e são ignoradas.
pub fn codigo(d: &Data) -> Option<i64> {
    match d {
        Data::Int(i) => Some(*i),
        Data::Float(f) if f.fract() == 0.0 && *f >= 0.0 => Some(*f as i64),
        Data::String(s) => {
            let t = s.trim();
            let t = t.strip_suffix(".0").unwrap_or(t);
            if !t.is_empty() && t.chars().all(|c| c.is_ascii_digit()) {
                t.parse().ok()
            } else {
                None
            }
        }
        _ => None,
    }
}

pub fn texto(d: &Data) -> String {
    match d {
        Data::Empty => String::new(),
        Data::String(s) => s.trim().to_string(),
        Data::Float(f) if f.fract() == 0.0 => format!("{}", *f as i64),
        outro => outro.to_string().trim().to_string(),
    }
}

pub fn numero(d: &Data) -> Option<f64> {
    match d {
        Data::Int(i) => Some(*i as f64),
        Data::Float(f) => Some(*f),
        Data::String(s) => {
            let t = s.trim().replace("R$", "").replace(' ', "");
            if t.is_empty() {
                return None;
            }
            // "1.234,56" (BR) ou "1234.56"
            let norm = if t.contains(',') {
                t.replace('.', "").replace(',', ".")
            } else {
                t
            };
            norm.parse().ok()
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Bases já interpretadas

#[derive(Clone, Debug, Default)]
pub struct Bases {
    /// 322 - Total, na ordem do relatório.
    pub total: Vec<Cliente>,
    /// 322 - Rb: clientes que já compraram o fornecedor.
    pub rb: HashSet<i64>,
    /// 302: clientes com bloqueio = Sim.
    pub bloqueados_302: HashSet<i64>,
    /// 1219: clientes com duplicata vencida.
    pub duplicatas_1219: HashSet<i64>,
    /// query_pag: todos os planos encontrados por cliente (código, descrição).
    pub query_pag: HashMap<i64, Vec<(String, String)>>,
    /// 364: produto -> nome e preço.
    pub precos: HashMap<i64, ProdutoBase>,
    /// 3315: cliente -> vendedor.
    pub vendedores: HashMap<i64, Vendedor>,
    /// 3315: clientes com "Atende Reckitt? = S".
    pub atende_reckitt: HashSet<i64>,
    /// Avisos de leitura (linhas estranhas, duplicidades etc.).
    pub avisos: Vec<String>,
    pub origem: String,
}

pub fn carregar(caminhos: &HashMap<TipoBase, PathBuf>, col: &Colunas) -> Result<Bases, String> {
    let mut b = Bases::default();
    let pegar = |t: TipoBase| -> Result<Grade, String> {
        let p = caminhos.get(&t).ok_or_else(|| format!("Falta a base {}", t.titulo()))?;
        ler_grade(p)
    };

    // 322 - Total
    let g = pegar(TipoBase::Total)?;
    let (c_cod, c_nome, c_ramo, c_val) = (
        coluna_idx(&col.total_codigo),
        coluna_idx(&col.total_nome),
        coluna_idx(&col.total_ramo),
        coluna_idx(&col.total_valor),
    );
    let mut vistos = HashSet::new();
    for l in &g {
        if let Some(cod) = codigo(cel(l, c_cod)) {
            if vistos.insert(cod) {
                b.total.push(Cliente {
                    codigo: cod,
                    nome: texto(cel(l, c_nome)),
                    ramo: {
                        let r = texto(cel(l, c_ramo));
                        if r.is_empty() {
                            "SEM RAMO".into()
                        } else {
                            r
                        }
                    },
                    posicao: b.total.len() + 1,
                    valor_mes: numero(cel(l, c_val)).unwrap_or(0.0),
                });
            }
        }
    }
    if b.total.is_empty() {
        return Err("A 322 - Total não tem nenhum código de cliente na coluna configurada.".into());
    }

    // 322 - Rb
    let g = pegar(TipoBase::Rb)?;
    let c = coluna_idx(&col.rb_codigo);
    b.rb = g.iter().filter_map(|l| codigo(cel(l, c))).collect();

    // 302 - bloqueio
    let g = pegar(TipoBase::Bloqueio302)?;
    let (c_cod, c_blq) = (coluna_idx(&col.b302_codigo), coluna_idx(&col.b302_bloqueio));
    for l in &g {
        if let Some(cod) = codigo(cel(l, c_cod)) {
            if bloqueio_sim(&texto(cel(l, c_blq))) {
                b.bloqueados_302.insert(cod);
            }
        }
    }

    // 1219 - duplicatas
    let g = pegar(TipoBase::Duplicatas1219)?;
    let c = coluna_idx(&col.d1219_codigo);
    b.duplicatas_1219 = g.iter().filter_map(|l| codigo(cel(l, c))).collect();

    // query_pag
    let g = pegar(TipoBase::QueryPag)?;
    let (c_cod, c_pl, c_desc) = (
        coluna_idx(&col.qp_codigo),
        coluna_idx(&col.qp_plano),
        coluna_idx(&col.qp_descricao),
    );
    for l in &g {
        if let Some(cod) = codigo(cel(l, c_cod)) {
            b.query_pag
                .entry(cod)
                .or_default()
                .push((texto(cel(l, c_pl)), texto(cel(l, c_desc))));
        }
    }

    // 364 - preços
    let g = pegar(TipoBase::Precos364)?;
    let (c_cod, c_nome) = (coluna_idx(&col.p364_codigo), coluna_idx(&col.p364_nome));
    for l in &g {
        if let Some(cod) = codigo(cel(l, c_cod)) {
            // Última coluna com número (ignorando a própria coluna do código).
            let preco = l
                .iter()
                .enumerate()
                .rev()
                .filter(|(i, _)| *i != c_cod)
                .find_map(|(_, d)| numero(d));
            if let Some(preco) = preco {
                b.precos.insert(
                    cod,
                    ProdutoBase {
                        nome: texto(cel(l, c_nome)),
                        preco,
                    },
                );
            }
        }
    }

    // 3315 - vendedores
    let g = pegar(TipoBase::Vendedores3315)?;
    let (c_at, c_cod, c_rc, c_rn) = (
        coluna_idx(&col.v3315_atende),
        coluna_idx(&col.v3315_codigo),
        coluna_idx(&col.v3315_rca_codigo),
        coluna_idx(&col.v3315_rca_nome),
    );
    let mut atende: HashMap<i64, bool> = HashMap::new();
    let mut duplos = 0;
    for l in &g {
        if let Some(cod) = codigo(cel(l, c_cod)) {
            let at = texto(cel(l, c_at)).to_uppercase().starts_with('S');
            let v = Vendedor {
                codigo: texto(cel(l, c_rc)),
                nome: texto(cel(l, c_rn)),
            };
            match atende.get(&cod) {
                None => {
                    atende.insert(cod, at);
                    b.vendedores.insert(cod, v);
                }
                Some(ja) => {
                    duplos += 1;
                    // Cliente em dois vendedores: fica quem atende Reckitt.
                    if !*ja && at {
                        atende.insert(cod, true);
                        b.vendedores.insert(cod, v);
                    }
                }
            }
        }
    }
    b.atende_reckitt = atende.iter().filter(|(_, a)| **a).map(|(c, _)| *c).collect();
    if duplos > 0 {
        b.avisos.push(format!(
            "3315: {duplos} cliente(s) aparecem com mais de um vendedor — usei o que tem \"Atende Reckitt? = S\"."
        ));
    }

    b.origem = "bases da pasta".into();
    Ok(b)
}

/// "Sim(S)", "SIM", "S" → bloqueado. "Não(N)", "N", vazio → liberado.
pub fn bloqueio_sim(t: &str) -> bool {
    let u = t.trim().to_uppercase();
    u.starts_with("SIM") || u == "S" || u.contains("(S)")
}

/// Plano da query_pag que NÃO tira o cliente: 0 ou vazio.
pub fn plano_neutro(plano: &str) -> bool {
    let t = plano.trim();
    t.is_empty() || t.parse::<f64>().map(|v| v == 0.0).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detecta_nomes() {
        assert_eq!(TipoBase::detectar("322 - Total.xlsx"), Some(TipoBase::Total));
        assert_eq!(TipoBase::detectar("322 - Rb.xlsx"), Some(TipoBase::Rb));
        assert_eq!(TipoBase::detectar("302 - Polybalas.xls"), Some(TipoBase::Bloqueio302));
        assert_eq!(
            TipoBase::detectar("1219 - Duplicatas 45 Dias.xlsx"),
            Some(TipoBase::Duplicatas1219)
        );
        assert_eq!(TipoBase::detectar("query_pag.xls"), Some(TipoBase::QueryPag));
        assert_eq!(
            TipoBase::detectar("364 - Preços e Produtos Reckitt.xlsx"),
            Some(TipoBase::Precos364)
        );
        assert_eq!(TipoBase::detectar("3315 - Tabela B.xls"), Some(TipoBase::Vendedores3315));
        assert_eq!(TipoBase::detectar("~$322 - Total.xlsx"), None);
        assert_eq!(TipoBase::detectar("notas.txt"), None);
    }
    #[test]
    fn regras() {
        assert!(bloqueio_sim("Sim(S)"));
        assert!(!bloqueio_sim("Não(N)"));
        assert!(!bloqueio_sim("N?o(N)"));
        assert!(plano_neutro("0"));
        assert!(plano_neutro(""));
        assert!(!plano_neutro("8"));
    }
}
