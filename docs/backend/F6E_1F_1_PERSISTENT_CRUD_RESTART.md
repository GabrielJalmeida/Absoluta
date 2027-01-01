# F6e.1f.1 — CRUD persistente host-only e reinicialização

Data: 01/01/2027. F6e.1e encerrada no recorte experimental: PR #86 mergeado em `5aa97ab` após CI 15/15, probe 3/3 e distribuição 3/3. Não houve nova sintaxe, definição de API pública, integração de driver no root ou autorização de operação real.

## Entrega
- `PostgresProbeGateway::dispatch_persistent`, opt-in Rust, recebe o mesmo Request checked, uma operação por borrow, escopo fixo pelo operador, deadline único com teto já existente e budgets ativos. Somente as operações stateful do manifest aprovado (criar, listar, atualizar, excluir) e health. Não executa roots escolhidos pelo cliente, não aceita snapshot do cliente, não encaminha para CRUD volátil ou stateless.
- Escritas reutilizam a coordenação checked F6e.1e; nenhuma dupla publicação memória/DB. Leitura usa query bounded read-only, mapper nominal, export checked listar, codec e nova validação dos invariantes/budgets do resultado sem alocar cópia de DTO. Não publica listagem parcial nem fallback quando worker/DB não pronto. Preflight de tupla/método/media/path antes de spawn.
- Erros internos preservam tipos de leitura, escrita e readiness; CommitUnknown não é um erro HTTP estabelecido. Se latch de incerteza ativo, health persistente não admite o proprietário como pronto para CRUD; leituras autorizadas continuam possíveis depois de cleanup, sem reset da latch.
- O contrato F6d.4, CLI/distribuição, fixture HTTP default, sintaxe e source .abs permanecem intactos. Não cria listener, REST público, autenticação ou API de produção. A camada de transporte opt-in e o contrato de resultados precisam de revisão separada, sem improvisar um novo erro wire.

## Prova planejada de restart
CI Linux inicia o mesmo PostgreSQL 18.7 descartável pinado e semeia A/B antes da bateria. Cada etapa restart_* roda em processo Rust separado, com filtro exato e verificação de que exatamente o teste solicitado executou. Para debug e release:
1. Criar dois produtos em A, incluindo UTF-8/NUL/emoji, espaços e ordem observável; testar fail por duplicidade, consultar B, parar o proprietário.
2. Reiniciar o mesmo container (validar ID, mudança de pg_postmaster_start_time e redescobrir mapeamento IPv4 loopback efêmero do mesmo container), sem migrar/reseed; novo processo verifica os dados, atualiza um produto, exclui o outro, testa fail por ausência, confere B.
3. Reiniciar novamente, novo processo verifica atualização/exclusão mantidas e limpa explicitamente apenas produtos de teste, conferindo A e B.

É restart controlado do serviço e processo host, não crash de energia, corrupção, backup/restauração, perda de volume, idempotência global ou garantia de durabilidade de produção. Não há PG real Windows nesta bateria.

## Gates
Novos: 1 preflight, 2 sintéticos de leitura (cancelamento e indisponibilidade sem memória), 1 PG real de limites de leitura, 3 etapas sequenciais com restart real debug/release. Previsão 20 novas execuções dirigidas, total 284. Draft `16e08577` (probe 53143096440): 175 execuções Linux aprovadas, inclusive os seis testes PG reais do host por perfil e etapa 1 de restart debug. O job falhou na checagem de infraestrutura após docker restart antes do segundo processo; não há evidência completa de restart nesse head. O runner exige mudança explícita de start time e mesmo ID, e agora permite redescobrir a porta efêmera por docker port do próprio container, contanto que permaneça loopback único; nenhuma mudança do schema/data ou código de teste. Formatação congelada SHA-256/diff e checks estritos restaurados; validar no head final antes de merge. Próximo: F6e.1f.2, fronteira de serviço local explícita e fechamento E6a apenas após revisar resultados, escopo e limites. F6e.2: reserva concorrente, idempotência e reconciliação.
