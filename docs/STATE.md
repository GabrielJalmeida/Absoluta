# ABSOLUTA — Estado de desenvolvimento

Data: 20/12/2026\
Baseline: 4.0\
Spec: 0.1-draft\
Branch: master\
Último commit confirmado no momento deste registro: `b606b43` — feat(core): complete S1 frontend, parser and lowering.\
Estado do working tree antes do commit F3: 4 arquivos rastreados modificados e 13 novos arquivos de código, testes, fixtures e exemplo, conforme `git status --short` informado.\
Fase: F3 — semântica e execução; F3.1–F3.4 verificadas em debug e release. F3.5 e gates finais pendentes.\
Marco alcançado: S1 executável — primeiro programa `.abs` executado pelo Core, pela CLI e pelo executável release diretamente, em 20/12/2026.\
Próxima tarefa: registrar o checkpoint de execução no Git e prosseguir com F3.5 — diagnósticos estruturados para ferramentas.

## Histórico verificado

| Marco | Evidência |
|---|---|
| F0 — Fundação | `be15af1`; workspace, dois crates, Git, toolchain fixada, Rust Edition 2024, resolver 3 |
| F1.1 — CLI | `3e1ce66`; ajuda, versão, argumentos, stdout/stderr e códigos de saída |
| F1.2 — Leitura de fontes | `736427d`; extensão .abs, leitura limitada a 1 MiB, caminhos do SO |
| F1.3/F1.4 — Source e integração | `bac1949`; SourceFile, FileId, Span, UTF-8, BOM, CRLF, diagnósticos, 29 testes |
| F2.1 — Lexer S1 | `154b099`; 43 testes, tokens FILE |
| F2.2–F2.4 — AST, parser, lowering e CLI | `b606b43`; 98 testes em debug e release; build release e Clippy aprovados; ADR 0001 e ADR 0002 |
| F3.1 — Resolver e catálogo de funções nativas | 107 testes aprovados; slots sequenciais, resolução de nomes, proteção de builtins |
| F3.2 — Sistema de tipos e Type Checker | 115 testes após types.rs; 125 após checker.rs; inferência local e representação checked |
| F3.3 — Valores e interpretador | 135 testes após value.rs; 147 após interpreter.rs; Hello World executado no Core com host fake |
| F3.4 — CLI semântica e execução S1 | 156 testes em debug e release, build release, Clippy e execução manual aprovados; commit F3 ainda pendente |

## Implementado e verificado

### F0 — Fundação [CONCLUÍDA]

- Dois crates, `absoluta-core` e `absoluta-cli`; dependência CLI → Core.
- Rust e Cargo 1.100.1, Edition 2024, Cargo resolver 3, toolchain fixada.
- Git local, baseline 4.0, comandos de qualidade.
- Primeiro commit: `be15af1`.

### F1 — Infraestrutura [CONCLUÍDA]

- CLI com `args_os()`, `--help` e `--version`; erros de uso, separação de streams e códigos de saída.
- `load.rs` na CLI; leitura real de `examples/core/hello.abs` (57 bytes no teste registrado), extensão `.abs` e limite de 1 MiB.
- Validação UTF-8 e limite compartilhado no Core.
- SourceFile, FileId, Span com offsets em bytes e limites UTF-8, extração segura, linha/coluna, BOM inicial e CRLF.
- Diagnósticos estruturados no Core; renderização central na CLI.
- Testes de arquivo ausente, tamanho limite, UTF-8 inválido, caminhos Unicode/espaços e argumentos.

### F2.1 — Lexer S1 [CONCLUÍDA]

- `token.rs` e `lexer.rs`; identificadores, inteiros decimais, textos/escapes, booleanos, operadores aritméticos e de comparação, vírgula, comentários, NL, ponto e vírgula, EOF.
- Spans originais, preservação de offsets BOM/CRLF, diagnósticos e limite de 200.000 tokens (incluindo EOF).
- Inspeção via `tokens FILE`.
- `show` é identificador, não keyword especial.

### F2.2 — AST e parser [CONCLUÍDA]

- `syntax.rs` e `parser.rs`; AST de superfície com Program, Stmt, Expr, operadores, spans e CallStyle.
- Precedência e associatividade, menos unário, agrupamentos, expressões e chamadas multilinha entre parênteses.
- Literais inteiros preservados como texto para posterior validação checked i64.
- Bindings, chamadas genéricas command/regular, argumentos posicionais, separadores e programa vazio.
- Comando aceita uma expressão completa; `show 10 + 10`, `show (10 + 5) * 2`, `show -10` e `show dobro(21)` reconhecidos sintaticamente. Atribuição distingue subtração de comando unário; ver ADR 0002. Funções definidas pelo usuário ainda não existem.
- Comparações encadeadas no mesmo nível rejeitadas; agrupamento explícito preservado.
- Limite de profundidade 128; recuperação em NL/;/EOF; até 32 diagnósticos sintáticos.
- ParseReport não disponibiliza programa parcial quando há erros. Erro léxico ou interno encerra análise.

### F2.3 — Lowering [CONCLUÍDA]

- `lower.rs`; representação não tipada separada da AST de superfície.
- Chamada command e regular normalizadas para Call comum, sem CallStyle.
- Remoção de Group após precedência determinada, preservando span da expressão interna.
- Bindings, valores literais, nomes, operações e chamadas aninhadas preservados.
- Nenhuma resolução de nomes, verificação de tipos ou execução antecipada.

### F2.4 — Inspeção sintática CLI e conformidade [CONCLUÍDA]

- `ast FILE` e `lowered FILE`: representação Debug de desenvolvimento.
- Na F2, `check FILE` verificava somente sintaxe. Este comportamento foi substituído pela verificação semântica em F3.4.
- Diagnósticos múltiplos com posição: erro ABS-PAR-001 em 1:8 e 2:13, exit 2, comprovado manualmente na F2.
- Testes de integração `syntax_cli.rs` com fixtures `syntax_only.abs` e `invalid_syntax.abs`.
- Golden tests de tokens e AST completa com spans, duas análises do mesmo input.
- Matriz determinística de 1.728 combinações de fragmentos; verificação de consistência de ParseReport e validade de spans de diagnóstico. Teste aprovado, não prova ausência de bugs.
- F2 consolidada no commit `b606b43`, com 98 testes em debug e release.

### F3.1 — Resolver e catálogo de funções nativas [CONCLUÍDA]

- `intent.rs` e `resolve.rs`; catálogo nativo `Builtin`, inicialmente apenas `show`.
- Slots lógicos atribuídos em ordem de declaração; `=` cria ou atualiza a mesma variável.
- RHS resolvido antes da criação do slot; auto-referência inicial e referências antecipadas rejeitadas.
- Identificadores de variáveis normalizados para SlotId; chamadas resolvidas para Builtin.
- Nomes de builtins protegidos; nomes indefinidos e tentativa de chamar variável diagnosticados.
- Resolução de nomes separada dos tipos e da execução. Evidência: 107 testes aprovados.

### F3.2 — Tipos e verificação semântica [CONCLUÍDA]

- `types.rs` e `checker.rs`; tipos S1: Int (i64), Text (UTF-8), Bool e Unit.
- Inferência estática local na primeira atribuição; atualizações precisam preservar o tipo; sem coerção implícita e sem `var`/`set`.
- Aritmética inteira, concatenação Text + Text, comparações relacionais de Int, igualdade/desigualdade entre valores compatíveis e menos unário de Int.
- `show` recebe exatamente um Int, Text ou Bool e retorna Unit; Unit não é valor atribuível nem imprimível.
- Limites de literais inteiros validados, incluindo -9223372036854775808. Overflow de operações e divisão por zero pertencem à execução.
- CheckedProgram possui campos privados e acesso somente de leitura; conversão a partir do programa resolvido por `check_program`.
- Type Checker não executa o programa nem emite saída. Evidência: 125 testes aprovados após subetapas de tipos e checker.

### F3.3 — Valores, interpretador e host [CONCLUÍDA]

- `value.rs`; Value distinto de Type, operações checked de i64, diagnósticos de overflow e divisão/resto por zero.
- Divisão inteira trunca em direção a zero; resto segue o sinal do dividendo; caso MIN / -1 e MIN % -1 diagnosticado como overflow.
- `interpreter.rs`; executa somente CheckedProgram; slots armazenam valores; avaliação das expressões e instruções em ordem.
- RuntimeHost isola a saída do Core; SpyHost testa execução sem terminal. A CLI implementa StdoutHost.
- Primeiro Hello World interno confirmado pelo teste `interpreter::tests::executes_hello_world`.
- Proteções iniciais configuráveis em RuntimeLimits: 500.000 passos; 1 MiB por valor textual; orçamento cumulativo de materialização e concatenação de textos de 8 MiB; saída total de 1 MiB incluindo terminadores LF.
- Estes limites não representam uma cota exata de memória total do processo, nem constituem sandbox do sistema operacional.
- Erros estáticos impedem qualquer execução; erros de runtime interrompem instruções seguintes, mas não desfazem saídas anteriores. Falha de saída do host classificada provisoriamente como erro interno.
- Evidência: 135 testes após operações de valores, 147 após interpretador.

### F3.4 — CLI semântica e execução [CONCLUÍDA]

- `run FILE` e execução direta de caminho `.abs` passam por source → lexer/parser → lowering → resolver → checker → interpretador.
- `check FILE` realiza análise semântica completa sem execução; imprime `Check OK` em caso válido.
- `source`, `tokens`, `ast` e `lowered` preservados como inspeções de desenvolvimento.
- Saída de `run` contém apenas a saída do programa; diagnósticos seguem para stderr.
- `RuntimeHost` e `StdoutHost` conectam a saída ao terminal sem introduzir IO direto no Core.
- Testes `runtime_cli.rs`: execução normal/direta, erros sintáticos e semânticos antes de saída, divisão por zero, overflow, limites, argumentos inválidos, check sem execução.
- `syntax_cli.rs` atualizado para o novo contrato de check, mantendo os testes anteriores de representação sintática.
- Evidência: 156 testes em debug e release, build release e Clippy; execução manual com Cargo e diretamente pelo binário release.
- Nome atual do executável: `absoluta-cli.exe`. Nomenclatura de distribuição `absoluta` proposta; instalação/PATH, alias `abs` e distribuição final ainda não implementados.

## Marco histórico — primeiro programa executado

Data: 20/12/2026. Arquivo: `examples/core/first_program.abs`.

```absoluta
show "Hello, World!"
show "Minha primeira linguagem de programação"

total = 10 + 5 * 2
show total

total = total + 10
show total

show "Absoluta" == "Absoluta"
```

Saída verificada:

```text
Hello, World!
Minha primeira linguagem de programação
20
30
true
```

Comandos comprovados nos logs e capturas do autor:

```powershell
cargo run --quiet -p absoluta-cli -- run examples/core/first_program.abs
cargo run --quiet -p absoluta-cli -- examples/core/first_program.abs
cargo run --quiet -p absoluta-cli -- check examples/core/first_program.abs
.\target\release\absoluta-cli.exe examples/core/first_program.abs
```

O marco S1 registra uma linguagem interpretada funcional em estágio inicial. Não representa lançamento público, conformidade integral, sandbox ou disponibilidade de recursos S2+.

## Contrato atual de diagnósticos e saída da CLI

| Exit code | Classe |
|---:|---|
| 0 | Sucesso |
| 1 | Uso inválido ou falha de fonte |
| 2 | Erro léxico ou sintático |
| 3 | Erro semântico (nome, tipo ou assinatura) |
| 4 | Erro de execução |
| 5 | Erro interno ou de infraestrutura |

Diagnósticos semânticos e de runtime já exercitados: ABS-NAME-001 (nome indefinido), ABS-NAME-002 (conflito com builtin), ABS-TYPE-001 (tipo incompatível/literal fora do intervalo), ABS-TYPE-004 (assinatura/callable inválido), ABS-RUN-001 (overflow), ABS-RUN-002 (divisão ou resto por zero), ABS-RUN-003 (limites), ABS-INT-001 (erro interno). A saída JSON ainda não foi implementada.

## Testes executados — checkpoint de 20/12/2026

| Conjunto | Debug aprovados | Release aprovados | Falhas |
|---|---:|---:|---:|
| CLI unitários (main/load) | 5 | 5 | 0 |
| CLI integração (cli.rs) | 12 | 12 | 0 |
| CLI integração sintática (syntax_cli.rs) | 6 | 6 | 0 |
| CLI integração de runtime (runtime_cli.rs) | 9 | 9 | 0 |
| Core unitários | 124 | 124 | 0 |
| **Total** | **156** | **156** | **0** |

Ambiente observado nos registros do projeto: Windows x86_64 MSVC, PowerShell, Rust/Cargo 1.100.1 fixados.

- `cargo fmt --all` e `cargo fmt --all -- --check`: aprovados.
- `cargo check --workspace --locked`: aprovado.
- `cargo test --workspace --locked --no-fail-fast`: 156/156 aprovados na revisão final.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: aprovado sem avisos.
- `cargo test --workspace --release --locked`: 156/156 aprovados.
- `cargo build --workspace --release --locked`: aprovado.
- Execução direta de `target/release/absoluta-cli.exe`: confirmada com o primeiro programa.
- `git diff --check`: sem erros de whitespace nos arquivos rastreados; avisos de conversão LF/CRLF registrados. Novos arquivos precisam ser incluídos na verificação staged antes do commit.
- Ainda não comprovados: `--offline` explícito, Linux/CI, fuzz dedicado, benchmarks e prova formal.

## Decisões e ADRs

- Dedicação variável, sem carga horária obrigatória; projeto pessoal de longo prazo.
- Primeiro caso de automação: CSV com dados fictícios.
- Arquitetura mestre 4.0, dois crates e separação Core/CLI preservadas.
- Repositório local; nenhum release público comprovado.
- E01: comandos sem parênteses aceitam expressões completas; chamadas regulares coexistem com interpretação única; sem keyword por verbo. ADR 0002 substitui o limite anterior a argumento atômico. A revisão sintática foi consolidada em F2.
- E01: blocos de controle e funções delimitados por indentação e dois-pontos; else/else if alinhados. Chaves não delimitam blocos; schema literals de S3 não são blocos.
- INDENT/DEDENT e regras exatas de layout só serão especificados/implementados em F4a.
- Forma principal de função sem anotações obrigatórias aprovada; forma anotada continua opcional. Algoritmo de inferência de parâmetros, retorno e assinaturas S2 permanece em avaliação em F4a.
- E02: tipagem estática forte com inferência local e sem coerção implícita aprovada e implementada para S1. `=` cria ou atualiza o mesmo slot; tipo fixado na primeira atribuição; sem `var`/`set` no núcleo inicial.
- Funções internas ao módulo por padrão; modificador `pub` para exposição pública explícita. Implementação e regras detalhadas de visibilidade adiadas até a fase de módulos. Visibilidade não substitui o sistema de permissões.
- CLI oferece `run FILE` e execução direta de `.abs`; comando oficial simplificado `absoluta` permanece proposta de distribuição futura.
- Limites de runtime iniciais são configuráveis e deverão ser consolidados conforme o contrato da linguagem e os gates do projeto. Não são garantias formais de isolamento.

## Limitações e pendências

- S1 executa programas sequenciais com variáveis, Int/Text/Bool, operações, comparações e `show`. Outros nomes de função reconhecidos sintaticamente são rejeitados enquanto não existirem no catálogo.
- Indentação, controle de fluxo, funções do usuário, listas, argumentos nomeados, módulos, CSV, automação e capacidades externas ainda não implementados.
- Recuperação do lexer interrompe no primeiro erro; recuperação do parser em grupos multilinha incompletos pode pular linhas. Nenhuma AST com erros é entregue para execução.
- Resolução e verificação de tipos interrompem no primeiro erro semântico.
- Diagnósticos humanos ainda não mostram trechos de código; posições usam percurso linear. Saída JSON e consolidação do contrato de diagnósticos pendentes (F3.5).
- Saídas de ast/lowered são Debug de desenvolvimento, não API estável.
- Limites de runtime são orçamentos lógicos e não equivalem a uma sandbox nem a uma medida exata de memória do processo. Falhas de host ainda classificadas como erro interno.
- Validação Linux/CI, `--offline` explícito, fuzz dedicado e benchmarks pendentes; a matriz limitada não substitui esses testes.
- Binário de desenvolvimento ainda denominado `absoluta-cli.exe`; distribuição pública e instalação definitiva pendentes.
- Commit F3.1–F3.4 ainda não realizado/confirmado neste registro. F3 não encerrada integralmente.

## Próxima tarefa única

Consolidar o checkpoint F3.1–F3.4 no Git:

1. Adicionar explicitamente os arquivos de implementação, novos testes, fixtures, exemplo e `docs/STATE.md`.
2. Conferir `git diff --cached --check`, `git diff --cached --stat` e `git status --short`, incluindo arquivos novos.
3. Criar o commit `feat(core): implement S1 semantic analysis and execution` e confirmar o hash com `git log -1 --oneline`.
4. Confirmar o estado do working tree. Registrar o hash do checkpoint no próximo update documental, sem inventar hash futuro.

## Próximas tarefas dependentes

1. F3.5 — diagnósticos estruturados (JSON), contrato de apresentação, separação stdout/stderr e testes de integração, conforme plano mestre.
2. F3.6 — conformidade e gates finais S1; validação de debug/release após alterações, revisão de limites e pendências aplicáveis.
3. F4a — especificação e implementação de layout (INDENT/DEDENT), controle de fluxo e funções da fatia S2, respeitando as decisões E01/E02 e os gates de arquitetura.

- Entrada interativa por meio da função nativa `ask`.
- Formas command e regular semanticamente equivalentes.
- Retorno do tipo Text por padrão.
- Implementação futura por meio do RuntimeHost.
- Limites de entrada e tratamento de EOF obrigatórios.
- Conversões explícitas de tipos.
- O comando check não solicita entrada.
- Decisão aprovada pelo autor em 20/12/2026.
- Implementação ainda pendente.

## Autoria

Gabriel José de Almeida, autor e responsável pelo projeto, com assistência de IA. Implementação e validações locais registradas nos logs e capturas compartilhados. Atualização do estado baseada exclusivamente nas evidências confirmadas até este checkpoint.
