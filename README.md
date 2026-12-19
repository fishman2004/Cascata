<div align="center">

<img src="assets/icon-256.png" width="104" alt="Cascata">

# Cascata

**Automações e limpeza de listas.**
Peneira os clientes, distribui as bonificações em cascata até bater cada meta, divide o trabalho entre quem vai digitar — sem nunca quebrar a carteira de um vendedor — e ainda digita tudo no WinThor sozinho.

[![build](https://github.com/fishman2004/Cascata/actions/workflows/release.yml/badge.svg)](https://github.com/fishman2004/Cascata/actions/workflows/release.yml)
![Rust](https://img.shields.io/badge/Rust-2021-dea584?logo=rust&logoColor=white)
![egui](https://img.shields.io/badge/UI-egui%200.38-2dd4bf)
![Windows](https://img.shields.io/badge/Windows-10%20%7C%2011-38bdf8?logo=windows&logoColor=white)
![Licença MIT](https://img.shields.io/badge/licen%C3%A7a-MIT-a78bfa)

[**⬇ Baixar instalador**](https://github.com/fishman2004/Cascata/releases/latest/download/Instalar-Cascata.exe) · [Página do projeto](https://fishman2004.github.io/Cascata) · [English](#english)

<img src="docs/img/etapa2-cascata.png" alt="Tela de produtos e metas com o gráfico da cascata" width="900">

</div>

---

## O problema

Para bater a meta de um fornecedor, a equipe comercial envia **bonificações** (produtos sem custo) para clientes que ainda não compraram aquele fornecedor no mês. Montar essa lista à mão leva horas:

1. pegar todos os clientes atendidos no mês;
2. tirar quem já comprou o fornecedor (bonificar quem já compra não move a meta);
3. tirar bloqueados, quem tem duplicata vencida e quem tem condição de pagamento especial;
4. decidir quais produtos vão em cada pedido até cada meta bater;
5. descobrir o vendedor de cada cliente e dividir os pedidos entre as pessoas que vão digitar — sem separar a carteira de um vendedor em duas listas.

O **Cascata** faz tudo isso em segundos, a partir dos relatórios que o ERP já exporta.

## Como funciona

| Etapa | O que acontece |
|---|---|
| **1 · Peneira** | Lê a pasta das bases e aplica as regras em ordem: `322 Total` − `322 Rb` (já atendidos) − `302` coluna O = Sim (bloqueio) − `1219` (duplicatas) − `query_pag` (qualquer plano ≠ 0; plano 0 ou vazio continua). Mostra o funil e o motivo de cada exclusão. |
| **2 · Produtos** | Você digita o código (ou parte do nome) e o **preço vem sozinho da 364** — a última coluna com número. Informa a categoria, a meta (quantos **clientes** precisam receber) e as unidades por pedido — 3 por padrão. |
| **3 · Vendedores** | Cruza com a `3315` (Tabela B). Cliente que aparece em dois vendedores fica com quem tem *Atende Reckitt? = S*. |
| **4 · Ramos e divisão** | Escolhe os ramos que vão receber, quantas pessoas vão digitar e a prioridade (quem mais comprou, quem menos comprou ou rodízio entre vendedores). |
| **5 · Plano final** | Uma lista por digitador, balanceada, **com os pedidos de cada vendedor sempre juntos**. Exporta para Excel — ou manda digitar direto no WinThor. |

### O modo cascata

A meta de cada produto é de **clientes atendidos** (um pedido por cliente), e cada pedido leva **3 unidades** por padrão — dá para mudar por produto. Meta de **158 clientes com Vanish** e **400 com Veja**:

```
pedidos   1 … 158   →  Vanish ×3 + Veja ×3   (158 clientes com Vanish: meta batida, ele sai)
pedidos 159 … 400   →  Veja ×3               (mais 242 clientes até os 400 de Veja)
```

Cada produto entra em todos os pedidos até atingir a sua meta de clientes; aí sai, e os outros seguem. O número de pedidos é o da maior meta — e o app avisa se a lista peneirada não tem clientes suficientes.

### A divisão entre digitadores

Os vendedores são distribuídos do maior para o menor, sempre para a lista mais leve (algoritmo LPT). Resultado: listas com quantidade de pedidos parecida e nenhum vendedor partido ao meio.

<p align="center">
  <img src="docs/img/etapa1-peneira.png" width="49%" alt="Peneira de clientes">
  <img src="docs/img/etapa5-plano.png" width="49%" alt="Plano final por digitador">
</p>

## Digitação automática (opcional)

Em **Extras → Digitação automática**, o Cascata digita no WinThor sozinho, clicando e apertando as teclas no seu lugar — o mesmo trabalho que as macros de VBA faziam, agora dentro do app:

| Rotina | O que faz | De onde vêm os dados |
|---|---|---|
| **316 · Pedidos de bonificação** | Para cada pedido: cliente → telemarketing → F10 → tipo de venda → plano de pagamento → RCA; para cada produto: código e quantidade; no fim grava (F2), passa pelo aviso de limite de crédito e abre o próximo (F9). | O plano montado no Cascata (todos os pedidos ou a lista de um digitador) ou uma **planilha pronta**: a lista que o Cascata exporta (`Digitador N.xlsx`), a planilha da macro antiga ou qualquer uma com cabeçalho `Cód. cliente` / `Cód. produto`. |
| **399 · Metas por fornecedor** | Abre "Por fornecedor", preenche mês e ano, e para cada fornecedor cola o código; para cada RCA cola o RCA, processa e cola venda e positivação previstas. | A mesma planilha da macro (aba `PLAY`). |

- **Pontos da tela** — clique em *Capturar* e deixe o mouse parado sobre o campo por 5 s. Pontos medidos em outra resolução são reescalados sozinhos.
- **Roteiro editável** — cada passo (clicar, digitar, colar, tecla, esperar) e cada espera pode ser ajustado se o WinThor mudar; o botão *restaurar* volta ao original.
- **Segurança** — **F12** ou mouse no **canto superior esquerdo** para na hora; **Pause** pausa e continua. Se parar no meio, o app já sugere de qual pedido continuar.
- **Simular** — mostra a sequência exata de ações dos dois primeiros pedidos sem tocar no mouse.
- **Clientes recusados** — o passo *Se aparecer janela* detecta avisos do WinThor (ex.: "Atenção — duplicata vencida há mais de 45 dias"), fecha o aviso, limpa a tela e segue para o próximo cliente; no fim aparece a lista dos pulados para copiar.
- **Vigia de telas** — se aparecer uma tela que trava o WinThor (ex.: *Bloqueios do Pedido de venda*, por limite de crédito) ou uma janela desconhecida ficar parada na frente, a digitação pausa e o alarme toca; a pessoa resolve e aperta **F5** para seguir para o próximo cliente (ou **Pause** para continuar de onde parou). Telas que só atrapalham o Cascata responde sozinho e segue: a pergunta *Confirma a impressão?* (sempre **Não**, mesmo quando o WinThor demora para gravar) e a *317 – Emitir Pedido de Venda*. Regras do tipo `título | texto` conferem também o texto da janela, e a tecla pode ser uma sequência (`Seta direita, Enter`).
- **Janela na frente** — o passo *Focar janela* garante que a tela do pedido está na frente antes de digitar; se ela nem abriu (o F10 falhou), o Cascata pausa e chama você em vez de digitar no lugar errado.
- **Sons** — um bipe a cada pedido digitado e um alarme quando um pedido é pulado ou a digitação para; dá para deixar rodando sozinho.
- **Outro PC** — *Exportar configuração* salva roteiros e pontos num arquivo `.json`; no outro PC é só *Importar* e recapturar os pontos se a resolução for diferente.

<p align="center">
  <img src="docs/img/automacao.png" width="49%" alt="Digitação automática">
  <img src="docs/img/automacao-roteiro.png" width="49%" alt="Editor de roteiro">
</p>

## O que sai no Excel

Uma pasta `Cascata AAAA-MM-DD HHhMM` com:

- **Plano completo.xlsx** — `Resumo` (metas, enviado, valor, divisão e funil), uma aba por digitador, `Clientes aptos` e `Removidos` (com o motivo de cada um);
- **Digitador 1.xlsx, Digitador 2.xlsx…** — um arquivo por pessoa, agrupado por vendedor, com coluna *Digitado* para ir marcando.

## Instalação

1. Baixe o **[`Instalar-Cascata.exe`](https://github.com/fishman2004/Cascata/releases/latest/download/Instalar-Cascata.exe)** (ou veja todas as versões em [Releases](https://github.com/fishman2004/Cascata/releases)).
2. Instale — **não precisa de administrador** (vai para `%LOCALAPPDATA%\Programs\Cascata`).
3. Abra pelo menu Iniciar. Para testar sem os relatórios do ERP, use o atalho **Cascata (demonstração)** ou o botão *Modo demonstração*.

Prefere sem instalar? Baixe só o [`Cascata.exe`](https://github.com/fishman2004/Cascata/releases/latest/download/Cascata.exe) e abra.
Para desinstalar: *Configurações → Aplicativos* ou o atalho *Desinstalar Cascata* no menu Iniciar (ele pergunta se apaga as configurações salvas).

### As bases

Coloque os relatórios numa pasta (por padrão o app procura `Área de Trabalho\Digitação`). Os nomes são reconhecidos pelo número da rotina:

| Arquivo | Usado para |
|---|---|
| `322 - Total.xlsx` | todos os clientes atendidos no mês (código na B, ramo na D) |
| `322 - Rb.xlsx` | clientes já atendidos com o fornecedor |
| `302 - ….xls` | cadastro — coluna **O** = bloqueio (`Sim(S)` / `Não(N)`) |
| `1219 - Duplicatas ….xlsx` | clientes com duplicata vencida (código na C) |
| `query_pag.xls` | planos de pagamento por cliente |
| `364 - Preços ….xlsx` | preço de cada produto (última coluna com número) |
| `3315 - Tabela B.xls` | vendedor (RCA) de cada cliente |

Se algum relatório mudar de layout, ajuste a letra da coluna em **⚙ Colunas** — fica salvo.

## Temas

Seis temas: **Cascata**, **Claro**, **Meia-noite**, **Floresta**, **Areia** e **Neon**.

<p align="center">
  <img src="docs/img/tema-1.png" width="32%" alt="Tema Claro">
  <img src="docs/img/tema-2.png" width="32%" alt="Tema Meia-noite">
  <img src="docs/img/tema-5.png" width="32%" alt="Tema Neon">
</p>

## Por dentro

Feito em **Rust**, sem runtime nem dependências externas: um `.exe` único.

| Peça | Crate |
|---|---|
| Interface nativa (modo imediato) | [`egui` / `eframe`](https://github.com/emilk/egui) — DirectX 12 via `wgpu`, com OpenGL de reserva |
| Leitura de `.xls` e `.xlsx` | [`calamine`](https://github.com/tafia/calamine) |
| Escrita do Excel formatado | [`rust_xlsxwriter`](https://github.com/jmcnamara/rust_xlsxwriter) |
| Diálogos do Windows | [`rfd`](https://github.com/PolyMeilex/rfd) |
| Instalador e desinstalador | [NSIS](https://nsis.sourceforge.io) |

```
src/
├── core/            regras de negócio (sem interface — testáveis)
│   ├── bases.rs     leitura das 7 bases, detecção pelo nome do arquivo
│   ├── peneira.rs   o funil de exclusões
│   ├── plano.rs     a cascata e a prioridade dos clientes
│   ├── divisao.rs   balanceamento por vendedor (LPT)
│   ├── exportar.rs  Excel final
│   ├── automacao/   digitação automática: roteiros, mouse/teclado (SendInput) e fontes de dados
│   └── demo.rs      dados fictícios do modo demonstração
├── ui/              telas, temas e widgets desenhados à mão
└── cli.rs           modo linha de comando
```

### Compilar

```bash
cargo test            # regras da peneira, cascata e divisão
cargo run --release   # abre o app
cargo run --release -- --demo           # já abre com dados fictícios
cargo run --release -- --cli --demo     # roda o plano no terminal
```

Instalador: `makensis -DVERSAO=1.0.0 installer/cascata.nsi`.
Cada versão nova enviada para a `main` (o `version` do `Cargo.toml`) vira uma Release com o instalador e o portátil, compilados pelo GitHub Actions.

---

## English

**Cascata** is a Windows desktop app (Rust + egui) for list cleaning and ERP automation. It builds promotional-bonus order plans to hit supplier targets. It filters the month's customer base through a chain of exclusion rules (already-served, blocked, overdue invoices, special payment terms), allocates products in a *cascade* — each product rides along in every order until its target is met, then drops out — maps each customer to their sales rep, and splits the work across N data-entry people with a longest-processing-time balancer that never splits a rep's orders across lists. Output is a formatted Excel workbook plus one file per person. An optional automation module replaces old VBA macros: it drives the WinThor ERP with `SendInput` (mouse and keyboard) through editable step scripts with calibratable screen points, resolution scaling, pause/resume and an emergency stop. Ships as a single `.exe` with a no-admin NSIS installer/uninstaller, six themes and a built-in demo mode with synthetic data.

## Licença

MIT © Kayo Ibiapino
