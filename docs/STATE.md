# ABSOLUTA — Estado de desenvolvimento

Data: 20/12/2026\
Baseline: 4.0\
Spec: 0.1-draft\
Branch: master\
Último commit confirmado: 154b099 — feat(core): implement S1 lexer and token inspection\
Estado do working tree: alterações F2 posteriores a 154b099 ainda não commitadas (último git status informado). ADR 0001 presente; ADR 0002 deverá ser incorporado.\
Fase: F2 — revisão técnica verificada; falta somente validação release revisada e commit.\
Marco alcançado: frontend sintático da fatia S1. S1 executável ainda não alcançado.\
Próxima fase: F3 — resolução de nomes, tipos e primeira execução completa.

## Histórico verificado

| Marco | Evidência |
|---|---|
| F0 — Fundação | be15af1; workspace, dois crates, Git, toolchain fixada, Rust Edition 2024, resolver 3 |
| F1.1 — CLI | 3e1ce66; ajuda, versão, argumentos, stdout/stderr e códigos de saída |
| F1.2 — Leitura de fontes | 736427d; extensão .abs, leitura limitada a 1 MiB, caminhos do SO |
| F1.3/F1.4 — Source e integração | bac1949; SourceFile, FileId, Span, UTF-8, BOM, CRLF, diagnósticos, 29 testes |
| F2.1 — Lexer S1 | 154b099; 43 testes, tokens FILE |
| F2.2–F2 — AST, parser, lowering e CLI | implementados e validados após 154b099; 98 testes debug; release anterior 92; release da revisão e commit pendentes |

## Implementado e verificado

### F0 — Fundação [CONCLUÍDA]

- Dois crates: absoluta-core e absoluta-cli; dependência CLI → Core.
- Rust e Cargo 1.100.1, Edition 2024, Cargo resolver 3, toolchain fixada.
- Git local, baseline 4.0, comandos de qualidade.
- Primeiro commit: be15af1.

### F1 — Infraestrutura [CONCLUÍDA]

- CLI com args_os(), --help e --version; erros de uso, separação de streams e códigos de saída.
- load.rs na CLI, leitura real de examples/core/hello.abs (57 bytes no teste registrado), extensão .abs e limite de 1 MiB.
- Validação UTF-8 e limite compartilhado no Core.
- SourceFile, FileId, Span com offsets em bytes e limites UTF-8, extração segura, linha/coluna, BOM inicial e CRLF.
- Diagnósticos estruturados no Core; renderização central na CLI.
- Testes de arquivo ausente, tamanho limite, UTF-8 inválido, caminhos Unicode/espaços e argumentos.

### F2.1 — Lexer S1 [CONCLUÍDA]

- token.rs e lexer.rs; identificadores, inteiros decimais, textos/escapes, booleanos, operadores aritméticos e de comparação, vírgula, comentários, NL, ponto e vírgula, EOF.
- Spans originais, preservação de offsets BOM/CRLF, diagnósticos e limite de 200.000 tokens (incluindo EOF).
- Inspeção via tokens FILE.
- show é identificador, não keyword especial.

### F2.2 — AST e parser [VERIFICADA]

- syntax.rs e parser.rs; AST de superfície com Program, Stmt, Expr, operadores, spans e CallStyle.
- Precedência e associatividade, menos unário, agrupamentos, expressões e chamadas multilinha entre parênteses.
- Literais inteiros preservados como texto para posterior validação checked i64.
- Bindings, chamadas genéricas command/regular, argumentos posicionais, separadores e programa vazio.
- Comando aceita uma expressão completa; show 10 + 10, show (10 + 5) * 2, show -10 e show dobro(21) reconhecidos. Atribuição distingue subtração de comando unário; ver ADR 0002.
- Comparações encadeadas no mesmo nível rejeitadas; agrupamento explícito preservado.
- Limite de profundidade 128; recuperação em NL/;/EOF; até 32 diagnósticos sintáticos.
- ParseReport não disponibiliza programa parcial quando há erros. Erro léxico ou interno encerra análise.

### F2.3 — Lowering [VERIFICADA]

- lower.rs; representação não tipada separada da AST de superfície.
- Chamada command e regular normalizadas para Call comum, sem CallStyle.
- Remoção de Group após precedência determinada, preservando span da expressão interna.
- Bindings, valores literais, nomes, operações e chamadas aninhadas preservados.
- Nenhuma resolução de nomes, verificação de tipos ou execução antecipada.

### F2.4 — Inspeção sintática CLI e conformidade [VERIFICADA]

- ast FILE e lowered FILE: representação Debug de desenvolvimento.
- check FILE: **somente sintaxe**, imprime Syntax OK (syntax only) em caso válido.
- Diagnósticos múltiplos com posição: erro ABS-PAR-001 em 1:8 e 2:13, exit 2, comprovado manualmente.
- Testes de integração syntax_cli.rs com fixtures syntax_only.abs e invalid_syntax.abs.
- Golden tests de tokens e AST completa com spans, duas análises do mesmo input.
- Matriz determinística de 1.728 combinações de fragmentos; verificação de consistência de ParseReport e validade de spans de diagnóstico. Teste aprovado, não prova ausência de bugs.

## Testes executados — checkpoint de 20/12/2026

| Conjunto | Aprovados | Falhas |
|---|---:|---:|
| CLI unitários (main/load) | 5 | 0 |
| CLI integração (cli.rs) | 12 | 0 |
| CLI integração sintática (syntax_cli.rs) | 6 | 0 |
| Core unitários | 75 | 0 |
| Total | 98 | 0 |

Ambiente observado nos logs: Windows x86_64 MSVC, PowerShell, Rust/Cargo 1.100.1 fixados.

- cargo fmt --all — aprovado.
- cargo fmt --all -- --check — aprovado.
- cargo check --workspace --locked — aprovado.
- cargo test --workspace --locked — aprovado: 98/98 na revisão.
- cargo clippy --workspace --all-targets --locked -- -D warnings — aprovado sem avisos.
- Execução manual de ast, lowered, check em hello.abs e check inválido: comprovada.

Release anterior à revisão: cargo test --workspace --release --locked (92/92) e cargo build --workspace --release --locked aprovados. Repetir release na revisão de 98 testes antes do commit. Ainda não comprovados: --offline explícito, Linux/CI, fuzz dedicado, benchmarks e prova formal.

## Decisões e ADRs

- Dedicação variável, sem carga horária obrigatória; projeto pessoal de longo prazo.
- Primeiro caso de automação: CSV com dados fictícios.
- Arquitetura mestre 4.0, dois crates e separação Core/CLI preservadas.
- Repositório local; nenhum release público comprovado.
- E01: comandos sem parênteses aceitam expressões completas; chamadas regulares coexistem com interpretação única; sem keyword por verbo. ADR 0002 substitui o limite anterior a argumento atômico.
- E01: blocos de controle e funções delimitados por indentação e dois-pontos; else/else if alinhados. Chaves não delimitam blocos; schema literals de S3 não são blocos.
- INDENT/DEDENT e regras exatas de layout só serão especificados/implementados em F4a.
- Forma principal de função sem anotações obrigatórias aprovada; forma anotada continua opcional. Algoritmo de inferência de parâmetros, retorno e assinaturas S2 permanece em avaliação em F4a.
- E01: autor revisou sintaxe, propôs simplificações e aprovou o caminho no diálogo de 20/12/2026; decisão consolidada em ADR 0002. Evidência técnica S1: 98 testes. Exemplos S2+ em papel não são recursos existentes.
- E02: tipagem estática forte com inferência local e sem coerção implícita aprovada para S1. = cria ou atualiza o mesmo slot; tipo fixado na primeira atribuição. Remover var/set do núcleo inicial. Validar em F3, sem dois sistemas de tipos.

- Funções internas ao módulo por padrão.
- Modificador pub para exposição pública explícita.
- Implementação e regras detalhadas de visibilidade
  adiadas até a fase de módulos.
- Visibilidade não substitui o sistema de permissões.

## Limitações e pendências

- A linguagem já lê, tokeniza e analisa arquivos .abs, inclusive normaliza a AST. Ainda não resolve nomes, não valida tipos e não executa programas .abs.
- check é sintático; pode aceitar nomes não definidos ou chamadas que posteriormente serão inválidas.
- Recuperação do lexer interrompe no primeiro erro; recuperação do parser em grupos multilinha incompletos pode pular linhas. Nenhuma AST com erros é entregue para execução.
- Diagnósticos humanos ainda não mostram trechos de código; posições usam percurso linear.
- Saídas de ast/lowered são Debug de desenvolvimento, não API estável.
- Indentação, controle, funções, listas e opções nomeadas ainda não implementados.
- Execução checked i64, host fake, JSON diagnostics, run, conformidade de execução S1 e testes de debug/release do evaluator são escopo F3.
- Validação Linux/CI, fuzz dedicado e benchmarks pendentes; a matriz limitada não substitui esses testes.
- Último commit F2 posterior a 154b099 ainda não confirmado.

## Próxima tarefa única

Encerrar F2: incorporar ADR 0002, executar test/build release da revisão, conferir diff (incluindo arquivos novos) e commitar. Atualizar o hash confirmado e evidência release após obter resultados; E01/E02 já decididos para S1.

Fase: F2 concluída
Próxima fase: F3 — Semântica e execução
Próxima tarefa: F3.1 — Resolução de nomes,
criação e atualização de variáveis e catálogo de funções nativas.

## Próximas tarefas dependentes

1. F3.1 — resolve.rs e intent.rs: tabela de símbolos sequencial e slots, criação/reatribuição por =, RHS antes de criar slot, resolução de show por catálogo, nomes indefinidos e proteção de builtins, sem host.
2. F3.2 — types.rs: tipos S1, inferência local, validação estática, assinatura de show e representação checked privada.
3. F3.3–F3.6 — valores, evaluator checked, RuntimeHost/FakeHost, run/check semântico e primeira execução real de hello.abs; gates de conformidade.

## Autoria

Gabriel José de Almeida, autor e responsável pelo projeto, com assistência de IA. Implementação e validações locais registradas nos logs compartilhados.
