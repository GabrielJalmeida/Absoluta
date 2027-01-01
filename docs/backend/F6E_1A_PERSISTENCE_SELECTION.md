# F6e.1a — seleção da persistência (E6a / B07)

Data: 01/01/2027 (Brasil). Status: **candidatos aprovados para PoC pelo autor; integração definitiva não homologada**.
Base: `5065e0eb96e098dc6511ac8614aad0b37f0f648c` (`main`, merge #76).
Autor do projeto: Gabriel José de Almeida.

## 1. Entrada verificada

- [Gate F6d.7](F6D_7_FINAL_GATE_REVIEW.md): F6d concluída somente no recorte local aprovado.
- Main: CI push [53084783164](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53084783164) e distribuição [53084783282](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53084783282) concluídas com `success`, consultadas nesta sessão. Nenhum PR aberto na entrada. Não reexecutamos a árvore Rust localmente.
- [F6d.3a](F6D_3A_PURE_TRANSITIONS.md), [F6d.3b](F6D_3B_MEMORY_CRUD.md) e `examples/core/produto_transitions.abs`: `Produto` possui id, nome e quantidade. Validações, capacidade de 1.000 produtos e lógica do CRUD são `.abs`. A ordem do snapshot é observável (lista); ordenar por id mudaria comportamento.
- `crates/absoluta-server/src/domain.rs`: gateway verifica contrato/body, decodifica, copia snapshot host-owned, invoca export checked, codifica retorno, verifica controle e só então publica candidato `ok`. `fail` não publica. O transporte entrega um request ao worker síncrono exclusivo; nenhum cliente escolhe o export ou fornece o snapshot.
- Manifests: Core, CLI e Server. Server tem `local-http` opt-in, Axum/Tower/Tokio; não contém driver DB (no Cargo.toml examinado). Baseline executor A; B e C não foram promovidos.
- Documentação base 29/12, F.1, H.1, B07, e [diretriz comparativa](../REVISAO_ESTRATEGICA.md): PG de referência, driver síncrono se A prevalece, SQL nomeado e tipado, tenant transação-local, resultado de commit explícito, sem ORM ou SQL dinâmico. A escolha não estava homologada.

Objetivo: conservar o domínio e a segurança atuais, substituindo a volatilidade pelo armazenamento durável. Perfil A continua: operador confiável fornece `.abs`; usuário envia dados fictícios; fixture privada em loopback. Não há autorização de deploy, dados reais, efeitos externos ou autenticação pública.

## 2. Comparação do banco (documental, sem ranking de performance)

| Candidato | Fundamento | Risco/custo no perfil ERP | Parecer nesta fatia |
|---|---|---|---|
| PostgreSQL | Transações, constraints, locks por linha, isolamento configurável, Row-Level Security (RLS), tipos de 64 bits e dados binários | Serviço separado, migração/backup, credenciais, conexões, locks, erros de serialização e resultado incerto exigem tratamento | Priorizar PoC; alinha ERP e tenancy futura |
| SQLite (WAL/STRICT) | Arquivo local, transação, rollback, constraints, leitor concorrente com escritor em WAL | Um escritor por vez, inclusive escopos distintos; WAL no mesmo host; FK deve ser habilitada por conexão; STRICT não elimina conversões de valores | Excelente referência local/embutida; não manter segundo adapter real nesta F6 |
| MySQL/InnoDB | Transações, MVCC, locks de registro, níveis de isolamento | Também viável, mas outro dialeto/driver e outra estratégia de defesa de tenancy; sem vantagem comprovada para as exigências B07/B08 | Manter como alternativa de revisão, não realizar integração dupla |
| JSON/arquivo próprio | Pouca infraestrutura | Reimplementar atomicidade, concorrência, recuperação, constraints, migrações; risco/custo desnecessário | Não usar como banco principal |
| Memória atual | Simples, isolada por instância | Perde estado no shutdown/restart; não prova durabilidade | Manter fixture de regressão e fake, nunca confundir com DB real |

RLS é defesa adicional: owner e roles com BYPASSRLS podem escapar das políticas normais; role da aplicação não deve ser owner/privilegiada, testar FORCE quando aplicável e políticas reais antes de uso público. F6f mantém gate próprio. RLS não substitui autenticação, identificação de tenant nem autorização de domínio. O SQL de aplicação será escopado mesmo antes desse gate.

## 3. Comparação dos drivers Rust

| Candidato | Encaixe | Limite ou risco | Proposta |
|---|---|---|---|
| `postgres` 0.19.x | API síncrona: wrapper de `tokio-postgres` e runtime interno; combina com worker A dedicado | CPU/latência/overhead não medidos; não chamar no reactor Tokio; cancelamento é best effort; TLS/limites de conexão e IO precisam de prova | Primeiro PoC, fora do Core e isolado do HTTP padrão |
| `tokio-postgres` 0.7.x | Cliente assíncrono de baixo nível | Requer gestão da connection future, bridge/execução e cancelamento; não ganha automaticamente do wrapper síncrono | Alternativa se A não satisfizer contenção/IO ou medição justificar |
| `SQLx` | Assíncrono, pool e macros de validação SQL Rust | Complexidade de features, dependências e cache offline; macros não validam código `.abs` por si; não há ganho medido | Revisitar se o pipeline async ou o contrato Rust demonstrar vantagem |
| `rusqlite` | API síncrona e controle do SQLite | Empacotamento da lib C, modelo single writer e escopo local | Referência de comparação, não adicionar à distribuição |

Versões acima são famílias candidatas, não pins. Selecionar major PG suportada (18 é referência documental; comparar ambiente 19 se pertinente), minor/imagem/digest, driver e features exatos no PoC; registrar compatibilidade com toolchain 1.100.1, licenças, árvore transitiva, lock diffs e advisories da versão efetiva. Não adicionar dependências ao workspace/cliente/distribuição sem avaliação e autorização. TLS e credenciais reais não são homologados neste passo; configuração do fixture estritamente local e descartável, sem fallback remoto ou segredos em `.abs`/logs.

## 4. Evidência executada: SQLite, alternativa de referência

Foi criado [probe isolado Python](../../tooling/backend-persistence-probes/sqlite_characterization.py), executado duas vezes, com oito casos aprovados em cada execução, saída determinística (sem tempo; não é benchmark). Usa `sqlite3` da biblioteca padrão, Linux, Python 3.12.16, SQLite 3.55.0, arquivos temporários próprios, WAL, `synchronous=FULL`, FK habilitada e timeout curto. Resultado [JSON](evidence/F6E_1A_SQLITE_RESULTS.json). Nenhuma instalação de crate/banco ocorreu.

| Caso | Resultado observado |
|---|---|
| Commit + fechar/reabrir | Linha preservada |
| Rollback | Estado anterior preservado |
| Falha de constraint na mesma transação | Alteração anterior ainda visível internamente; rollback explícito restaura |
| PK, FK, unique ordinal, checks | Seis entradas inválidas recusadas |
| Bytes UTF-8 via bind | Acentos, aspas, barra, NUL e emoji retornam idênticos |
| Escopo e ordenação | IDs repetidos em escopos diferentes; remoção escopada e ordem explícita |
| STRICT e tipo | String numérica `"7"` foi materializada como integer 7; DB não substitui decoder/checker |
| WAL | Leitura vê último commit; segundo escritor de escopo distinto recebe SQLITE_BUSY e recupera após rollback |

Reprodução: `python3 tooling/backend-persistence-probes/sqlite_characterization.py` (Python >= 3.12 com SQLite >= 3.37, sem rede). Em Windows usar `python` se disponível. A saída JSON registra a versão do ambiente real. O probe usa SQL específico do SQLite, não é adapter, regra de negócio, teste de Rust, benchmark ou teste independente de falha de energia/processo. PostgreSQL/MySQL/drivers não executados: não há cargo, rustc, PostgreSQL ou Docker disponíveis neste executor. O close/reopen não prova crash recovery, RLS, isolamento hostil ou concorrência multiworker da Absoluta.

## 5. Proposta de fronteira técnica (internal-only, sujeita à homologação)

```text
HTTP local → decoder checked → worker A (escopo fictício fixado pelo host)
         → abrir transação e reservar escopo → ler snapshot ordenado/limitado
         → invocar .abs pura → validar/codificar resultado e verificar controle
         → fail: rollback | ok: persistir candidato -> COMMIT confirmado
         → responder somente após resultado confirmado (ou erro redigido/incerto)
```

- Core não conhece SQL, driver, socket, senha, tenant de transporte ou arquivos de banco. Um port/adaptor estreito no lado do host, inicialmente com fixture de memória e implementação experimental isolada, sem trait público final. O adapter real permanece opt-in; default CLI/Core e fixture atual inalterados. O banco é a fonte durável, não fazer dual-write DB+memória como fontes independentes.
- Uma conexão por worker inicialmente, sem pool dinâmico ou aumento de concorrência; escopo de teste fornecido pela configuração confiável, nunca pelo payload. Duas instâncias/escopos fictícios em testes, sem identidade real. Credenciais, host e schema pertencem ao operador; rejeitar configuração fora da fixture autorizada.
- Tabelas propostas apenas para o probe: registro de escopo + produtos por `(scope_id,id)`, ordinal único por scope, constraints/FK/not null, id e quantidade mapeados a `BIGINT` com checagem; ordem `ORDER BY ordinal` explícita. Preservar exclusão/reinserção e ordem observável, sem auto-id ou reordenação por id. Ler no máximo 1001 registros como sentinela, rejeitar >1000 ou materialização acima dos limites; contabilizar bytes, tipos e identidade nominal antes de invocar. Não carregar resultados ilimitados e depois cortar. Migrations versionadas, papel DDL separado do papel operacional, versão incompatível falha fechada.
- Uma decisão de mapping necessária: PostgreSQL `text` não consegue guardar o caractere NUL, enquanto o decoder atual usa string JSON e o domínio Produto rejeita somente nome vazio. Não introduzir rejeição/trim/coerção silenciosa nem alterar `.abs`/wire. Proposta para a primeira fixture: coluna `BYTEA` com UTF-8 validado nas duas direções e `octet_length > 0`, apenas como encoding interno de nome; `text` na linguagem permanece exatamente `text`. Provar roundtrip de espaços, Unicode, NUL e `i64::MAX`, rejeitar dados corrompidos, e reavaliar mapeamento quando busca/colação for necessária. Se autor preferir delimitar subconjunto de texto persistível, documentar como mudança separada de contrato. Suporte geral a models/wrappers persistentes, JSON/array SQL, Decimal e pesquisa textual não são implícitos.
- Named queries controladas pelo host (IDs internos, SQL estático, binds de valores; sem nomes/SQL enviados pelo cliente, concatenação de dados, ORM ou schema dinâmico). Todas as leituras/escritas incluem escopo; manter teste negativo cruzado. SQL protege invariantes; decisão de domínio `.abs` continua sendo executada de verdade. Inicialmente avaliar substituição atômica do snapshot limitado sob lock na linha de escopo; comparar diff de linhas depois se necessário (write amplification). Nenhuma API/sintaxe nova aqui.
- Escopos concorrentes não compartilham estado. Para o mesmo escopo, lock do registro pai no início da transação + leitura e publicação dentro dela, incluindo exclusividade de ordinal; nunca ler fora e gravar snapshot baseado em versão antiga. Exigir timeout de lock e statement, deadline monotônico único, limite de conexão/cleanup e defesas de SO/IO conforme F6c. `connect_timeout` não é deadline global e cancelar query não prova que ela foi interrompida.
- Estados internos devem diferenciar `não executado`, `rollback confirmado`, `commit confirmado`, `resultado incerto`. Não declarar rollback se COMMIT foi enviado mas resposta perdida. Antes do commit, `fail`, controle, codificação/limite ou outro erro abortam e exigem confirmação/descartar conexão. Depois de confirmação, timeout/disconnect HTTP não desfaz o commit. Sem retry cego; incerteza exige reconciliar e liberar slot apenas com cleanup comprovado. Gate E5/E6b idempotência e outbox stub será testado em F6e.2. Nenhum campo de wire público ou erro textual definitivo aprovado agora.

## 6. Protocolo de PoC e critérios de avanço

Antes de fixar dependências: medir no Linux e Windows (cliente Rust) contra versão PG fixada e local autorizada; serviço descartável sem dados externos. Não declarar velocidade com base na matriz qualitativa. Mesmo schema/invariantes, mesma fonte `.abs`, mesmos budgets, mesma duração e número de requisições, mesma configuração de durabilidade e amostras; separar connect/prepare, leitura, transição, persist/commit. Calibrar 0/100/1000 produtos; caso de dois clients no mesmo escopo e dois escopos; reportar p50/p95/p99, sucesso útil, RSS, CPU, waits, timeout e cleanup, versão e hardware, repetições e falhas. Separar teste de banco direto de ponta a ponta. Provas de PG real não substituíveis por SQLite/fake. Comparação de drivers assíncronos só se necessária com contrato equivalente, sem trocar executor por conveniência.

Gate duro de F6e.1: migrations/versões, binds e escopo fixo, identidade e tipos exatos, roundtrip/ordem, quantidade/capacidade, transação e rollback confirmado, read-your-writes conforme contrato, reabrir/restart real, falha antes/depois de commit, concorrência/timeout controlado e regressão F6d/CI. Nenhum falso sucesso, crescimento sem limite, vazamento ou lost update em cenários impostos. Gate F6e.2 (G4a): reserva/cancelamento concorrente de estoque, idempotência chave + fingerprint no mesmo commit, resultado incerto e reconciliação, outbox stub, falha/restart e backup/restauração no escopo aprovado; zero oversell, duplicação e vazamento nos testes. Exposição pública, REST definitivo, auth, RLS real e operação geral continuam bloqueados por gates/decisões independentes.

## 7. Subdivisão operacional aprovada em direção geral (detalhes submetidos a ADR)

| Marco | Saída pequena e verificável |
|---|---|
| F6e.1a | Revisão/PoC comparativo, ADR B07 candidato e decisão do autor |
| F6e.1b | Port/adapter host-only, conexões limitadas e scope configurado; prova do driver |
| F6e.1c | Migrations/constraints/versionamento e mapeamento de dados da fixture |
| F6e.1d | Queries nomeadas, binds, decoder/revalidação, limite de materialização |
| F6e.1e | Coordenação transacional/rollback, lock e controle |
| F6e.1f | CRUD local persistente com regra `.abs`, isolamento/restart, gate E6a |
| F6e.2a | Reserva/cancelamento e concorrência de estoque |
| F6e.2b | Idempotência e prevenção de duplicação |
| F6e.2c | Reconciliação, falha/restart e restauração, outbox stub |
| F6e.2d | Bateria integrada, auditoria/documentação e gate G4a |

## 8. Decisão B07 — proposta original e aceite

Autor aprova PostgreSQL como banco **candidato prioritário**, `postgres` síncrono como driver **de PoC host-only**, mantendo executor A, com queries nomeadas/bind e transações escopadas, sem nova sintaxe pública? O aceite autoriza prova controlada com DB descartável e resolução/inspeção de dependências no PoC; **não** fixa versões, schema público, grants, API ou publicação, nem substitui gate de integração. O mapping UTF-8 binário para nome da fixture é proposta interna de compatibilidade; confirmar comportamento no PostgreSQL real antes de promovê-lo. Exposição, efeitos de DB na linguagem, mutabilidade, sintaxe e contrato público continuam dependendo de decisões explícitas.

Em 01/01/2027 o autor aprovou explicitamente PostgreSQL como candidato prioritário e `postgres` síncrono como primeiro driver experimental. A [prova real PostgreSQL](F6E_1A_POSTGRES_PROBE.md) foi executada e aprovada no Linux (6/6 debug + 6/6 release); a revisão congelada ainda deve validar CI, Windows e auditoria isolada. O workspace do ensaio é independente, sem alteração do Core, CLI, manifesto/lock do workspace principal, sintaxe, efeitos ou comportamento da distribuição. F6e.1a continua em validação; F6e.1b só integra após revisar evidência e limites. Não atualizar site/manual como se DB já existisse.

## Fontes primárias consultadas

- PostgreSQL: [isolamento](https://www.postgresql.org/docs/18/transaction-iso.html), [RLS](https://www.postgresql.org/docs/18/ddl-rowsecurity.html), [timeouts](https://www.postgresql.org/docs/current/runtime-config-client.html), [tipos texto](https://www.postgresql.org/docs/18/datatype-character.html), [tipos binários](https://www.postgresql.org/docs/18/datatype-binary.html).
- SQLite: [WAL](https://www.sqlite.org/wal.html), [STRICT](https://www.sqlite.org/stricttables.html), [quirks](https://www.sqlite.org/quirks.html).
- MySQL: [modelo de transação InnoDB, 8.4](https://dev.mysql.com/doc/refman/8.4/en/innodb-transaction-model.html).
- Rust drivers: [`postgres`](https://docs.rs/postgres/), [Config](https://docs.rs/postgres/latest/postgres/config/struct.Config.html), [CancelToken](https://docs.rs/postgres/latest/postgres/struct.CancelToken.html), [`tokio-postgres` CancelToken](https://docs.rs/tokio-postgres/latest/tokio_postgres/struct.CancelToken.html), [SQLx query macro](https://docs.rs/sqlx/latest/sqlx/macro.query.html), [`rusqlite` InterruptHandle](https://docs.rs/rusqlite/latest/rusqlite/struct.InterruptHandle.html).
