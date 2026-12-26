# Absoluta |A|

Linguagem de programação autoral escrita em Rust, com sintaxe simples, tipagem estática forte e execução determinística. Uma linguagem para expressar intenções com controle: código quando há certeza; IA explícita quando houver interpretação (etapa futura).

**Estado:** 0.1.0 de desenvolvimento · spec 0.1-draft · F4a/S2 tecnicamente concluída; 454 testes aprovados em debug e release offline no Windows x86_64 MSVC. Catálogo RF06 consolidado (09365ec). F4b.1 concluída tecnicamente: 485 testes release offline aprovados; Core debug 400/400, commit a801ef0. F4b.2a: política TOML de console e limites, 508 testes debug aprovados. F4b.2b: escopos lexicais, 523/523 testes release offline, Core debug 416/416, Clippy e build release aprovados; commit/push F4b.2 pendentes. Não é um release estável nem um sandbox.

## Primeiro programa

Salve como hello.abs:

```abs
show "Hello, World!"
```

No terminal, após instalar a CLI:

```powershell
absoluta hello.abs
```

## A linguagem hoje

```abs
ask nome = "Qual seu nome? "
ask int idade = "Qual sua idade? "

if idade >= 18:
    show "{nome} é maior de idade"
else:
    show "{nome} é menor de idade"

numeros = [10, 20, 30]
int vazia = []
numeros[0] = 15
show len(numeros)

for numero in numeros:
    show numero
```

Função simples; o checker infere uma assinatura estática a partir do corpo e dos usos:

```abs
fn multiplicar(a, b):
    return a * b

show multiplicar(6, 7)
```

Forma avançada: tipo explícito e expressão final como resultado:

```abs
fn media(float a, float b) -> float:
    (a + b) / 2.0

show media(3.0, 5.0)
```

Tipos: int, float, text e bool; listas homogêneas desses tipos. Não há coerções implícitas. `=` cria ou atualiza variável sem alterar seu tipo; blocos usam quatro espaços e dois-pontos. `ask` lê entrada escalar validada por meio do host; `show` imprime uma expressão. Float binário não garante precisão decimal exata.

## Desenvolvimento local

Na raiz do workspace com a toolchain Rust fixada no repositório:

```powershell
cargo install --path crates/absoluta-cli --locked --force
absoluta examples/core/first_program.abs
absoluta examples/core/ask.abs
```

Durante desenvolvimento, sem reinstalar:

```powershell
cargo run --quiet -p absoluta-cli -- examples/core/functions.abs
```

| Comando | Uso |
|---|---|
| absoluta FILE.abs | Executar diretamente |
| absoluta run FILE.abs | Executar explicitamente |
| absoluta check FILE.abs | Verificar sintaxe/nomes/tipos sem execução ou stdin |
| absoluta check FILE.abs --format json | Diagnósticos JSON v1 e requisitos de efeitos de console |
| absoluta FILE.abs --policy FILE.toml | Política restritiva de console/limites (F4b.2a; -p também aceito) |
| absoluta run FILE.abs --format json | Diagnósticos JSON Lines em stderr |
| absoluta tokens FILE.abs | Inspecionar tokens |
| absoluta ast FILE.abs | Inspecionar AST |
| absoluta lowered FILE.abs | Inspecionar AST normalizada |
| absoluta source FILE.abs | Inspecionar leitura (desenvolvimento) |
| absoluta --help / --version | Referência local |

Exemplos adicionais em examples/core: conditionals.abs, logical.abs, lists.abs, list_display.abs, iteration.abs, interpolation.abs, indexing.abs, functions.abs, float.abs e ask.abs. Extensão de linguagem VS Code local em tooling/vscode (checkpoint F3; realce S2 ainda requer revisão); ícone do binário incorporado para Windows.

## Arquitetura

```text
.abs (fonte UTF-8)
  → Lexer / Tokens
  → Parser / AST
  → Lowering (normalização)
  → Resolver (nomes, slots, funções)
  → Inferência e Checker (tipos)
  → CheckedProgram
  → Interpretador / RuntimeHost
```

- crates/absoluta-core: análise e execução, sem I/O direto de console.
- crates/absoluta-cli: processo, arquivo fonte, diagnósticos, stdin/stdout.
- examples/core: programas de demonstração.
- docs: plano, decisões e evidências.
- tooling/vscode: suporte de editor local.

## Verificações

```powershell
cargo fmt --all -- --check
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --release --locked --offline
cargo build --workspace --release --locked --offline
```

Checkpoint F4b.1: 485 testes release offline (400 Core + 85 CLI), 400 Core debug no trecho de log final, Clippy sem avisos e build release offline aprovados em F4b.1b. F4b.1a: 470 testes debug integrais. Commit/push F4b.1 confirmados (a801ef0); F4b.2a: 508 testes debug aprovados (401 Core + 107 CLI), check/fmt/Clippy e autorização manual confirmados. F4b.2b: 523/523 release offline (416 Core + 107 CLI), 416 Core debug no trecho recebido, Clippy e build release offline aprovados. Linux/CI, auditoria e corpus independente não comprovados.

## Documentação e direção

- [Estado operacional](docs/STATE.md)
- [Plano mestre — baseline 4.0](docs/PROJETO_FINAL_ABSOLUTA.md)
- [Decisões F4a](docs/F4a_DECISOES.md)
- [Listas, controle e interpolação](docs/F4a_LISTAS.md)
- [Funções](docs/F4a_FUNCOES.md)
- [Float](docs/F4a_FLOAT.md)
- [Entrada ask](docs/F4a_ASK.md)
- [Catálogo de assinaturas e efeitos — RF06](docs/F4a_RF06.md)

- [F4b.1a — análise de efeitos](docs/F4b1_EFEITOS.md)
- [F4b.1b — autorização de console](docs/F4b1_AUTORIZACAO.md)

- [F4b.2a — política TOML](docs/F4b2_POLICY.md)
- [F4b.2b — escopos lexicais de arquivos](docs/F4b2_ESCOPO_ARQUIVOS.md)

Próximo gate: commitar e publicar no remoto privado o checkpoint F4b.2; depois F4b.3 (dry-run), filesystem seguro e F4c (CSV fictício). Os nomes futuros --read/-r e --write/-w já foram aprovados, mas as flags são rejeitadas até existir adapter seguro. IA, browser, módulos, tabelas e permissões de arquivos ainda não são funcionalidades implementadas. A publicação será deliberada pelo autor após os gates; licença pública ainda não definida.

Autoria: Gabriel José de Almeida, com assistência de IA.
