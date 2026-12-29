# F6c.3c / E5a.1 — Porta fake de saída e recibos

**29/12/2026. Base:** `f8c6abd8ac5d5c0e1065427b0c609120c079dfe4`.
F6c.3b integrada no [PR #28](https://github.com/GabrielJalmeida/Absoluta/pull/28)
com [CI](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52633439478)
e [distribuição](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52633439482)
verdes em Windows/Linux. Oito testes novos e adaptação de um teste existente.
Pós-merge F6c.3a verde; pós-merge de #28 iniciado.

## Escopo e alterações

Primeira fatia E5a, local, Perfil A, dados fictícios. Conforme arquitetura
mestre E.5, separar requisitos estáticos, grant, orçamento, dispatch e
resultado. Não altera gramática, sintaxe, dependências ou CLI.

- `FakeOutputRoot`: operador escolhe uma referência de declaração checked
  pertencente ao programa, com contrato escalar e análise conservadora de
  efeitos por raiz e chamadas transitivas. Só admite `ConsoleWrite/Stdout`
  com `FakeOutputGrant::Allow`. `Deny` não autoriza efeitos. Uma raiz pura
  não recebe autoridade mesmo com Allow. Rejeitar console read, arquivos,
  AI, tabelas e documentos. Topo não roda; outras declarações não são
  entradas selecionáveis; não é um loader de serviço.
- `FakeOutputHost`: único tipo concreto aceito pela nova rota privada do
  evaluator; não aceita host arbitrário, não envia texto a destino real,
  não armazena texto, não faz rede, DB, arquivos ou console real. Usa o
  gateway AuthorizedHost de console existente, com grant fixo e restrito.
  PureBundle mantém o host inerte sem grants; CLI e diagnósticos legados
  preservados. A lógica de execução escalar é compartilhada privadamente.
- Fixture em memória: sequência limitada de classificações Confirmed,
  FailedKnown ou UnknownOutcome, sem payload. Cada dispatch simulado
  consome uma posição; orçamento separado de número de efeitos e limite
  duro experimental de 64. Reserva dos slots de recibo antes de executar.
  Exceder a quota ou faltar fixture recusa dispatch e não cria recibo.
  O budget lógico de bytes de saída existente continua valendo; cargas
  aceitas antes de uma recusa não são desfeitas.
- Checkpoint cooperativo imediatamente antes do dispatch e após registrar
  o recibo, antes de retornar. Em caso de falha ou controle, para sem
  repetir ou recorrer a outro adapter. Recibos anteriores e o atual
  (se houve dispatch) sobrevivem a runtime fault, controle ou erro de
  validação do retorno. Cada chamada possui seu host, posição de fixture,
  ledger e recibos independentes.
- Recibo redigido: operação/escopo fixos pelo tipo (simulated stdout),
  sequência local a partir de um e classificação. UnknownOutcome simula
  uma incerteza, não afirma mutação real; a sequência é apenas referência
  local do caso, não um ID de reconciliação durável.

## Limites

É teste funcional do modelo de efeitos, não implementação de autorização
multi-tenant, persistência de receipts, exactly-once, idempotência,
reconciliação, timestamps, fingerprint ou replay estrito. A fixture
contém apenas classificações, não valida digest do argumento nem exige
consumo integral: não é replay. Não há política de produção homologada.
O valor 64 é teto da experiência, não limite padrão da futura API.
A simulação não mede latência de I/O real ou garante isolamento físico;
não há scheduler. Não declarar G3a completo: E4 ainda precisa medir lag e
contensão, e E5a precisa validar replay/escopo em fatias próprias.

## Testes adicionados

Dois unitários do port (controle antes e depois de dispatch, inclusive
resultado incerto; latch sem redispatch) e oito integração: grants por
raiz, proveniência, rejeição de outras famílias, chamada condicional
transitiva, topo ignorado, ordem e budgets, quota/fixture/bytes, falha
conhecida/incerta, recibos após falha aritmética, rejeições prévias e
oito chamadas simultâneas independentes. Todos os cenários fictícios.
Validação em CI Windows/Linux, incluindo experimental-files, debug e
release, auditoria, benchmark existente e distribuição.

```sh
cargo fmt --all -- --check
cargo test -p absoluta-core --test backend_fake_output --locked
cargo test -p absoluta-core --test backend_fake_output --features experimental-files --locked
cargo test --workspace --locked
cargo test --workspace --features absoluta-cli/experimental-files --locked
```

Rust/Cargo indisponível na sessão. Não se afirma execução local dos testes.
Gate de merge: CI e distribuição completos verdes; sem nova sintaxe ou
autoridade real. Próxima fatia: E5a.2 fixture/replay estrito e medição E4,
depois E3 restrita com cargas comparáveis.
