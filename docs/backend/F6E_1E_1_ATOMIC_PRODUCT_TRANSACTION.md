# F6e.1e.1 — Transação atômica experimental de Produto

Data: 01/01/2027. Base: PR #83, merge `8d1f8b9c` (F6e.1d.2b concluída: CI 15/15, probe 3/3, distribuição 3/3).

## Recorte
Apenas a fixture local controlada do PostgreSQL e a ferramenta isolada `postgres-poc`. Nenhum efeito externo, nova sintaxe, operação HTTP, dependência de driver no workspace raiz ou CRUD persistente habilitado. Esta fatia não integra escrita ao worker/host nem invoca código .abs em uma transação.

## Estratégia técnica
- Transação explícita READ COMMITTED, read-write, com limites de sessão já estabelecidos e synchronous_commit=on. Não significa tolerância a falhas de armazenamento/replicação demonstrada.
- Verificação da identidade do papel, fixture, ledger, catálogo e privilégios, com lock cooperante compartilhado de migração. Lock exclusivo da linha pai do escopo; leitura só depois da aquisição do lock. Escritores do protocolo cooperam por escopo.
- Snapshot inicial e candidato limitados, validação antes de DML; SQL fixo parametrizado. Substituição integral inicial do snapshot no mesmo escopo, não uma estratégia final de desempenho. Contagens conferidas e releitura exata no interior da transação.
- Tipos distinguem transação aberta e preparada; apenas a segunda permite commit. Confirmações do servidor são necessárias para afirmar commit ou rollback. Erro na confirmação do commit = resultado incerto, nunca presumir rollback nem repetir automaticamente. Conexão incerta deve ser descartada; reconciliação posterior.
- O timeout de transação PG de 8 s não substitui o deadline original do supervisor. Integração bidirecional e protocolo de término ficam para a próxima fatia.

## Validação
Três testes puros de validação/resultado e oito testes reais ignorados por padrão, executados na fixture CI Linux debug/release: visibilidade e reabertura; rollback após DML; candidato inválido e origem corrompida; contenção por escopo e leitura fresca; capacidade e vazio; lock de migração e início indisponível; término da conexão antes da confirmação; falha SQL com rollback e liberação do lock. Teste de término antes de COMMIT não equivale a injetar perda de resposta após COMMIT enviado. Probe preliminar no head e1da2e123: 3/3 jobs aprovados (Linux 132/132, Windows 74/74, total 206/206 execuções dirigidas debug/release; 28 novas). Os oito testes reais passaram em Linux debug/release; Windows valida build, Clippy e testes sintéticos, não PostgreSQL real. Auditoria de dependências isoladas aprovada. Formatação recuperada do runner e verificada por SHA-256; revisão estrita com cargo fmt --check reinstalado, gates do head final pendentes. PR #84 permanece draft até aprovação exata.

## Próximo
F6e.1e.2: coordenador bidirecional host/worker usando deadline original; validação pré-commit, confirmação explícita, falha/cleanup supervisionado e teste de perda de confirmação após envio. F6e.1f: CRUD persistente apenas após gates e contrato da fase. Idempotência/reconciliação da operação real pertencem a F6e.2.
