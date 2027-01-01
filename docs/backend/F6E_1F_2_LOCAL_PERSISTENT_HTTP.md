# F6e.1f.2 — HTTP local persistente (experimental)

Data: 01/01/2027. Entrada: PR #87 mergeado em `cc7ed7bcedee92c16baf738d65fafffa0a2932c6`, CI 15/15, probe 3/3, distribuição 3/3. Quatro mudanças reais de start time do PostgreSQL e 284 execuções dirigidas comprovadas. Esta fatia está em revisão, não em produção.

## Fronteira
- Opt-in explícito Rust `http::serve_persistent_fixture`, somente com **ambas** as features `local-http,local-postgres-probe`. O operador fornece caminho absoluto do worker confiável, FixtureConfig e FixtureScope fixo; não há CLI, serviço publicável, novos comandos .abs, credenciais em wire ou driver novo no lock root.
- Mesmo listener IPv4 loopback em porta efêmera, fronteiras Host/Origin/Upgrade, máximo 8 sockets/uma invocação, 64 KiB, deadline original de 2 s, lifetime do socket 5 s. Reutiliza o supervisor e os limites checked; o fixture em memória e scalar não mudam de comportamento.
- Somente as quatro rotas stateful do manifesto candidate. `GET /health` consome a mesma admissão e consulta realmente o worker/PG; endereço anunciado indica boot checked, não saúde do banco. Nenhuma rota stateless, seleção de escopo, snapshot enviado pelo cliente, caminho de executável ou SQL via HTTP.
- Resposta de domínio `ok` após commit confirmado, `fail` após rollback confirmado; listagem validada e bounded. Sem fallback para memória. O serviço serializa requisições de um único proprietário; não equivale a isolamento multiusuário nem resolve concorrência entre proprietários.
- Vocabulário candidate F6d.4 intacto: erro de transporte/codificação interno redigido; indisponibilidade e latch `not-ready`, controle `deadline`; incerteza de commit recebida pelo host mapeada ao **já existente** HTTP 500 `internal`, preservando latch sticky e diagnóstico fixo no operador. Não mapeia incerteza a `fail` ou rollback. Um cliente que receba erro, timeout (inclusive antes de confirmação chegar ao HTTP), ou perca conexão **não pode inferir que a escrita não ocorreu**. Sem retry de negócio automático. Não é ainda protocolo de idempotência, reconciliação ou representação wire definitiva de commit incerto.
- Durante shutdown, fecha admissão e mantém o proprietário enquanto cleanup não confirmado; tenta apenas cleanup do port, sem reiniciar o serviço nem reenviar comando. Se a recuperação nunca for confirmada, shutdown poderá permanecer aguardando, com diagnóstico redigido; não promete limite de tempo de teardown ou recuperação de falha de SO. Não reutilizar o slot/owner manualmente até resolução.

## Evidência planejada
- Preflight Linux/Windows debug+release: tradução conservadora de incerteza, executável relativo sem endereço, rotas negativas, strict JSON, ausência de fallback e health indisponível.
- Sintético Linux/Windows debug+release: handshake bloqueado no peer local mantém o único permit (busy em outro request) até deadline, sem outro child.
- Real PostgreSQL descartável Linux debug+release: CRUD completo em TCP local, UTF-8/NUL/emoji, duplicidade/ausência, novo proprietário encontra estado, outro escopo intacto; perda de ACK ao host após commit real por binário específico, HTTP 500, latch health/escrita 503, observador independente confirma e limpa apenas registro de teste.
- Nenhuma mudança nos artefatos do contrato, fonte .abs, root lock ou distribuição. Não afirmar execução de testes até evidência CI; 20 execuções dirigidas adicionais planejadas (12 preflight, 4 sintéticas, 4 reais).

Próximo gate: revisar CI, limites e resultado observado antes do fechamento E6a. F6e.2 mantém reserva concorrente, idempotência e reconciliação como trabalho futuro. Não há publicação nem integração operacional definitiva.
