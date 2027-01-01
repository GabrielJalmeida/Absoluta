# F6e.1d.2b — transporte supervisionado de snapshot

Status: PR draft. F6e.1d.2a integrada (PR #82, `df87030f`), CI 15/15, probe 3/3, distribuição 3/3. Somente leitura, sem transação de negócio ou CRUD persistente.

## Protocolo local fechado v1
- Std-only no pacote compartilhado. Frame binário `ABSPG001` (8 bytes), scope u8 1/2, contagem u32 LE, total de texto u32 LE; cada registro id/ordinal/quantity i64 LE, comprimento u32 LE e UTF-8 exato. EOF obrigatório, sem concatenação, saída parcial ou trailing bytes; versão/escopo desconhecidos rejeitados.
- Limites ativos enviados pelo host em env isolada, sem fallback ou aumento: domínio 1000 registros, nome 1 MiB, soma 8 MiB; máximo lógico no fio 17 + 28*1000 + 8 MiB. Checagem antes de alocar vetor e nome, SQL já limita antes da transferência; rejeição por tamanho, UTF-8, ordinal, duplicado, metadados inconsistentes, EOF incompleto, escopo. Não garante RSS total.
- Worker de prontidão existente reconhece operação fechada `read-snapshot-v1` somente por env host-only. Conecta à fixture loopback autorizada, faz leitura checked na transação read-only, fecha conexão antes de emitir frame. Sem código/dados sensíveis em erro, nenhum SQL fornecido por cliente ou rede externa.
- Mesmo ConnectionPort e slot por instância, um filho direto e uma thread leitora. Pipe drenado concorrentemente com supervisão, nunca espera saída antes de drenar. Sucesso somente com status zero, frame inteiro validado, EOF, filho reapado, leitora join e deadline/token ainda válidos. Erro/cancelamento/deadline descartam resultado; kill não comprova término. Quarentena retém filho ou leitora não confirmada; recovery explícito, 1s de graça de cleanup além do deadline. Sem garantia de contenção de descendentes arbitrários; o worker fixo não cria outros processos. Drop apenas best effort; proprietário deve manter slot em cleanup incerto.
- `PostgresProbeGateway::read_product_snapshot` é Rust host-only opt-in, verifica lifecycle, escopo fixo, mapper checked e budgets RuntimeLimits; usa o mesmo deadline/token; valida modelo nominal e lista após IPC. Não publica estado no gateway em memória, não invoca regra de negócio, não disponibiliza HTTP ou sintaxe nova.
- O binário sintético existe apenas no workspace do ensaio, não na distribuição; não conecta a serviço algum. A seed real é fictícia, explícita e confinada ao container descartável no CI. Sem mudanças de schema, lockfiles, dependências ou distribuição.

## Gates
8 testes unitários novos do port (7 codec + 1 quarentena), 5 testes de subprocesso sintético, 1 teste PG real de transporte, 3 testes do host (preflight, cancelamento TCP, leitura real checked com seed A/B). Linux/Windows debug/release nos sintéticos, PG real apenas Linux. CI e evidência no SHA definitivo obrigatórios. Draft captura formatação no runner; restaurar fmt --check antes do merge.

## Continuidade
Após gates, F6e.1d fecha a leitura do Produto via named query/binds e mapeamento nominal. Antes de persistir: F6e.1e named binds de escrita, lock pai por escopo, leitura/transição/publicação em uma transação, rollback confirmado, commit confirmado versus resultado incerto, deadlines e cleanup. Não expor CRUD novo, retries cegos ou API externa. F6e.1f trata CRUD persistente e evidências de restart.
