# Absoluta — Desenvolvimento de software e backend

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


**Checkpoint F6e.1a (01/01/2027):** autor homologou PostgreSQL como candidato prioritário e `postgres` síncrono como driver de PoC host-only. [Seleção B07](backend/F6E_1A_PERSISTENCE_SELECTION.md) e [prova real](backend/F6E_1A_POSTGRES_PROBE.md): 8/8 SQLite em duas execuções; PostgreSQL 18.7 + driver 0.19.15, 6/6 debug e 6/6 release em Linux (run 53091522431), Clippy verde. Lock e imagem isolados congelados; CI do head final, auditoria isolada e compilação Windows pendentes. Ainda sem adapter integrado, mudança de sintaxe, dependências do workspace principal, API pública, banco de produto ou deploy. Próxima ação: concluir revisão da PoC e F6e.1b host-only com limites de conexão/cleanup e testes de DB real.

**Checkpoint F6d.7 (31/12/2026):** [revisão final dos gates](backend/F6D_7_FINAL_GATE_REVIEW.md): A–D prontos, testados e mergeados com CI verde; **F6d fechada no recorte local aprovado**. Contrato público/REST, binding path/query/header, códigos estáveis, Problem Details e versionamento final continuam bloqueando exposição externa. Próxima fase: F6e persistência. Site da documentação atualizado somente depois deste fechamento, portando conteúdo para a versão verdadeira da Vercel.

**Checkpoint F6d.6d (31/12/2026):** [execução do topo da raiz](backend/F6D_6D_ROOT_TOP_LEVEL_EXECUTION.md): `absoluta run app.abs` existente executa só o topo do arquivo raiz chamando `pub fn` de módulos importados; `use` nunca executa módulo importado, que continua só com declarações. `check` confere sem executar, policy/efeitos/capabilities são preflight e nenhum comando/flag/palavra de entrada foi criado. Contenção F6d.5 preservada. Resta revisão final E; F6d ainda não declarada fechada e site da documentação intocado.

**Checkpoint F6d.6c3 (31/12/2026):** [erro nominal em `result`](backend/F6D_6C3_NOMINAL_ERROR_RESULT.md): `result list Produto ErroProduto` preserva identidade exata do erro, `error(r).codigo` lê encadeado, forma legada `text` continua válida e não há propagação automática. Domínio/JSON estrito usam `{"fail":{...}}`; probe stateless `/resultado-erro` fora do candidato, que continua só CRUD `Produto` instável. Decisão C completa no recorte aprovado; F6d segue aberta até D/E e site da documentação intocado.

**Checkpoint F6d.6c2 (31/12/2026):** [domínio e codec JSON de valores compostos](backend/F6D_6C2_COMPOSITE_DOMAIN_CODEC.md): `Pedido` composto atravessa export de domínio e JSON estrito aninhado, com identidade nominal por registry também aninhada, orçamento/ledger contando texto e listas internos e probe stateless `/pedido` fora do candidato. Manifesto/OpenAPI/cliente sabem gerar campo composto; candidato continua só CRUD `Produto` instável. Erro nominal em `result` segue como próxima subfatia C. F6d continua aberta; site da documentação intocado.

**Checkpoint F6d.6c1 (31/12/2026):** [campos compostos finitos](backend/F6D_6C1_COMPOSITE_FIELDS.md): autor aprovou campo model, `list` de model, optional de escalar/model/lista e leitura encadeada somente leitura, sem recursão, sem `optional optional`, sem `list list`, sem `result` em campo e sem construção parentizada. Cópia profunda sem aliasing e ledger preservados. Backend/codec/contrato composto e erro nominal em `result` seguem em subfatias da decisão C. F6d continua aberta; site da documentação intocado.

**Checkpoint F6d.6b (31/12/2026):** [cópia e reatribuição por valor](backend/F6D_6B_VALUE_COPY_REASSIGNMENT.md): autor aprovou `Produto copia = caderno`, `list Produto outra_lista = produtos` e reatribuição do valor inteiro sem aliasing e sem `.copy()`. Tipo nominal exato, campos imutáveis, parâmetro local, variável de iteração somente leitura, igualdade estrutural fora e custo no ledger. F6d continua aberta; site da documentação intocado.

**Checkpoint F6d.6a (31/12/2026):** [construção de model em bloco indentado](backend/F6D_6A_MODEL_BLOCK_CONSTRUCTION.md): autor aprovou somente `return Produto:` e `produtos.add Produto:`, mantendo a construção indentada com nome como forma principal e rejeitando construção parentizada ou escondida em outros contextos. Campos, identidade nominal, ordem/efeitos dos inicializadores, limites/ledger e capacidade do `add` reutilizam a semântica existente. F6d continua aberta; site da documentação intocado.

**Decisão estratégica do autor — 26/12/2026:** tornar a Absoluta uma
linguagem de propósito geral com vocação backend, além de automação,
dados e IA explícita. Desenvolver aplicações completas é parte do
caminho principal, não uma extensão opcional esquecida no backlog.

**Checkpoint F6d.5 (31/12/2026):** [adapter filesystem/CLI de módulos locais](backend/F6D_5_MODULE_FILESYSTEM_ADAPTER.md): `check FILE.abs` existente carrega projeto com `use` somente de módulos irmãos contidos no diretório da raiz, com nome exato, sem seguir symlink/reparse, rejeitando hardlink/objeto inseguro, ciclo, privacidade violada e topo executável; exemplo em `examples/projects/modulos`. Sem sintaxe/comando/flag novos e sem execução de projeto. F6d.1 módulos fica parcial forte no recorte local; G1, G5a e contrato público continuam parciais, F6d não fechada e site da documentação intocado.

**Checkpoint F6d.4 caminho A (31/12/2026):** [contrato candidato sobre o RPC local](backend/F6D_4_CANDIDATE_CONTRACT.md): autor escolheu seguir plano/roadmap/B06 sem REST agora e sem redefinir G5a. Manifesto Rust conferido no boot virou fonte única em `crates/absoluta-server/src/contract.rs` e gera `contracts/f6d4-candidate/openapi.json` (OpenAPI 3.1.0, versão `0.1.0-candidate.1`, CRUD Produto + health, tuplas posicionais, `ok`/`fail`, erros de transporte) e `client.ts` tipado somente loopback, testado contra fixture real. Rotas stateless de probe ficam fora do candidato; attributes/DSL só foram comparados documentalmente, sem sintaxe nova. G5a fica parcial forte/provado no recorte candidato; F6d não fechada até revisar G1/F6d.1, adapter filesystem/CLI de módulos e contrato público/REST. Site da documentação intocado.

**Revisão de gates F6d.4 (31/12/2026):** [matriz de fechamento](backend/F6D_4_GATE_REVIEW.md): CRUD local, G2 composto no recorte finito, estado/concorrência da fixture e fronteira loopback estão provados; G1/F6d.1 seguem parciais fora da família homologada e sem adapter filesystem/CLI de módulos; G5a segue ausente porque não há manifesto público, schema/versionamento, OpenAPI candidato, cliente TS testado nem comparação DX manifesto versus attributes/DSL. **F6d não fechada.** Falta decisão do autor entre contrato candidato sobre o RPC atual, REST agora ou redefinição explícita de G5a.

**Checkpoint F6d.3b (31/12/2026):** [CRUD de Produto em memória](backend/F6D_3B_MEMORY_CRUD.md): host Rust guarda snapshot `list Produto` vazio por instância da fixture loopback; regras/transições `.abs` devolvem `result list Produto text`; somente `ok` codificado e dentro do deadline publica o snapshot inteiro, enquanto `fail`, JSON inválido, erro de execução, cancelamento/deadline e limite de resposta preservam o anterior. Rotas RPC locais `POST /produtos/criar`, `/produtos/listar`, `/produtos/atualizar` e `/produtos/excluir`, com contratos posicionais estritos e validações/capacidade da F6d.3a. Gateway exclusivo em worker síncrono único com um permit de voo serializa ler→transicionar→codificar→publicar; excedentes recebem `busy` existente. Sem sintaxe/vocabulário novo, persistência, autenticação, listener externo, REST/OpenAPI ou dependências. F6d.1/G1/G2 composto/G5a abertos; F6d não fechada.

**Checkpoint F6d.3a (31/12/2026):** [Transições puras de lista](backend/F6D_3A_PURE_TRANSITIONS.md): autor aprovou host como dono do snapshot e regra `.abs` pura devolvendo `result list Produto text`, e homologou `produtos.add(novo)`, `produtos[0] = atualizado` e `produtos.remove(0)`. `add`/`remove` são ações de lista somente como instrução completa sobre variável/parâmetro nomeado, sem retorno, encadeamento, receiver temporário/de campo ou sistema genérico de métodos; não existe `replace`. Listas escalares e nominais preservam tipo/identidade exatos, índice `int` zero-based, bounds controlados, cópia anterior intacta e ledger compartilhado; `len` aceita lista nominal sem copiar o snapshot. Exemplo `examples/core/produto_transitions.abs` prova criar/atualizar/excluir/consultar/listar, validações, duplicado, inexistente e capacidade de 1.000. Quinze testes novos. Sem HTTP/estado nesta fatia: publicação atômica e rotas locais ficam para F6d.3b. F6d.1/G1/G2 composto/G5a abertos.

**Checkpoint de retomada (31/12/2026):** F0–F5.7 concluídas no recorte aprovado; F6c servidor HTTP experimental local concluída (#50). F6d em andamento. Main de código `6ca4a50`: funções/listas nominais, dispatch checked e codec JSON estrito integrado (#60–62). Optional/result nominais (#63) e fixture HTTP composto (#64) têm CI verde em seus heads originais, mas permanecem drafts não integrados. A pausa é documental: reconciliar e validar os PRs em ordem, sem iniciar CRUD ou novas decisões não homologadas. Consulte o [checkpoint de retomada completo](backend/F6D_HANDOFF_2026-12-31.md) para decisões, SHAs, gates e próximos passos. Sem backend de produção, persistência ou deploy homologados. Os estados anteriores abaixo são históricos.

**Histórico das entregas até F6d (31/12/2026):** F0–F5.7 concluídas no recorte aprovado.
Servidor HTTP experimental implementado (F6c, loopback e fixtures);
[gate de fechamento](backend/F6C_6_GATE_REVIEW.md) aceito no PR #50,
CI e distribuição verdes, main `eef8f66`. [F6d.0](backend/F6D_0_TYPE_BASELINE.md)
caracterizou tipos existentes; F6d.1a [fronteira interna de listas](backend/F6D_1_LIST_BOUNDARY.md)
integrada no PR #51, main `5bbc8ba`, sem ampliar HTTP.
[Decisões do autor](backend/F6D_1_SURFACE_DECISIONS.md): model, use, list,
optional, result; [anotações explícitas de listas](backend/F6D_1_EXPLICIT_LISTS.md)
integradas no PR #52 (main `8ef811d`). [Declaração de models e preview owned](backend/F6D_1_MODEL_SCHEMA.md)
integrado no PR #53 (main `47e0903`). [Instâncias locais por indentação e leitura de campos](backend/F6D_1_MODEL_INSTANCES.md) integradas no PR #54 (main `146d11b`). [Contratos nominais internos, wrappers locais e módulos vinculados](backend/F6D_1_DOMAIN_LOCAL_PROJECT.md) integrados no PR #55 (main `6cfb161b`): optional/result escalar local, `use`, `pub fn` e chamadas qualificadas via carregador de projeto do Core. [Ponte de domínio checked](backend/F6D_1_CHECKED_DOMAIN_BRIDGE.md) integrada no PR #56 (main `802d121`): o contrato de domínio deriva da assinatura checked e o host usa a mesma allowlist de exportação. [Armazenamento nominal local](backend/F6D_1_NOMINAL_RUNTIME_STORAGE.md) integrado no PR #57 (main `7f328b6`), um slot por instância com identidade e projeção exatas. [Assinaturas nominais explícitas](backend/F6D_1_NOMINAL_FUNCTION_SIGNATURES.md) integradas no PR #58 (main `5ae370b`): parâmetros/retornos de model, retorno por `return` e cópias contabilizadas sem mudar o retorno escalar/lista. [Listas nominais locais](backend/F6D_1_NOMINAL_LISTS.md) integradas no PR #59 (main `b45719b`): declarações explícitas, leitura por índice e iteração sobre binding imutável. [Assinaturas de listas e bindings de retorno](backend/F6D_1_NOMINAL_LIST_FUNCTIONS.md) integradas no PR #60 (main `9fdeb1b`); [dispatch nominal checked](backend/F6D_1_NOMINAL_DOMAIN_DISPATCH.md) integrado no #61 (`c503661`); [codec JSON de domínio](backend/F6D_2_DOMAIN_JSON_CONTRACT.md) integrado no #62 (`6ca4a50`). Wrappers nominais e fixture HTTP composto em drafts #63/#64, com CI verde nos heads anteriores; integração final, carregador no CLI/diretório e CRUD ainda abertos. F6d.1 permanece aberta.
Contratos definitivos, tecnologias de produção, escopo de versões e
métricas dependem de evidência, ADR e aprovação. Não há banco integrado,
backend de produção homologado ou autorização de tráfego externo.
[Estado detalhado](STATE.md) e [fechamento F5](F5_ACEITE.md).

## 1. Identidade

- A linguagem deve ser útil para software comum, inclusive quando não há
  nenhuma tarefa de IA. IA, automação e dados são diferenciais, não
  pré-condições para escrever um programa.
- A aplicação backend deve poder ter regras de negócio e coordenação de
  operações escritas em .abs, com bibliotecas e adapters auditáveis.
- Sintaxe principal simples, forma avançada quando necessária,
  sem duplicar a semântica. Tipagem estática forte, inferência,
  privacidade por padrão e autorização explícita permanecem.
- Competir por utilidade, correção, segurança, ergonomia, desempenho,
  previsibilidade, manutenção, interoperabilidade e ecossistema.
  Igualdade ou superioridade em relação a linguagens maduras é meta,
  não propriedade demonstrada; não há garantia de adoção.
- A superfície deve favorecer tanto desenvolvedores humanos quanto
  ferramentas de IA: regras claras, exemplos válidos, diagnósticos
  acionáveis, documentação consultável e APIs estáveis.

## 2. Trilha principal

A abertura do repositório continua elegível após F5, condicionada aos
gates de publicação e à autorização explícita do autor. Não depende da
conclusão de F6, nem equivale ao lançamento estável. F4b, F4c, F4d e F5
continuam na ordem já definida. F6a (DX) é incremental; F6b (cliente
HTTP e navegador) não substitui a trilha servidor.

| Etapa | Objetivo e entrega mínima planejada | Gate de evidência |
|---|---|---|
| F6c — Servidor HTTP | POC local, roteamento, requests/responses, lifecycle, aplicação organizada; revisar lacunas do núcleo e arquitetura do host. | Servidor de fixture em loopback, parsing e limites, métodos/status, rejeição de entradas inválidas, shutdown e testes negativos. |
| F6d — APIs | Rotas, parâmetros, JSON, contratos tipados, validação, tratamento de erros, documentação de contrato e testes de API. | CRUD de domínio fictício inicialmente em memória; contratos testados, inclusive entradas inválidas e compatibilidade. |
| F6e — Persistência | Banco de dados, consultas parametrizadas, tipos, migrations, transações, tratamento de falha; escolher primeiro adapter por evidência. | CRUD persistente, rollback, constraints, concorrência de acesso aplicável, restart, backups/restauração testados conforme escopo. |
| F6f — Segurança web | Identidade, autenticação, autorização por recurso, integração com capabilities, segredos e medidas de segurança HTTP adequadas; amadurecer controles iniciados em F6c. | Casos não autorizados rejeitados, isolamento e ausência de vazamentos nos testes, threat model atualizado, revisão de dependências. |
| F6g — Operação e performance | Modelo de concorrência/cancelamento, isolamento entre requests, quotas, observabilidade, instalação, empacotamento e deploy. | Testes de carga e falha reproduzíveis, serviço reinicia e encerra adequadamente, recursos limitados, suporte de plataforma explicitado. |
| F6h — Aplicação de referência | Construir um sistema backend completo, preferencialmente um recorte de ERP web com dados fictícios, código de negócio em Absoluta. | Fluxo ponta a ponta por cliente web/API, persistência, autorização, regras de domínio, testes, deploy em ambiente controlado e documentação de operação. |

A segurança começa em F6c (e nos fundamentos atuais), não apenas em
F6f. Protótipos ficam locais e com fixtures até passar pelas avaliações
necessárias; nenhum serviço experimental deve ser exposto a tráfego
não confiável antes disso. Dependências reais entre etapas serão
refinadas por checkpoint, sem implementar todas juntas.

## 3. Recursos para software sustentável

Antes de F6c, identificar lacunas por tarefas representativas e
priorizar o mínimo necessário em fatias verificáveis dentro de F6c–h
ou em F6a quando pertinente. Não são novas sintaxes homologadas:

- Módulos/importação, visibilidade interna por padrão e pub explícito
  (decisão prévia), organização de projetos, resolução e versionamento
  de dependências, builds reproduzíveis.
- Tipos compostos e modelagem de domínio, ausência/erro e propagação,
  coleções adequadas, conversões e precisão quando requeridas.
- Testes de código .abs, biblioteca padrão e documentação de contratos,
  configuração, integração com editor, diagnósticos e depuração.
- Estado de aplicação, lifecycle, ownership/isolamento, concorrência e
  limites. Escolher modelo de execução por correção e experimentação,
  não por imitação de Rust, Go ou JavaScript.
- Interfaces estreitas entre código .abs, host Rust e serviços externos;
  segredos e permissões não pertencem a instruções de IA nem a código
  arbitrário. Erros públicos não devem expor informações internas.
- Distribuição de bibliotecas, política de compatibilidade e migração.
  Registry público, FFI geral, macros, JIT ou VM não são exigências
  automáticas; só avançam mediante necessidade comprovada.

## 4. Comparação antes de cada decisão

Seguir [REVISAO_ESTRATEGICA.md](REVISAO_ESTRATEGICA.md).
Comparar referências relevantes em Python (FastAPI/Django), Rust
(Axum/Actix), Go, Java/Kotlin, C#/.NET e TypeScript/Node, entre outras.
Não presumir versões, comportamentos ou defeitos atuais. Pesquisar
documentação, padrões, código, incidentes e medições na ocasião.
Comparar também opções de bancos de dados, drivers, testes, contratos,
autenticação, deploy e operações, sem aprovar bibliotecas antecipadamente.

Workloads equivalentes: serviço CRUD simples, regras de negócio, dados
inválidos, API autenticada, transação interrompida, carga concorrente,
restart e integração de dados/IA quando o caso exigir. Igualar
invariantes e requisitos de segurança. Registrar:

- esforço de configuração, implementação e manutenção; compreensão,
  diagnóstico, tempo para corrigir falhas e qualidade dos exemplos;
- testes funcionais, erros, segurança, isolamento e recuperação;
- latência, throughput, pico de RAM, startup e recursos sob carga;
- versões, plataforma, cenário, código/fixtures, repetições e limites;
- interoperabilidade, portabilidade, lock-in, dependências e custo.

Para ferramentas de IA, construir tarefas de referência e medir
percentual de programas válidos/corretos, uso apropriado das APIs,
capacidade de corrigir diagnóstico e ausência de efeitos imprevistos.
Publicar exemplos testados e documentação de versão consultável,
inclusive contratos estruturados quando úteis. Não otimizar por
recomendação de um modelo específico nem alegar preferência de mercado
sem evidência.

## 5. Marco de aplicação e release

O ERP é um teste de realidade, não toda a definição da linguagem.
Selecionar um domínio pequeno (por exemplo clientes, produtos e pedidos
fictícios) com regras de negócio, validação, autenticação/autorização,
persistência e interface web consumindo a API. Frontend pode usar
tecnologia web existente; adapters de infraestrutura são permitidos,
mas as regras e o backend demonstrado não serão substituídos por uma
aplicação Python/JS/Rust escondida. Usar dados fictícios, sem operação
financeira real. Validar opções de deploy; Vercel é objetivo do autor
a investigar, não suporte prometido.

F6c–h integram o caminho principal antes da estabilização geral F7.
A baseline anterior definiu o mínimo 1.0 como S3, S4 e S6, com browser
experimental condicional. Recomenda-se tornar obrigatório um recorte
backend validado para a versão estável anunciada como linguagem backend;
homologar o escopo exato e os gates de 1.0 com o autor antes de
congelar a versão em F7. Não confundir código público após F5 com
backend estável, nem equiparação funcional com paridade total de
ecossistema ou maturidade de concorrentes.

Não alterar a próxima tarefa técnica, os gates de segurança
existentes, a arquitetura Core/CLI ou a linguagem atual por esta decisão.


## Decisão de sequência — 28/12/2026

O autor aprovou um ciclo obrigatório [F5.7 — aperfeiçoamento e desempenho](F5_7_APERFEICOAMENTO.md) após a integração de IA e o aceite S4, antes de iniciar construção de APIs e backend. A trilha F6c–h permanece aprovada; este novo gate reforça o núcleo, os limites de efeitos e os adapters existentes sem ampliar o escopo funcional. DX incremental pode continuar, mas a implementação do servidor e das APIs aguarda o aceite do ciclo.
