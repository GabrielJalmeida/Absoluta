# F6e.1a — prova inicial PostgreSQL / B07

Data: 01/01/2027. Autor aprovou explicitamente PostgreSQL como candidato
prioritário e `postgres` como driver experimental Rust nesta sessão.
O aceite autoriza PoC controlada; não autoriza API pública, nova sintaxe,
capability, efeito geral de DB na linguagem ou dependência do Core/CLI.

## Entrega e primeira evidência executada

- Workspace isolado `tooling/postgres-poc`, `postgres = "=0.19.15"` sem
  features adicionais; separado do workspace/distribuição principal.
- Rust 1.100.1; primeira prova real Linux no head
  `ee519d6d02e451f3146c9a6449b9b11ec70ab7fe`, workflow dedicado
  [53091522431](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53091522431),
  job 164403944261, concluído com `success`. Clippy e compilação aprovados.
- PostgreSQL 18.7 (Debian 18.7-1.pgdg13+5), imagem verificada
  `postgres@sha256:6ffe8a1f493d046f17c6ba72238347d9b9c63bf90d1dd385ecee394942eaf8bc`.
  Senhas efêmeras mascaradas, conta operacional sem superuser/BYPASSRLS e
  schema fixture separado. Conexão exclusivamente IPv4 loopback, sem TLS
  somente para a fixture descartável.
- Seis testes distintos em debug e release, 12 execuções aprovadas, zero
  falhas/ignores na seleção explícita. O lockfile e a fonte formatada
  emitidos pelo runner foram descomprimidos e conferidos byte a byte por
  SHA-256: lock `62745daabd753e6afda3f41337c2d7d2ed074f9289a1d40f75f68edb1c61d873`,
  fonte `febcf706f1ea27451d7eda01942fb5b09a74b5820a30b635f9c9c16f9f47dfe0`.
  Lock isolado inclui 85 pacotes (84 externos, contando todos os alvos),
  `tokio` 1.55.1, `tokio-postgres` 0.7.19, `postgres-protocol` 0.6.13 e
  `postgres-types` 0.2.15. Inventário de licenças/MSRV no log; auditoria de
  advisories e compilação Windows programadas no head congelado.

| Teste real | Evidência observada |
|---|---|
| `role_and_version` | Conta restrita, confirmação de versão/fixture, DDL negado, conexão recuperada |
| `exact_roundtrip_and_reconnect` | Commit, fechar/reabrir, ordem observável, i64::MAX, UTF-8/aspas/NUL/emoji/espaços exatos |
| `explicit_rollback` | Snapshot original preservado após delete + insert e rollback explícito |
| `constraints_and_transaction_failure` | PK, ordinal, checks, FK e SQLSTATE de transação abortada; rollback restaura estado |
| `scoped_queries_and_locks` | Mesmo escopo bloqueado com timeout, escopo diferente progride, consultas/escritas escopadas |
| `statement_timeout_and_recovery` | Query longa recusada pelo timeout do servidor, rollback e query posterior funcionam |

O primeiro run gerou o lock isolado e formatou a fixture; a revisão seguinte
fixa versões/digest, valida `--locked`, exige fmt e Clippy, adiciona checks
Windows e cargo-audit da árvore isolada. Não integrar antes de CI/distribuição
do head exato e revisão do inventário/auditoria.

## Limitações e sequência

É prova real de infraestrutura, **não** resultado de performance, benchmark
comparado, prova de RLS/autenticação, crash recovery, idempotência ou SLA.
Ainda não há adapter no servidor, SQL público na linguagem, migrations de
produto, integração com `DomainGateway`, reconstrução nominal checked,
controle global de bytes nem solução de commit incerto. As consultas por
escopo desta fixture não são isolamento contra um operador SQL hostil.
O lockfile do workspace principal permanece inalterado. F6e.1b deve criar
fronteira host-only e limites; a integração real PG depende de gates de
conexão/cleanup (stall/disconnect), licenças/advisories, teste Windows de DB
real e protocolo de estado. A estratégia B07 continua provisória até E6a.

A decisão de superfície continua: nenhuma sintaxe ou regra pública nova
sem aval do autor. F6d permanece concluída localmente, exposição bloqueada.
