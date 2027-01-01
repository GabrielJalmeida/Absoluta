# F6e.1e.2b — Transição checked sobre transação supervisionada

Data: 01/01/2027. PR #85 (F6e.1e.2a) mergeado em `b01e0d7`, CI 15/15, probe 3/3, distribuição 3/3. Experimental local, somente Rust host. Não muda sintaxe, .abs, contrato publicado, listener HTTP, driver root ou CRUD público.

## Caminho
- `PostgresProbeGateway::transition_product` recebe somente comando do manifest checked já existente (Transition: criar, atualizar, excluir). Rejeita lifecycle, path não-transition, método, mídia, limites, tupla e tipo antes de spawn. Não aceita snapshot do cliente, root arbitrário ou código .abs fornecido por usuário. O gateway em memória continua privado e não é publicado.
- Deadline efetivo é min(deadline original, teto de 10 s do port) calculado antes do preflight, sem renovação. Token e runtime budgets são os mesmos durante decode, snapshot locked, execução export checked, encode da resposta e antes do commit. Usa registry nominal e mapper exato Produto.
- O candidato é o resultado ok checked; resposta inteira é codificada antes de enviar candidato. Resposta fail do domínio só sai após rollback confirmado. Falha de domínio, mapeamento, execução, serialização ou controle não autoriza commit. Releitura staged é comparada exatamente pelo port e revalidada nominalmente pelo mapper (propriedade do buffer transferida sem cópia). Resposta ok só após terminal confirmado + EOF + zero + reap + join dentro do deadline. Não reclassificar sucesso comprovado em falha tardia por um checkpoint pós-commit.
- Falha após autorização positiva produz CommitUnknown, sem retornar o corpo pré-calculado. Latch de bloqueio das novas escritas deste gateway por toda sua vida útil, inclusive após recover; não é persistente, global ou mecanismo de idempotência. Leituras para observação independente usam outro worker apropriado; a reconciliação fica para F6e.2. Nenhum retry automático.

## Falha real de entrega
A ferramenta isolada inclui binário de teste separado, fora da distribuição, que usa exatamente a mesma sessão transacional do worker até o commit confirmado pelo PostgreSQL e fechamento da conexão; omite deliberadamente o frame final. Nenhuma opção de fault injection no worker normal. Teste exige que o host reporte CommitUnknown, bloqueie nova escrita e que outra conexão confirme os dados realmente persistidos. Isso caracteriza perda da resposta worker→host após commit real, não perda da confirmação driver→PostgreSQL nem crash de storage. A limpeza da fixture é explícita, por outra operação, nunca retry da operação ambígua.

## Validação planejada
Um novo teste de preflight (quatro execuções debug/release Linux/Windows), um sintético de cancelamento TCP (quatro execuções) e três PG reais Linux debug/release (seis execuções): regras checked incluindo criar/atualizar/excluir e falhas de domínio, limite de resposta antes de DML, perda de entrega pós-commit com bloqueio de escrita. Total esperado: 264 execuções dirigidas, 14 novas. Draft captura formatação; verificação estrita e gates SHA exato obrigatórios antes de merge. Sem garantia de performance/produção ou novo contrato HTTP.

## Continuidade
Após gates, encerrar F6e.1e no recorte experimental e iniciar F6e.1f: serviço/CRUD persistente explícito, reinicialização, resultados e limites, mantendo contrato candidato não publicado até aprovação. Idempotência/concorrência de estoque/reconciliação são F6e.2.
