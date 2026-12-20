# ABSOLUTA — Estado de desenvolvimento

Data: 20/12/2026\
Baseline: 4.0\
Spec: 0.1-draft\
Branch: main, rastreando origin/main\
Último commit técnico confirmado: `c890355` — feat(cli): finalize Absoluta S1 executable and local editor support.\
Working tree na última verificação: limpo, sincronizado com origin/main; atualização documental ainda a commitar.\
Remoto: https://github.com/GabrielJalmeida/Absoluta.git — push comprovado; manter privado conforme decisão do autor, visibilidade a confirmar no GitHub.\
Fase: F3 concluída tecnicamente no escopo S1 local; F4 não iniciada.\
Marco alcançado: S1 executável, primeiro programa real, semântica, runtime, JSON v1, comando absoluta instalado e 174 testes debug/release offline aprovados.\
Próxima tarefa de desenvolvimento: F4a — especificação de layout/indentação e INDENT/DEDENT, na próxima sessão; antes, versionar este checkpoint documental.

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
| F3.4 — CLI semântica e execução S1 | f7aa605; 156 testes debug/release, build, Clippy e execução manual |
| Decisões/documentação | 6534bf7; primeiro marco de execução e decisões de linguagem |
| F3.5 — JSON e exits | 408f234; schema v1, 174 testes debug/release, contrato de saída reconciliado |
| F3.6 — Executável e tooling local | c890355; 174 testes debug/release offline, build release, Clippy, instalação local |
| GitHub | main → origin/main, push confirmado, sem alterações locais pendentes na última consulta |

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
- Nome histórico do executável nesta subetapa: `absoluta-cli.exe`. F3.6 renomeou o binário para `absoluta.exe` (package continua `absoluta-cli`).

### F3.5 — Diagnósticos JSON e conformidade de exits [CONCLUÍDA]

- `render.rs`, CLI e `json_cli.rs`: formato humano padrão e `--format json` em check/run.
- Check: objeto em stdout com schema_version=1, file, ok, diagnostics, requirements e truncated; check não executa nem solicita entrada. requirements=[] em S1 não comprova análise de efeitos.
- Run: saída de show em stdout; diagnósticos JSON Lines em stderr, com schema_version e truncated. Erros de argumento/flag inválida podem continuar em formato humano.
- Diagnóstico: code, severity, message, file, span com offsets de byte, linha/coluna e notes/help (vazios/nulos quando não aplicáveis).
- Parser limita diagnósticos a 32 e sinaliza truncamento. Renderer humano sanitiza caracteres de controle e bidi em diagnósticos; show mantém conteúdo do programa, sem garantia de sandbox de terminal.
- Exit codes reconciliados com o plano mestre; códigos ABS-* preservados. Falha de host de saída ainda é interna.
- Dependência serde_json 1.0.157 na CLI, registrada no Cargo.lock; 16 testes de integração JSON ao final.
- Commit `408f234`; 174 testes aprovados em debug/release.

### F3.6 — Conformidade local S1, executável e editor [CONCLUÍDA TECNICAMENTE]

- Package absoluta-cli mantém seu nome; target binário `absoluta`, integração usa CARGO_BIN_EXE_absoluta.
- Build release e `cargo install --path crates/absoluta-cli --locked --bin absoluta` confirmados; execução `absoluta examples/core/first_program.abs` produz a mesma saída. Nenhum alias abs nem instalação/distribuição independente do Cargo comprovado.
- Ícone do autor incorporado em Windows com `build.rs`, `assets/absoluta.ico` e winresource 0.1.34 como dependência de build Windows.
- Configuração local do DefaultIcon de .abs no perfil Windows tentada sem substituir ícone preexistente; não equivale a uma associação de abertura automática.
- Extensão mínima em `tooling/vscode/absoluta-language` com manifesto e ícone PNG; copiada para pasta de extensões local. Exibição visual de ícones de arquivo após reload ainda não confirmada. TextMate/LSP/formatter não implementados.
- 174 testes debug e release em modo locked/offline, fmt check, Clippy sem warnings e build release aprovados. Dependências previamente em cache; não equivale a teste de instalação limpa.
- Commit técnico `c890355`; remoto sincronizado após renomear master para main. Controle permanece privado por decisão do autor; conferir a visibilidade no GitHub.
- Corpus formal independente, CI Linux, fuzz e auditorias ainda não comprovados. F4 não iniciada.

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
.\target\release\absoluta-cli.exe examples/core/first_program.abs # F3.4 histórico
.\target\release\absoluta.exe examples/core/first_program.abs # F3.6
absoluta examples/core/first_program.abs
```

O marco S1 registra uma linguagem interpretada funcional em estágio inicial. Não representa lançamento público, conformidade integral, sandbox ou disponibilidade de recursos S2+.

## Contrato atual de diagnósticos e saída da CLI

| Exit code | Classe |
|---:|---|
| 0 | Sucesso |
| 1 | Uso inválido ou falha de fonte |
| 2 | Erro léxico, sintático ou semântico (nome, tipo ou assinatura) |
| 3 | Erro de execução ou limite |
| 4 | Reservado: autorização/política (não implementado em S1) |
| 5 | Erro interno (inclui classificação provisória de falha de host de saída) |
| 6 | Reservado: incerteza/cancelamento controlado (não implementado em S1) |

Diagnósticos semânticos/runtime exercitados: ABS-NAME-001/002, ABS-TYPE-001/004, ABS-RUN-001/002/003 e ABS-INT-001. Contrato reconciliado em F3.5, sem renumerar códigos ABS-*. JSON v1 disponível em check/run; detalhes nas seções F3.5 e master §7.

## Testes executados — checkpoint final de 20/12/2026

| Conjunto | Debug aprovados | Release aprovados | Falhas |
|---|---:|---:|---:|
| CLI unitários | 7 | 7 | 0 |
| CLI integração (cli.rs) | 12 | 12 | 0 |
| CLI integração sintática (syntax_cli.rs) | 6 | 6 | 0 |
| CLI integração runtime (runtime_cli.rs) | 9 | 9 | 0 |
| CLI integração JSON (json_cli.rs) | 16 | 16 | 0 |
| Core unitários | 124 | 124 | 0 |
| **Total** | **174** | **174** | **0** |

Ambiente observado: Windows x86_64 MSVC, PowerShell, Rust/Cargo 1.100.1 fixados.

Gates finais comprovados nos logs:
- `cargo fmt --all -- --check`: aprovado.
- `cargo test --workspace --locked --offline`: 174/174.
- `cargo test --workspace --release --locked --offline`: 174/174.
- `cargo clippy --workspace --all-targets --locked --offline -- -D warnings`: aprovado sem avisos.
- `cargo build --workspace --release --locked --offline`: aprovado.
- `cargo check --workspace --locked`: aprovado em checkpoint anterior, assim como test/build release e execução manual.
- `git diff --cached --check`: aprovado antes do commit c890355.
- `git status -sb`: main...origin/main; `git log -1 --oneline`: c890355 (HEAD -> main, origin/main). Sem alterações reportadas no working tree antes desta revisão documental.

Não comprovados: CI Linux, fuzz dedicado, corpus formal independente, benchmarks, instalação sem Rust em ambiente limpo, auditoria integral de dependências/segredos e prova formal de segurança. Testes offline usam dependências já obtidas; os resultados nesta seção vêm dos logs do autor, não de execução independente.

## Decisões e ADRs

- Dedicação variável, sem carga horária obrigatória; projeto pessoal de longo prazo.
- Primeiro caso de automação: CSV com dados fictícios.
- Arquitetura mestre 4.0, dois crates e separação Core/CLI preservadas.
- Repositório GitHub criado e sincronizado; manter privado. Visibilidade a confirmar pelo autor. Abertura pública somente após F5, condicionada a licença, identidade, segurança e autorização do autor; nenhum release público.
- E01: comandos sem parênteses aceitam expressões completas; chamadas regulares coexistem com interpretação única; sem keyword por verbo. ADR 0002 substitui o limite anterior a argumento atômico. A revisão sintática foi consolidada em F2.
- E01: blocos de controle e funções delimitados por indentação e dois-pontos; else/else if alinhados. Chaves não delimitam blocos; schema literals de S3 não são blocos.
- INDENT/DEDENT e regras exatas de layout só serão especificados/implementados em F4a.
- Forma principal de função sem anotações obrigatórias aprovada; forma anotada continua opcional. Algoritmo de inferência de parâmetros, retorno e assinaturas S2 permanece em avaliação em F4a.
- E02: tipagem estática forte com inferência local e sem coerção implícita aprovada e implementada para S1. `=` cria ou atualiza o mesmo slot; tipo fixado na primeira atribuição; sem `var`/`set` no núcleo inicial.
- Funções internas ao módulo por padrão; modificador `pub` para exposição pública explícita. Implementação e regras detalhadas de visibilidade adiadas até a fase de módulos. Visibilidade não substitui o sistema de permissões.
- CLI oferece `run FILE` e execução direta de `.abs`; comando oficial simplificado `absoluta` instalado localmente. Ícone do executável e suporte inicial do editor antecipados para F3.6, sem alterar o gate de tooling avançado.
- Limites de runtime iniciais são configuráveis e deverão ser consolidados conforme o contrato da linguagem e os gates do projeto. Não são garantias formais de isolamento.

## Limitações e pendências

- S1 executa programas sequenciais com variáveis, Int/Text/Bool, operações, comparações e show. Outros nomes de função são rejeitados enquanto não existirem no catálogo.
- Indentação, controle de fluxo, funções do usuário, listas, argumentos nomeados, módulos, CSV, ask, automação e capacidades externas ainda não implementados.
- Lexer interrompe no primeiro erro; recuperação do parser em grupos multilinha incompletos pode pular linhas. Nenhuma AST com erros é entregue para execução. Resolver e checker interrompem no primeiro erro semântico.
- Diagnósticos humanos não mostram trechos com caret, posições usam percurso linear. JSON v1 implementado, sem análise de efeitos; ast/lowered são Debug de desenvolvimento, não API estável.
- Limites de runtime são orçamentos lógicos, não sandbox nem medida exata de memória do processo. Falhas de host ainda classificadas provisoriamente como internas; saída show não é sanitização de terminal.
- Validação Linux/CI, fuzz dedicado, corpus formal independente, benchmarks, revisão de segurança/segredos/licenças e instalação em ambiente limpo sem Rust permanecem pendentes. A lista de arquivos rastreados foi conferida, não todo o conteúdo/histórico.
- Visualização do ícone .abs após recarregar editor/explorador não confirmada; nenhuma distribuição pública.
- Privacidade do remoto a confirmar pelo autor. Atualização documental final ainda a commitar; nenhum hash futuro presumido.

## Próxima tarefa única — início da próxima sessão

F4a, primeira subetapa: especificar as regras de layout da linguagem S2 antes de editar lexer/parser. Manter indentação e dois-pontos aprovados (sem chaves de bloco), decidir regras de espaços/tabs, linhas vazias/comentários, grupos multilinha, INDENT/DEDENT, dedent inválido, EOF e profundidade/limites. Definir exemplos válidos/inválidos e invariantes de spans; revisar ADRs 0001/0002 e regras de S2 do master. Só depois implementar em pequenos checkpoints com regressão integral S1 (174 testes de baseline). Não começar F4 hoje; primeiro versionar docs, verificar git status e push para main.

## Próximas tarefas dependentes

1. F4a — layout/INDENT/DEDENT, controle if/else if/else e operações booleanas; definir escopo e atribuição antes de executar.
2. F4a — listas homogêneas, for, funções sem anotações obrigatórias com opção de tipagem explícita; decidir inferência de assinaturas e retorno.
3. F4b — efeitos e capacidades, policy, FakeHost/dry-run, segurança de filesystem conforme gates; F4c/d dados e primeiro caso CSV fictício; F5 IA explícita.
4. Entrada interativa `ask` — decisão aprovada, implementação pendente em subgate a definir: Text por padrão, command e regular equivalentes, RuntimeHost, limites de entrada/EOF, conversões explícitas, check não solicita entrada. Não antecipar a implementação nem inventar regras não aprovadas.

F4 ainda não iniciada. Retomar com o plano mestre baseline 4.0, este STATE, ADRs existentes e o código de main; atualizar contagens e hashes apenas após evidência.

## Autoria

Gabriel José de Almeida, autor e responsável pelo projeto, com assistência de IA. Implementação e validações locais registradas nos logs e capturas compartilhados. Atualização do estado baseada exclusivamente nas evidências confirmadas até este checkpoint.
