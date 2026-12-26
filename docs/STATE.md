# ABSOLUTA — Estado de desenvolvimento

Data: 26/12/2026 (encerramento técnico F4b.2).\
Baseline: 4.0 | Spec: 0.1-draft | CLI/Core: 0.1.0.

**Fase: F4b.2 — implementação e validação concluídas no Windows; commit/push pendentes.** F4b.2a: 508/508 debug aprovados, check/fmt/Clippy e política de console verificados. F4b.2b: 523/523 release offline, 416/416 Core debug no trecho recebido, Clippy e build release offline aprovados. Próximo subgate: F4b.3 — dry-run.

Branch: main (último estado confirmado). Último commit local/remoto comprovado: `a801ef0` — feat(core): implement effect analysis and capability authorization. Remoto: `origin/main` (GabrielJalmeida/Absoluta). F4b.2a/2b verificadas conforme logs, ainda sem commit confirmado; atualizar o hash após confirmação. Repositório deve permanecer privado conforme decisão do autor.

## Histórico

| Marco | Evidência |
|---|---|
| F0 | be15af1 — workspace Rust, toolchain fixada, Git |
| F1 | 3e1ce66, 736427d, bac1949 — CLI, leitura, SourceFile/Span/diagnósticos, integração |
| F2 | 154b099, b606b43 — lexer, AST, parser, lowering; 98 testes debug/release |
| F3 | f7aa605, 6534bf7, 408f234, c890355, 304cc5f — resolução, checker, interpretador, saída local, JSON v1, executável absoluta, ícone e editor local; 174 testes debug/release offline |
| F4a — controle | Layout, if/else if/else e operadores lógicos; variáveis com tipo fixo e escopos |
| F4a — listas | Listas homogêneas, prefixos, show, len, for, interpolação, índices; 313 testes debug no checkpoint de indexação |
| F4a — funções | Formas simples e avançada, inferência e execução; 384 testes debug |
| F4a — float | 410 testes debug; exemplo executado |
| F4a — ask | 444 testes debug/release; exemplo interativo executado e instalação release comprovada; commit 90336cc |
| F4a — RF06 | 454 testes debug/release, build release offline, fmt, check e Clippy aprovados; commit/push 09365ec |
| F4b.1a — análise de efeitos | 470 testes debug, JSON manual, fmt, check e Clippy aprovados; incorporada no release F4b.1b |
| F4b.1b — autorização de console | 485 testes release offline (400 Core, 85 CLI), 400 Core em debug, Clippy e build release offline aprovados; commit/push a801ef0 |
| F4b.2a — política TOML | 508/508 debug (401 Core + 107 CLI), fmt, check, Clippy e autorização manual verificados; revisão cumulativa release em F4b.2b |
| F4b.2b — escopo lexical | 523/523 release offline (416 Core + 107 CLI), 416 Core debug no trecho recebido, Clippy e build release offline aprovados; sem I/O de script |

## Implementado e verificado

- Core/CLI em Rust Edition 2024, resolver Cargo 3, Rust/Cargo 1.100.1 fixados.
- Pipeline: SourceFile/Span → Lexer/Tokens → Parser/AST → Lowering → Resolver → Inferência/Checker → CheckedProgram → análise de requisitos → Interpretador → host autorizado → RuntimeHost.
- CLI: absoluta FILE.abs, run, check (sem execução), tokens, ast, lowered, source, help/version; JSON v1 para run/check; exits 0/1/2/3/5 e mapeamento de ABS-CAP-001 ao exit 4 verificado por teste unitário. 6 ainda reservado.
- UTF-8, CRLF/BOM, limites de fonte 1 MiB e tokens 200.000, diagnósticos com posição, sem AST parcial executável.
- Blocos por quatro espaços e dois-pontos, indent/dedent, if/else if/else, for; Bool estrito, and/or com curto-circuito e not; escopo de bloco e locais frescos em iteração.
- Escalares: int (i64 checked), float (f64 finito), text (UTF-8), bool; Unit interno. Inferência local com tipo fixado na primeira atribuição. = cria/atualiza, sem var/set e coerções implícitas.
- Listas homogêneas de escalares: literal com inferência, `int numeros = []` ou outro prefixo contextual para vazia; show, len, for, igualdade estrutural, índice zero-based e atualização sem redimensionamento, cópia por valor/snapshot.
- Interpolação direta de variável escalar `"Olá, {nome}!"`; {{ e }} literais; sem expressão arbitrária entre chaves.
- Funções nomeadas no topo: simples `fn multiplicar(a, b):` + return, avançada `fn multiplicar(int a, int b) -> int:` + expressão final sem return. Inferência monomórfica por restrições, erros de ambiguidade, frames separados, sem captura/recursão, checagem de todos os caminhos.
- Entrada `ask nome`, `ask nome = "Nome? "`, `ask int idade = "Idade? "`, também float/text/bool. Novo nome sem anotação é Text, slot existente conserva tipo escalar. Mensagem Text, stdout sem LF extra e flush, stdin pelo RuntimeHost; EOF, entrada inválida e limites diagnosticados. check não executa, não lê stdin e não emite prompts.
- Limites de passos, texto, saída, listas, chamadas e descida combinada; entrada 64 KiB/linha e 1 MiB cumulativo. Quadros detalhados nos documentos F4a.
- RF06: catálogo central BuiltinSpec para show/len; assinatura compartilhada por inferência, checker e validação defensiva do interpretador. show tem efeito ConsoleWrite; len não tem efeito de host direto. ask_effects registra ConsoleRead e ConsoleWrite quando há prompt. Entrada simulada com dois argumentos existe somente em testes; ausente na compilação de produção.

- F4b.1a: requirements em check JSON v1, análise conservadora de console.read/write, atravessa funções alcançáveis e inclui ramos potenciais sem executar. F4b.1b usa CapabilitySet explícito, preflight e autorização antes de cada acesso ao host. Ver [efeitos](F4b1_EFEITOS.md) e [autorização](F4b1_AUTORIZACAO.md).

## Qualidade — último checkpoint F4b.2b

| Suíte | Release offline | Falhas |
|---|---:|---:|
| CLI unitários | 20 | 0 |
| ask_cli | 4 | 0 |
| catalog_cli | 1 | 0 |
| cli | 12 | 0 |
| float_cli | 3 | 0 |
| functions_syntax_cli | 10 | 0 |
| indexing_cli | 3 | 0 |
| interpolation_cli | 1 | 0 |
| json_cli | 22 | 0 |
| lists_cli | 3 | 0 |
| policy_cli | 13 | 0 |
| runtime_cli | 9 | 0 |
| syntax_cli | 6 | 0 |
| Core | 416 | 0 |
| **Total** | **523** | **0** |

Evidência de 26/12/2026: cargo test --workspace --release --locked --offline
523/523; cargo build --workspace --release --locked --offline aprovado;
cargo clippy --workspace --all-targets --locked -- -D warnings aprovado.
O log debug recebido inicia no meio da suíte do Core e confirma 416/416;
não contém a saída CLI inicial. F4b.2a anterior: 508/508 debug completos.
Repetir fmt --check e check --locked finais antes do commit; o trecho
mais recente não inclui suas saídas. Nenhum resultado Linux/CI ou
auditoria independente é inferido deste gate.

## Qualidade — checkpoint release anterior (F4b.1)

| Suíte | Debug (CLI F4b.1a; Core F4b.1b) | Release offline F4b.1b | Falhas |
|---|---:|---:|---:|
| CLI unitários | 11 | 11 | 0 |
| ask_cli | 4 | 4 | 0 |
| cli | 12 | 12 | 0 |
| float_cli | 3 | 3 | 0 |
| functions_syntax_cli | 10 | 10 | 0 |
| indexing_cli | 3 | 3 | 0 |
| interpolation_cli | 1 | 1 | 0 |
| json_cli | 22 | 22 | 0 |
| lists_cli | 3 | 3 | 0 |
| runtime_cli | 9 | 9 | 0 |
| syntax_cli | 6 | 6 | 0 |
| catalog_cli | 1 | 1 | 0 |
| Core | 400 | 400 | 0 |
| **Total** | **Log final parcial** | **485** | **0** |

Release offline: contagem integral confirmada na revisão final F4b.1b. Debug: o trecho final recebido confirma 400/400 testes do Core; a parte inicial da saída CLI não estava incluída. Os 85 CLI em debug correspondem à contagem já observada na revisão F4b.1a; não se afirma que o log final mostra integralmente 485/485 debug. Todos os 85 testes de CLI foram comprovados na revisão final em release.

- cargo fmt --all e cargo fmt --all -- --check: aprovados.
- cargo check --workspace --locked: aprovado.
- cargo test --workspace --locked: 400/400 Core na revisão corrigida F4b.1b; 470/470 integral em F4b.1a.
- cargo test --workspace --release --locked --offline: 485/485 F4b.1b.
- cargo build --workspace --release --locked --offline: aprovado.
- git diff --cached --check: aprovado no commit F4b.1 (a801ef0); repetir no próximo checkpoint. Avisos LF/CRLF foram observados em checkpoints anteriores.
- cargo clippy --workspace --all-targets --locked -- -D warnings: aprovado.
- Checkpoint pré-RF06: cargo install --path crates/absoluta-cli --locked --force: aprovado, build otimizado e substituição de absoluta.exe; aviso de override do rustup, não erro de compilação.
- absoluta examples/core/ask.abs: execução interativa real comprovada.
- Release integral pré-RF06: 444/444 conforme registro complementar do autor. Revisão RF06: 454/454 debug e release offline. Debug offline, Linux/CI, fuzz dedicado, auditoria e benchmark ainda não comprovados para RF06. Gate release F3 histórico: 174/174 offline.
- A suíte não prova ausência de bugs.

## F4b.2a — Verificada em debug

- TOML escolhido para policy, --policy/-p explicitamente selecionado. A política restringe console e os nove limites de RuntimeLimits; campos desconhecidos, duplicatas e valores inválidos são rejeitados.
- --read/-r e --write/-w aprovados como nomes de grants futuros; ainda rejeitados na CLI enquanto não houver adapters seguros.
- Check com política valida requisitos sem executar. ABS-CAP-004/exit 4 para política inválida. Ver [F4b2_POLICY.md](F4b2_POLICY.md).
- Cargo.lock atualizado pelo Cargo; check/test --locked e Clippy aprovados.
- 508/508 testes debug: 401 Core, 107 CLI. Execução do first_program com console.write concedido aprovada; ask negado com ABS-CAP-001 antes de prompt. A revisão cumulativa F4b.2b foi aprovada em release offline.

## F4b.2b — Verificada

- `file_scope.rs`: caminhos relativos portáveis e limitados, grants Read e WriteNew independentes, interseção lexical com teto opcional.
- Alvo conhecido é avaliado pelo escopo; alvo dinâmico só pode ser adiado quando existe sobreposição de grant e teto; precisa de validação concreta posterior.
- Modelo puro, sem operação no SO, integração de CLI/policy ou declaração de novo builtin. Flags de filesystem continuam rejeitadas.
- 15 testes novos aprovados em release como parte dos 523. Ver [F4b2_ESCOPO_ARQUIVOS.md](F4b2_ESCOPO_ARQUIVOS.md).

## Decisões de linguagem aprovadas

Ver [F4a_DECISOES.md](F4a_DECISOES.md) para registro consolidado e os documentos [listas](F4a_LISTAS.md), [funções](F4a_FUNCOES.md), [float](F4a_FLOAT.md) e [ask](F4a_ASK.md). Mantém-se a simplificação sem abdicar de tipagem e validação. Funções internas por padrão e pub explícito serão implementados apenas na fase de módulos. Convenções futuras de tuplas, dicionários, listas heterogêneas, conversões, Decimal e visibilidade ainda não concretizadas.

## Limitações

- RF06 declara efeitos diretos; F4b.1a analisa requisitos transitivos de console. F4b.1b autoriza apenas console. F4b.2a inclui policy externa para console; F4b.2b modela escopos lexicais de diretório sem grants efetivos no host. Ainda sem dry-run, arquivos/rede, CSV/tabelas, IA, browser ou módulos.
- ask é leitura de console, não autorização; pode bloquear indefinidamente; limites de bytes não são timeout; sem retry automático ou modo secreto.
- Sem recursão, closures, while, listas aninhadas/heterogêneas, expansão de listas, fatiamento, indexação Text, operações mistas int/float, expoente decimal ou arredondamento monetário exato.
- Não afirmar que runtime seja sandbox ou linguagem pronta para produção. Os diagnósticos humanos escapam controles perigosos, mas stdout de programa não é sanitização universal.
- Suporte VS Code local e ícone do executável vieram de F3; realce das novas construções S2 ainda deve ser atualizado/revalidado no tooling. Sem LSP. Repositório remoto privado; sem release público.
- Baseline mestre e roadmap preservados; o trabalho diário pode parar neste ponto sem perder continuidade.

## Próxima tarefa única

Encerrar o checkpoint versionado F4b.2: confirmar fmt --check e check --locked finais (não visíveis no trecho mais recente), revisar diff, commitar incluindo Cargo.lock atualizado pelo Cargo, e push. Próxima implementação: F4b.3 (dry-run com host simulado e resultados honestos); não liberar adaptadores externos antes dos próprios gates.

## Próximas etapas dependentes

1. F4b — modelo de autoridade/capabilities, análise de requisitos, autorização pelo host, dry-run honesto e testes negativos. Sem leitura/escrita externa antes do gate.
2. F4c — primeira automação de valor com CSV fictício e schema, validação, filtro e saída autorizada.
3. F4d, F5, F6, F7 e F8 conforme plano mestre; não ampliar escopo antecipadamente.

Autoria: Gabriel José de Almeida, com assistência de IA. Evidências registradas a partir de logs locais compartilhados, não de auditoria independente.
