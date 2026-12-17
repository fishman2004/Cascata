//! Modo demonstração: bases fictícias geradas na hora, para testar o
//! Cascata sem ter os relatórios do ERP (e para mostrar no portfólio).

use super::bases::Bases;
use super::{Cliente, ItemMeta, ProdutoBase, Vendedor};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545F4914F6CDD1D)
    }
    fn f(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[(self.next() % v.len() as u64) as usize]
    }
}

const NOMES: [&str; 24] = [
    "ANA",
    "JOSE",
    "MARIA",
    "FRANCISCO",
    "ANTONIO",
    "JOAO",
    "LUCIA",
    "PEDRO",
    "RITA",
    "CARLOS",
    "PAULO",
    "SEVERINO",
    "JOANA",
    "MARCOS",
    "RAIMUNDA",
    "LUIZ",
    "FERNANDA",
    "TIAGO",
    "BEATRIZ",
    "EDSON",
    "GABRIELA",
    "IVONE",
    "RENATO",
    "SANDRA",
];
const SOBRENOMES: [&str; 20] = [
    "SILVA",
    "SANTOS",
    "OLIVEIRA",
    "SOUZA",
    "LIMA",
    "PEREIRA",
    "COSTA",
    "ALVES",
    "ARAUJO",
    "MEDEIROS",
    "BARBOSA",
    "CAVALCANTI",
    "NASCIMENTO",
    "FARIAS",
    "ROCHA",
    "DANTAS",
    "MOURA",
    "FREITAS",
    "TAVARES",
    "LACERDA",
];
const NEGOCIOS: [&str; 10] = [
    "MERCADINHO",
    "COMERCIAL",
    "DEPOSITO",
    "MERCEARIA",
    "FARMACIA",
    "SUPERMERCADO",
    "BOMBONIERE",
    "CONVENIENCIA",
    "ATACAREJO",
    "PADARIA",
];
const RAMOS: [(&str, u32); 10] = [
    ("INDEP - 01-04", 50),
    ("TRADI", 15),
    ("FARMACIAS E DROGARIAS", 11),
    ("SUPER P - 05-09", 5),
    ("CONVENIENCIA", 4),
    ("BOMBONIERE", 3),
    ("PADARIA", 3),
    ("ATACADO", 2),
    ("SUPER G - 10+", 2),
    ("PERFUMARIA", 5),
];
const PRACAS: [&str; 5] = ["JP", "CG", "ST", "BJ", "PT"];

pub const PRODUTOS: [(i64, &str, f64); 12] = [
    (7225, "VANISH PO REFIL 400GR WHITE", 19.79),
    (7227, "VANISH PO REFIL 400GR PINK", 19.79),
    (127612, "VANISH LIQUIDO REFIL 500ML PINK", 10.59),
    (299419, "VANISH PO SACHE 120GR PINK", 7.13),
    (6050, "VEJA MULTIUSO 500ML CAMPESTRE 10% OFF", 5.29),
    (269590, "VEJA MULTIUSO 500ML ORIGINAL 10% OFF", 5.29),
    (128651, "VEJA MULTIUSO 750ML ORIGINAL", 6.59),
    (151912, "HARPIC AROMA PLUS 20G LAVANDA", 3.79),
    (77500, "HARPIC LIQ 500ML CLORO ATIVO", 15.24),
    (145041, "VPS 500ML LAV DA FRANCA/LAV E BAUNILHA", 5.99),
    (178128, "VPS 2LTS LAV DA FRANCA/LAV E BAUNILHA", 15.99),
    (102294, "FINISH PO 450G ADVANCED POWER", 36.03),
];

pub fn bases_demo() -> Bases {
    let mut r = Rng(0x00C4_5CA7_A2026);
    let mut b = Bases::default();

    let vendedores: Vec<Vendedor> = (0..18)
        .map(|i| Vendedor {
            codigo: format!("{}", 40 + i * 7),
            nome: format!(
                "B-{}-{:02}- {} {}",
                PRACAS[i % PRACAS.len()],
                i + 1,
                r.pick(&NOMES),
                r.pick(&SOBRENOMES)
            ),
        })
        .collect();
    let peso_total: u32 = RAMOS.iter().map(|(_, p)| p).sum();

    let n = 1400;
    let mut valor: f64 = 180_000.0;
    for i in 0..n {
        let codigo = 280_000 + i as i64 * 7 + (r.next() % 5) as i64;
        let mut alvo = (r.next() % peso_total as u64) as u32;
        let mut ramo = RAMOS[0].0;
        for (nome, p) in RAMOS {
            if alvo < p {
                ramo = nome;
                break;
            }
            alvo -= p;
        }
        let nome = if r.f() < 0.45 {
            format!("{} {} {}", r.pick(&NEGOCIOS), r.pick(&NOMES), r.pick(&SOBRENOMES))
        } else {
            format!("{} {} DA {}", r.pick(&NOMES), r.pick(&SOBRENOMES), r.pick(&SOBRENOMES))
        };
        valor *= 0.9965;
        b.total.push(Cliente {
            codigo,
            nome,
            ramo: ramo.into(),
            posicao: i + 1,
            valor_mes: (valor * 100.0).round() / 100.0,
        });

        let x = r.f();
        if x < 0.32 {
            b.rb.insert(codigo);
        } else if x < 0.36 {
            b.bloqueados_302.insert(codigo);
        } else if x < 0.375 {
            b.duplicatas_1219.insert(codigo);
        } else if x < 0.50 {
            b.query_pag
                .entry(codigo)
                .or_default()
                .push(("8".into(), "BONIFICACAO".into()));
        } else if x < 0.53 {
            // plano 0: aparece na query mas NÃO sai da lista
            b.query_pag.entry(codigo).or_default().push(("0".into(), String::new()));
        }
        if r.f() > 0.01 {
            b.vendedores.insert(codigo, r.pick(&vendedores).clone());
            if r.f() < 0.7 {
                b.atende_reckitt.insert(codigo);
            }
        }
    }
    for (cod, nome, preco) in PRODUTOS {
        b.precos.insert(
            cod,
            ProdutoBase {
                nome: nome.into(),
                preco,
            },
        );
    }
    b.avisos
        .push("Modo demonstração: todos os nomes e números são fictícios.".into());
    b.origem = "demonstração".into();
    b
}

/// Produtos de exemplo (o caso do Vanish 158 + Veja 400).
pub fn itens_demo() -> Vec<ItemMeta> {
    vec![
        ItemMeta {
            codigo: 7227,
            nome: "VANISH PO REFIL 400GR PINK".into(),
            categoria: "VANISH".into(),
            meta: 158,
            qtd_por_pedido: 3,
            preco: 19.79,
        },
        ItemMeta {
            codigo: 269590,
            nome: "VEJA MULTIUSO 500ML ORIGINAL 10% OFF".into(),
            categoria: "VEJA".into(),
            meta: 400,
            qtd_por_pedido: 3,
            preco: 5.29,
        },
        ItemMeta {
            codigo: 151912,
            nome: "HARPIC AROMA PLUS 20G LAVANDA".into(),
            categoria: "HARPIC".into(),
            meta: 240,
            qtd_por_pedido: 3,
            preco: 3.79,
        },
    ]
}
