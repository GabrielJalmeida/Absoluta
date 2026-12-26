# ABSOLUTA — Estado de desenvolvimento

Data: 25/12/2026 (checkpoint de encerramento técnico de F4a).\
Baseline: 4.0 | Spec: 0.1-draft | CLI/Core: 0.1.0.

**Fase: F4a — Núcleo S2 concluída tecnicamente no Windows.** S2 executa programas reais; catálogo RF06 e gates locais aprovados. Encerramento documental fornecido neste checkpoint; commit/push da revisão ainda pendentes. Próxima fase: F4b, não iniciada.

Branch: main (último estado confirmado). Último commit local/remoto comprovado: `90336cc` — feat: checkpoint S2 functions, lists, floats and interactive input. Remoto: `origin/main` (GabrielJalmeida/Absoluta). A revisão RF06 foi validada sobre esse HEAD; commit e push do encerramento ainda não comprovados. Repositório deve permanecer privado conforme decisão do autor.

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
| F4a — RF06 | 454 testes debug/release, build release offline, fmt, check e Clippy aprovados; commit/push pendentes |

## Implementado e verificado

- Core/CLI em Rust Edition 2024, resolver Cargo 3, Rust/Cargo 1.100.1 fixados.
- Pipeline: SourceFile/Span → Lexer/Tokens → Parser/AST → Lowering → Resolver → Inferência/Checker → CheckedProgram → Interpretador → RuntimeHost.
- CLI: absoluta FILE.abs, run, check (sem execução), tokens, ast, lowered, source, help/version; JSON v1 para run/check; exits 0/1/2/3/5. 4 e 6 reservados.
- UTF-8, CRLF/BOM, limites de fonte 1 MiB e tokens 200.000, diagnósticos com posição, sem AST parcial executável.
- Blocos por quatro espaços e dois-pontos, indent/dedent, if/else if/else, for; Bool estrito, and/or com curto-circuito e not; escopo de bloco e locais frescos em iteração.
- Escalares: int (i64 checked), float (f64 finito), text (UTF-8), bool; Unit interno. Inferência local com tipo fixado na primeira atribuição. = cria/atualiza, sem var/set e coerções implícitas.
- Listas homogêneas de escalares: literal com inferência, `int numeros = []` ou outro prefixo contextual para vazia; show, len, for, igualdade estrutural, índice zero-based e atualização sem redimensionamento, cópia por valor/snapshot.
- Interpolação direta de variável escalar `"Olá, {nome}!"`; {{ e }} literais; sem expressão arbitrária entre chaves.
- Funções nomeadas no topo: simples `fn multiplicar(a, b):` + return, avançada `fn multiplicar(int a, int b) -> int:` + expressão final sem return. Inferência monomórfica por restrições, erros de ambiguidade, frames separados, sem captura/recursão, checagem de todos os caminhos.
- Entrada `ask nome`, `ask nome = "Nome? "`, `ask int idade = "Idade? "`, também float/text/bool. Novo nome sem anotação é Text, slot existente conserva tipo escalar. Mensagem Text, stdout sem LF extra e flush, stdin pelo RuntimeHost; EOF, entrada inválida e limites diagnosticados. check não executa, não lê stdin e não emite prompts.
- Limites de passos, texto, saída, listas, chamadas e descida combinada; entrada 64 KiB/linha e 1 MiB cumulativo. Quadros detalhados nos documentos F4a.
- RF06: catálogo central BuiltinSpec para show/len; assinatura compartilhada por inferência, checker e validação defensiva do interpretador. show tem efeito ConsoleWrite; len não tem efeito de host direto. ask_effects registra ConsoleRead e ConsoleWrite quando há prompt. Entrada simulada com dois argumentos existe somente em testes; ausente na compilação de produção.

## Qualidade — última evidência local

| Suíte | Debug | Release offline | Falhas |
|---|---:|---:|---:|
| CLI unitários | 11 | 11 | 0 |
| ask_cli | 4 | 4 | 0 |
| cli | 12 | 12 | 0 |
| float_cli | 3 | 3 | 0 |
| functions_syntax_cli | 10 | 10 | 0 |
| indexing_cli | 3 | 3 | 0 |
| interpolation_cli | 1 | 1 | 0 |
| json_cli | 18 | 18 | 0 |
| lists_cli | 3 | 3 | 0 |
| runtime_cli | 9 | 9 | 0 |
| syntax_cli | 6 | 6 | 0 |
| catalog_cli | 1 | 1 | 0 |
| Core | 373 | 373 | 0 |
| **Total** | **454** | **454** | **0** |

- cargo fmt --all e cargo fmt --all -- --check: aprovados.
- cargo check --workspace --locked: aprovado.
- cargo test --workspace --locked: 454/454.
- cargo test --workspace --release --locked --offline: 454/454.
- cargo build --workspace --release --locked --offline: aprovado.
- git diff --check: sem erros de whitespace; avisos LF/CRLF. Arquivos novos devem ser conferidos no diff staged.
- cargo clippy --workspace --all-targets --locked -- -D warnings: aprovado.
- Checkpoint pré-RF06: cargo install --path crates/absoluta-cli --locked --force: aprovado, build otimizado e substituição de absoluta.exe; aviso de override do rustup, não erro de compilação.
- absoluta examples/core/ask.abs: execução interativa real comprovada.
- Release integral pré-RF06: 444/444 conforme registro complementar do autor. Revisão RF06: 454/454 debug e release offline. Debug offline, Linux/CI, fuzz dedicado, auditoria e benchmark ainda não comprovados para RF06. Gate release F3 histórico: 174/174 offline.
- A suíte não prova ausência de bugs.

## Decisões de linguagem aprovadas

Ver [F4a_DECISOES.md](F4a_DECISOES.md) para registro consolidado e os documentos [listas](F4a_LISTAS.md), [funções](F4a_FUNCOES.md), [float](F4a_FLOAT.md) e [ask](F4a_ASK.md). Mantém-se a simplificação sem abdicar de tipagem e validação. Funções internas por padrão e pub explícito serão implementados apenas na fase de módulos. Convenções futuras de tuplas, dicionários, listas heterogêneas, conversões, Decimal e visibilidade ainda não concretizadas.

## Limitações

- RF06 declara efeitos diretos, sem análise transitiva de efeitos, política de permissões, dry-run, capacidades de arquivos/rede, CSV/tabelas, IA, browser ou módulos.
- ask é leitura de console, não autorização; pode bloquear indefinidamente; limites de bytes não são timeout; sem retry automático ou modo secreto.
- Sem recursão, closures, while, listas aninhadas/heterogêneas, expansão de listas, fatiamento, indexação Text, operações mistas int/float, expoente decimal ou arredondamento monetário exato.
- Não afirmar que runtime seja sandbox ou linguagem pronta para produção. Os diagnósticos humanos escapam controles perigosos, mas stdout de programa não é sanitização universal.
- Suporte VS Code local e ícone do executável vieram de F3; realce das novas construções S2 ainda deve ser atualizado/revalidado no tooling. Sem LSP. Repositório remoto privado; sem release público.
- Baseline mestre e roadmap preservados; o trabalho diário pode parar neste ponto sem perder continuidade.

## Próxima tarefa única

Registrar commit/push do encerramento F4a sem incluir arquivos pessoais de teste. Depois iniciar F4b.1: modelar efeitos/requisitos/outcomes e capacidades e construir análise conservadora transitiva a partir de CheckedProgram e dos descritores RF06. Incluir efeitos de expressões e prompts, corpos de funções alcançáveis e todos os ramos possíveis; check permanece sem host. Não liberar adaptadores externos antes da autorização e gates de F4b.

## Próximas etapas dependentes

1. F4b — modelo de autoridade/capabilities, análise de requisitos, autorização pelo host, dry-run honesto e testes negativos. Sem leitura/escrita externa antes do gate.
2. F4c — primeira automação de valor com CSV fictício e schema, validação, filtro e saída autorizada.
3. F4d, F5, F6, F7 e F8 conforme plano mestre; não ampliar escopo antecipadamente.

Autoria: Gabriel José de Almeida, com assistência de IA. Evidências registradas a partir de logs locais compartilhados, não de auditoria independente.
