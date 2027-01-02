# ABSOLUTA — Estado de desenvolvimento

**Checkpoint F6g.5 (02/01/2027):** F6g.4 homologada (#106, merge `fac8527`, 21/21 obrigatórios e 4/4 preview; dois ZIPs verificados, 828 hashes de membros, quatro ciclos reais, 18 operações HTTP). [F6g.5 — gate final experimental](backend/F6G_5_FINAL_GATE_REVIEW.md) candidata: evidências F6g.0–4 consolidadas, regressão de dois processos simultâneos independentes, preservação de peer após stop, recusa de mistura do pacote experimental em CLI ZIP/tar/instalador, auditorias e pendências explícitas. 17 testes Python locais e quatro sessões do binário Linux anteriormente homologado passaram; exigir novo CI 21/21, preview, marcadores e artefatos de ambos SO e árvore exata antes de fechar. Executor A provisório, sem nova sintaxe/dependência/deploy. F6h ERP de referência apenas após aceite experimental e deliberações próprias.

**Checkpoint F6g.2b (02/01/2027):** F6g.2a integrada (#103, merge `5afa700`, 21/21 obrigatórios e 4/4 preview, 250 observações release validadas). No Windows, tempo de supervisor 0,169–0,252 ms, probe TCP pós-stop 2,006–2,023 s; causa do atraso isolada ao probe nestes ensaios, mecanismo de SO não determinado. [F6g.2b — perfil PostgreSQL](backend/F6G_2B_POSTGRES_PROFILE.md) integrada pelo PR #104: 45 amostras validadas na fixture descartável Linux, saúde/listagem/atualização, pares concorrentes same-scope, perda de resposta após commit, latch bloqueado, observador independente, limpeza explícita e escopo B intacto. Gates 21/21 e marcador release válido confirmados antes do merge. Sem mudança de sintaxe, dependências, contrato público, quota, pooling ou deploy.

**Checkpoint F6g.2a (02/01/2027):** F6g.1 integrada (#102, merge `64c92f8`, 21/21 obrigatórios e 4/4 preview; árvore equivalente; testes HTTP observados Linux/Windows debug/release aprovados). [F6g.2a — carga, falha e shutdown](backend/F6G_2A_LOAD_FAILURE_PROFILE.md) integrada no PR #103: perfil pareado opt-in versus padrão, 12 ondas de saturação, timeout de corpo incompleto antes de dispatch, integridade e recuperação, medição separada do supervisor e do probe TCP pós-stop. CI obrigatória 21/21 e dois marcadores release validados. PG real, falhas pós-dispatch e demais recortes F6g.2 seguem separados. Sem nova sintaxe, dependências, contrato público, mudança de limites ou deploy.

**Checkpoint F6g.1 (02/01/2027):** F6g.0 integrada (#101, merge `79d8e0a`, 21/21 gates e 4/4 preview, árvore idêntica ao head validado); 176 observações Linux/Windows e anomalia de shutdown Windows ~2 s, sem causa determinada. [F6g.1 — observabilidade host-only](backend/F6G_1_HOST_OBSERVABILITY.md) integrada pelo PR #102: métricas agregadas, opt-in, por instância, sem rota de métricas ou dados de clientes. Aceite confirmado com 21/21 gates e árvore equivalente. Próximo recorte: carga/falhas e caracterização do shutdown. Sem nova sintaxe, mudança de contrato público ou deploy; gates de segurança pré-produção permanecem.

**Checkpoint F6g.0 (01/01/2027):** F6f experimental concluída (#97–100); #100 merge `95ab646`, 21/21 obrigatórios e 4/4 preview, árvore idêntica ao head testado. [Entrada F6g.0 — baseline operacional](backend/F6G_0_OPERATION_BASELINE.md) em validação: HTTP local de domínio, 88 observações por execução, catálogo fictício, leitura/atualização, saturação controlada, health, busy e shutdown/restart; CI coleta amostras brutas em Linux/Windows release. Nenhuma alteração de sintaxe, runtime, quota, dependência, contrato público ou deploy. Pendências pré-produção F6f permanecem. Exigir 21/21 e dois marcadores antes do merge.

**Checkpoint F6f.5 (01/01/2027):** F6e encerrada no recorte local (#94–96); F6f.0–4 integradas (#97–99), cada PR com 21/21 jobs obrigatórios; main base `f78ea1f` (árvore exata de #99). [Revisão final F6f.5](backend/F6F_5_FINAL_GATE_REVIEW.md): threat model atualizado, dois audits revistos, quatro versões yanked registadas como pendência de manutenção e três regressões negativas adicionais. **F6f experimental somente concluída quando o PR F6f.5 estiver mergeado com 21/21 gates estritos no head exato e árvore equivalente.** Autenticação real, ACL/RLS, egress, TLS, credenciais e listener autenticado permanecem gates pré-produção. F6g é o próximo recorte após o aceite. Nenhuma nova sintaxe ou contrato público.

**Checkpoint F6f.2–4 (01/01/2027):** F6f.0 #97 (`7e5bd10`) e F6f.1 #98 (`e47be89`) aceitas (21/21 CI cada, árvores exatas). [F6f.2–4 — autorização vinculada, escopo e contenção](backend/F6F_234_SCOPED_SECURITY.md) em revisão: gateway Rust protegido host-only seleciona owner por identidade e regra exata de catálogo/rota; duas partições em memória e PG fixo, sem parâmetro de scope ou grants. Headers de contenção, teste de no-effects e segredo, dez testes dirigidos novos previstos. CI 21/21 no SHA final obrigatório. Não constitui autenticação de rede, ACL por produto, RLS, política de credenciais de produção ou contrato público. F6f.5 é o próximo gate de revisão/homologação experimental.

**Checkpoint F6f.1 (01/01/2027):** autor aprovou protótipo local de identidade fictícia do host, decisão explícita e deny-by-default. [F6f.1 — identidade e decisão fechada](backend/F6F_1_HOST_IDENTITY_PROBE.md) em revisão, dependente de #97: módulo Rust opt-in separado, tabela 3×2, rejeição de políticas ambíguas, callback não executado em recusa; seis novos testes previstos, incluindo gateway checked em memória. Sem autenticação real, binding de rota/recurso, alteração de runtime legado, dependência, sintaxe/contrato ou deploy. Exigir gate estrito e predecessor integrado antes do merge.

**Checkpoint F6f.0 (01/01/2027):** F6e encerrada no recorte local aprovado: #94 (`408f51c`), #95 (`44f91e6`), #96 (`7f3aec0`) mergeados na main com 21/21 jobs obrigatórios em cada head exato; #96 também preview 4/4 e 454/454 dirigidos. [F6f.0 — inventário de confiança e regressão local](backend/F6F_0_SECURITY_BASELINE.md) em revisão: testes de metadados não confiáveis, separação de instâncias e rejeição estrutural sem mutação; não constituem autenticação/autorização ou isolamento de tenants. F6f em desenvolvimento; decisões de segurança/identidade/contrato ainda sujeitas a aceite, CI estrito pendente.

**Checkpoint F6e.2d (01/01/2027):** [Revisão final da persistência experimental](backend/F6E_2D_FINAL_GATE_REVIEW.md). F6e.1a–1f e F6e.2a integradas; #94 (journal/restore), #95 (checked/reconciliação) e #96 (outbox e gate) são candidatos sucessivos. Prova preliminar completa #96 454/454 dirigidos (286 Linux, 168 Windows), 3/3 probe. **A F6e só fica concluída quando os três PRs estiverem mergeados com 21/21 jobs estritos no SHA exato** (ver relatório e situação dos PRs). Esta condição, quando cumprida na main, abre F6f — autenticação/autorização/segurança web, ainda sem sintaxe ou contrato público aprovado. Sem deploy, dados reais ou promessas de produção.


**Checkpoint F6e.2b/c checked (01/01/2027):** [protocolo durável e reconciliação](backend/F6E_2BC_CHECKED_RECONCILIATION_GATE.md) PR #95 draft, prova preliminar Linux 286/286, perda de ACK real e reconciliação exata, same-key e latch; revisão estrita em progresso. #96 implementa outbox stub exigido no G4a. Nenhum fechamento antecipado; aguardar predecessores e gates exatos.

**Checkpoint F6e.2b/c (01/01/2027):** [Journal durável e recuperação](backend/F6E_2BC_DURABLE_RECEIPT_RECOVERY.md) PR #94 draft, preliminar 444/444, 280 Linux/164 Windows, probe 3/3, distribuição 3/3, CI geral 13/15 apenas formato. Restart real e restore verificado em instância descartável separada. Alterações próprias transplantadas sobre head estrito #93; quatro gates de formato restaurados. Não mergear até #93 homologado e gates próprios 21/21 no head exato. #95 integra protocolo checked e latch; F6e não encerrada.

**Checkpoint F6e.2a.3b/c (01/01/2027):** PR #92 mergeado (`59fa2b1`), CI 15/15, probe 3/3, distribuição 3/3, 394/394 dirigidos. [Transporte e reserva checked real](backend/F6E_2A_3BC_SUPERVISED_RESERVATION.md) PR #93 draft preliminar 424/424 (264 Linux, 160 Windows); concorrência/cancelamento/isolamento B confirmados em debug/release real. CI geral preliminar 13/15 (somente rustfmt), probe 3/3, distribuição 3/3. Formatação congelada; revisão estrita de todos os gates ainda pendente. F6e.2b/c em drafts empilhados, sem homologação; não declarar fase completa.

**Checkpoint F6e.2a.3a (01/01/2027):** PR #91 mergeado (`345bbfd`), CI 15/15, probe 3/3, distribuição 3/3, 370/370 dirigidos (236 Linux, 134 Windows, 30 novos). [Mapeamento checked da reserva](backend/F6E_2A_3A_CHECKED_RESERVATION_MAPPING.md) em draft: DTO compartilhada sem driver, manifesto nominal e registry exatos, estado e candidato bounded, comando fechado, runtime/token/deadline, rejeição redigida. Preliminar Linux 248/248 dirigidos; Windows revelou teste de mutação de fixture sensível a CRLF, corrigido sem mudança de runtime. Rustfmt conferido e strict restaurado. Testes previstos 394 dirigidos e gates estritos ainda obrigatórios; sem IPC, SQL .abs, integração real, contrato público ou sintaxe. Próximos: transporte supervisionado, prova real concorrente, idempotência/reconciliação e gate final.

**Checkpoint F6e.2a.2b (01/01/2027):** PR #90 mergeado (`2265e97`), CI 15/15, probe 3/3, distribuição 3/3 no head estrito `ea84a40`; 340/340 execuções dirigidas (216 Linux, 124 Windows), 10 novas, esquema isolado versionado aprovado. [Porta transacional de reserva](backend/F6E_2A_2B_RESERVATION_TRANSACTION.md) em draft: snapshot bounded sob lock do registro stock, transição append/cancelamento única, reread exato, confirmação/rollback/commit incerto sem retry. Preliminar Linux `94d5a25`: 236/236 dirigidos (20 novos), audit lock aprovado, contenção e rollback reais aprovados em debug/release; rustfmt conferido e strict restaurado. Total dirigido previsto 370; sem integração checked .abs supervisionada, rota, sintaxe, novo driver ou dependência. F6e.2a permanece em desenvolvimento; gates estritos obrigatórios antes do merge.

**Checkpoint F6e.2a.2a (01/01/2027):** F6e.2a.1 mergeada em `30cc836` (PR #89, CI 15/15, probe 3/3, distribuição 3/3, 330/330 dirigidos, 26 novos). [Schema isolado versionado de reserva](backend/F6E_2A_2A_RESERVATION_SCHEMA.md) em revisão: namespace separado do CRUD, estoque físico e ledger de reserva limitado a 32, constraints e grants, checks de digest/fingerprint e migração explícita. Sem alteração do catálogo, sintaxe, contrato ou dependências; o schema ainda não garante saldo agregado/oversell nem executa transições .abs sobre DB. Preliminar Linux `b927289`: 216/216 dirigidos, 10 novos, audit lock aprovado, migração e constraints reais debug/release; formatação conferida e gate estrito restaurado; distribuição passa a ser disparada também por mudanças no probe isolado. Head estrito deve passar CI, probe e distribuição antes do merge. Próxima fatia: transação bounded do agregado sob lock e bridge checked.

**Checkpoint F6e.2a.1 (01/01/2027):** F6e.1a–1f concluída no recorte local, [gate E6a](backend/F6E_1F_FINAL_GATE_REVIEW.md), PR #88 mergeado (`fd3f593`), CI 15/15, probe 3/3 e distribuição 3/3; 304/304 dirigidos. [Reserva/cancelamento pure .abs](backend/F6E_2A_1_STOCK_RESERVATION_FIXTURE.md) e ensaio real de duas instâncias HTTP CRUD em desenvolvimento: agregado fictício de um produto, saldo por subtração, reserva ativa/cancelada com ID retido, sem publicação ou persistência de reserva nesta fatia. Preliminar Linux revelou que `result int text` em assinatura de função ainda não é suportado pelo parser; fixture ajustada para `result Saldo text` sem mudança de sintaxe ou compilador. Segunda preliminar corrigida: 330/330 dirigidos, CI 15/15, probe 3/3 e distribuição 3/3; dois arquivos rustfmt idênticos, workflow estrito restaurado. Gate final antes do merge e planejamento do agregado durável F6e.2a.2; sem sintaxe/contrato/driver/schema novos.

**Checkpoint F6e.1f.2 (01/01/2027):** PR #87 mergeado (`cc7ed7b`), CI 15/15, probe 3/3, distribuição 3/3; 284/284 execuções dirigidas, quatro restarts PG verificados sem reseed. [HTTP persistente local](backend/F6E_1F_2_LOCAL_PERSISTENT_HTTP.md) em revisão: opt-in separado, somente CRUD stateful, health real no mesmo slot, sem fallback, incerteza redigida e latch mantido, nenhum novo contrato/sintaxe, driver root ou deploy. Preliminar PR #88: probe 3/3, 304/304 execuções dirigidas (192 Linux, 112 Windows, 20 novas), distribuição 3/3; CI 13/15, somente formatação root. Formatação Rust conferida e congelada; workflow estrito restaurado. Validação do head final ainda obrigatória antes do merge. F6e.1f não encerrada.

**Checkpoint F6e.1f.1 (01/01/2027):** F6e.1e concluída, PR #86 mergeado (`5aa97ab`, CI 15/15, probe 3/3, distribuição 3/3). [CRUD persistente host-only](backend/F6E_1F_1_PERSISTENT_CRUD_RESTART.md) em draft: dispatch stateful checked sem fallback, listar nominal e bounded, health fail-closed em incerteza, restart sequencial de processos host e PG real sem reseed. Preliminar Linux 175 execuções aprovadas, incluindo criação inicial; falha na checagem pós-restart corrigida com redescoberta loopback do mesmo container e assert explícito de novo postmaster. Revisão estrita pendente PR #87; ainda não há prova completa de restart. Sem listener, novo contrato HTTP/sintaxe ou driver root. Próximo F6e.1f.2, fronteira de serviço local e gate E6a.

**Checkpoint F6e.1e.2b (01/01/2027):** PR #85 mergeado (`b01e0d7`), CI 15/15, probe 3/3, distribuição 3/3. [Transição checked supervisionada](backend/F6E_1E_2B_CHECKED_TRANSACTION.md) em draft: preflight manifesto, snapshot locked, execução .abs e resposta pré-DML, releitura checked, resultado após confirmação, perda de resposta pós-commit real e latch de escrita em incerteza. Probe preliminar 3/3, 264/264 execuções dirigidas (14 novas), distribuição 3/3; perda de resposta ao host após commit real verificada. CI geral preliminar 13/15, somente formatação root; revisão estrita pendente PR #86. Sem novo contrato HTTP, mudança de sintaxe, driver root ou CRUD público. Próximo fechamento 1e e F6e.1f após gates.

**Checkpoint F6e.1e.2a (01/01/2027):** F6e.1e.1 mergeada (PR #84, `95b2714`, CI 15/15, probe 3/3). [Coordenador supervisionado](backend/F6E_1E_2A_SUPERVISED_TRANSACTION.md) em draft: IPC fechado em duas direções, snapshot inicial/candidato/staged, autorização explícita e EOF, mesmo slot e deadline, commit incerto sem retry. Probe preliminar 3/3, 250/250 execuções dirigidas (44 novas) e distribuição 3/3. CI geral preliminar 13/15, somente formatação em Linux/Windows; revisão estrita com formato congelado pendente no PR #85. Sem integração da transição checked no host ou CRUD persistente, sintaxe, HTTP ou driver root. Próximo F6e.1e.2b.

**Checkpoint F6e.1e.1 (01/01/2027):** F6e.1d concluída, PR #83 mergeado (`8d1f8b9c`), CI 15/15, probe 3/3, distribuição 3/3. [Transação atômica de Produto](backend/F6E_1E_1_ATOMIC_PRODUCT_TRANSACTION.md) em draft: escrita controlada, lock por escopo, leitura após lock, validação e releitura exata, resultados confirmados ou incertos sem repetição automática. Probe preliminar 3/3, 206/206 execuções dirigidas (28 novas, debug/release, PG real Linux). Formatação congelada e revisão estrita pendente no PR #84. Sem escrita host/worker, CRUD, sintaxe, HTTP ou driver no root. Próximo: coordenador bidirecional supervisionado.

**Checkpoint F6e.1d.2b (01/01/2027):** PR #82 mergeado (`df87030f`), CI 15/15, probe 3/3, distribuição 3/3. [Transporte supervisionado de snapshot](backend/F6E_1D_2B_SUPERVISED_SNAPSHOT_TRANSPORT.md) em draft: protocolo binário fechado, limites antes de alocação, EOF+exit+reap+join, mesma porta, seed PG real, mapper checked no host. Draft probe 3/3 e 178/178 execuções dirigidas (64 novas). Revisão estrita pendente. Sem publicação, transação de negócio, CRUD, sintaxe, HTTP ou driver root.

**Checkpoint F6e.1d.2a (01/01/2027):** [mapeamento nominal checked](backend/F6E_1D_2A_CHECKED_PRODUCT_MAPPING.md) em draft separado dependente do PR #81 (`f698717e`). DTO/limites std-only compartilhados, conversão para/de `list Produto` com identidade de schema e registry checked, budgets ativos, validação integral, token/deadline. Sem IPC de dados, persistência, dispatch, sintaxe/HTTP ou driver root. Draft probe 3/3, 114/114 execuções dirigidas (20 novas, 10 em cada plataforma). Revisão estrita pendente; não mergear antes do predecessor e CI estrito.

**Checkpoint F6e.1d.1 (01/01/2027):** F6e.1c.1 mergeada (PR #80, `39370dae`), gates 15/15 CI e 3/3 probe. [Consulta nomeada e DTO limitado](backend/F6E_1D_1_BOUNDED_SNAPSHOT.md) em desenvolvimento: snapshot read-only escopado, orçamento antes da transferência, mapeamento exato e validação defensiva. Draft: probe 3/3, CI geral verde, 94/94 execuções de teste dirigidas (30 novas, debug/release). Revisão estrita em validação no SHA final; modelo nominal/ledger/worker de dados continuam na F6e.1d.2. Sem CRUD, sintaxe, HTTP ou driver no root.

**Checkpoint F6e.1c.1 (01/01/2027):** F6e.1b.2 mergeada (PR #79, `747c4439`), gates 15/15 CI, 3/3 PG, 3/3 distribuição, 4/4 preview, 2/2 E3; fronteira local de prontidão aprovada, sem CRUD e sem PG real no Windows, TLS/capacidade/produção fora. [Migração versionada](backend/F6E_1C_1_VERSIONED_MIGRATION.md) em revisão: operador DDL separado, SQL 0001/checksum, assinatura de catálogo, ledger, lock cooperante e verificação read-only, sem alteração de sintaxe/HTTP/driver no root. PoC preliminar 64/64 execuções debug/release (12 novas PG real Linux); rollback DDL confirmado, legado rejeitado sem reparo, reaplicação no-op. CI definitivo pendente.

**Checkpoint F6e.1b.2 (01/01/2027):** [ponte de prontidão host-only](backend/F6E_1B_2_HOST_BRIDGE.md) mergeada (PR #79, commit `747c4439`): supervisor comum std-only (`absoluta-postgres-port`), feature Rust opt-in `local-postgres-probe` e gateway de domínio checked privado. Deadline/token do Core, escopo fixo, resultado sanitizado, drain/cleanup; somente prontidão, sem dispatch de negócio, persistência ou driver no workspace principal. Locks registram apenas o pacote local; contrato HTTP e sintaxe intactos. 52/52 execuções debug/release Linux/Windows repetidas no SHA definitivo, gates completos verdes. F6e.1c iniciada no checkpoint posterior.

**Checkpoint F6e.1b.1 (01/01/2027):** F6e.1a mergeada (PR #77, `68f89253`), driver e lock isolados; F6e.1b.1 mergeada (PR #78, `f247109d`) com 15/15 CI geral e 3/3 probe. [Porta de conexão host-only](backend/F6E_1B_1_CONNECTION_PORT.md): processo descartável, deadline, cancelamento, confirmação de cleanup, testes de falhas TCP e fixture real. Sem integração ao gateway, sintaxe, dependência principal ou exposição externa. F6e.1b segue aberta até validação e integração de domínio; F6e.1c ainda não iniciada.

**Checkpoint F6e.1a (01/01/2027):** autor homologou PostgreSQL como candidato prioritário e `postgres` síncrono como driver de PoC host-only. [Seleção B07](backend/F6E_1A_PERSISTENCE_SELECTION.md) e [prova real](backend/F6E_1A_POSTGRES_PROBE.md): 8/8 SQLite em duas execuções; PostgreSQL 18.7 + driver 0.19.15, 6/6 debug e 6/6 release em Linux (run 53091522431), Clippy verde. Lock e imagem isolados congelados; CI do head final, auditoria isolada e compilação Windows pendentes. Ainda sem adapter integrado, mudança de sintaxe, dependências do workspace principal, API pública, banco de produto ou deploy. Próxima ação: concluir revisão da PoC e F6e.1b host-only com limites de conexão/cleanup e testes de DB real.

**Checkpoint F6d.7 (31/12/2026):** [revisão final dos gates](backend/F6D_7_FINAL_GATE_REVIEW.md): A–D prontos, testados e mergeados com CI verde; **F6d fechada no recorte local aprovado**. Contrato público/REST, binding path/query/header, códigos estáveis, Problem Details e versionamento final continuam bloqueando exposição externa. Próxima fase: F6e persistência. Site da documentação atualizado somente depois deste fechamento, portando conteúdo para a versão verdadeira da Vercel.

**Checkpoint F6d.6d (31/12/2026):** [execução do topo da raiz](backend/F6D_6D_ROOT_TOP_LEVEL_EXECUTION.md): `absoluta run app.abs` existente executa só o topo do arquivo raiz chamando `pub fn` de módulos importados; `use` nunca executa módulo importado, que continua só com declarações. `check` confere sem executar, policy/efeitos/capabilities são preflight e nenhum comando/flag/palavra de entrada foi criado. Contenção F6d.5 preservada. Resta revisão final E; F6d ainda não declarada fechada e site da documentação intocado.

**Checkpoint F6d.6c3 (31/12/2026):** [erro nominal em `result`](backend/F6D_6C3_NOMINAL_ERROR_RESULT.md): `result list Produto ErroProduto` preserva identidade exata do erro, `error(r).codigo` lê encadeado, forma legada `text` continua válida e não há propagação automática. Domínio/JSON estrito usam `{"fail":{...}}`; probe stateless `/resultado-erro` fora do candidato, que continua só CRUD `Produto` instável. Decisão C completa no recorte aprovado; F6d segue aberta até D/E e site da documentação intocado.

**Checkpoint F6d.6c2 (31/12/2026):** [domínio e codec JSON de valores compostos](backend/F6D_6C2_COMPOSITE_DOMAIN_CODEC.md): `Pedido` composto atravessa export de domínio e JSON estrito aninhado, com identidade nominal por registry também aninhada, orçamento/ledger contando texto e listas internos e probe stateless `/pedido` fora do candidato. Manifesto/OpenAPI/cliente sabem gerar campo composto; candidato continua só CRUD `Produto` instável. Erro nominal em `result` segue como próxima subfatia C. F6d continua aberta; site da documentação intocado.

**Checkpoint F6d.6c1 (31/12/2026):** [campos compostos finitos](backend/F6D_6C1_COMPOSITE_FIELDS.md): autor aprovou campo model, `list` de model, optional de escalar/model/lista e leitura encadeada somente leitura, sem recursão, sem `optional optional`, sem `list list`, sem `result` em campo e sem construção parentizada. Cópia profunda sem aliasing e ledger preservados. Backend/codec/contrato composto e erro nominal em `result` seguem em subfatias da decisão C. F6d continua aberta; site da documentação intocado.

**Checkpoint F6d.6b (31/12/2026):** [cópia e reatribuição por valor](backend/F6D_6B_VALUE_COPY_REASSIGNMENT.md): autor aprovou `Produto copia = caderno`, `list Produto outra_lista = produtos` e reatribuição do valor inteiro sem aliasing e sem `.copy()`. Tipo nominal exato, campos imutáveis, parâmetro local, variável de iteração somente leitura, igualdade estrutural fora e custo no ledger. F6d continua aberta; site da documentação intocado.

**Checkpoint F6d.6a (31/12/2026):** [construção de model em bloco indentado](backend/F6D_6A_MODEL_BLOCK_CONSTRUCTION.md): autor aprovou somente `return Produto:` e `produtos.add Produto:`, mantendo a construção indentada com nome como forma principal e rejeitando construção parentizada ou escondida em outros contextos. Campos, identidade nominal, ordem/efeitos dos inicializadores, limites/ledger e capacidade do `add` reutilizam a semântica existente. F6d continua aberta; site da documentação intocado.

**Checkpoint F6d.5 (31/12/2026):** [adapter filesystem/CLI de módulos locais](backend/F6D_5_MODULE_FILESYSTEM_ADAPTER.md): seguindo o plano após a F6d.4, `absoluta check FILE.abs` carrega projeto local com `use` somente de arquivos `<identificador>.abs` irmãos da raiz, via diretório aberto contido, nome exato, sem seguir symlink/reparse, rejeitando hardlink/objeto inseguro e preservando limites do Core. Exemplo multiarquivo em `examples/projects/modulos`; host Rust pode carregar com allowlist explícita de exports puros. Sem sintaxe/comando/flag novos, sem execução de projeto/topo, policy de projeto, registry ou dependência remota. Módulos ficam parciais fortes no recorte local; G1/F6d.1, G5a e contrato público seguem parciais e a F6d não está fechada. Site da documentação intocado.

**Checkpoint F6d.4 caminho A (31/12/2026):** [contrato candidato sobre o RPC local](backend/F6D_4_CANDIDATE_CONTRACT.md): autor escolheu seguir plano/roadmap/B06 sem REST agora e sem redefinir G5a. Manifesto Rust conferido no boot virou fonte única em `crates/absoluta-server/src/contract.rs` e gera `contracts/f6d4-candidate/openapi.json` (OpenAPI 3.1.0, versão `0.1.0-candidate.1`, CRUD Produto + health, tuplas posicionais, `ok`/`fail`, erros de transporte) e `client.ts` tipado somente loopback, testado contra fixture real. Rotas stateless de probe ficam fora do candidato; attributes/DSL só foram comparados documentalmente, sem sintaxe nova. G5a fica parcial forte/provado no recorte candidato; F6d não fechada até revisar G1/F6d.1, adapter filesystem/CLI de módulos e contrato público/REST. Site da documentação intocado.

**Revisão de gates F6d.4 (31/12/2026):** [matriz de fechamento](backend/F6D_4_GATE_REVIEW.md): CRUD local, G2 composto no recorte finito, estado/concorrência da fixture e fronteira loopback estão provados; G1/F6d.1 seguem parciais fora da família homologada e sem adapter filesystem/CLI de módulos; G5a segue ausente porque não há manifesto público, schema/versionamento, OpenAPI candidato, cliente TS testado nem comparação DX manifesto versus attributes/DSL. **F6d não fechada.** Falta decisão do autor entre contrato candidato sobre o RPC atual, REST agora ou redefinição explícita de G5a.

**Checkpoint F6d.3b (31/12/2026):** [CRUD de Produto em memória](backend/F6D_3B_MEMORY_CRUD.md): host Rust guarda snapshot `list Produto` vazio por instância da fixture loopback; regras/transições `.abs` devolvem `result list Produto text`; somente `ok` codificado e dentro do deadline publica o snapshot inteiro, enquanto `fail`, JSON inválido, erro de execução, cancelamento/deadline e limite de resposta preservam o anterior. Rotas RPC locais `POST /produtos/criar`, `/produtos/listar`, `/produtos/atualizar` e `/produtos/excluir`, com contratos posicionais estritos e validações/capacidade da F6d.3a. Gateway exclusivo em worker síncrono único com um permit de voo serializa ler→transicionar→codificar→publicar; excedentes recebem `busy` existente. Sem sintaxe/vocabulário novo, persistência, autenticação, listener externo, REST/OpenAPI ou dependências. F6d.1/G1/G2 composto/G5a abertos; F6d não fechada.

**Checkpoint F6d.3a (31/12/2026):** [Transições puras de lista](backend/F6D_3A_PURE_TRANSITIONS.md): autor aprovou host como dono do snapshot e regra `.abs` pura devolvendo `result list Produto text`, e homologou `produtos.add(novo)`, `produtos[0] = atualizado` e `produtos.remove(0)`. `add`/`remove` são ações de lista somente como instrução completa sobre variável/parâmetro nomeado, sem retorno, encadeamento, receiver temporário/de campo ou sistema genérico de métodos; não existe `replace`. Listas escalares e nominais preservam tipo/identidade exatos, índice `int` zero-based, bounds controlados, cópia anterior intacta e ledger compartilhado; `len` aceita lista nominal sem copiar o snapshot. Exemplo `examples/core/produto_transitions.abs` prova criar/atualizar/excluir/consultar/listar, validações, duplicado, inexistente e capacidade de 1.000. Quinze testes novos. Sem HTTP/estado nesta fatia: publicação atômica e rotas locais ficam para F6d.3b. F6d.1/G1/G2 composto/G5a abertos.

**Checkpoint de retomada (31/12/2026):** F0–F5.7 concluídas no recorte aprovado; F6c servidor HTTP experimental local concluída (#50). F6d em andamento. Main de código `6ca4a50`: funções/listas nominais, dispatch checked e codec JSON estrito integrado (#60–62). Optional/result nominais (#63) e fixture HTTP composto (#64) têm CI verde em seus heads originais, mas permanecem drafts não integrados. A pausa é documental: reconciliar e validar os PRs em ordem, sem iniciar CRUD ou novas decisões não homologadas. Consulte o [checkpoint de retomada completo](backend/F6D_HANDOFF_2026-12-31.md) para decisões, SHAs, gates e próximos passos. Sem backend de produção, persistência ou deploy homologados. Os estados anteriores abaixo são históricos.

**Checkpoint F6d.1i (31/12/2026):** [Invocação nominal de domínio](backend/F6D_1_NOMINAL_DOMAIN_DISPATCH.md): autor homologou `list Produto catalogo = listar(produtos)`, o binding tipado preserva identidade/imutabilidade. Ponte pura local executa exports nominais checked explícitos com validação de campos/listas, ledger e retorno revalidado. Oito novos testes; CI pendente. Sem ampliar HTTP, effects, grants ou dependências. Optional/result compostos homologados para a próxima fatia; F6d.1/G1/G2 composto/G5a abertos.

**Checkpoint F6d.1h (31/12/2026):** [Assinaturas de listas nominais e bindings de retorno](backend/F6D_1_NOMINAL_LIST_FUNCTIONS.md): o autor aprovou `fn listar(list Produto produtos) -> list Produto:` com `return produtos` e `Produto outro = consultar(produto)`. Tipagem nominal exata, argumentos e retornos owned e contabilizados; binding imutável recebe valor pronto, não substitui construtor indentado. Sete testes novos, CI pendente. Host escalar/lista permanece restrito; wrappers compostos, contratos HTTP e CRUD abertos.

**Checkpoint F6d.1g (31/12/2026):** [Listas nominais locais](backend/F6D_1_NOMINAL_LISTS.md): declaração explícita vazia e preenchida por literal, elementos de identidade exata, indexação tipada e iteração imutável com cópia somente do item visitado. Corrige a resolução de operadores sobre model (sem descartar o restante da expressão); nove testes novos e casos de regressão. PR #59 integrado à main `b45719b` (CI 52948187387 15/15, E3 52948187404 2/2, distribuição 52948187317 3/3; pós-merge CI/distribuição 52949900580 e 52949900558 verdes). Não amplia mutação, assinaturas de listas nominais, campos aninhados, transporte HTTP, grants ou releases. F6d.1/G1/G2 composto/G5a continuam abertos.

**Checkpoint F6d.1f (31/12/2026):** [Assinaturas nominais de funções](backend/F6D_1_NOMINAL_FUNCTION_SIGNATURES.md): parâmetros e retornos de model explicitamente anotados, retorno nominal por `return` homologado, identidade exata por módulo, cópia contabilizada no mesmo ledger e isolamento de frames. Oito novos testes; PR #58 integrado à main `5ae370b` (CI 52913710494 15/15, E3 52913710426 2/2, distribuição 52913710400 3/3). Pós-merge CI 52946941444 em execução e distribuição 52946941399 verde. A forma anterior de retorno escalar/lista permanece; não há novas permissões ou wire HTTP. Atribuição de retorno a binding, listas nominais, wrappers de primeira classe, host nominal e CRUD permanecem abertos. F6d.1/G1/G2 composto/G5a abertos.

**Checkpoint F6d.1e (31/12/2026):** PR #56 integrado à main `802d121` (CI 52894092532 15/15, E3 52894092588 2/2, distribuição 52894092512 3/3). [Armazenamento nominal no runtime](backend/F6D_1_NOMINAL_RUNTIME_STORAGE.md): uma instância local ocupa um único slot `Type::Model(ModelId)` e um valor imutável, com projeções por índice validadas pelo checker e runtime, construção atômica em ordem escrita, contabilização de frame equivalente e leitura direta de listas sem cópia extra. Três novos testes; PR #57 integrado à main `7f328b6` (CI 52912328417 15/15, E3 52912328395 2/2, distribuição 52912328374 3/3). Pós-merge CI 52913369375 e distribuição 52913369336 verdes. Sem nova gramática, assinatura nominal ainda não executável; solver de assinaturas conserva o universo anterior, próximos passos tipos nominais em parâmetros/retornos e listas. F6d.1/G1/G2 composto/G5a continuam abertos.

**Checkpoint F6d.1d (31/12/2026):** PR #55 integrado à main `6cfb161b` (CI 52889580670, E3 52889580643, distribuição 52889580665; pós-merge CI 52890766265 e distribuição 52890766386 verdes). Autor homologou `fn consultar(Produto produto) -> Produto:`, `return produto`, listas nominais vazias e preenchidas, indexação e iteração. [Ponte de domínio checked](backend/F6D_1_CHECKED_DOMAIN_BRIDGE.md): metadados derivados de funções checked pertencentes ao programa, mesma allowlist/imports diretos para consulta e despacho, execução de domínio escalar/lista exclusivamente pelo avaliador puro existente, confirmação de retorno e limites. Sete testes novos; PR #56 integrado à main `802d121` (CI 52894092532 15/15, E3 52894092588 2/2, distribuição 52894092512 3/3; pós-merge CI 52910673531 e distribuição 52910673381 verdes). Nenhum novo efeito, sintaxe executável, formato HTTP, dependência ou release. Model e lista nominal de primeira classe ainda pendentes; F6d.1/G1/G2 composto/G5a abertos.

**Checkpoint F6d.1c (30/12/2026):** Atualização do autor: `fail` substitui `err` sem alias.  PR #54 integrado main `146d11b` (CI 52873184507 15/15, E3 52873184511 2/2, distribuição 52873184547 3/3, pós-merge CI 52874361002 e distribuição 52874361064 verdes). Autor aprovou `optional text ... = none`, `has`, `value`, `result int text ... = ok(...)`/`fail(...)`, `is_ok`, `error`, `use estoque`, `pub fn` e chamadas qualificadas. [Contratos de domínio, wrappers locais e módulo vinculado](backend/F6D_1_DOMAIN_LOCAL_PROJECT.md): contratos nominais Rust-only para argumentos/retornos de model, listas nominais homogêneas, optional/result; execução .abs de wrappers escalares locais e chamadas entre módulos via carregador controlado do Core. 24 novos testes. Ainda faltam tipos nominais/wrappers de primeira classe em .abs, `list Produto`, integração de projeto ao CLI/adapter de disco e contratos HTTP compostos; F6d.1, G1/G2 composto e G5a abertos. Preflight 52876978116: testes direcionados verdes nos dois SOs, Linux workspace/experimental/release e Clippy verdes; Windows validação ampliada em conclusão na preparação. Merge somente com preflight, CI/E3 quando acionado e distribuição verdes.

**Checkpoint F6d.1b.2 (30/12/2026):** PR #53 integrado main `47e0903` (preflight 52867056249 3730 execuções, CI 52867586209 15/15, E3 52867586171 2/2, distribuição 52867586185 3/3). Autor aprovou construção exclusivamente por indentação `Produto produto:`. [Instâncias locais](backend/F6D_1_MODEL_INSTANCES.md): projeção `produto.nome`, slots de campos privados, inicializadores em ordem sob ledger existente, limpeza de escopo, tipagem exata e preflight de efeitos. Sem valores nominais de primeira classe, parâmetros/retornos de model, `list Produto`, optional/result/módulos ou HTTP composto; G1/G2 composto e G5a abertos. Preflight 52872496844 verde: Linux 2212, Windows 2211 execuções aprovadas, cinco ignores preexistentes/condicionais; fmt, Clippy, workspace default, experimental Core e release dirigido verdes. Onze arquivos SHA256 idênticos. CI/E3/distribuição do PR pendentes. Pós-merge anterior CI 52871446314 e distribuição 52871446355 verdes.

**Checkpoint F6d.1b.1 (30/12/2026):** PR #52 integrado main `8ef811d` (preflight 52851417830, CI 52851989471 15/15, E3 52851989453 2/2, distribuição 52851989445 3/3). [Declaração de models e preview Rust-only](backend/F6D_1_MODEL_SCHEMA.md): parser, lowering, registro e checked metadata; campos escalares/listas escalares; construção owned por nome internamente, validação de tipo, limites agregados, cancelamento e identidade de esquema. Preflight 52867056249 verde (Windows/Linux: 3730 execuções aprovadas, quatro ignoradas preexistentes; fmt e Clippy verdes; dez arquivos com SHA256 idênticos aos testados). CI/E3/distribuição do PR ainda pendentes. Sem implementação de construção/acesso de model em `.abs`, alteração do solver, grants ou wire HTTP. F6d.1, G1/G2 composto e G5a permanecem abertos.

**Checkpoint F6d.1a.2 (30/12/2026):** F6d.1a interna PR #51 integrada main `5bbc8ba`, preflight 52839660629 (148/148), CI 52840064852 (15/15), E3 52840064961 (2/2), distribuição 52840064945 (3/3). Autor confirmou [decisões de superfície](backend/F6D_1_SURFACE_DECISIONS.md): model, use, list, optional, result (não outcome), modelos com campos nomeados sem parênteses, compatibilidade da anotação legada. [Anotações explícitas de listas](backend/F6D_1_EXPLICIT_LISTS.md): parser, AST/lowering/resolver, inferência e checker; quatro famílias existentes também nas assinaturas, contexto de vazio, sem ampliar Type::ALL, runtime, wire ou grants. Sete testes novos; preflight 52851417830 verde nos dois SOs: 1940 execuções aprovadas, dois ignorados preexistentes, Clippy e fmt verdes, hashes dos nove arquivos idênticos. Merge só após preflight e CI/E3/distribuição integral verdes. Model/optional/result/import ainda não implementados, G1/G2 composto e G5a abertos; construção e tipos nominais próxima fatia.

**Checkpoint F6d.1a (30/12/2026):** PR #50 integrado main `eef8f66`, preflight 52830208865 (212/212 execuções), CI 52830802960 15/15, comparação 52830802923 2/2, distribuição 52830802955 3/3; pós-merge CI 52832907183 e distribuição 52832907106 verdes. F6c concluída apenas no recorte HTTP local escalar. Autor autorizou contratos/execução internos e recusou nova sintaxe antes de proposta detalhada. [Fronteira de listas existentes](backend/F6D_1_LIST_BOUNDARY.md): descriptor owned independente, quatro famílias homogêneas, allowlist sem efeitos, invocação fresca e ledger incluindo entradas materializadas, codec JSON limitado separado da HTTP escalar. Onze testes novos. Preflight 52839660629 Linux 74 execuções verdes; Windows em validação na preparação (merge só após ambos e CI/distribuição verdes). [Proposta de domínio não homologada](backend/F6D_1_DOMAIN_DESIGN_PROPOSAL.md): records, List, Option/Result, módulos, contrato JSON e CRUD. F6d.1 inteira não encerrada; G1/G2 composto e G5a abertos. Sem ampliação de wire HTTP, sintaxe, estado compartilhado ou efeitos. Próxima decisão: revisão da proposta pelo autor.

**Checkpoint F6c.6 / F6d.0 (30/12/2026):** F6c.5f integrada PR #49 main `0050cd9`, preflight 52823980316 236/236, CI 52824646666 15/15 e distribuição 52824646750 3/3; pós-merge CI 52826718076 15/15 e distribuição 52826718183 3/3 verdes. [Gate final F6c](backend/F6C_6_GATE_REVIEW.md): observação das reservas após drain+join, 3 unitários + 2 TCP novos (8 ondas/wave test, 72 respostas por execução, restart/isolamento de instâncias); decisões B03–B06 restritas. [Entrada F6d.0](backend/F6D_0_TYPE_BASELINE.md): caracterização das 4 famílias de listas existentes, scalar boundary e allowlist preservadas, sem nova sintaxe ou implementação composta pública. Preflight 52830208865 Linux 106/106, 360 respostas registradas; Windows debug/repetições verdes e release/F6d pendentes na preparação; merge só após preflight e CI+distribuição integral verdes. Se satisfeitos, F6c concluída no recorte local e F6d.0 iniciada; G1/G2 composto, G3 ampliado, G4/G5/G6/G7 continuam abertos. Próxima ação E1b.1: propor/experimentar descriptor owned de listas existentes sem ampliar wire/authority; aprovação do autor antes de sintaxe/semântica pública. Sem release ou uso externo.

**Checkpoint F6c.5f / E7a (30/12/2026):** F6c.5e integrada PR #48 main `1cf48d0`, CI 52791977050 (15/15), distribuição 52791976979 (3/3), preflight 52791467664 (196 execuções), pós-merge CI 52793393671 (15/15) e distribuição 52793393504 (3/3) verdes. [Lifecycle supervisionado](backend/F6C_5F_SUPERVISED_LIFECYCLE.md): owner abandonment sinaliza supervisor independente em runtime vivo; gate fecha também o único sender e nega late enqueue, IO shutdown respeita expiração, 5 testes unitários e 2 TCP novos. Preflight 52823980316 Linux 118 execuções verdes, Windows debug e repetições verdes, release ainda em validação; CI integral deste PR pendente. Sem novas dependências, sintaxe, quotas, grants, efeito real, wire estável ou release. Não confundir abort com await do cleanup nem garantir cleanup sob teardown do runtime. E7a/G3/G4/G6 abertos; próxima ação: revisar evidências e gate final F6c.

**Checkpoint F6c.5e / E7a (30/12/2026):** F6c.5d integrada PR #47 main `c64a428`, CI 52783379898 (15/15), distribuição 52783379851 (3/3), preflight 52783539312 (75/75 cenários Windows, 45 filhos recolhidos e 30 recusas sem spawn). Pós-merge CI 52785247518 (15/15) e distribuição 52785247541 (3/3) verdes. [Contrato HTTP e framing](backend/F6C_5E_HTTP_PROTOCOL.md): WireError privado mantém status/códigos/Allow, framing visível validado, contagem final e trailers entregues verificados, health exige corpo conhecido vazio. Três testes unitários e quatro TCP novos; validação pendente. Sem nova sintaxe/dependência/wire estável, ampliação de quota/grant, efeitos reais ou release. E7a/G3/G4/G6 abertos.

**Checkpoint F6c.5d / E7a (30/12/2026):** F6c.5c integrada no PR #46, main `5e984684`, CI pré-merge 52776985059 e distribuição 52776985061 verdes; preflight 52776421747 passou 140 execuções de testes (112 ciclos de disconnect/recovery). CI pós-merge 52778793049 e distribuição 52778793278 verdes; quatro etapas HTTP debug/release validadas. [Manifesto tipado verificado](backend/F6C_5D_VERIFIED_MANIFEST.md): nomes checked exatos em vez de índices, aridade/ordem/tipos/retorno verificados no boot, tabela única do worker/roteador, sete novos testes. Primeira CI 52782493158: quatro etapas HTTP verdes; falha E4.4c Windows (Job Object active=1 após reap). Correção de confirmação de cleanup com janela CLEANUP existente, falha fechada e respeito a deadline/cancel; 12/12 resource e 8/8 admission Python locais verdes. nova CI pendente; sem sintaxe, alteração de wire, dependências, efeitos reais, arquivo de manifesto externo ou release. E7a/G3/G4/G6 abertos.

**Checkpoint F6c.5c / E7a (30/12/2026):** F6c.5b PR #45 integrado em `5d494896`, CI pré-merge 52769608736 (15/15), distribuição 52769608641 (3/3), preview 52769608648 (4/4), E3 52769608652 (2/2); smoke 52769745917 health 200/multiply 42/exit 0. Pós-merge CI 52771522930 falhou Windows/Linux no helper de admissão HTTP (4/5 integração por SO; 2 unitários e 7 gateway verdes), distribuição 52771522944 verde. [Reparo e prova de lifecycle](backend/F6C_5C_HTTP_LIFECYCLE.md): handshake 100 Continue em vez de probes concorrentes, 8 ciclos de disconnect/recovery, cinco testes unitários adicionais de controle, gate e erros redigidos; validação repetida e CI pendentes. Não alterar timeout, capacidade, dependências, sintaxe, runtime do transporte ou release; G3/E7a/G4/G6 permanecem abertos.

**Checkpoint F6c.5b / E7a (30/12/2026):** F6c.5a integrada no PR #44, main `5a1c9bbd`, CI 52764336037 (15/15), distribuição 52764335957 (3/3), preview 52764335830 (4/4), E3 52764335886 (2/2); pós-merge CI 52765768959 e distribuição 52765768969 verdes. [Adapter HTTP local opt-in](backend/F6C_5B_LOCAL_HTTP.md), Axum/Tower/Tokio + dependências fixadas; lock gerado em branch de ensaio, 22 novos pacotes sem mudança de versão dos existentes, inventário de licenças conferido. Fixture `.abs` checked, HTTP/1 IPv4 loopback porta efêmera, worker síncrono único, body e sockets limitados, deadline, controle e drain; sete testes novos de HTTP/sockets; CI Windows/Linux pendente. Sem nova sintaxe, manifesto público, autorização real, listener externo, efeito real, DB ou release. E7a parcial/G3/G4/G6 abertos; validar a integração e avançar a revisão E7a de ciclo de vida/contenção e contrato wire.

**Checkpoint F6c.5a / E7a (30/12/2026):** [Gateway local sem transporte](backend/F6C_5A_LOCAL_GATEWAY.md), novo crate `absoluta-server` separado do Core; manifesto tipado, boot com allowlist checked, health, despacho síncrono puro, codec/controle e shutdown irreversível; sete testes de integração destinados ao CI. E3 anterior integrado e A baseline provisório; não promover B/C nem incorporar pool nesta fatia. Sem sintaxe, novas dependências externas, porta, efeito real ou release. CI e distribuição pendentes; E7a/G3/G4/G6 continuam abertos. Próximo: adapter HTTP Axum/Tower + Tokio exclusivamente loopback após revisão de dependências e limites.

**Histórico F6c.4/E3 (30/12/2026):** F6c.4/E3 integrada no [PR #42](https://github.com/GabrielJalmeida/Absoluta/pull/42), main `06450492`; CI 52759726339 (15/15), distribuição 52759726373 (3/3), comparação 52759726411 (2/2) verdes. [Relatório final](backend/F6C_4_E3_RESULTS.md) e [evidência conferida](backend/evidence/E3_RESULTS.json): 60/60 processos, 12.000 sucessos, 240 cancelamentos, 10.765 amostras RSS válidas, ambos os ZIPs/hashes/commit/logs e recomputação independente conferidos. B ganho misto médio -0,42% Linux/-1,17% Windows; C +3,86%/+5,39% abaixo de 25% aprovado, p99 misto pior. A baseline provisório MVP; B/C apenas fixtures, sem promoção de produção. Nenhuma sintaxe, dependência, HTTP/DB, autoridade real ou release nova. G3/E7a/G4/G6 seguem exigências futuras; avançar próxima etapa do plano arquitural após aceite de E3.

**Histórico F6c.4c/E3 (30/12/2026):** F6c.4a e F6c.4b integradas nos PRs #40/#41, main `9f68f8de`, CI 52754649831/52755567226 (15/15 cada), distribuição 52754649844/52755567158 (3/3 cada); equivalência bidirecional sem arquivos após merge #40 revista. F6c.4c: [A/B/C e comparação pareada](backend/F6C_4C_EXECUTOR_COMPARISON.md), mesma fixture checked/steps, ponte B mantém worker, continuação C libera compute com reserva de invocação. 3 testes funcionais novos, workflow E3 dedicado a 30 processos/OS, 6.000 sucessos esperados/OS, logs/RSS/latência/ocupação/cancel e comparação pareada. Protocolo congelado, Python parser sintético aprovado localmente, Rust/CI e resultados reais pendentes. Sem sintaxe, dependência, efeito externo, API pública, seleção definitiva ou release.

**Histórico F6c.4b/E3-A (30/12/2026):** F6c.4a/E3 contrato funcional PR #40: rustfmt corrigido e orçamento do fixture 7+9=16 corrigido conforme cobrança real de parâmetros e slots; CI 52754649831 em validação no momento desta preparação, distribuição 52754649844 verde. Autor aprovou calibração (2 workers, 4 clientes, fake 5/50 ms, promoção B/C condicionada a ganho repetível ≥25% preservando puro/segurança). F6c.4b/E3-A: [executor síncrono](backend/F6C_4B_SYNC_EXECUTOR.md) em branch empilhada sobre o head corrigido de #40, 2 workers dedicados, 4 reservas ativas e 4 pendentes, cap 1/1 por principal, fake I/O limitado, três novos testes de execução concorrente e recuperação; Rust e CI desta fatia pendentes. Merge de E3-A bloqueado até #40 integrado e validação do head/base final; sem escolha de modelo, benchmark, sintaxe, HTTP/DB, efeito real ou release.

**Histórico F6c.4a/E3 (30/12/2026):** F6c.3m/E4.4d integrada no [PR #39](https://github.com/GabrielJalmeida/Absoluta/pull/39), main `d41c73c7`, CI 52749477781 (15/15 obrigatórios), distribuição 52749477861 (3/3). [Evidência conferida](backend/evidence/E4_4D_RESULTS.json): 16/16 cenários de tenant, 10 filhos recolhidos, seis recusas sem spawn; cumulativo E4.4b-v2/c/d 42/42, 30 recolhidos, 12 recusas. [G3a](backend/F6C_3_GATE_REVIEW.md) aceito exclusivamente para E3 simulado. F6c.4a/E3: [contrato funcional comum](backend/F6C_4A_EXECUTION_CONTRACT.md), oito testes de duas raízes puras, continuação inteira possuída, ledger de steps cumulativo, recibo fake e publicação após controle; compilação/CI pendentes. Nenhuma nova sintaxe, dependência, efeito real, HTTP/DB, release ou executor escolhido. Calibração de benchmark com autor antes de medir; G3/E7a/G4/G6 futuros preservados.

**Histórico F6c.3m/E4.4d (30/12/2026):** F6c.3l/E4.4c e revisão E4.4b-v2 integradas no [PR #38](https://github.com/GabrielJalmeida/Absoluta/pull/38), main `09b56222`, CI 52716408163/distribuição 52716408155 verdes. [Resultados verificados](backend/evidence/E4_4BC_RESULTS.json) 26/26 cenários, 20 filhos recolhidos, seis recusas sem spawn, ZIPs/hash/CRC/SHA/readbacks; watchdog Windows 1 s CPU user, saída 97 (não enforcement nativo), Linux SIGXCPU, pool final zero. F6c.3m/E4.4d: [admissão por cliente](backend/F6C_3M_TENANT_ADMISSION.md), cap global e por principal fixo, FIFO entre elegíveis, sem auth/dados reais, 42 testes Python locais cumulativos verdes; CI Rust real pendente. G3a/E3 abertos; sem nova sintaxe, dependência, autoridade, HTTP/DB ou release. Sem isolamento físico global de produção.

**Histórico F6c.3l/E4.4c (30/12/2026):** F6c.3k/E4.4b integrada no [PR #37](https://github.com/GabrielJalmeida/Absoluta/pull/37), main `eb5d63e4`, CI 52676725951/distribuição 52676725956 verdes Windows/Linux. [Resultados E4.4b conferidos](backend/evidence/E4_4B_RESULTS.json): 12/12 cenários, 12 filhos recolhidos, ZIPs/hashes revisados. F6c.3l/E4.4c: [admissão concorrente limitada](backend/F6C_3L_BOUNDED_ADMISSION.md), 2 slots ativos e 2 pendentes FIFO, cap de bytes, deadline original e cancelamento antes de spawn, reserva até limpeza, pool bloqueado em incerteza; 7/7 cenários de admissão por SO em 52679736779, mas regressão CPU Windows comprovada: [incidente verificado](backend/evidence/E4_4B_CPU_REGRESSION.json), 4,96875 s user vs 1 s configurado, sem término por limite. E4.4b-v2 mantém quota nativa, adiciona monitor de contabilidade/encerramento confirmado, descarta sucesso acima da quota e exige atribuição + teto experimental de 2 s medido; 36 testes Python locais verdes. CI real da revisão pendente, merge bloqueado. Sem nova sintaxe, dependência, autoridade, HTTP/DB ou release; limites experimentais, sem isolamento de árvore/startup, quota física global ou sandbox; G3a/E3 pendentes.

**Histórico F6c.3k/E4.4b (30/12/2026):** F6c.3j/E4.4a integrada no [PR #36](https://github.com/GabrielJalmeida/Absoluta/pull/36), main `6524094c`, CI 52670671232/distribuição 52670671258 verdes Windows/Linux. Pós-merge E4.3b também verde (52669748394/52669748513). [Resultados E4.4a](backend/evidence/E4_4A_RESULTS.json) 16/16 cenários e filhos recolhidos, ZIPs conferidos. F6c.3k/E4.4b: [quotas de recursos do SO](backend/F6C_3K_OS_RESOURCE_PROBE.md), gate antes de input, Linux prlimit e Windows Job Object próprios, memory/CPU controle/recusa/recuperação, sem fallback; 23 testes Python locais verdes, Rust/Windows/CI pendentes. Limites experimentais VA/commit e CPU diferentes, sem sandbox, árvore ou quota global; sem sintaxe, core, dependência, autoridade, HTTP/DB ou release. G3a/E3 pendentes.

**Histórico F6c.3j/E4.4a (30/12/2026):** F6c.3i/E4.3b integrada no [PR #35](https://github.com/GabrielJalmeida/Absoluta/pull/35), main `891c1f4e`, CI 52667607101 e distribuição 52667607124 verdes Windows/Linux. Pós-merge E4.3a também verde (52666901929/52666901934). [Resultados E4.3b](backend/evidence/E4_3B_RESULTS.json) 40/40 processos, 4.120 registros, 2.817 RSS/HWM, 19.840 tempos e 2.480 interrupções, hashes/recomputação conferidos. F6c.3j/E4.4a: [ciclo de vida do filho direto](backend/F6C_3J_PROCESS_LIFECYCLE.md), worker Rust fixo, supervisor experimental Python, pipes limitados, kill/wait/join, falha parcial/overflow/deadline/cancel e vizinho/recuperação; 15 testes Python locais verdes; Rust/CI pendentes. Sem mudança de sintaxe, core, autoridade, dependência, HTTP, DB ou release. Sem sandbox ou quota física; G3a/E3 pendentes, próxima evidência contenção de recursos do SO.

**Histórico F6c.3i/E4.3b (29/12/2026):** F6c.3h/E4.3a integrada no [PR #34](https://github.com/GabrielJalmeida/Absoluta/pull/34), main `976aa1a3`; CI 52663945854 e distribuição 52663945843 verdes Windows/Linux, 13 novos testes. Pós-merge E4.2b CI 52662674461/distribuição 52662674483 verdes. F6c.3i/E4.3b: [perfil experimental do codec](backend/F6C_3I_CODEC_PROFILE.md), quatro workloads, cinco processos por workload/SO, latência isolada, cancel/deadline com overlap conservador e RSS amostrado; nove testes Python locais verdes, Rust/CI pendentes. Sem sintaxe, dependência, runtime, autoridade real, HTTP, DB ou release. G3a/E3 pendentes, próximo revisar evidências e contenção física/processos.

**Histórico F6c.3h/E4.3a (29/12/2026):** F6c.3g/E4.2b integrada no [PR #33](https://github.com/GabrielJalmeida/Absoluta/pull/33), main `9fae831f`; CI 52661568492 e distribuição 52661568483 verdes Windows/Linux; pós-merge E4.2a verde. [Resultados E4.2b](backend/evidence/E4_2B_RESULTS.json) 20/20 processos, 2.760 registros, 1.240 cancelamentos e 620 deadlines ativos, 620 batches overlap, hashes ZIP verificados. F6c.3h/E4.3a: [codec escalar JSON limitado](backend/F6C_3H_SCALAR_JSON_CODEC.md), PoC local decode/encode, tetos ensaio de request/resposta/argumentos, controle e erros redigidos, 13 novos testes destinados ao CI; sem nova sintaxe, dependência, autoridade, HTTP, DB ou release. G3a/E3 pendentes, próximo perfil de codec e contenção física/processos.

**Histórico F6c.3g/E4.2b (29/12/2026):** F6c.3f/E4.2a integrada no [PR #32](https://github.com/GabrielJalmeida/Absoluta/pull/32), main `0b8b97d`; CI 52659173398 e distribuição 52659173390 verdes Windows/Linux, cinco novos testes. Pós-merge E4.1 CI 52658473091/distribuição 52658473102 verdes. F6c.3g/E4.2b: [perfil temporal texto/frames](backend/F6C_3G_BOUNDARY_PROFILE.md), duas cargas, cinco processos release por workload/OS, cancel/deadline/overlap, RSS amostrado e coleta validada com cinco testes Python locais. Rust/CI pendentes, sem números medidos declarados. Sem sintaxe, dependência, runtime de produção ou autoridade nova; release pré-alpha preservada. G3a/E3 ainda pendentes; fronteira codec limitada após evidência E4.2b.

**Histórico F6c.3f/E4.2a (29/12/2026):** F6c.3e/E4.1 integrada no [PR #31](https://github.com/GabrielJalmeida/Absoluta/pull/31), main `750b7c0`; CI 52656610389 e distribuição 52656610128 verdes Windows/Linux. ZIPs brutos baixados, hashes/contagens/resumos verificados: 5/5 processos por SO, 155/155 cancelamentos ativos por cenário e deadlines, 155/155 batches overlap, 5/5 fake não cooperativo, 10/10 quotas por SO. [Metadados e resultados](backend/evidence/E4_1_RESULTS.json). F6c.3f/E4.2a: [fronteiras texto/depth](backend/F6C_3F_BOUNDARY_CONTAINMENT.md), cinco novos testes determinísticos, CI pendente; sem sintaxe, dependência, runtime de produção ou autoridade nova. G3a/E3 ainda pendentes; próximo E4.2b lag texto/frames e fronteira codec. Release pré-alpha preservada.

**Histórico F6c.3e/E4.1 (29/12/2026):** F6c.3d/E5a.2 integrada no [PR #30](https://github.com/GabrielJalmeida/Absoluta/pull/30), main `1d0fa09`; CI 52638724283 e distribuição 52638724385 verdes Windows/Linux, dez novos testes. Pós-merge F6c.3c verde. F6c.3e/E4.1: [protocolo de contenção in-process](backend/F6C_3E_CONTAINMENT_PROFILE.md), harness Rust, coletor Python e job matricial para cinco processos independentes por OS, cancel/deadline, vizinho benigno, quotas, fake não cooperativo e RSS amostrado. 3 testes Python locais verdes; Rust/CI pendente; nenhum resultado de performance declarado. Sem alteração de linguagem, runtime, dependência ou efeito real. G3a/E3 ainda não homologados. Release pré-alpha preservada.

**Histórico F6c.3d/E5a.2 (29/12/2026):** F6c.3c/E5a.1 integrada no [PR #29](https://github.com/GabrielJalmeida/Absoluta/pull/29), main `71f1310`; CI 52636484130 e distribuição 52636484088 verdes Windows/Linux, dez novos testes. Pós-merge de F6c.3b verde. F6c.3d/E5a.2: [replay estrito fake](backend/F6C_3D_STRICT_FAKE_REPLAY.md) implementado para CI; fixture vinculada à raiz, sequência/tipo/bytes exatos, sem fallback, recibos preservados e status de divergência distinto de interrupção. Sem sintaxe, dependência, autoridade real, HTTP/DB ou journal durável; valores de limites experimentais. Próximo: evidências E4 de contenção/lag e E3 restrita após G3a. Release pré-alpha preservada.

**Histórico F6c.3c/E5a.1 (29/12/2026):** F6c.3b/E4 integrada no [PR #28](https://github.com/GabrielJalmeida/Absoluta/pull/28), main `f8c6abd`; CI 52633439478 e distribuição 52633439482 verdes em Windows/Linux, oito novos testes e adaptação de cancelamento. Pós-merge da F6c.3a verde. F6c.3c/E5a.1: [saída fake e recibos](backend/F6C_3C_FAKE_OUTPUT.md) implementados para validação; apenas stdout simulado por raiz, quota/controle/recibos redigidos, sem nova sintaxe, dependência, autoridade real, HTTP ou DB. G3a ainda pendente; E5a.2 replay estrito e E4 medidas de contenção/lag antes de E3. Release pré-alpha preservada.

**Histórico F6c.3b/E4 (29/12/2026):** F6c.3a/E4 integrada no [PR #27](https://github.com/GabrielJalmeida/Absoluta/pull/27), main `10bf19d5`; CI 52631039536 e distribuição 52631039517 verdes em Windows/Linux, seis novos testes. E2b pós-merge verde. F6c.3b/E4: [ledger lógico e relatório de uso](backend/F6C_3B_BUDGET_LEDGER.md) implementados para CI; sem novas sintaxes, grants, HTTP, DB ou dependências. Próximo após CI: E4 protocolo de medições de contenção/lag, E5a efeitos exclusivamente fake e E3 comparação de execução limitada. Release pré-alpha preservada.

**Histórico F6c.3a/E4 (29/12/2026):** F6c.2b/E2b integrada no [PR #26](https://github.com/GabrielJalmeida/Absoluta/pull/26), main `8a95c556`. CI 52628485933 e distribuição 52628485955 aprovadas (Windows/Linux, três novos testes; E2a pós-merge também verde). F6c.3a/E4: [controle cooperativo da invocação](backend/F6C_3A_INVOCATION_CONTROL.md), [B03](adr/backend/B03-invocation-control.md) recorte experimental; cancelamento/deadline monotônico, sem novo grant ou sintaxe, validação pendente. Próxima ação após gate: E4 ledger/medição de contenção e E5a host fake/receipts, com E3 comparação de executores somente após controle validado. Release pré-alpha preservada.

**Histórico F6c.2b/E2b (29/12/2026):** F6c.2/E2a integrada no [PR #25](https://github.com/GabrielJalmeida/Absoluta/pull/25), main `1bc1ace6`. CI 52603453186 e distribuição 52603453503 verdes em Windows/Linux (18 novos testes, zero falhas); pós-merge CI 52627900168 e distribuição 52627900105 iniciadas. E2b: [análise de efeitos por raiz](backend/F6C_2B_ROOT_EFFECTS.md), sem grants, com teste do host inerte preservado. Validação desta nova fatia pendente. Sem sintaxe, dependências, serviço de rede, DB ou dados reais; release pré-alpha intacta. Próximo após gate: E3/E4, plano experimental de controle e execução limitada conforme ADRs e critérios de aceite.

**Histórico F6c.2/E2a (29/12/2026):** F6c.1/E1a integrada no PR #24, main `d2bf810`; CI 52596839077 e distribuição 52596839142 verdes: Windows 1104/1168, Linux 1105/1169 em debug/release padrão/experimental, zero falhas, symlink Windows aprovado separadamente. Pós-merge CI 52598219687 e distribuição 52598219683 verdes. F6c.2/E2a: [PoC invocação escalar pura](backend/F6C_2_PURE_INVOCATION.md), [B02](adr/backend/B02-checked-invocation.md) restrito a PoC local; 18 testes novos, gate CI pendente na criação do PR. Sem sintaxe nova, efeitos externos, HTTP/DB ou dados reais. Autor autorizou continuidade, dados fictícios e merges técnicos condicionados ao CI integral. Próxima ação após CI: E2b análise por raiz. Release pré-alpha intacta.

**Histórico F6c.1 (29/12/2026):** F6c.0 / E0 integrada no PR #23, main `e4712bbe`, CI 52589211459 e distribuição 52589211411 verdes, CI pós-merge 52590307677 e distribuição 52590307637 verdes. Autor aprovou PoCs locais totalmente simuladas e dados exclusivamente fictícios, merges técnicos após CI verde, sem nova sintaxe sem consentimento e relatório por checkpoint. F6c.1/E1a: [contrato escalar verificado](backend/F6C_1_SCALAR_CONTRACT.md), [B01](adr/backend/B01-types-boundary.md) experimental, [B02](adr/backend/B02-checked-invocation.md) proposta para próxima etapa. Release pré-alpha preservada. Nenhum servidor/DB/efeito novo. CI desta etapa pendente no momento da criação do PR. Próxima tarefa após CI: F6c.2/E2a invocação escalar pura sem topo. Registros abaixo são históricos, não ordens para reverter a publicação.

**Histórico F6c.0 (29/12/2026):** F6c.0 / E0 iniciado por autorização do autor, após PR #22 integrado na main `a16acfc7` e CI pós-merge 52585592766 / distribuição 52585592805 aprovadas. Repositório público; release v0.1.0-pre-alpha.1 preservada. [Baseline e testes de caracterização](backend/F6C_0_BASELINE.md), [B01](adr/backend/B01-types-boundary.md) e [B02](adr/backend/B02-checked-invocation.md) são drafts de PoC; gate G0 depende de CI do PR e revisão. Dados fictícios confirmados. Próxima tarefa única após G0: E1a descriptor escalar interno, sem sintaxe nova. Nenhum servidor/DB/efeito novo. As informações abaixo são registros históricos, não comandos para reverter a publicação.

Data: 27/12/2026 (F4c.3a–3b concluídas, bcb9e69 e CI #3 verde; F4c.4 validada, commit 0fc984c e CI #4 verde; F4c.5 aprovada no benchmark; aceite S3 e CI #5 aprovados (3ffbf24)).\
Baseline: 4.0 | Spec: 0.1-draft | CLI/Core: 0.1.0.

**Checkpoint de publicação (28/12/2026):** F5 fechada via PR #12 em `637cbe4`, CI #55 verde. Autor aprovou MIT OR Apache-2.0. Preparação pré-alpha: README, manual HTML, metadados de licença, contribuição, revisão de segurança e workflow de candidatos privados. Ver [gate de publicação](PUBLICACAO.md); PR #13 integrado em `b6bfbbb`, CI #56 e quatro jobs de preview aprovados. [Benchmark hospedado atualizado](PUBLICACAO_RESULTADOS.md) com relatório bruto preservado. Autor aceitou preservar o e-mail de autoria; revisão final de privacidade/licenças e distribuição, teste local e autorização de abertura ainda pendentes. Nenhuma implementação F6 ou mudança de visibilidade nesta etapa.

**Checkpoint anterior (28/12/2026):** F5.5 multiprovedor integrado à main (local/Ollama, Gemini, OpenAI e custom OpenAI-compatible); seleção e autorização separadas, política `[ai]` com `providers`, sem sintaxe nova no script. F5.6 gate CI #41 verde Windows/Linux, audit 112 dependências, PR #9 integrado em `434c033`: Windows 1075/1139 testes ativos padrão/experimental, Linux 1076/1140, zero falhas; symlink Windows aprovado explicitamente, 29 testes Python e smoke sintético ambos aprovados. [Evidência e limites](F5_6_VALIDACAO.md). F5.7: baseline Windows/Linux CI #46 e comparação de desempenho CI #51 concluídos; candidato de frame descartado, preparo OpenAI isolado 39,53% Windows / 46,86% Linux, sem alteração de sintaxe ou ganho de inferência demonstrado. [Registro de fechamento condicionado à CI integral](F5_ACEITE.md). Próximo marco: preparar publicação/guia; F6/backend permanece planejado, repositório privado até autorização.

**Histórico anterior:** [F5.4 — parecer de avaliação](F5_4_ACEITE.md): PoC local Ollama/Qwen aprovada no E07 Windows (DEV 24/24; TEST 112/120 corretos, macro-F1 0,95692, contrato válido 100%, zero falhas técnicas). PoC Gemini real smoke 4/4, repetição interrompida timeout; gate de qualidade remoto não avaliado, 29 testes offline Windows aprovados. Autor decidiu integração aberta a modelos e provedores selecionáveis. [F5.5 — arquitetura multiprovedor](F5_5_MULTIPROVEDOR.md) planejada, sem código real integrado ao Rust; F5.3 [replay e simulação E07](F5_3_REPLAY_E07.md) validada no Windows, matriz 1043/1099 ativos padrão/experimental, zero falhas (debug/release), 1 ignorado por configuração; Clippy, build, smoke e avaliador aprovados; F5.2 [engine offline com fixture](F5_2_ENGINE_FAKE.md) aprovada no Windows nos alvos direcionados (17/17 padrão e experimental, spy 1/1, tipos 11/11, depth_cli 3/3, check e ambos Clippy); F5.1 [ai.classify estático](F5_1_CLASSIFY_TIPOS.md) 11/11 padrão e experimental, depth_cli 3/3 e Clippy ambos aprovados no Windows; sem execução de IA real por script.  F4d.4f.3 aprovada localmente no Windows (994 padrão / 1050 experimental), CI cumulativa ainda pendente. F4d.5a baseline aprovado (189 amostras, 27 aquecimentos, 27 RSS, 4 probes, 9/9 testes Python); inventário de 75 dependências recebido. [Parecer](F4d_5_PARECER.md). F4d.6a profiling aprovado no Windows (106 ativos e profiling manual aprovado); F4d.6b redução de alocações aprovada localmente no Windows (110 ativos em debug/release, redução de 30,05% no decode tipado de 10 mil linhas); F4d.6c decoder aprovado localmente (113 ativos em ambos os perfis, decode 53,05 ms a 10 mil linhas, inspect ligeiramente mais lento); F4d.6d guard XML aprovado localmente no Windows (116 ativos, decode 48,15 ms, Core 49,03 ms a 10 mil linhas); F4d.6e comparação pareada e matriz cumulativa aprovadas localmente (994/1050, 116 PoC, zero falhas, 294 amostras; meta competitiva não atingida); F4d.6f perfil CLI aprovado localmente (42 amostras); F4d.6g caminhos XML aprovada localmente (120 ativos PoC, -6,15% Core puro a 10 mil linhas); F4d.6h handles emprestados funcionalmente aprovada, ganho misto (não consolidada); F4d.6i atributos XML aprovada no recorte puro Windows (124 ativos PoC em ambos os perfis; redução pareada de 24,06% a 10 mil linhas). Autor decidiu adiar otimizações refinadas para aperfeiçoamento após a meta do produto. [Gate final F4d](F4d_ACEITE.md) aprovado no Windows; commit e3a6021 publicado; CI cumulativa pendente de confirmação; [revisão inicial F5](F5_0_REVISAO_IA.md) aprovada em direção pelo autor.

**Fase: E05.8 e CI #1 verificadas no recorte observado; E05 encerrada no recorte experimental; F4c.1 PoC validada no Windows; F4c.2a validada no Windows; F4c.2b validada em debug/release padrão e experimental no Windows após correção iterativa de pilha; commit e CI aprovados (74c5345); F4c.3a validada localmente: 829/855 ativos padrão/experimental em debug/release; F4c.3b validada: 847/873 ativos padrão/experimental em debug/release; bcb9e69 e CI #3 verde; F4c.4 validada no Windows: 851/888 ativos padrão/experimental, zero falhas; commit 0fc984c e CI #4 verde; F4c.5 aprovada no benchmark Windows: 126/126 amostras, 36 aquecimentos, 18 medições de memória, 16/16 probes Absoluta, 12/12 testes Python; aceite pessoal S3 e CI #5 aprovados (3ffbf24).** F4b.2: 523/523 release offline, commit/push 6cdf580. F4b.3: 549/549 debug e exemplos manuais comprovados. F4b.4a: 560 ativos debug/release offline aprovados (428 Core + 132 CLI), 1 symlink ignorado por padrão e aprovado separadamente em debug, fmt/check/Clippy/build release aprovados no Windows. F4b.4b: 572 ativos debug (432 Core + 140 CLI), symlink aprovado separadamente, fmt/check/Clippy aprovados no Windows; dois bloqueios de mutação pelo SO (erro 32); aprovação Windows confirmada pelo autor. F4b.4c: 584 ativos previstos (440 Core + 144 CLI), 1 ignorado no Windows; modelo puro Core e I/O exclusivo de testes. Aprovação de toda F4b.4 no Windows confirmada expressamente pelo autor em 26/12/2026; logs detalhados de F4b.4c indisponíveis. F4b.4d: 590 ativos release offline Windows (440 Core + 150 CLI), 1 symlink ignorado, Core 440 debug no trecho recebido, alvo 29 ativos debug, Clippy e build release aprovados. F4b.5a: 600 ativos release offline Windows (440 Core + 160 CLI), 1 ignorado, Core 440 e alvo 39 debug no trecho, Clippy/build release aprovados. F4b.5b: 613 ativos release offline Windows (448 Core + 165 CLI), 1 ignorado; Core 448 e alvo 44 debug no trecho anterior; build release aprovado antes da correção. Fmt/check/Clippy e release offline aprovados após correção de chunks_exact_to_as_chunks. F4b.6a: 630 ativos release offline Windows, 1 ignorado, Clippy/check JSON aprovados. F4b.6b: 650 ativos release offline Windows, 1 ignorado, Clippy/build release aprovados após correção. F4b.6c: 664 ativos release offline Windows aprovados, Core debug 493 no trecho, 1 symlink ignorado, Clippy/build release e checks dos exemplos aprovados. F4b.6d: 679 ativos release offline Windows, 1 ignorado, Core debug 508 no trecho, Clippy/build release aprovados. F4b.6e: 694 ativos release offline Windows aprovados, 1 symlink ignorado, Clippy/build e exemplos simulate aprovados. E05.1 verificada: 705 ativos release offline Windows, 1 ignorado, Clippy/build aprovados; E05.2 verificada: 719 ativos release offline Windows, 1 ignorado, Clippy/build aprovados; E05.3 verificada: 732 ativos release offline Windows, 1 ignorado, build release aprovado; fmt/check/debug integral e Clippy não aparecem no log. E05.4 verificada: 746 ativos release offline Windows, 1 ignorado, build aprovado; fmt/check/debug integral e Clippy não aparecem no log. E05.5 validada no recorte local observado: 749 ativos padrão previstos (683 nos resumos visíveis do log truncado), 3/3 adapter_api com feature, builds release e check com feature aprovados antes da correção de lint; Clippy padrão/com feature aprovado após a correção, testes release observados aprovados. E05.6 validada no recorte local observado: bootstrap/status na CLI experimental, 750 ativos padrão previstos (683 nos resumos visíveis do log truncado), 10/10 adapter_api com feature; check/Clippy/build com feature e build padrão aprovados. E05.7: grants -r/-w e policy restritiva, apenas build não padrão; 751 ativos padrão e 770 com feature em release offline; teste de symlink separado aprovado; 20/20 no alvo adapter_api; três execuções manuais independentes completas. Check/Clippy/build experimentais e build padrão aprovados.

Branch: main (último estado confirmado). Último commit local/remoto comprovado: `c140d6d` — feat: implement typed JSON and experimental CSV/JSON conversion. Remoto: `origin/main` (GabrielJalmeida/Absoluta). Clone Linux limpo no log (main...origin/main). E05.8 aplicada, validada em release Windows e versionada com CI; working tree Windows limpo no checkpoint E05.8; F4c.1–F4c.2b aplicadas e validadas localmente depois, ambas as lockfiles atualizadas; versionadas no commit 74c5345, working tree limpo segundo log do autor; CI Windows/Linux aprovada. F4c.3a–3b aprovadas localmente no Windows, commit/push bcb9e69 e working tree limpo no log; CI #3 Success em 5m44s conforme captura do autor. F4c.4 aplicada e aprovada na matriz Windows, commit/push 0fc984c, working tree limpo no log, Cargo.lock inalterado; CI #4 verde em 6m21s na captura do autor. F4c.5 aprovada na matriz completa Windows sobre 0fc984c; harness independente, sem mudanças no Rust; commit/push 3ffbf24 e CI #5 aprovada em 5m21s; aceite manual S3 aprovado no recorte experimental. F4d.1 iniciada com as decisões aprovadas pelo autor; PoC JSON isolada aprovada (19/19 debug e release offline, Clippy e fmt no Windows); F4d.2 aprovada localmente no Windows (888 padrão / 925 experimental, debug/release, zero falhas, um ignorado por configuração, exit 0); F4d.3 aprovada localmente no Windows (907 padrão / 950 experimental, debug/release, zero falhas, um ignorado por configuração, exit 0 em duas rodadas; 89 testes direcionados distintos, check/Clippy/build release experimental, smoke e simulação aprovados). Commit/push c140d6d, working tree limpo e CI #6 Success (6m29s) confirmados pelo autor; lockfiles isoladas CSV/JSON validadas em release offline (1/1 e 19/19). Repositório deve permanecer privado conforme decisão do autor.

## Histórico

Em 26/12/2026, Gabriel confirmou expressamente a aprovação de toda a F4b.4 no Windows, inclusive os checkpoints cujos logs não conseguiu compartilhar. Isso encerra a validação local informada, não a homologação E05 nem a validação Linux.

| Marco | Evidência |
|---|---|
| F0 | be15af1 — workspace Rust, toolchain fixada, Git |
| F1 | 3e1ce66, 736427d, bac1949 — CLI, leitura, SourceFile/Span/diagnósticos, integração |
| F2 | 154b099, b606b43 — lexer, AST, parser, lowering; 98 testes debug/release |
| F3 | f7aa605, 6534bf7, 408f234, c890355, 304cc5f — resolução, checker, interpretador, saída local, JSON v1, executável absoluta, ícone e editor local; 174 testes debug/release offline |
| F4a — controle | Layout, if/else if/else e operadores lógicos; variáveis com tipo fixo e escopos |
| F4a — listas | Listas homogêneas, prefixos, show, len, for, interpolação, índices; 313 testes debug no checkpoint de indexação |
| F4a — funções | Formas simples e avançada, inferência e execução; 384 testes debug |
| F4a — float | 410 testes debug; exemplo executado |
| F4a — ask | 444 testes debug/release; exemplo interativo executado e instalação release comprovada; commit 90336cc |
| F4a — RF06 | 454 testes debug/release, build release offline, fmt, check e Clippy aprovados; commit/push 09365ec |
| F4b.1a — análise de efeitos | 470 testes debug, JSON manual, fmt, check e Clippy aprovados; incorporada no release F4b.1b |
| F4b.1b — autorização de console | 485 testes release offline (400 Core, 85 CLI), 400 Core em debug, Clippy e build release offline aprovados; commit/push a801ef0 |
| F4b.2a — política TOML | 508/508 debug (401 Core + 107 CLI), fmt, check, Clippy e autorização manual verificados; revisão cumulativa release em F4b.2b |
| F4b.2b — escopo lexical | 523/523 release offline (416 Core + 107 CLI), 416 Core debug no trecho recebido, Clippy e build release offline aprovados; sem I/O de script; commit/push 6cdf580 |
| F4b.3 — dry-run | 549/549 debug (428 Core + 121 CLI), fmt/check/Clippy e dois testes manuais aprovados; release cumulativo F4b.4a aprovado; commit pendente |
| F4b.4a — POC de leitura | 560 ativos debug/release offline Windows, 1 symlink aprovado em debug separado; Linux pendente |
| F4b.4b — identidade | 572 ativos debug Windows, symlink separado aprovado, fmt/check/Clippy; aprovação Windows confirmada pelo autor; Linux pendente |
| F4b.4c — orçamento | 584 ativos previstos, 1 ignorado no Windows; aprovação Windows confirmada pelo autor; logs detalhados indisponíveis; Linux pendente |
| F4b.4d — trabalho do FS | 590 ativos release offline Windows, 1 ignorado, alvo 29 debug, Clippy e build release aprovados |
| F4b.5a — escrita nova | 600 ativos release offline Windows, 1 ignorado; Clippy/build release aprovados; Linux pendente |
| F4b.5b — journal | 613 ativos release offline Windows, 1 ignorado; fmt/check/Clippy aprovados após correção; Linux pendente |
| F4b.6a — read/save estático | 630 ativos release offline Windows, 1 ignorado; Clippy/check JSON aprovados; sem I/O |
| F4b.6b — read/save simulado | 650 ativos release offline, 1 ignorado, Clippy/build release aprovados após correção |
| F4b.6c — read binding e caminhos por variável | 664 ativos release offline, 1 ignorado; Clippy/build e check exemplos aprovados |
| F4b.6d — dry-run de arquivos em memória | 679 ativos release offline Windows, 1 ignorado, Clippy/build release aprovados |
| F4b.6e — simulate/--with | 694 ativos release offline Windows; CLI sem efeitos reais de arquivo |
| E05.1 — port experimental | 705 ativos release offline Windows, 1 ignorado, Clippy/build aprovados |
| E05.2 — recuperação de run | 719 ativos release offline Windows; Clippy/build aprovados, 1 ignorado |
| E05.3 — vínculo de fonte e journal | 732 ativos release offline Windows, 1 ignorado, build aprovado |
| E05.4 — reconciliação e retenção | 746 ativos release offline Windows, 1 ignorado, build aprovado |
| E05.5 — adapter Rust experimental | 683 ativos nos resumos visíveis (749 previstos); 3/3 API com feature; Clippy aprovado nos dois modos |
| E05.6 — bootstrap e status | 683 ativos nos resumos visíveis (750 previstos); 10/10 com feature; Clippy/check/build experimentais aprovados |
| E05.7 — execução controlada experimental | Windows/NTFS e Linux/ext4: 751 padrão/770 feature debug/release offline, quatro demonstrações sintéticas aprovadas, d667788; gate E05 pendente |
| E05.8 — arquivamento | Windows release: 757 padrão/783 experimental, 27/27 adapter_api; fmt/check/Clippy aprovados; CI #1 verde; promoção pendente |
| Infraestrutura CI | Workflow Windows/Linux automático aprovado em 6763265 e 74c5345; macOS opcional não homologado |
| F4c.1–F4c.2b | 811/837 ativos em debug/release padrão/experimental, 0 falhas, 1 ignorado por configuração; commit 74c5345 e CI verdes |
| F4c.3a — runtime puro | 829/855 ativos padrão/experimental debug/release, zero falhas, 1 ignorado por configuração; 18/18 runtime, 17/17 codec, 3/3 depth, fmt/check/Clippy aprovados |
| F4c.3b — CSV simulado | 847/873 ativos padrão/experimental debug e release, zero falhas, 1 ignorado por configuração; 14/15 Core isolado, 3/3 CLI e 3/3 depth, fmt/check/Clippy aprovados; demonstração virtual aprovada, bcb9e69 e CI #3 verde |
| F4c.4 — CSV real experimental | 851/888 ativos padrão/experimental em debug/release Windows, zero falhas, 1 ignorado; adapter_api 38/38, smoke real, inventário e cargo audit exit 0; commit/push 0fc984c e CI #4 verde (6m21s); sem liberação padrão |

## Implementado e verificado

- Core/CLI em Rust Edition 2024, resolver Cargo 3, Rust/Cargo 1.100.1 fixados.
- Pipeline: SourceFile/Span → Lexer/Tokens → Parser/AST → Lowering → Resolver → Inferência/Checker → CheckedProgram → análise de requisitos → Interpretador → host autorizado → RuntimeHost.
- CLI: absoluta FILE.abs, run, check (sem execução), tokens, ast, lowered, source, help/version; JSON v1 para run/check; exits 0/1/2/3/5 e mapeamento de ABS-CAP-001 ao exit 4 verificado por teste unitário. 6 associado a ABS-DRY-001 na F4b.3 verificada em debug (incomplete); cancelamento e demais incertezas de adapters permanecem futuros.
- UTF-8, CRLF/BOM, limites de fonte 1 MiB e tokens 200.000, diagnósticos com posição, sem AST parcial executável.
- Blocos por quatro espaços e dois-pontos, indent/dedent, if/else if/else, for; Bool estrito, and/or com curto-circuito e not; escopo de bloco e locais frescos em iteração.
- Escalares: int (i64 checked), float (f64 finito), text (UTF-8), bool; Unit interno. Inferência local com tipo fixado na primeira atribuição. = cria/atualiza, sem var/set e coerções implícitas.
- Listas homogêneas de escalares: literal com inferência, `int numeros = []` ou outro prefixo contextual para vazia; show, len, for, igualdade estrutural, índice zero-based e atualização sem redimensionamento, cópia por valor/snapshot.
- Interpolação direta de variável escalar `"Olá, {nome}!"`; {{ e }} literais; sem expressão arbitrária entre chaves.
- Funções nomeadas no topo: simples `fn multiplicar(a, b):` + return, avançada `fn multiplicar(int a, int b) -> int:` + expressão final sem return. Inferência monomórfica por restrições, erros de ambiguidade, frames separados, sem captura/recursão, checagem de todos os caminhos.
- Entrada `ask nome`, `ask nome = "Nome? "`, `ask int idade = "Idade? "`, também float/text/bool. Novo nome sem anotação é Text, slot existente conserva tipo escalar. Mensagem Text, stdout sem LF extra e flush, stdin pelo RuntimeHost; EOF, entrada inválida e limites diagnosticados. check não executa, não lê stdin e não emite prompts.
- Limites de passos, texto, saída, listas, chamadas e descida combinada; entrada 64 KiB/linha e 1 MiB cumulativo. Quadros detalhados nos documentos F4a.
- RF06: catálogo central BuiltinSpec para show/len; assinatura compartilhada por inferência, checker e validação defensiva do interpretador. show tem efeito ConsoleWrite; len não tem efeito de host direto. ask_effects registra ConsoleRead e ConsoleWrite quando há prompt. Entrada simulada com dois argumentos existe somente em testes; ausente na compilação de produção.

- F4b.1a: requirements em check JSON v1, análise conservadora de console.read/write, atravessa funções alcançáveis e inclui ramos potenciais sem executar. F4b.1b usa CapabilitySet explícito, preflight e autorização antes de cada acesso ao host. Ver [efeitos](F4b1_EFEITOS.md) e [autorização](F4b1_AUTORIZACAO.md).

## Qualidade — último checkpoint F4b.2b

| Suíte | Release offline | Falhas |
|---|---:|---:|
| CLI unitários | 20 | 0 |
| ask_cli | 4 | 0 |
| catalog_cli | 1 | 0 |
| cli | 12 | 0 |
| float_cli | 3 | 0 |
| functions_syntax_cli | 10 | 0 |
| indexing_cli | 3 | 0 |
| interpolation_cli | 1 | 0 |
| json_cli | 22 | 0 |
| lists_cli | 3 | 0 |
| policy_cli | 13 | 0 |
| runtime_cli | 9 | 0 |
| syntax_cli | 6 | 0 |
| Core | 416 | 0 |
| **Total** | **523** | **0** |

Evidência de 26/12/2026: cargo test --workspace --release --locked --offline
523/523; cargo build --workspace --release --locked --offline aprovado;
cargo clippy --workspace --all-targets --locked -- -D warnings aprovado.
O log debug recebido inicia no meio da suíte do Core e confirma 416/416;
não contém a saída CLI inicial. F4b.2a anterior: 508/508 debug completos.
Fmt --check e check --locked finais, diff --cached --check, commit e push
confirmados no log complementar do checkpoint 6cdf580. Nenhum resultado Linux/CI ou
auditoria independente é inferido deste gate.

## Qualidade — checkpoint release anterior (F4b.1)

| Suíte | Debug (CLI F4b.1a; Core F4b.1b) | Release offline F4b.1b | Falhas |
|---|---:|---:|---:|
| CLI unitários | 11 | 11 | 0 |
| ask_cli | 4 | 4 | 0 |
| cli | 12 | 12 | 0 |
| float_cli | 3 | 3 | 0 |
| functions_syntax_cli | 10 | 10 | 0 |
| indexing_cli | 3 | 3 | 0 |
| interpolation_cli | 1 | 1 | 0 |
| json_cli | 22 | 22 | 0 |
| lists_cli | 3 | 3 | 0 |
| runtime_cli | 9 | 9 | 0 |
| syntax_cli | 6 | 6 | 0 |
| catalog_cli | 1 | 1 | 0 |
| Core | 400 | 400 | 0 |
| **Total** | **Log final parcial** | **485** | **0** |

Release offline: contagem integral confirmada na revisão final F4b.1b. Debug: o trecho final recebido confirma 400/400 testes do Core; a parte inicial da saída CLI não estava incluída. Os 85 CLI em debug correspondem à contagem já observada na revisão F4b.1a; não se afirma que o log final mostra integralmente 485/485 debug. Todos os 85 testes de CLI foram comprovados na revisão final em release.

- cargo fmt --all e cargo fmt --all -- --check: aprovados.
- cargo check --workspace --locked: aprovado.
- cargo test --workspace --locked: 400/400 Core na revisão corrigida F4b.1b; 470/470 integral em F4b.1a.
- cargo test --workspace --release --locked --offline: 485/485 F4b.1b.
- cargo build --workspace --release --locked --offline: aprovado.
- git diff --cached --check: aprovado no commit F4b.1 (a801ef0); repetir no próximo checkpoint. Avisos LF/CRLF foram observados em checkpoints anteriores.
- cargo clippy --workspace --all-targets --locked -- -D warnings: aprovado.
- Checkpoint pré-RF06: cargo install --path crates/absoluta-cli --locked --force: aprovado, build otimizado e substituição de absoluta.exe; aviso de override do rustup, não erro de compilação.
- absoluta examples/core/ask.abs: execução interativa real comprovada.
- Release integral pré-RF06: 444/444 conforme registro complementar do autor. Revisão RF06: 454/454 debug e release offline. Debug offline, Linux/CI, fuzz dedicado, auditoria e benchmark ainda não comprovados para RF06. Gate release F3 histórico: 174/174 offline.
- A suíte não prova ausência de bugs.

## F4b.2a — Verificada em debug

- TOML escolhido para policy, --policy/-p explicitamente selecionado. A política restringe console e os nove limites de RuntimeLimits; campos desconhecidos, duplicatas e valores inválidos são rejeitados.
- --read/-r e --write/-w aprovados como nomes de grants futuros; ainda rejeitados na CLI enquanto não houver adapters seguros.
- Check com política valida requisitos sem executar. ABS-CAP-004/exit 4 para política inválida. Ver [F4b2_POLICY.md](F4b2_POLICY.md).
- Cargo.lock atualizado pelo Cargo; check/test --locked e Clippy aprovados.
- 508/508 testes debug: 401 Core, 107 CLI. Execução do first_program com console.write concedido aprovada; ask negado com ABS-CAP-001 antes de prompt. A revisão cumulativa F4b.2b foi aprovada em release offline.

## F4b.2b — Verificada

- `file_scope.rs`: caminhos relativos portáveis e limitados, grants Read e WriteNew independentes, interseção lexical com teto opcional.
- Alvo conhecido é avaliado pelo escopo; alvo dinâmico só pode ser adiado quando existe sobreposição de grant e teto; precisa de validação concreta posterior.
- Modelo puro, sem operação no SO, integração de CLI/policy ou declaração de novo builtin. Flags de filesystem continuam rejeitadas.
- 15 testes novos aprovados em release como parte dos 523. Ver [F4b2_ESCOPO_ARQUIVOS.md](F4b2_ESCOPO_ARQUIVOS.md).

## F4b.3 — Verificada em debug

- CLI `absoluta FILE.abs --dry-run` ou `absoluta run FILE.abs --dry-run`; aceita --format e --policy/-p, rejeita check com dry-run e duplicatas.
- Core `dry_run_program` recebe programa checado, fixtures in-memory, limites e capacidades. Nenhum adapter real é recebido ou acionado. A CLI não recebe fixtures nem lê stdin em dry-run.
- Requisitos potenciais continuam conservadores; somente o caminho simulado produz transcript. Falta de fixture ao alcançar ask = incomplete, ABS-DRY-001/exit 6; não inventa valor nem EOF.
- Complete/failed/incomplete no relatório; saída show/prompts simulada rotulada, sem mistura com stdout bruto de run; formato JSON v1 em objeto único, diagnósticos inclusos. Política e budgets são respeitados, mesmo em simulação.
- 12 testes Core e 14 testes CLI adicionais; 549/549 debug aprovados, fmt/check/Clippy limpos. first_program: complete, 5 escritas simuladas; ask: incomplete, somente prompt simulado, ABS-DRY-001 em 1:5, sem entrada real. Release cumulativo com F4b.4a aprovado; commit pendente. Ver [F4b3_DRY_RUN.md](F4b3_DRY_RUN.md).

## F4b.4a — POC de leitura (verificada no Windows)

- Experimento isolado em `crates/absoluta-cli/tests/file_read_poc.rs`, não integrado ao CLI/Core/runtime. cap-std, cap-fs-ext e winapi-util são dependências de desenvolvimento; aquisição e compilação confirmadas pelo Cargo; lockfile local deve ser preservado.
- Escopo lexical seguido por abertura relativa a handles, componente único e sem seguir symlink; metadata do handle, tipo/volume/nlink e limites de bytes reais. Teste somente em fixtures controladas.
- 11 casos ativos aprovados no Windows (10 comuns e junction), symlinks Windows ignorado no padrão e aprovado separadamente em debug. Total cumulativo: 560 ativos em debug e release offline; build release, fmt/check e Clippy aprovados. Linux pendente.
- Não constitui adapter de produção, contenção sob mutação concorrente nem sandbox. Flags filesystem continuam rejeitadas. Ver [F4b4_LEITURA_POC.md](F4b4_LEITURA_POC.md).

## F4b.4b — Identidade (verificada em debug no Windows)

- Core: raízes efetivas da interseção lexical para operação solicitada, ordenadas e sem duplicatas, sem I/O.
- Sessão de fixture mantém handles das raízes e ancestrais, seleciona raiz mais específica sem fallback, revalida cadeia e folha antes da leitura e retorno. Não garante contenção atômica.
- 4 novos testes Core e 8 CLI; 572 ativos debug aprovados. Testes de symlinks/junction ampliados para a sessão fixada, aprovados (symlink separadamente). Mutações controladas distinguem alteração observada de operação impedida pelo SO; log registrou dois bloqueios erro 32. Fmt/check/Clippy aprovados; aprovação Windows confirmada pelo autor; Linux pendente; ver [F4b4_IDENTIDADE.md](F4b4_IDENTIDADE.md).
- Não habilita read/save nem flags filesystem. Nenhuma nova dependência; lockfile local de F4b.4a preservado.

## F4b.4c — Contabilidade cumulativa (aprovada pelo autor no Windows)

- Core file_budget.rs: limites puros por payload, bytes reportados por Read e tentativas; interseção por mínimos e tetos candidatos. Reserva headroom de 1 byte para EOF sem ultrapassar total; contabiliza sonda, não reembolsa falhas.
- Sessão de teste retém orçamento; 8 testes Core e 4 CLI novos; 584 ativos previstos. Dois testes existentes de mutação também verificam contabilidade. Autor confirmou aprovação em 26/12/2026; log detalhado não disponível.
- Nenhuma integração de produção, nova dependência ou formato de política. Ver [F4b4_LIMITES_LEITURA.md](F4b4_LIMITES_LEITURA.md).

## F4b.4d — Trabalho de metadata e retenção de raízes (verificada em release Windows)

- Orçamento exclusivo da sessão do POC: teto experimental de 2.000.000 operações/avanços explícitos de metadata e 256 componentes de cadeias de raízes fixadas; sem reset entre tentativas; contabiliza setup, falhas e verificações posteriores. Não é contagem de syscalls/descritores globais nem timeout.
- Limite anterior de 4.096 avanços por busca preservado. Alvo negado antes de lookup; falhas não reembolsam trabalho/bytes e esgotamento antes do retorno rejeita payload.
- Seis testes adicionais somente CLI/file_read_poc: 590 ativos aprovados em release Windows, 29 ativos no alvo debug Windows e um symlink ignorado; Clippy/build release aprovados. Core 440/440 no trecho debug recebido. Dois bloqueios de mutação erro 32 no log intercalado. Symlink separado desta revisão e Linux pendentes. Ver [F4b4_TRABALHO_FS.md](F4b4_TRABALHO_FS.md).
- Nenhuma alteração de código de produção, dependências, lockfile, flags ou sintaxe. F4b.4a original continua como POC de referência. Não é sandbox, read/save continuam bloqueados.

## F4b.5a — Escrita nova (verificada em release Windows)

- Alvo file_read_poc, módulo tests/support/file_write_noclobber.rs; reusa fixação de raízes por operação explícita, sem conceder Read a WriteNew ou vice-versa.
- Estágio interno exclusivo via create_new, gravação e sync_all, publicação por hard_link sem clobber, checagem de identidade e cleanup exclusivamente do estágio; Unknown bloqueia a sessão. Orçamento experimental de payload, tentativas, metadata e cleanup. Não é transação durável, sandbox ou autorização de produção.
- Dez testes novos: 600 ativos release offline aprovados (440 Core, 160 CLI); alvo 39 ativos + 1 symlink ignorado em debug Windows. Core 440 debug no trecho recebido; Clippy/build release aprovados; fmt/check e debug integral não aparecem no trecho. Symlink separado e Linux pendentes. Ver [F4b5_ESCRITA_POC.md](F4b5_ESCRITA_POC.md).
- Nenhuma alteração na linguagem, Cargo.lock ou dependências. Flags/read/save seguem bloqueados.

## F4b.5b — Journal experimental (verificada em release Windows)

- Modelo puro file_journal.rs: 128 operações, IDs sequenciais locais, Begin/Finish, estados de falha conhecida, negação, confirmação e Unknown; recuperação estrutural limitada e bloqueio de efeito pendente/incerto.
- POC de escrita registra início antes do I/O do alvo e resultado após a operação, sincronizando o arquivo de journal em fixture confiável fora da raiz do projeto. Falha de registro bloqueia a sessão; falha após publicação não remove o destino.
- Sem caminhos/conteúdo no journal; sem promessa de persistência após crash, autenticação, proteção de reinício ou reconciliação real. Read representável, não integrado à leitura do POC. Sem nova dependência, flag, builtin ou sintaxe.
- 13 novos testes: 613 ativos release offline aprovados (448 Core + 165 CLI), 1 symlink ignorado; Core 448 e alvo 44 ativos debug no trecho. Build release aprovado antes da correção. A substituição por as_chunks foi validada com fmt/check/Clippy e test release offline (613 ativos), sem falhas. Ver [F4b5_JOURNAL.md](F4b5_JOURNAL.md), incluindo proposta de recorte E05; sintaxe principal posteriormente aprovada.

## F4b.6a — Superfície e efeitos estáticos de arquivos (verificada em release)

- Gabriel aprovou a opção A em 26/12/2026: `conteudo = read "entrada/arquivo.txt"` e `save conteudo to: "saida/arquivo.txt"`.
- A regra genérica de sufixo nomeado conserva label/span na AST e lowering; resolver valida opções de catálogo e normaliza para Call. to não é palavra reservada; chamadas regulares equivalentes mantidas como alternativa.
- read(Text) → Text e save(Text, Text) → Unit; efeitos fs.read e fs.write.new independentes. check JSON resume alvos conservadoramente como dinâmicos/não resolvidos, sem caminho ou payload no relatório de requisitos. Run/dry-run negam preflight antes de efeitos; não existe grant de arquivos na API ou flags.
- 12 testes de integração Core e 5 CLI novos: 630 ativos release offline Windows, 1 symlink ignorado; Clippy e check JSON manual aprovados. Core debug 460 no trecho, sem log CLI debug completo, fmt/check/build release finais. [F4b6a_SUPERFICIE.md](F4b6a_SUPERFICIE.md).

## Decisões de linguagem aprovadas

Ver [F4a_DECISOES.md](F4a_DECISOES.md) para registro consolidado e os documentos [listas](F4a_LISTAS.md), [funções](F4a_FUNCOES.md), [float](F4a_FLOAT.md) e [ask](F4a_ASK.md). Mantém-se a simplificação sem abdicar de tipagem e validação. Funções internas por padrão e pub explícito serão implementados apenas na fase de módulos. Convenções futuras de tuplas, dicionários, listas heterogêneas, conversões, Decimal e visibilidade ainda não concretizadas. Diretriz permanente aprovada pelo autor em 26/12/2026: aprender com acertos e falhas de linguagens, bibliotecas e frameworks; pesquisa, comparação, benchmarks, protótipos, ADR e testes antes dos respectivos domínios de dados (antes de F4c), IA (antes de F5), consumo HTTP/API, construção de APIs/servidores e visualização. Ver [REVISAO_ESTRATEGICA.md](REVISAO_ESTRATEGICA.md) e [REVISAO_ESTRATEGICA_DADOS.md](REVISAO_ESTRATEGICA_DADOS.md). ERP web como caso futuro de validação; servidor/API de construção é distinto de F6b HTTP de consumo. Decisão do autor em 26/12/2026: backend de propósito geral no caminho principal F6c–h (servidor, APIs, persistência, segurança, operação e aplicação completa). Ver [ROADMAP_BACKEND.md](ROADMAP_BACKEND.md). A abertura pública após F5 continua condicionada aos gates; recorte de backend estável 1.0 a homologar. Nenhuma engine, framework, novo recurso ou sintaxe aprovados por esta diretriz.

## F4b.6b — Execução simulada (verificada em release)

- Simulador privado cfg(test), percurso real do interpretador, preflight por chamada potencial, grant/ceiling por operação e revalidação lexical no gateway. Caminhos exclusivamente literais; dados de ask/read autorizados como payload, não como caminho.
- Snapshot em memória, leitura Text UTF-8, escrita nova sem clobber, quotas, journal puro e ABS-RUN-008 candidato. Nenhuma API pública aceita simulador de arquivos; CLI/dry-run e flags continuam bloqueados.
- 20 novos testes unitários, 650 ativos release offline Windows (468 unitários Core + 12 integração Core + 170 CLI), 1 ignorado; Clippy/build release aprovados após correção da inicialização de Analysis no teste. Trecho debug confirma 480 Core. Ver [F4b6b_SIMULACAO.md](F4b6b_SIMULACAO.md).


## F4b.6c — Read binding e caminhos em variáveis (verificada em release)

- Autor aprovou nova forma principal read dados from: caminho. Cria ou atualiza a variável Text, sem show/releitura implícitos. AST Read desce para binding com builtin read; expressões existentes seguem compatibilidade técnica. save dados to: caminho preservado.
- Simulação privada admite variáveis com atribuições exclusivamente literais, até 16 valores distintos por slot, todos preflightados por operação/frame e revalidados contra prova de site e scope no gateway. Ask, read, parâmetros, iteração e expressões calculadas não são origem autorizável inicial.
- 14 novos testes; 664 ativos release offline Windows (476 Core unitários + 17 Core integração + 171 CLI), 1 ignorado. Core debug 493 no trecho, Clippy/build release e checks dos exemplos aprovados. [F4b6c_READ_BINDING.md](F4b6c_READ_BINDING.md).


## F4b.6d — Dry-run de arquivos em memória (verificada em release)

- API Rust dry_run_program_with_files, snapshot por chamada, fixtures explícitas Directory/File/Absent, distinção de desconhecido (incomplete) e ausência comprovada (failed). Nenhum host externo, carregador de fixtures do SO ou adapter real.
- Preflight de todos os alvos potenciais, grants/ceiling por operação e revalidação preservados; journal virtual sem paths/payloads, quotas e no-clobber. Ausência de fixture não concede autorização.
- CLI, run comum e dry-run de console continuam negando read/save; flags de arquivo ainda bloqueadas. 15 testes novos de integração Core sem cfg(test); 679 ativos release offline Windows (476 Core unitários + 32 integração Core + 171 CLI), 1 ignorado, Clippy/build release aprovados. Core debug 508 no trecho. Ver [F4b6d_DRY_RUN_ARQUIVOS.md](F4b6d_DRY_RUN_ARQUIVOS.md).

## F4b.6e — Comando simulate (verificada)

- Autor aprovou absoluta simulate FILE e absoluta simulate FILE --with FILE.toml. Alias --dry-run mantido por compatibilidade; JSON v1 preserva mode=dry-run, inclui file_records e missing_file_fixture.
- Descrição TOML explícita (1 MiB, 128 entradas e 128 respostas), conteúdo virtual inline, grants read/write separados de fixtures, nenhum fallback para OS/stdin. Seleção de policy v1 nega file grants virtuais por ausência de permissões de arquivo.
- 15 testes CLI novos; 694 ativos release offline Windows (476 Core unitários + 32 integração Core + 186 CLI), 1 ignorado. Clippy/build release e demonstrações simulate aprovados. Sem mudança de dependências/Core. Run e -r/-w ainda negam acesso externo. Ver [F4b6e_SIMULATE.md](F4b6e_SIMULATE.md).

## E05.1 — Port experimental de arquivos (verificada)

- Recorte aprovado pelo autor em 26/12/2026: flags futuras -r/-w independentes, raízes relativas à fonte, local controlado, sem overwrite/delete/mkdir, sem retry de Unknown. Gate técnico segue pendente.
- Autoridade compartilhada com simulador; adapter confiável sob feature experimental-files, ativada nos testes. POCs de leitura/escrita conectados ao interpreter em fixtures, journal de fixture comum com begin/finish; journal Core em memória; erros tipados inclusive ABS-RUN-009. CLI real e flags permanecem bloqueadas. 11 testes adicionais, 705 ativos release offline Windows aprovados (483 Core unitários + 32 integração Core + 190 CLI), Clippy/build aprovados, 1 symlink ignorado. Trecho debug file_surface 17/17; fmt/check/debug integral e symlink separado não aparecem no log.
- Ver [F4b_E05_1_PORT.md](F4b_E05_1_PORT.md) para contrato, validação e limites.

## E05.2 — Recuperação do journal e retenção (verificada)

- Core file_run: envelope de run versionado, ID local, selo terminal Completed/Stopped, recuperação read-only. Sem selo, Unknown ou histórico malformado, bloquear novas admissões. Nenhum replay.
- Store de fixtures separado da pasta do script: histórico limitado a 16 runs, nomes exatos, nofollow, identidade e links, IDs contíguos, reserva exclusiva, persistência begin/finish/seal. Sem deleção/rotação automática. Sem garantir durabilidade após queda elétrica, segurança contra adulteração ou reconciliação automática.
- 6 testes Core e 8 CLI novos; 719 ativos release offline Windows (489 Core unitários + 32 integração Core + 198 CLI), 0 falhas, 1 ignorado. Clippy/build aprovados; trecho debug file_surface 17/17. Fmt/check/debug integral e symlink separado não aparecem no log recebido. Ver [F4b_E05_2_RECUPERACAO.md](F4b_E05_2_RECUPERACAO.md).

## E05.3 — Vínculo de fonte, raiz e journal (verificada)

- Modelo puro file_project.rs: marcador versionado com identidades de âncora, raiz e store distintos no mesmo dispositivo. Não é autenticação.
- Bootstrap relativo a uma âncora confiável de fixture: abre fonte .abs por handles, limita bytes, verifica metadados e usa sua pasta como raiz dos grants; vincula marker e cada run ao store, sem migração automática.
- Revalidação de fonte, cadeias e journal antes/depois de efeitos, sem selo se resultado incerto. Preserva isolamento do port e política; nenhum acesso real da CLI habilitado.
- 4 testes Core + 9 CLI; 732 ativos release offline Windows (493 Core unitários + 32 integração Core + 207 CLI), zero falhas, 1 ignorado. Build release aprovado; fmt/check/debug integral, Clippy e symlink separado não aparecem no trecho. Ver [F4b_E05_3_VINCULO.md](F4b_E05_3_VINCULO.md).

## E05.4 — Reconciliação e retenção (verificada)

- Modelo puro file_reconcile.rs, envelope POC-3 para runs vinculados, evidencia identidade/tamanho da publicação preparada antes de hard_link, sem path/payload. Formato anterior apenas para a prova não vinculada; sem migração automática.
- Review do histórico limitado a 16 runs, Available/NeedsReview/Full; histórico inválido bloqueia, sem rotação/deleção/alteração. Compare candidato explicitamente autorizado para metadados, sem ler conteúdo; correspondência não comprova sucesso, destino original ou integridade.
- Falha de registro de evidência impede publicação, mantém run não selado; nenhuma inspeção desbloqueia run incerto. 7 testes Core + 7 CLI; 746 ativos release offline Windows (500 Core unitários + 32 integração Core + 214 CLI), zero falhas, 1 ignorado, build aprovado. Fmt/check/debug integral, Clippy e symlink separado não comprovados nesse log. Ver [F4b_E05_4_RECONCILIACAO.md](F4b_E05_4_RECONCILIACAO.md).

## E05.5 — Adapter Rust experimental (validada no recorte local observado)

- O código de handle/identidade, read/write, journal e reconciliação muda para src/file_adapter no crate CLI, com a feature não padrão experimental-files e dependências opcionais nas versões já usadas em testes. Nenhum novo crate de workspace.
- API Rust ControlledProject recebe âncora Dir já aberta por host confiável, fonte relativa, grants/teto, capacidades e limites, sem inferir permissões. Inicialização explícita; abertura não recria store; review sem alterar estado. Códigos de fault injection e fixtures somente em build de testes.
- 73 testes de filesystem existentes preservados (72 ativos Windows + 1 symlink ignorado); 3 testes novos do host no conjunto padrão, mais 3 no alvo adapter_api com feature. 749 ativos padrão previstos (500 Core unitários + 32 integração Core + 217 CLI). Sem rota no executável naquele checkpoint, sem liberação das flags. 683 ativos nos resumos do log truncado e 3/3 testes de API comprovados; Clippy padrão/com feature aprovado após correção de lint. Ver [F4b_E05_5_ADAPTER.md](F4b_E05_5_ADAPTER.md).

## E05.6 — Administração experimental do journal (validada no recorte local observado)

- Sob a feature não padrão, comandos files init FILE.abs e files status FILE.abs. Âncora é o diretório atual escolhido pelo operador; fonte relativa obrigatoriamente abaixo de uma subpasta dedicada. Store fixo run-journal ao lado da árvore de fonte, nunca criado automaticamente; não usar diretório de trabalho hostil.
- Init cria store novo exclusivamente e valida abertura e histórico vazio; não sobrescreve nem restaura. Falha após criação bloqueia confiança e preserva registros. Status lista estado (available/needs-review/full), IDs, estado do run e efeito/outcome, sem path, payload ou detalhes de identidade; exit 0 só significa inspeção válida.
- Nenhum script é executado ou recebe grants. CLI padrão rejeita a administração, e ambas as builds mantêm bloqueio de -r/-w/--read/--write. Sem mudança de sintaxe .abs, lock ou novos pacotes.
- 750 ativos padrão previstos (500 Core unitários + 32 integração Core + 218 CLI), 1 ignorado Windows; 10 testes no alvo adapter_api com feature (3 existentes + 7 novos). 683 ativos nos resumos do log truncado e 10/10 testes de API/CLI comprovados; check/Clippy/build experimental e build padrão aprovados. Ver [F4b_E05_6_BOOTSTRAP.md](F4b_E05_6_BOOTSTRAP.md).

## E05.7 — Execução controlada experimental (validada no recorte Windows/Linux comprovado)

- Apenas build com feature: run FILE.abs ou FILE.abs com -r/--read DIR e -w/--write DIR seleciona adapter real confiável e store inicializado em E05.6. No máximo 64 concessões explícitas, relativas ao pai da fonte. Sem flags usa rota comum de console e nega efeitos de arquivo; build padrão mantém bloqueio inclusive se journal existir. Check/simulate/--dry-run não aceitam grants reais.
- Policy opcional explicitamente selecionada aceita [fs] read_roots/write_roots somente nessa rota. Omissão nega, interseção não amplia; console/limites restringidos como antes. Proibido overwrite, delete e mkdir. Reservado o namespace .absoluta-poc-stage-* inclusive para leitura/grants e simulação.
- Preflight estático de proveniência e grants antes de pinagem/reserva, repetido no Core na execução. Dado vindo de ask/read não é caminho autorizado. Fonte e diagnóstico usam o mesmo snapshot; sem reabrir caminho ambiente para executar. Journal mantém no-clobber, erros tipados, bloqueio após Unknown, limite 16 sem rotação; após reserva, falha de verificação tratada como Unknown.
- 751 ativos padrão (501 Core unitários + 32 integração Core + 218 CLI) e 770 com feature em release offline; 1 symlink ignorado nas suítes e aprovado em teste release separado duas vezes; 20/20 adapter_api e três execuções manuais independentes confirmados. Check/Clippy/build com feature e build padrão aprovados. Sem alteração de sintaxe, Cargo.lock ou dependências resolvidas. Ver [F4b_E05_7_EXECUCAO.md](F4b_E05_7_EXECUCAO.md).

- Complemento local: E05.7: revisão d667788, Windows x86_64 MSVC (NTFS nas unidades do repositório e temporário) e Kali Linux x86_64 GNU (ext4, temporário de testes em ext4; /tmp do sistema em tmpfs); suites debug/release offline e builds padrão/experimental, fmt/check/Clippy aprovados. Windows: 751 ativos padrão e 770 com feature, um symlink ignorado e aprovado separadamente duas vezes; Linux: 751/770 ativos, nenhum ignorado. Três demonstrações Windows e uma Linux completas; cmp confirmou igualdade dos bytes no Linux. Resultados são locais, não auditoria independente.

## E05.8 — Arquivamento explícito (release Windows validada)

- E05.8 implementada, aprovada como decisão de desenho pelo autor em 26/12/2026: arquivamento explícito, apenas lotes de 16 runs selados conhecidos; originais preservados, IDs monotônicos por store, 16 lotes arquivados + até 16 ativos (272 no total). Sem rotação, remoção, recuperação ou replay automáticos. CI Windows/Linux verde no resumo; avanço experimental restrito aprovado pelo autor; promoção pendente; nenhuma promoção à build padrão.
- Novo comando experimental `files archive FILE.abs`; status permanece somente leitura. Nenhum grant ou efeito de script. Arquivo de histórico vinculado, original revalidado e mantido. Corrupção, lacuna ou incerteza bloqueia. Não é backup autônomo, redução de espaço ou prova criptográfica.
- 3 testes Core + 3 de adapter no modo padrão + 7 testes com feature novos. 27/12/2026: Windows local E05.8 — cargo fmt, cargo check padrão e Clippy padrão/experimental aprovados; release offline 757 ativos padrão e 783 com feature, zero falhas, 1 symlink ignorado por suite; adapter_api 27/27 (incluídos nos 783). Debug integral, fmt --check, symlink separado e builds release separados não constam do log local; CI #1 posteriormente verde nos dois jobs obrigatórios, sem logs individuais nesta revisão. Ver [F4b_E05_8_ARQUIVO.md](F4b_E05_8_ARQUIVO.md).

## Integração contínua (CI)

- CI aprovada pelo autor em 27/12/2026: automatizar Windows/Linux no GitHub Actions para cada push em main e PR para main; macOS opcional sob execução manual. Workflow e smoke sintético versionados em 6763265. CI #1: Success (Ubuntu 24.04 e Windows 2025, macOS opcional não executado, 4m05s), conforme captura do autor; logs individuais e FS dos runners não acessíveis. Kali permanece para testes específicos de segurança/FS. Repositório privado e feature de arquivos continuam restritos. Ver [CI.md](CI.md).

## Limitações

- RF06 declara efeitos diretos; F4b.1a analisa requisitos transitivos de console. F4b.1b autoriza apenas console. F4b.2a inclui policy externa para console; F4b.2b modela escopos lexicais de diretório sem grants efetivos no host. F4b.3 adiciona dry-run de console/puro; F4b.4a/4b/4c/4d e 5a têm I/O exclusivo de testes; F4b.5b acrescenta modelo puro e journal só em testes; F4b.6a introduz análise estática read/save; F4b.6b executa apenas em memória nos testes; F4b.6c acrescenta binding e proveniência limitada; F4b.6d disponibiliza simulação virtual pela API Rust; F4b.6e verificada integra a CLI de simulação. E05.7 permite I/O real restrito somente na build experimental em âncora controlada; build padrão ainda sem I/O real de scripts. Rede, execução real de CSV/tabelas, IA, browser ou módulos ainda não implementados; simulação de tabela candidata; codec puro CSV e análise estática de tabelas já existem.
- ask é leitura de console, não autorização; pode bloquear indefinidamente; limites de bytes não são timeout; sem retry automático ou modo secreto.
- Sem recursão, closures, while, listas aninhadas/heterogêneas, expansão de listas, fatiamento, indexação Text, operações mistas int/float, expoente decimal ou arredondamento monetário exato.
- Não afirmar que runtime seja sandbox ou linguagem pronta para produção. Os diagnósticos humanos escapam controles perigosos, mas stdout de programa não é sanitização universal.
- Suporte VS Code local e ícone do executável vieram de F3; realce das novas construções S2 ainda deve ser atualizado/revalidado no tooling. Sem LSP. Repositório remoto privado; sem release público.
- Baseline mestre e roadmap preservados; o trabalho diário pode parar neste ponto sem perder continuidade.

## Revisão estratégica F4c (aprovada)

Referências pandas, Polars, DuckDB, Arrow e Rust csv; experimentos locais Python/pandas/Arrow, com equivalência semântica dos dados válidos e probes de defaults. Não inclui benchmark da Absoluta, Polars ou DuckDB. Ver [F4c_PROPOSTA.md](F4c_PROPOSTA.md). Autor aprovou columns indentado sem chaves, where, separator opcional (vírgula padrão), quatro tipos escalares, filtro imutável, show limitado e validação estrita. Ver [F4c_DECISOES.md](F4c_DECISOES.md). Nenhuma sintaxe nova executável ainda. F4c.1 validada em 27/12/2026 no Windows: 17/17 testes debug e 17/17 release offline, Clippy e fmt --check aprovados; lockfile isolada fornecida no log (csv 1.4.0). F4c.2a validada em 27/12/2026 após corrigir expectativa stdout de simulate: 789 ativos em debug e release padrão offline, 815 ativos em release experimental offline, 1 ignorado em cada, zero falhas; Clippy padrão após a correção, Clippy experimental antes da correção de teste, fmt/check e smoke da PoC (1/1) aprovados. Lockfile raiz adicionou csv 1.4.0, csv-core 0.1.13 e ryu 1.0.23 sem atualizar versões existentes. F4c.2b conecta Type::Table(SchemaId), slots, filtro e catálogo show/len/save à análise estática, preserva domínio de inferência S2 nas funções e separa CheckedAnalysis de CheckedProgram. Ainda sem orçamento cumulativo, efeitos de tabela ou execução .abs; check/run/simulate validam tipos antes de bloquear o programa válido. F4c.2b: 10/10 testes de tipos, 3/3 de preview CLI, Clippy padrão/experimental, 801 ativos release padrão e 827 ativos release experimental (incluindo 1 doctest por configuração), 1 ignorado em cada. Debug integral falhou duas vezes em parser::tests::executes_near_depth_boundaries (STATUS_STACK_OVERFLOW). Correção candidata compacta SchemaId e a expressão resolvida de filtro, separa processamento específico de tabelas e chamadas e adiciona regressões no checker e CLI. Sem aumento da pilha, redução dos limites ou mudança da sintaxe. Primeira revisão: Core depth 1/1 e table_types 12/12 aprovados no Windows; CLI debug falhou. Diagnóstico repetido: cadeia de 128 termos passa parse/lower/resolve e estoura na checagem; blocos/grupos isolados passam. Revisão iterativa do checker/inferência e da mesma espinha em efeitos/evaluator validada no Windows, sem reduzir limites ou mudar permissões, com 7 testes novos (5 Core e 2 CLI). Ver [F4c_2b_PILHA.md](F4c_2b_PILHA.md) e [F4c_2b_TIPOS.md](F4c_2b_TIPOS.md). Ver [F4c_2a_SINTAXE.md](F4c_2a_SINTAXE.md). Ver [F4c_1_POC.md](F4c_1_POC.md).

Validação final da revisão iterativa no Windows (logs de 27/12/2026):

| Configuração offline, lockfile fixada | Aprovados | Falhas | Ignorados |
|---|---:|---:|---:|
| Debug padrão | 811 | 0 | 1 |
| Release padrão | 811 | 0 | 1 |
| Debug experimental-files | 837 | 0 | 1 |
| Release experimental-files | 837 | 0 | 1 |

Cada total inclui um doctest; 3.296 aprovações somadas nas quatro configurações, não testes distintos. Fmt --check, check, Clippy com -D warnings nos dois modos e ambos os builds release aprovados. Regressão depth_cli: 3/3 no executável; Core lib isolado: 502/502; table_types: 12/12. O teste ignorado não foi executado separadamente neste checkpoint. Evidência fornecida pelo autor, não execução independente. CI F4c aprovada no commit 74c5345 (Windows/Linux, captura e log do autor); CI #1 verde refere-se ao commit anterior 6763265. Não há prova geral de ausência de overflow nem benchmark do motor de tabelas.

## F4c.3a — aprovação local

Logs de 27/12/2026: 18/18 table_runtime, 17/17 table_conformance,
3/3 depth_cli; fmt/check/Clippy padrão/experimental aprovados.
Suítes offline completas: debug e release padrão 829 ativos cada,
debug e release experimental 855 ativos cada, 1 ignorado por configuração,
zero falhas e exit 0 em todas. 3.368 aprovações agregadas, não testes
distintos. CI e novo commit ainda não informados; último hash 74c5345.
Ver [F4c_3a_RUNTIME_PURO.md](F4c_3a_RUNTIME_PURO.md).

## F4c.3b — aprovação local

Logs de 27/12/2026: cargo fmt, check offline, table_simulation Core isolado
14/14 sem feature e 15/15 com feature; table_simulation_cli 3/3;
depth_cli 3/3; Clippy padrão/experimental com -D warnings aprovados.
A demonstração de CSV virtual foi concluída: IDs Text 0001 e 0003,
Gabriel e Ana ativos, contagem 2, fs.read e fs.write.new confirmados
no host de simulação, sem efeito real do script.

| Configuração offline | Aprovados | Falhas | Ignorados | Exit |
|---|---:|---:|---:|---:|
| Debug padrão | 847 | 0 | 1 | 0 |
| Release padrão | 847 | 0 | 1 | 0 |
| Debug experimental | 873 | 0 | 1 | 0 |
| Release experimental | 873 | 0 | 1 | 0 |

A matriz foi repetida com os mesmos totais. São 3.440 aprovações
agregadas em uma matriz, não testes distintos. A previsão de 846 no
modo padrão foi substituída pelo total observado de 847; o alvo Core
isolado sem feature tem 14 testes, mas a suite de workspace pode ativar
a feature do Core pela dev-dependency da CLI. Não se trata de um teste
adicional criado nesta atualização documental. Um ignorado por configuração
não é aprovação; execução explícita dele não consta deste log.
Fmt --check e builds release separados não constavam do log local;
CI #3 Success para bcb9e69 em 5m44s conforme captura do autor. Os jobs
obrigatórios do workflow são Windows/Linux, sem inspeção individual dos logs. Ver [F4c.3b](F4c_3b_SIMULACAO_CSV.md).

## F4c.4 — validação local do CSV real experimental

Evidência: logs do autor em 27/12/2026, Windows, sobre bcb9e69.
Fmt executado, check offline, Clippy com -D warnings nos dois modos,
build release experimental e smoke real sintético aprovados.
Testes isolados: table_file_port 4/4 experimental, adapter_api 38/38
experimental release, table_simulation_cli 3/3, depth_cli 3/3.

| Configuração offline | Aprovados | Falhas | Ignorados | Exit |
|---|---:|---:|---:|---:|
| Debug padrão | 851 | 0 | 1 | 0 |
| Release padrão | 851 | 0 | 1 | 0 |
| Debug experimental | 888 | 0 | 1 | 0 |
| Release experimental | 888 | 0 | 1 | 0 |

3.478 aprovações agregadas nas quatro configurações, não testes distintos.
Os totais confirmam a previsão. O teste ignorado não consta como executado
separadamente neste checkpoint. Fmt --check e build release padrão separados
não constam do log local; permanecem no gate CI.

Smoke aprovado: read/write autorizados e bytes exatos, CSV tipado real,
negação de grants, no-clobber, journal selado; archive explícito, recusa
de histórico cheio e IDs monotônicos. Sem promoção para build padrão.

Após cargo fetch --locked, cargo metadata --locked --offline --all-features
concluiu e exibiu inventário de dependências (incluindo csv 1.4.0,
csv-core 0.1.13 e ryu 1.0.23). Cargo audit: base com 1.695 advisories,
50 dependências examinadas, exit 0, sem alerta no log. Trata-se de
evidência pontual do checkout do autor, não garantia de segurança.
Licenças declaradas inventariadas; alguns valores foram truncados na
tabela PowerShell e os crates próprios ainda não declaram licença.
Revisão integral de licenças, notices e obrigações de redistribuição
permanece gate de publicação. Não alterar Cargo.lock neste checkpoint.

Commit/push 0fc984c comprovados; working tree limpo e Cargo.lock inalterado nos logs. CI #4 Success (6m21s), conforme captura do autor em 27/12/2026; workflow possui Windows/Linux obrigatórios, sem inspeção individual dos jobs. F4c.4 aprovada no recorte experimental controlado.
Ver [F4c.4](F4c_4_EXECUCAO_CSV.md) e [protocolo F4c.5](F4c_5_BENCHMARKS.md).

## Próxima tarefa única

S3 encerrado no recorte experimental: aceite manual aprovado, commit/push
3ffbf24, working tree limpo e CI #5 verde em 5m21s conforme evidências
do autor. F4c.5: [parecer](F4c_5_PARECER.md), [relatório v2](F4c_5_RESULTADOS_WINDOWS.json),
126/126 amostras, 36 aquecimentos, 18 medições de memória, 16/16 probes
e 12/12 testes Python. Nenhuma promoção de feature.

F4d.1 aprovada no Windows conforme log do autor: 19/19 debug e release
offline, zero falhas; lockfile offline gerada, fmt executado e Clippy
-D warnings verde. Ver [PoC](F4d_1_POC_JSON.md).

F4d.2: [leitura JSON integrada](F4d_2_LEITURA_JSON.md) aprovada
no Windows: 888 padrão e 925 experimental em debug/release, todos com
zero falhas, um ignorado e exit 0; matriz repetida com mesmos resultados.
Check, Clippy ambos os modos, execução virtual JSON -> CSV e testes
direcionados aprovados conforme logs. Cargo.lock raiz mudou apenas as
arestas serde e serde_json do Core; nenhuma versão nova no lock.

F4d.3: [encoder e conversão CSV/JSON](F4d_3_CONVERSAO_JSON.md)
aprovados no Windows. Formato por extensão, serialização JSON
limitada/determinística, preflight comum à simulação e ao adapter
real experimental. Sem mudanças nas permissões padrão, sem XLSX, sem
novas dependências nesta etapa. Check, Clippy padrão/experimental,
build release experimental, 89 testes direcionados distintos, smoke
real e demonstração virtual aprovados conforme logs do autor.

| Configuração | Aprovados | Falhas | Ignorados | Exit |
|---|---:|---:|---:|---:|
| Debug padrão | 907 | 0 | 1 | 0 |
| Release padrão | 907 | 0 | 1 | 0 |
| Debug experimental | 950 | 0 | 1 | 0 |
| Release experimental | 950 | 0 | 1 | 0 |

Matriz executada duas vezes, sem mudança de resultados. Contagens
por configuração, não somar como testes únicos.

**Próxima ação:** implementar [F5.5 — arquitetura multiprovedor](F5_5_MULTIPROVEDOR.md), com base Rust atual completa e testes offline, sem exigir rodada remota paga; avaliação remota extensa opcional e independente da homologação de transporte; confirmar CI do commit e3a6021 da F4d. F5.1 [contrato estático](F5_1_CLASSIFY_TIPOS.md) aprovada nos testes direcionados Windows, após [revisão inicial F5.0](F5_0_REVISAO_IA.md) aprovada em direção pelo autor. Histórico: [F4d.6i — atributos XML](F4d_6I_ATRIBUTOS_XML.md) aprovada no recorte puro, após [F4d.6h — handles emprestados](F4d_6H_HANDLES.md) funcionalmente aprovada, ganho misto e não consolidada, após [F4d.6g — caminhos XML](F4d_6G_CAMINHOS_XML.md) aprovada localmente (120 ativos PoC; -6,15% Core puro a 10 mil linhas), após [F4d.6f — perfil CLI](F4d_6F_PERFIL_CLI.md) aprovado localmente (42 amostras), após [F4d.6e — comparação pareada](F4d_6E_COMPARATIVO.md) validada no Windows (meta competitiva insuficiente); [F4d.6d — guard XML](F4d_6D_GUARD.md) aprovada localmente; [F4d.6c — decoder](F4d_6C_DECODER.md) aprovada localmente; [F4d.6b — alocações XML](F4d_6B_ALOCACOES_XML.md) aprovada localmente no Windows; profiling F4d.6a aprovado no Windows; F4d.5a baseline aprovado e inventário recebido; [F4d.4f.3](F4d_4F3_EXECUCAO_INSPECT.md) aprovada localmente no Windows. F4d.4f.2 e correção de pilha aprovadas no Windows: 986/1036 ativos padrão/experimental debug/release, zero falhas, um ignorado e exit 0. CI pendente. F4d.4a: contrato aprovado; F4d.4b: 39/39 debug/release; F4d.4c: 92/92; F4d.4d.0: 104/104 debug/release Windows, zero falhas, audit exit 0, inventário e perfil de recursos recebidos. Integração pura aprovada: 14/14 bridge, matriz 921/964 ativos padrão/experimental, zero falhas, um ignorado em cada configuração, audit exit 0. F4d.4d.2 aprovada no Windows (938/981 ativos padrão/experimental em duas rodadas da matriz, zero falhas, um ignorado por configuração; Clippy aprovado após correção as_chunks). F4d.4e leitura real experimental aprovada no Windows (947/997 ativos padrão/experimental, zero falhas, um ignorado, exit 0 em cada modo), nenhuma nova permissão; F4d.4f.1 núcleo puro aprovado no Windows (960/1010, zero falhas, um ignorado, exit 0); F4d.4f.2 aprovada (986/1036), F4d.4f.3 aprovada (994/1050), F4d.5 baseline aprovado, F4d.6 profiling e otimização (RF11 e CI pendentes), F5 em sequência.

## Próximas etapas dependentes

1. F4b — encerrada no recorte experimental controlado, promoção separada e bloqueada.
2. F4c — revisão estratégica aprovada pelo autor; PoC isolada validada; sintaxe F4c.2a validada; tipos F4c.2b aprovados localmente e CI (74c5345); runtime puro F4c.3a validado no Windows; F4c.3b simulação validada e CI verde em bcb9e69; F4c.4 religa o adapter real experimental, aprovada localmente e CI #4 verde em 0fc984c; F4c.5 benchmark comparativo aprovado; aceite pessoal S3 e CI #5 (3ffbf24) aprovados. Repetir revisão nos gates de IA, APIs de consumo, futura construção de APIs e visualização.
3. F4d.1–3 aprovadas; commit/push e CI #6 verde (c140d6d); F4d.4a pesquisa concluída e contrato aprovado, F4d.4b PoC isolada aprovada localmente, F4d.4c decoder isolado aprovado localmente (92/92 debug/release, audit exit 0), F4d.4d.0 integridade física aprovada localmente (104/104 debug/release, audit exit 0, perfil e inventário recebidos), F4d.4d.1 integração pura aprovada (921/964), F4d.4d.2 sintaxe/simulação aprovada (938/981), F4d.4e gate real experimental aprovado no Windows (947/997), F4d.4f.1 núcleo puro aprovado (960/1010); F4d.4f.2 sintaxe/simulação e correção de pilha aprovadas (986/1036), F4d.4f.3 execução real experimental aprovada no Windows (994/1050), F4d.5 baseline concluído, F4d.6 otimizações refinadas encerradas por decisão do autor, sem declaração de liderança absoluta; gate funcional RF11 aprovado no Windows, commit e3a6021 publicado, CI a confirmar; F5.0 direção aprovada pelo autor. Abertura pública elegível após F5 mediante gates e autorização.
4. Após F5/S4 e antes de backend/construção de APIs, executar [F5.7 — aperfeiçoamento e desempenho](F5_7_APERFEICOAMENTO.md), decisão do autor em 28/12/2026. F6a DX incremental, F6b experimental e caminho principal F6c–h conforme [ROADMAP_BACKEND.md](ROADMAP_BACKEND.md); F7 estabilização e F8 evolução. Não antecipar implementação.

Autoria: Gabriel José de Almeida, com assistência de IA. Evidências registradas a partir de logs locais compartilhados, não de auditoria independente.


## Gate F5.3 — 28/12/2026

Correção da inicialização de teste em effects.rs de quatro para cinco efeitos, aplicada pelo autor. Matriz local completa: 1043 padrão e 1099 experimental em debug/release, zero falhas, um ignorado em cada configuração; PoC XLSX 124 ativos, um ignorado em ambos perfis. Fmt, check, Clippy, build release, Python e smoke exit 0; replay manual complete (3 matched, 0 remaining, 3 chamadas, 188 bytes lógicos de entrada, 63 de resposta). Avaliador E07 5/5 no log anterior. Commit e CI cumulativa F5 ainda pendentes.

## Decisão posterior de roteiro

Em 28/12/2026 o autor solicitou aperfeiçoamento do desempenho e robustez após a integração de IA e antes de backend/construção de API, reforçando a base da linguagem. Fase F5.7 obrigatória no caminho principal; ver contrato de preparação em F5_7_APERFEICOAMENTO.md.
