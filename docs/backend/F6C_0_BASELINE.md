# F6c.0 / E0 — Baseline e contrato de entrada do backend

**29/12/2026 · F6 iniciada por autorização do autor.** Este PR caracteriza a
linguagem da pré-alpha, sem implementar servidor, nova sintaxe, efeito ou API
pública. G0 ainda requer CI deste PR e revisão dos ADRs. A primeira prova de
invocação direta é E1a/E2a, não este teste de execução legada.

## Revisão de partida e evidência

- Main verificada: `a16acfc7e855c05263d4a7d29cbc79c1d2414509`; PR #22 integrado.
  Release pública de referência v0.1.0-pre-alpha.1 em `d89a64802e301885a4dedb4ced8529b9145bf109`.
  Não alterar tag, artefatos ou versões.
- [CI pós-merge](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52585592766)
  e [distribuição](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52585592805)
  concluídas com sucesso. F5.7: [aceite](../F5_ACEITE.md), PR #12 integrado;
  os benchmarks legados não são medidas de servidor.
- Logs dos jobs [Linux](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52585592766/job/162713516934)
  e [Windows](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52585592766/job/162713517110):
  Rust 1.100.1 (20ddd0171), Cargo 1.100.1 (3acc79c0c). Totais somados dos
  resumos cargo test do workspace, não testes únicos, antes deste PR:

| Configuração | Linux ativos | Windows ativos | Falhas | Ignorados Windows |
|---|---:|---:|---:|---:|
| Debug padrão | 1083 | 1082 | 0 | 1 |
| Release padrão | 1083 | 1082 | 0 | 1 |
| Debug experimental | 1147 | 1146 | 0 | 1 |
| Release experimental | 1147 | 1146 | 0 | 1 |

Windows: symlink ignorado na matriz e aprovado em teste separado. Linux:
zero ignorados. Fmt, check/lint, builds release, smoke filesystem/IA sintética,
performance baseline nos dois SOs, auditoria de 112 dependências e inventário
de licenças no job Linux concluídos. macOS opcional foi pulado.
- Workspace: Core e CLI, resolver 3, Rust edition 2024; codec XLSX por path,
  workspace isolado. `Cargo.lock` SHA-256
  `b39631d3b6aad2cd2af7ad164cb2a3bc11a78c8fd6e1e9a59a7d2fcaf4b8a6ea`.
  Não há alteração de manifests, lockfile, toolchain ou workflows.
- Verificação: 30 arquivos selecionados do SHA, bytes conferidos contra os
  hashes Git. Auditoria estática dirigida, não de toda a árvore ou de todos
  os transitivos. Executor desta sessão sem Rust/Cargo; resultados acima são
  CI já executada no SHA exato, não rerun local. CI do novo PR será a prova
  compilada. Inventário completo de unsafe/FFI e metadados locais ainda
  pendentes; a inspeção dirigida não constitui certificação.

## Inventário dirigido e bloqueios

| Superfície observada | Invariante / lacuna antes de serviço |
|---|---|
| `lib.rs` → lex/parse/lower/resolve/check | Reusar pipeline, não aceitar fonte ou AST por requisição. |
| `types.rs::Type`, `infer.rs::Domain` | Copy, 9 candidatos de assinatura; lista escalar, Int, Float, Text, Bool e Unit; Table(SchemaId)/Document internos. Não ampliar bitmask para composição ilimitada. |
| `value.rs::Value`, `float.rs::FiniteFloat` | Valores possuídos; i64, float finito (zero canônico), String, Bool; ListValue escalar, TableValue/DocumentValue com armazenamento Arc em table_runtime, Unit. Excluir objetos de sessão da primeira fronteira. |
| `checker.rs::CheckedProgram/CheckedFunction` | Campos privados, getters de assinatura (tipos, nome, FunctionId, span e slots); CheckedAnalysis distinto de executável; assinaturas não preservam nomes de parâmetros nem prova explícita de anotação no getter atual. Não concedem autoridade. |
| `resolve.rs` | Frames de função separados; proibição de captura global/recursão. Preservar a semântica. |
| `interpreter.rs::execute_program` | Instancia slots e budgets e executa topo; retorno externo Result<(), Diagnostic>. Não existe invoke direto. |
| `interpreter.rs::function_call` | Valida ID/arity, limita depth, cobra frame, avalia args uma vez da esquerda para direita e move valores, troca/restaura slots inclusive em erro, verifica retorno. Refatoração incremental deve preservar ordem/orçamento/diagnóstico. |
| `effects.rs::analyze_effects_with_calls` | Raiz statements do topo; fila de reachability transitive, condition May/Always; efeito em função unused não aparece. Nunca usar esse relatório como preflight de handler. |
| `host.rs::CapabilitySet / AuthorizedHost` | Default deny; autoriza console por grant e alvo, file/AI via sessão explícita; preflight + runtime. Outcome conhecido/incerto não deve ser perdido na futura fronteira. |
| `checker.rs::require_non_table_execution / require_file_data_execution` | Ordinary runtime rejeita tabela/inspection/AI; simulation não autoriza port live. Preservar feature gates. |
| `RuntimeLimits` | 500000 steps, max call depth 32 (eval descent 136), texto 1 MiB / 8 MiB acumulado, stdout 1 MiB, input 64 KiB / 1 MiB acumulado, lista 10000 / 100000 itens. Contabilidade lógica, não limite físico RSS nem cancelamento/deadline de I/O. |

Primeira prova: função escalar chamada diretamente a partir de programa já
verificado, sem executar código de topo ou acessar console/arquivo/IA/DB/rede.
Exemplo da gramática existente:

```abs
fn multiply(int a, int b) -> int:
    a * b
```

## Escopo e threat model inicial (rascunho de PoC)

Somente programas locais de deployment, escritos/revisados pelo operador
(Perfil A, proposta a ratificar); dados fictícios confirmados pelo autor.
Cliente futuro envia valores de entrada, nunca fonte executável, código,
handle ou grant. Nenhuma exposição de rede nesta etapa. Sem sandbox de
código hostil, promessa de contenção física ou segurança de produção.

Ameaças que governam E1/E2: entrypoint não permitido, handle de outro bundle,
argumento errado, efeito direto/indireto oculto, topo executável inesperado,
estado misturado entre chamadas, orçamento reiniciado/ignorado, modos de
checker/host confundidos e mensagens contendo dados sensíveis. Deny-by-default:
E2a admite apenas função pura escalar; sem efeitos reais até análise por raiz
e gates específicos. Separar teste de engine (topo não executado) do loader
de serviço (topo executável será rejeitado). Todos os efeitos legados da CLI
continuam com a autorização existente.

Para os futuros agentes reutilizáveis de IA: reservar extensibilidade para
módulos, contratos, contexto próprio, ferramentas com grants e replay.
Importação não significa execução/autorização; nenhum registry, sintaxe
`use ai.*` ou runtime autônomo implementado em F6c.0.

## Testes de caracterização

`crates/absoluta-core/tests/backend_baseline.rs`: oito testes destinados a
provar assinatura sem topo, raiz de efeitos legada e chamada transitiva,
ramo conservador, negação antes de saída, aridade/tipo, separation de
simulation table vs runtime, assertion compile-time Send+Sync de CheckedProgram
com execuções legadas concorrentes em hosts próprios e não contaminação após
falha. O ensaio de threads usa o runtime antigo, não comprova isolamento de
um futuro bundle/entrypoint nem performance HTTP.

Executar no checkout da branch, mantendo a matriz existente:

```sh
cargo fmt --all -- --check
cargo test -p absoluta-core --test backend_baseline --locked
cargo test -p absoluta-core --test backend_baseline --features experimental-files --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --workspace --features absoluta-cli/experimental-files --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo test --workspace --features absoluta-cli/experimental-files --locked
cargo test --workspace --release --locked
cargo test --workspace --features absoluta-cli/experimental-files --release --locked
```

CI obrigatória deve repetir fmt/check/lint/test/build, smoke, audit e baseline
de performance em Windows/Linux. Nenhuma redução de gates. No momento da
criação destes testes, sua execução ainda não ocorreu.

## Próxima ação única depois de G0

Revisar os drafts [B01](../adr/backend/B01-types-boundary.md) e
[B02](../adr/backend/B02-checked-invocation.md); se CI verde e autor ratificar
o recorte de PoC, iniciar F6c.1/E1a: descriptor interno/versionado mínimo
sobre os tipos existentes, sem alteração de gramática. E2a prossegue depois
da prova. Arena de tipos, records, Option/Result, módulos, rotas, banco e
HTTP serão propostas independentes, não compromissos deste checkpoint.
