# F6e.1 — revisão de saída E6a (persistência experimental local)

Data: 01/01/2027. Base congelada: `fd3f593ed06ebcc1f9061e78ca42b1355d0cf269`, merge [PR #88](https://github.com/GabrielJalmeida/Absoluta/pull/88). Head efetivamente verificado `7718d4cdc1021914e18e2e5f352eaacdf382362a`: [CI](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53146575978) 15/15 requeridos, [probe](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53146575991) 3/3, [distribuição](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53146575976) 3/3. Logs Linux 164576049311 e Windows 164576049279: 304/304 execuções dirigidas (192 Linux, 112 Windows, 20 novas de HTTP); quatro reinicializações controladas do mesmo PG. Todos os gates estritos verificados no SHA exato antes do merge.

## Gate E6a no recorte autorizado

| Critério | Evidência existente e resultado |
|---|---|
| Migração/versão/constraints | Workflow PG pinado aplica migração, recusa schema legado incompatível, comprova rollback atômico em DDL e no-op em repetição. |
| Binds nomeados e escopo | `tooling/postgres-poc/tests/live.rs` exercita o recorte de escopo, queries estáticas, limites e roles da fixture; escopo nunca entra pelo HTTP. |
| Tipos, identidade, ordem, limites | Mapper nominal Produto e transportes bounded; roundtrip UTF-8, NUL, i64, ordem observável, rejeição de corrupção/capacidade. |
| Transações e read-your-writes | Stage, releitura exata, resolução explícita; domínio checked .abs, resposta pré-codificada, publicação só após commit confirmado. Fail exige rollback confirmado. |
| Restart real | [PR #87](https://github.com/GabrielJalmeida/Absoluta/pull/87), quatro restarts PG, processos HTTP/host separados, sem reseed entre estágios e fixture B intacta. |
| Controle e incerteza | Perda real de resposta após ACK de commit no PG (binário de fault separado), latch no proprietário, sem replay ou fallback; controle antes da autorização e limites testados. |
| Concorrência/timeout controlados | `transaction_same_scope_serialized_different_scope_independent`: dois clientes PG, segundo escritor de A bloqueado até rollback confirmado por lock timeout, B independente, novo escritor lê estado commitado e atualiza; `synthetic_health_uses_exclusive_worker_and_original_deadline`: admissão exclusiva e timeout no HTTP. |
| Regressão F6d e distribuição | CI root e distribuição verdes; sem novas sintaxes, contrato wire, driver no lock root ou mudanças nos artefatos de distribuição. |

**Resultado: F6e.1a–1f concluída para a fixture local autorizada.** A decisão B07 continua restrita ao candidato experimental. Não é homologação definitiva de arquitetura de produção, desempenho comparativo, Windows com PG real, recuperação de desastre, idempotência, segurança de tenants, RLS/autenticação, deploy, erro wire definitivo ou API de reserva. Não afirmar que uma resposta HTTP perdida significa rollback. Testes de reserva/cancelamento concorrentes ponta-a-ponta são gate G4a da F6e.2, não implícitos nesta saída.

Próximo: F6e.2a, protótipo de transição checked de estoque e depois persistência atômica do agregado de reserva + estoque. Critério: sem oversell, sem criação de estoque por repetição de cancelamento, estado válido e controle de concorrência. Separar a prova de domínio puro da prova de armazenamento real e nunca usar o snapshot de um cliente como estado confiável.
