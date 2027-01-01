# F6e.1d.1 — consulta nomeada e DTO limitado

Status: PR #81, revisão estrita pendente no head definitivo. Draft `95d65207` aprovado.

## Recorte
- F6e.1c.1 foi integrada em `39370dae` (PR #80, CI 15/15 e probe 3/3).
- Consulta estática `ReadProductSnapshot`, somente host Rust no workspace isolado. A SQL recebe apenas binds de escopo fixo e limites numéricos. Não entra no Core/CLI/HTTP, nem expõe SQL ao código .abs.
- Cada leitura verifica versão, assinatura do catálogo, permissões, escopo e adquire lock compartilhado de migração na mesma transação read-only Repeatable Read. Sem reexecução automática.
- A SQL calcula a quantidade (até 1001 sentinela), soma em bytes e maior nome a partir de metadados da coleção ordenada; só une os dados do produto se os três limites passarem. Snapshot vazio ou excedido retorna apenas uma linha de metadados, sem payload. Escopo incluído nas duas leituras. O PostgreSQL pode realizar trabalho interno para avaliar a consulta; a garantia é sobre materialização lógica/transferida, não RSS do banco ou heap total do processo.
- Capacidade 1000 e limites máximos 1 MiB por nome e 8 MiB agregados, compatíveis com a capacidade de Produto e defaults atuais de RuntimeLimits. Host pode apertar, nunca ampliar, inclusive zero. Não representa orçamento de execução/ledger ou limites de transporte HTTP. A ponte futura deve derivar limites menores do invocador e validar o ledger e o tipo nominal.
- Mapeamento exato BIGINT e BYTEA UTF-8; preserva NUL/Unicode/espaços e i64::MAX. Rejeita id inválido, quantidade negativa, ordinal fora de faixa ou não crescente, ids duplicados, nome vazio/corrompido, metadados inconsistentes ou parciais. Ordinal pertence ao armazenamento, não é campo do model. Retorno somente após commit da leitura; erro sanitizado após rollback, ou indisponível se rollback falhar.
- O teste de caracterização anterior agora usa a consulta limitada em lugar do SELECT que só limitava linhas.
- Nenhuma alteração em migration 0001, lockfiles, dependências, sintaxe, interfaces de rede, distribuição ou gateway de negócios.

## Gates
5 testes unitários novos (Linux e Windows debug/release) e 5 testes reais novos (Linux PostgreSQL 18.7 debug/release): escopo/vazio/limites exatos, 8 MiB e excesso, 1000 linhas e excesso por limite apertado, UTF-8 corrompido e recuperação, contenção da migração. Cobertura anterior deve continuar verde. Windows sem PG real. A revisão preliminar formatou no runner; os arquivos resultantes tiveram SHA-256 conferido e somente ajustes de formatação/vírgulas finais. Agora `cargo fmt --all -- --check` obrigatório, Clippy, auditoria e CI verde no head exato.

## Continuidade
F6e.1d.2: ponte checked para o model nominal Produto, orçamento ativo do invocador, transporte host-only supervisionado e contratos de consulta/escrita com binds. Não confundir DTO com instância nominal e não ampliar acesso ao DB antes de teste. F6e.1e trata transação de negócio, commit/rollback/incerteza; F6e.1f CRUD persistente. A distribuição e site público permanecem inalterados.

## Evidências preliminares
- [Probe 53109617828](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53109617828): 3/3 jobs aprovados, incluindo PostgreSQL real Linux, Windows sintético e auditoria isolada. 94/94 execuções dirigidas (66 Linux, 28 Windows; 30 acréscimos = 5 unitários × 2 perfis × 2 plataformas + 5 reais × 2 perfis Linux). Em Linux, live 11/11 debug + 11/11 release; 8 MiB exatos aceitos e excesso rejeitado, 1000 linhas em ordem, recuperação após rejeição, isolamento e lock compartilhado. No Windows não houve banco real.
- [CI geral 53109617857](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53109617857): sucesso. Estes resultados pertencem ao draft, não substituem a validação estrita do novo head.
- A leitura aceita um Client fornecido pelo Rust confiável no ensaio; não é uma porta de conexão pública. A fixture real de CI usa apenas loopback e não há IPC de dados na ponte de prontidão atual.
