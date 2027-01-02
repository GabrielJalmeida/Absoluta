# ABSOLUTA — PROJETO FINAL
## Especificação mestre de produto, linguagem e engenharia de software

**Checkpoint F6g.5 (02/01/2027):** F6g.4 homologada (#106, merge `fac8527`, 21/21 obrigatórios e 4/4 preview; dois ZIPs verificados, 828 hashes de membros, quatro ciclos reais, 18 operações HTTP). [F6g.5 — gate final experimental](backend/F6G_5_FINAL_GATE_REVIEW.md) candidata: evidências F6g.0–4 consolidadas, regressão de dois processos simultâneos independentes, preservação de peer após stop, recusa de mistura do pacote experimental em CLI ZIP/tar/instalador, auditorias e pendências explícitas. 17 testes Python locais e quatro sessões do binário Linux anteriormente homologado passaram; exigir novo CI 21/21, preview, marcadores e artefatos de ambos SO e árvore exata antes de fechar. Executor A provisório, sem nova sintaxe/dependência/deploy. F6h ERP de referência apenas após aceite experimental e deliberações próprias.

**Checkpoint F6g.2b (02/01/2027):** F6g.2a integrada (#103, merge `5afa700`, 21/21 obrigatórios e 4/4 preview, 250 observações release validadas). No Windows, tempo de supervisor 0,169–0,252 ms, probe TCP pós-stop 2,006–2,023 s; causa do atraso isolada ao probe nestes ensaios, mecanismo de SO não determinado. [F6g.2b — perfil PostgreSQL](backend/F6G_2B_POSTGRES_PROFILE.md) integrada pelo PR #104: 45 amostras validadas na fixture descartável Linux, saúde/listagem/atualização, pares concorrentes same-scope, perda de resposta após commit, latch bloqueado, observador independente, limpeza explícita e escopo B intacto. Gates 21/21 e marcador release válido confirmados antes do merge. Sem mudança de sintaxe, dependências, contrato público, quota, pooling ou deploy.

**Checkpoint F6g.2a (02/01/2027):** F6g.1 integrada (#102, merge `64c92f8`, 21/21 obrigatórios e 4/4 preview; árvore equivalente; testes HTTP observados Linux/Windows debug/release aprovados). [F6g.2a — carga, falha e shutdown](backend/F6G_2A_LOAD_FAILURE_PROFILE.md) integrada no PR #103: perfil pareado opt-in versus padrão, 12 ondas de saturação, timeout de corpo incompleto antes de dispatch, integridade e recuperação, medição separada do supervisor e do probe TCP pós-stop. CI obrigatória 21/21 e dois marcadores release validados. PG real, falhas pós-dispatch e demais recortes F6g.2 seguem separados. Sem nova sintaxe, dependências, contrato público, mudança de limites ou deploy.

**Checkpoint F6g.1 (02/01/2027):** F6g.0 integrada (#101, merge `79d8e0a`, 21/21 gates e 4/4 preview, árvore idêntica ao head validado); 176 observações Linux/Windows e anomalia de shutdown Windows ~2 s, sem causa determinada. [F6g.1 — observabilidade host-only](backend/F6G_1_HOST_OBSERVABILITY.md) integrada pelo PR #102: métricas agregadas, opt-in, por instância, sem rota de métricas ou dados de clientes. Aceite confirmado com 21/21 gates e árvore equivalente. Próximo recorte: carga/falhas e caracterização do shutdown. Sem nova sintaxe, mudança de contrato público ou deploy; gates de segurança pré-produção permanecem.

**Checkpoint F6g.0 (01/01/2027):** F6f experimental concluída (#97–100); #100 merge `95ab646`, 21/21 obrigatórios e 4/4 preview, árvore idêntica ao head testado. [Entrada F6g.0 — baseline operacional](backend/F6G_0_OPERATION_BASELINE.md) em validação: HTTP local de domínio, 88 observações por execução, catálogo fictício, leitura/atualização, saturação controlada, health, busy e shutdown/restart; CI coleta amostras brutas em Linux/Windows release. Nenhuma alteração de sintaxe, runtime, quota, dependência, contrato público ou deploy. Pendências pré-produção F6f permanecem. Exigir 21/21 e dois marcadores antes do merge.

**Checkpoint F6f.5 (01/01/2027):** F6e encerrada no recorte local (#94–96); F6f.0–4 integradas (#97–99), cada PR com 21/21 jobs obrigatórios; main base `f78ea1f` (árvore exata de #99). [Revisão final F6f.5](backend/F6F_5_FINAL_GATE_REVIEW.md): threat model atualizado, dois audits revistos, quatro versões yanked registadas como pendência de manutenção e três regressões negativas adicionais. **F6f experimental somente concluída quando o PR F6f.5 estiver mergeado com 21/21 gates estritos no head exato e árvore equivalente.** Autenticação real, ACL/RLS, egress, TLS, credenciais e listener autenticado permanecem gates pré-produção. F6g é o próximo recorte após o aceite. Nenhuma nova sintaxe ou contrato público.

**Checkpoint F6e.2d (01/01/2027):** [Revisão final da persistência experimental](backend/F6E_2D_FINAL_GATE_REVIEW.md). F6e.1a–1f e F6e.2a integradas; #94 (journal/restore), #95 (checked/reconciliação) e #96 (outbox e gate) são candidatos sucessivos. Prova preliminar completa #96 454/454 dirigidos (286 Linux, 168 Windows), 3/3 probe. **A F6e só fica concluída quando os três PRs estiverem mergeados com 21/21 jobs estritos no SHA exato** (ver relatório e situação dos PRs). Esta condição, quando cumprida na main, abre F6f — autenticação/autorização/segurança web, ainda sem sintaxe ou contrato público aprovado. Sem deploy, dados reais ou promessas de produção.


**Checkpoint de retomada (31/12/2026):** F0–F5.7 concluídas no recorte aprovado; F6c servidor HTTP experimental local concluída (#50). F6d em andamento. Main de código `6ca4a50`: funções/listas nominais, dispatch checked e codec JSON estrito integrado (#60–62). Optional/result nominais (#63) e fixture HTTP composto (#64) têm CI verde em seus heads originais, mas permanecem drafts não integrados. A pausa é documental: reconciliar e validar os PRs em ordem, sem iniciar CRUD ou novas decisões não homologadas. Consulte o [checkpoint de retomada completo](backend/F6D_HANDOFF_2026-12-31.md) para decisões, SHAs, gates e próximos passos. Sem backend de produção, persistência ou deploy homologados. Os estados anteriores abaixo são históricos.

**Atualização de checkpoint (28/12/2026):** F5.5 multiprovedor e F5.6 gate CI integrados. O [parecer de F5](F5_ACEITE.md) registra a revisão funcional, perfil de desempenho e respectivos limites. O autor decidiu preparar documentação e publicação após F5, antes de iniciar F6 backend/API. Este marco não publica o repositório, não homologa novas sintaxes e não prova servidor de produção. Os registros anteriores abaixo são históricos.

**Versão documental:** baseline 4.0 — checkpoint F4c.2b aprovado (74c5345), F4c.3a validada localmente, F4c.3b validada e CI verde em bcb9e69; F4c.4 aprovada, 0fc984c e CI #4 verde; F4c.5 benchmark aprovado, aceite S3/CI #5 aprovados (3ffbf24); F4d.1 aprovada (19/19 debug e release offline, Clippy Windows); F4d.2 e F4d.3 aprovadas no Windows (888/925 e 907/950 ativos padrão/experimental, respectivamente); CI #6 verde no commit c140d6d; arquitetura e ampliação estratégica backend preservadas.\
**Data:** 19/12/2026 (baseline); atualização: 27/12/2026.\
**Autor e autoridade de decisão:** Gabriel José de Almeida.\
**Natureza:** linguagem autoral de propósito geral com vocação backend, implementada em Rust, orientada a intenções, automação e dados, com IA explícita.\
**Estado atual:** F4c.2b concluída no commit 74c5345, 811/837 testes ativos padrão/experimental em debug e release offline, zero falhas, CI Windows/Linux aprovada conforme logs/captura do autor. F4c.3a aprovada localmente (829/855 ativos padrão/experimental em debug/release, 1 ignorado, zero falhas, fmt/check/Clippy aprovados). F4c.3b integra tabelas ao evaluator e simulação autorizada, aprovada localmente no Windows (847/873 ativos padrão/experimental, debug/release offline, zero falhas, um ignorado por configuração, check/Clippy e demonstração aprovados); commit bcb9e69, CI #3 Success em 5m44s; F4c.4 introduz somente CSV real experimental, aprovada no Windows (851/888 ativos padrão/experimental por modo debug/release offline, zero falhas, um ignorado por configuração; smoke real, check, Clippy e build release experimental aprovados; inventário de dependências e cargo audit exit 0). Commit/push 0fc984c e CI #4 verde em 6m21s; F4c.5 benchmark Windows aprovado (126/126 amostras, 16/16 probes, 12 testes do harness), aceite S3/CI #5 aprovados (3ffbf24); F4d.1–3 aprovadas localmente conforme logs do autor; F4d.3: 907/950 ativos padrão/experimental por configuração debug/release, zero falhas, 1 ignorado, exit 0 em duas rodadas, smoke real e simulação aprovados. Commit/push e CI #6 verde no commit c140d6ds de confirmação. Revisão integral de licenças antes de publicação. Build padrão continua bloqueada.

**Checkpoint anterior:** 27/12/2026: Windows local E05.8 — cargo fmt, cargo check padrão e Clippy padrão/experimental aprovados; release offline 757 ativos padrão e 783 com feature, zero falhas, 1 symlink ignorado por suite; adapter_api 27/27 (incluídos nos 783). Debug integral, fmt --check, symlink separado e builds release separados não constam do log local; CI #1 posteriormente verde nos dois jobs obrigatórios, sem logs individuais nesta revisão. CI aprovada pelo autor em 27/12/2026: automatizar Windows/Linux no GitHub Actions para cada push em main e PR para main; macOS opcional sob execução manual. Workflow e smoke sintético versionados em 6763265. CI #1: Success (Ubuntu 24.04 e Windows 2025, macOS opcional não executado, 4m05s), conforme captura do autor; logs individuais e FS dos runners não acessíveis. Kali permanece para testes específicos de segurança/FS. Repositório privado e feature de arquivos continuam restritos. Ver docs/CI.md.

**Evidência anterior:** E05.7: revisão d667788, Windows x86_64 MSVC (NTFS nas unidades do repositório e temporário) e Kali Linux x86_64 GNU (ext4, temporário de testes em ext4; /tmp do sistema em tmpfs); suites debug/release offline e builds padrão/experimental, fmt/check/Clippy aprovados. Windows: 751 ativos padrão e 770 com feature, um symlink ignorado e aprovado separadamente duas vezes; Linux: 751/770 ativos, nenhum ignorado. Três demonstrações Windows e uma Linux completas; cmp confirmou igualdade dos bytes no Linux. Resultados são locais, não auditoria independente. E05.8 implementada, aprovada como decisão de desenho pelo autor em 26/12/2026: arquivamento explícito, apenas lotes de 16 runs selados conhecidos; originais preservados, IDs monotônicos por store, 16 lotes arquivados + até 16 ativos (272 no total). Sem rotação, remoção, recuperação ou replay automáticos. CI Windows/Linux verde no resumo; avanço experimental restrito aprovado pelo autor; promoção pendente; nenhuma promoção à build padrão.

**Histórico de checkpoints:** F0–F4a concluídas tecnicamente no Windows, 454 testes debug/release offline e commit/push 09365ec. F4b.1a validada: 470 testes debug, fmt, check, Clippy e relatório JSON. F4b.1b validada no Windows: capacidades de console, preflight e host autorizado, 485 testes release offline, Core debug 400/400 no trecho final, Clippy e build release offline aprovados. Commit/push F4b.1 confirmados: a801ef0. F4b.2a verificada em debug: política TOML de console e budgets, 508/508 testes aprovados, fmt/check/Clippy e execução manual. F4b.2b verificada: 523/523 testes release offline (416 Core + 107 CLI), 416/416 Core debug no trecho recebido, Clippy e build release offline aprovados; escopos lexicais sem I/O real. Fmt/check finais e commit/push F4b.2 confirmados: 6cdf580. F4b.3 verificada em debug: 549/549 testes, fmt/check/Clippy e exemplos manuais aprovados; release cumulativo com F4b.4a aprovado. F4b.4a verificada no Windows: 560 ativos debug/release offline, 1 symlink ignorado no padrão e aprovado separadamente em debug; build release aprovado. F4b.4b verificada em debug Windows: 572 ativos (432 Core + 140 CLI), symlink aprovado separadamente e fmt/check/Clippy, dois bloqueios de rename erro 32 observados; aprovação Windows confirmada pelo autor; Linux pendente. F4b.4c aprovada pelo autor no Windows: orçamento cumulativo, 584 ativos previstos (440 Core + 144 CLI), 1 ignorado Windows; aprovação Windows confirmada pelo autor; logs detalhados indisponíveis. F4b.4d verificada: 590 ativos release offline Windows (440 Core + 150 CLI), 1 symlink ignorado; alvo 29 ativos debug, Core 440 debug no trecho, Clippy/build release aprovados. F4b.5a verificada em release Windows: 600 ativos (440 Core + 160 CLI), 1 ignorado, Clippy/build release aprovados. F4b.5b verificada em release Windows: 613 ativos (448 Core + 165 CLI), 1 ignorado; fmt/check/Clippy aprovados após correção; E05 pendente. F4b.6a verificada em release offline Windows: 630 ativos, 1 ignorado, Clippy e check JSON aprovados. F4b.6b verificada em release Windows: 650 ativos, 1 ignorado, Clippy/build release aprovados após correção. F4b.6c verificada: 664 ativos release offline Windows, Core debug 493 no trecho, 1 ignorado, Clippy/build release/check exemplos aprovados. F4b.6d verificada: 679 ativos release offline Windows, 1 ignorado, Core debug 508 no trecho, Clippy/build release aprovados. F4b.6e verificada: 694 ativos release offline Windows; E05.1 verificada: 705 ativos release offline Windows; E05.2 verificada: 719 ativos release offline Windows, 1 ignorado, Clippy/build aprovados; E05.3 verificada: 732 ativos release offline Windows, 1 ignorado, build aprovado; E05.4 verificada: 746 ativos release offline Windows, 1 ignorado e build aprovado; E05.5 validada no recorte local observado: adapter Rust não padrão, 683 ativos nos resumos visíveis (749 previstos), 3/3 testes de API com feature, Clippy aprovado padrão/com feature. E05.6 validada no recorte local observado: 683 ativos nos resumos visíveis (750 previstos), 10/10 API/CLI com feature, check/Clippy/build experimentais e build release padrão aprovados. E05.7 validada no recorte Windows comprovado: execução controlada apenas na build experimental; 751 ativos padrão e 770 com feature em release offline; teste de symlink separado aprovado; 20/20 no alvo adapter_api; três execuções manuais independentes completas; gate E05 pendente; commits F4b.3/4a/4b/4c/4d/5a/5b/6a/6b/6c/6d/6e pendentes. Último commit remoto confirmado: 6cdf580. Spec 0.1-draft; versão 0.1.0. Ver docs/STATE.md.\
**Horizonte estratégico:** 2026–2029 (indicativo, não promessa).

**Diretriz permanente do autor (26/12/2026):** aprender com acertos e falhas de tecnologias existentes, pesquisando fontes, medindo resultados equivalentes e testando alternativas antes de decidir arquitetura/sintaxe; aplicar a dados, IA, consumo e construção de APIs, visualização e outros domínios relevantes. Excelência demonstrada em critérios explícitos, sem alegação de superioridade universal. Ver [REVISAO_ESTRATEGICA.md](REVISAO_ESTRATEGICA.md).

**Como ler esta revisão:** §2.6, §5 (regras atualizadas), §14 F4a e docs/F4a_DECISOES.md prevalecem sobre propostas anteriores incompatíveis de S2. As auditorias, propostas condicionais e checkpoints históricos são preservados como histórico, não evidência de implementação. Não confundir execução local com release estável, certificação de segurança ou suporte multiplataforma.

> Código quando há certeza. IA quando há interpretação. Absoluta para unir os dois.\
> Expressar a intenção. Manter o controle.

## Sumário

1. [Decisão central](#1-decisão-central)
2. [Auditoria e estado real](#2-auditoria-e-estado-real)
3. [Visão de produto](#3-visão-de-produto)
4. [Princípios e requisitos](#4-princípios-e-requisitos)
5. [Especificação da linguagem](#5-especificação-da-linguagem)
6. [Arquitetura e contratos internos](#6-arquitetura-e-contratos-internos)
7. [CLI e diagnósticos](#7-cli-e-diagnósticos)
8. [Capacidades e dados](#8-capacidades-e-dados)
9. [IA explícita](#9-ia-explícita)
10. [Navegador e interoperabilidade](#10-navegador-e-interoperabilidade)
11. [Segurança e resiliência](#11-segurança-e-resiliência)
12. [Tecnologias e fundamentação](#12-tecnologias-e-fundamentação)
13. [Qualidade e testes](#13-qualidade-e-testes)
14. [Trilha operacional](#14-trilha-operacional)
15. [Governança e continuidade](#15-governança-e-continuidade)
16. [Análise de riscos](#16-análise-de-riscos)
17. [Evolução e entrega](#17-evolução-e-entrega)
18. [Decisões e experimentos](#18-decisões-e-experimentos)
19. [Referências técnicas](#19-referências-técnicas)
20. [PROTOCOLO DE INICIALIZAÇÃO DO PROJETO COM IA](#20-protocolo-de-inicialização-do-projeto-com-ia)
21. [Auditoria final](#21-auditoria-final)

# 1. Decisão central

Absoluta será uma **linguagem de propósito geral com vocação backend, superfície intencional simples e núcleo determinístico, estaticamente tipado por inferência local**, útil para desenvolver software comum, automação e dados. Expressa cálculos, algoritmos e workflows sem modelos de IA. Quando há interpretação semântica, invoca intenção de IA explícita; resultados são validados e controlados independentemente do fornecedor.

O diferencial não é “Python com menos caracteres”, um chatbot, nem apenas biblioteca de funções. É compor operações úteis com vocabulário estruturado, baixa cerimônia, inspeção de ações, autorização externa e tratamento honesto da incerteza. O iniciante não precisa conhecer Result<T,E>, lifetimes, schemas JSON ou protocolos de navegador, mas o motor respeita essas fronteiras.

Preservar o design da v3.1 em duas camadas é decisivo: não transformar Absoluta em clone de Rust/TypeScript, nem supor que uma frase intuitiva já define semântica. O §5 especifica uma superfície de intenções extensível, com uma única interpretação. O §18 define experimentos antes do congelamento.

**Autoridade:** Gabriel. A missão delegou arbitragem técnica, não homologação de cada nova sintaxe. Este documento é referência única após sua aprovação em F0; fontes originais são evidência histórica, não dependências. Estados de decisão: A = aceito no plano histórico; R = recomendado nesta baseline, sujeito à aprovação geral; P = provisório com teste; O = aberto; D = diferido; X = rejeitado no escopo. Estados de entrega, independentes: PLANEJADO, IMPLEMENTADO, VERIFICADO (evidência registrada e delimitada), BLOQUEADO. Não se inventam resultados.

Ordem: correção/segurança/autoria → semântica definida → facilidade de uso sem ocultar consequências → valor implementado → manutenção → otimização baseada em medição.

| Nível | Evidência de sucesso | Não confundir com |
|---|---|---|
| S0 fundação | Workspace reproduzível, CLI | Linguagem |
| S1 fatia | Arquivo .abs real analisado, executado e testado | MVP útil |
| S2 núcleo | Valores, expressões, controle, funções e listas | Plataforma completa |
| S3 MVP de valor | Ler tabela, validar/filtrar, salvar sob permissões, falhar com segurança | Automação irrestrita |
| S4 diferencial | IA explícita fake/replay offline e modelo real avaliado | Garantia de verdade |
| S5 automação | Navegador controlado com autorização e reconciliação | Sandbox |
| S6 release | Instalação, compatibilidade, segurança e testes | Liderança de mercado |

O mínimo de produto 1.0 da baseline original é S3 + S4 + S6. Em 26/12/2026, o autor aprovou backend como caminho principal, com F6c–F6h antes da estabilização geral F7; ver [ROADMAP_BACKEND.md](ROADMAP_BACKEND.md). O recorte backend obrigatório para 1.0 deve ser homologado antes de congelar o release. A recomendação é exigir o recorte funcional validado para anunciar uma versão estável backend. A abertura pública após F5 continua condicionada aos gates de §17.4. S5 é ambição importante, mas **não bloqueará 1.0 se não atingir segurança**; nesse caso será experimental separado. S3/S4 insuficientes bloqueiam 1.0. Essa mudança explícita em relação ao roadmap evita que a maturidade de um adapter defina a da linguagem.

# 2. Auditoria e estado real

## 2.1 Inventário

ABSOLUTA_FINAL_ANALYSIS.zip contém um ZIP interno (ABSOLUTA_ANALYSIS.zip) e três consolidações externas. Foram encontradas **10 entradas Markdown, 9 conteúdos distintos**. Os dois planos v2.4 têm 120.716 bytes e SHA-256 idêntico: 182cfa61d2d9a5edaf976483a66c81128b6f5b69e39f131fe04a801ecf3c4db6. Não constituem cópia truncada, ao contrário da afirmação v3.0/v3.1. Não há implementação oficial no ZIP.

| ID | Arquivo original | Finalidade e limitações |
|---|---|---|
| M1 | ABSOLUTA_MASTER_PLAN_2026_2029_v2.4_RUST.md | Plano autoral de continuidade (41 seções): constituição, história, arquitetura, protótipos, riscos, metodologia, estado. |
| M1b | ABSOLUTA_MASTER_PLAN_2026_2029_v2.4_RUST__02.md | Duplicata byte a byte; não conta como fonte independente. |
| R1 | ABSOLUTA_ARCHITECTURE_REVIEW_CLAUDE-SONNET-5.5_2026-12-17_BLOCO_A.md | Diagnóstico minucioso; só Bloco A recebido, não B–I nem pesquisa externa. |
| R2 | absoluta_architecture_review_gemini_2026_12_17_md.md | Avaliação A–I, comparativos, casos, componentes, segurança, fases; declara ausência de navegação em tempo real. |
| R3 | ABSOLUTA_ARCHITECTURE_REVIEW_GPT-6_2026-12-17.md | Blueprint, contratos, benchmarks propostos, cenários, referências; não inspecionou código nem fez provas/benchmarks próprios. |
| R4 | ABSOLUTA_ARCHITECTURE_REVIEW_Grok_2026-12-17.md | A–I, dinâmica-first, adapters e roadmap; fontes parcialmente incompletas. |
| R5 | ABSOLUTA_ARCHITECTURE_REVIEW_Perplexity_2026-12-17.md | A–I condensado, base recebida por essa IA terminava em 41.6, pesquisa delimitada. |
| C1 | ABSOLUTA_UNIFIED_ARCHITECTURE_BASELINE_v1.0.md | Auditoria minuciosa, síntese das 5 revisões, 45 ADRs candidatos, 9 dúvidas experimentais; proposta não aprovada. |
| C2 | absoluta_architecture_blueprint_v3_0.md | Arbitragem: estática, chaves, AST, needs, AiOutcome, dois crates; superfície muito próxima de Rust. |
| C3 | absoluta_architecture_blueprint_v3_1.md | Identidade de duas camadas, inferência de permissões, erros internos e intenções simples; candidato, não implementação. |

Método: inspeção estrutural dos arquivos e cruzamento de seus conteúdos, decisões, propostas, riscos, contratos e checkpoints com C1, que registra leitura integral das sete entradas internas. Os arquivos extensos foram examinados por seções e pontos de decisão relevantes; não se afirma que cada linha ou referência de todas as revisões foi independentemente revalidada. Pesquisa externa adicional concentrada nas decisões de maior impacto. As recomendações não ganham autoridade por quantidade de IAs concordando.

## 2.2 A–E: contribuições por documento

A positivas; B negativas (rejeitar/corrigir); C problemas potenciais; D oportunidades; E inconclusivas.

| Fonte | A | B | C | D | E / destino |
|---|---|---|---|---|---|
| M1/M1b | P1–P12, intent-first, progressividade, separação Rust/linguagem e IA, 18 protótipos, aprender fazendo, autoria, estratégia | Corrigir cinco crates, S1 supostamente satisfeito, confidence e códigos divergentes | Quatro projetos em um, pausa infinita, cronograma sem capacidade | Fatias verticais, segurança cedo, estudo just-in-time | Sintaxe, tipos, memória, Git, horas/semana, caso de dados; §§5,14,15 |
| R1 | Auditoria de contradições, effects precoce, procedência, pedido vs grant | Não atribuir revisão B–I ausente | Auto-grant, dados sem tipo, risco de toolchain dupla, códigos instáveis | Registro de falhas, testes de conformidade | Caso real; §§8,11,13 |
| R2 | SourceDb/spans, parser manual, fake/replay, supervisor, modelos de dados, riscos | VM obrigatória, gramática dita regular para aninhamento, COW antecipado; tensão estática/dinâmica | Complexidade especulativa, promessas de determinismo absoluto | Validação em duas etapas, medidas, resource lifecycle | Tipos, browser, async, Decimal, memória; §§5–12 |
| R3 | APIs regulares, resolução, AST, interfaces, grafo e cenários, fases, CLI/erro | Expor toda a complexidade técnica na superfície diária | HIR amplo, dry-run enganoso, custo de duplicar backend | Host injetável, estado incerto, fixtures contratuais | Ergonomia e desempenho; §§5–10 |
| R4 | AST inicial, protocolo, fases, fronteiras e riscos | Dynamic-first/mutabilidade padrão e referências compartilhadas; permissions não concede | Erro tarde em lotes e sidecar inseguro | Inferência local com checagem, adapters opcionais | Modelo de valores e navegador; §§5,8,10 |
| R5 | Açúcar de chamada, regras semânticas, capabilities, fake, custo zero | Dynamic + gradual simultaneamente, tipos complexos cedo | Duas gramáticas, processo confundido com segurança | Sintaxe sem parênteses delimitada | Tipagem e gramática; §§5,8 |
| C1 | Rastreabilidade, fluxo/dependência/deploy distintos, DRY, compatibilidade, 45 ADRs | Não escolher chamadas convencionais ignorando v3.1; não reabrir todas decisões sem limite | ACCEPTED confundido com aprovação; excesso documental | Compactar governança e integrar evolução | Experimentos tipagem/memória/VM; §§14,18 |
| C2 | Arquitetura estática, checked Int, host, Result/Option, erros semânticos | fn, enum, generics, needs no cotidiano; VM/Decimal em fase fixa | Erros incompatíveis com iniciante, cassetes sensíveis | Contrato interno sem impor sintaxe | Gramática e erros; §§5,6,9 |
| C3 | Superfície de intenção, lowering, inferência, fallback | IR tipado antes de types, wildcard e broadcast ambíguos, fallback indistinto | Permissão dinâmica incompleta, verbos crescem, replay vaza dados | Catálogo sem nova regra por verbo, esquema, proveniência e efeito | Validar açúcar, tabela e adapters; §§5,8,9,18 |

## 2.3 Contradições resolvidas

| Conflito | Resolução e justificativa |
|---|---|
| 14/15 crates maduros, “five current crates” x dois oficiais | Dois pacotes e módulos conforme necessário. Fronteira lógica não obriga crate. |
| S1 atingido por greet | Não: primeiro .abs executável é F3. |
| ABS2001 parser, ABS3001 nome indefinido, ABS-DATA-404 | Uma taxonomia por estágio; nome indefinido é frontend, não runtime. |
| Resolver 3 = edição de tudo | Registrar toolchain e edition por manifesto; preferir 2024 se validada [F01–02]. |
| Confidence >= 0.90 x score não calibrado | Não autorizar ações com auto-score; schema, domínio e abstenção. |
| Permissions no código x autorização externa | Inferência de requisitos + teto de política externa + grant e verificação no ato. |
| C2 linguagem convencional x C3 intenção | Preservar intenção visível: açúcar único sobre chamadas regulares; opções avançadas regulares, sem gramática por verbo. |
| Lowering tipado antes de resolução/types | AST superfície → lowering não tipado → resolução → types → representação verificada. |
| Read glob e classify tabela.coluna sem multiplicidade | Read um arquivo; lote explícito futuramente; classificar tabela com coluna e saída nomeadas. |
| Fallback Outros esconde falhas | Categoria legítima ≠ erro; fallback só para abstenção/saída inválida deliberadamente definida, com marca; timeout/cap/custo abortam. |
| Check/dry-run “zero efeitos” absolutos | Check lê a fonte e escreve relatório, sem efeitos do programa. Dry-run estrito não lê dados reais nem executa serviços; para em valor desconhecido. |
| COW escolhido e ciclos impossíveis x closures | Semântica de valor não cíclico; owned/clone primeiro; COW só se perfil justificar. |
| Bytecode fase fixa x AST suficiente | AST referência; VM somente E04 e testes diferenciais. |
| Binário único x Node/browser/LLM | Core nativo e adapters opcionais, instalação explícita. |
| Datas 2027–29 x capacidade solo | Metas indicativas com gates; declarar horas disponíveis, não prometer prazo. |
| Duplicata truncada | Hash igual; não descartar por suposto defeito. |
| Scaffold antigo x oficial | Acervo não oficial; não copiar nem contar como progresso. |

## 2.4 Checkpoint de partida

Registro histórico de 17–19/12/2026; não descreve o estado atual.

Segundo M1 §§2.5,8.1,40, em 17/12/2026 Gabriel criou F:\Projects\absoluta; a sandbox F:\Projects\absoluta-rust-check e o scaffold archive/claude-scaffold-2026-12-08/ são não oficiais. Workspace resolver 3, dois membros (absoluta-core lib, absoluta-cli bin) e dependência local CLI→Core. Core expõe greet(), CLI a chama; cargo check --workspace e cargo run -p absoluta-cli relatados OK, imprimindo Hello from Absoluta Core!. O teste cargo run -p absoluta-cli -- hello.abs mostrou apenas argumentos via std::env::args(), não abriu arquivo. Pausa de arquitetura vigente; VS Code e PowerShell oficiais.

Naquele checkpoint, não comprovados: leitura de .abs, lexer/parser/AST, type checker, evaluator, runtime, testes da linguagem, fmt/clippy, CI, Git/remoto, toolchain/edition/MSRV efetivos, benchmark, licença. O arquivo não inclui repo; verificar em F0. O scaffold histórico tem Number(f64), Text, Bool, None e outras decisões provisórias; não utilizar como implementação oficial.

## 2.5 Checkpoint operacional — 20/12/2026

Evidência: logs do PowerShell, resultados Cargo e capturas de tela compartilhados por Gabriel. Não se trata de execução independente deste documento sobre o repositório local. A baseline 4.0, a spec 0.1-draft e o roadmap F0–F8 permanecem; esta atualização registra fatos, decisões aprovadas e discrepâncias ainda abertas.

| Marco | Evidência confirmada |
|---|---|
| F0 | be15af1 — workspace, Git, toolchain fixada, Rust/Cargo 1.100.1, Edition 2024, resolver 3 |
| F1.1 | 3e1ce66 — CLI help/version, argumentos e streams |
| F1.2 | 736427d — carregamento real de .abs, limite 1 MiB |
| F1.3/F1.4 | bac1949 — SourceFile, Span, diagnósticos e integração; 29 testes |
| F2.1 | 154b099 — lexer e inspeção de tokens; 43 testes |
| F2 completa | b606b43 — parser, AST, lowering, integração, ADR 0001/0002; 98 testes debug/release |
| F3.1 | resolver e catálogo; 107 testes |
| F3.2 | tipos e checker; 125 testes ao final |
| F3.3 | valores, interpretador e host fake; 147 testes ao final |
| F3.4 | CLI check semântico, run explícito/direto; 156 testes debug/release; execução release comprovada; commit f7aa605 |
| F3.5 | 408f234 — diagnósticos JSON versionados e reconciliação de exit codes; 174 testes debug/release |
| F3.6 | c890355 — executable absoluta.exe, ícone incorporado, suporte local VS Code, 174 testes debug/release offline; build release e Clippy aprovados |
| Git remoto | main rastreando origin/main, push confirmado em c890355; working tree limpo antes deste update |

F3.1–F3.4 foram consolidadas em f7aa605, decisões e documentação em 6534bf7, F3.5 em 408f234 e F3.6 em c890355. A conformidade técnica local S1 está verificada; não equivale a release público, auditoria de segurança ou suporte multiplataforma. Remoto: https://github.com/GabrielJalmeida/Absoluta.git; decisão de mantê-lo privado, visibilidade ainda a confirmar pelo autor. Publicação pública somente após F5 e gates aplicáveis de licença, segurança, identidade e autorização. Na data deste checkpoint histórico, F4 não havia sido iniciada; o estado atual está em §2.6. O projeto é de longo prazo, com dedicação variável, sem horas semanais impostas. O primeiro caso de automação (F4c) utilizará CSV com dados fictícios.

### Primeiro programa executado

Arquivo: examples/core/first_program.abs.

~~~abs
show "Hello, World!"
show "Minha primeira linguagem de programação"

total = 10 + 5 * 2
show total

total = total + 10
show total

show "Absoluta" == "Absoluta"
~~~

Saída observada em terminal:

~~~text
Hello, World!
Minha primeira linguagem de programação
20
30
true
~~~

Comprovados: cargo run --quiet -p absoluta-cli -- run examples/core/first_program.abs; cargo run --quiet -p absoluta-cli -- examples/core/first_program.abs; execução direta de target/release/absoluta-cli.exe (histórico F3.4) e target/release/absoluta.exe (F3.6); instalação local por cargo install --path crates/absoluta-cli --locked --bin absoluta e execução absoluta examples/core/first_program.abs. A análise check da CLI resolve nomes e tipos sem emitir saída do programa (Check OK). S1 não exige var/set ou anotação de tipos.

Limitações históricas de F3: S2+ ainda não implementados naquele momento; somente show no catálogo; sem capacidades externas, CSV, IA, browser, módulos, sandbox, flags de autorização, release público ou instalador independente. JSON diagnostics v1 e exit codes S1 implementados e testados; requisitos de efeitos ainda não analisados. O ícone do executável e extensão local VS Code estão versionados; a exibição visual do ícone de .abs no explorador/editor não foi confirmada após configuração. Tooling de linguagem avançado permanece futuro.

## 2.6 Checkpoint operacional — F4a (25/12/2026)

Evidência: logs locais compartilhados pelo autor, arquivos de implementação e exemplos do checkpoint. Não se trata de auditoria independente nem teste desta revisão documental.

| Recorte | Estado técnico |
|---|---|
| Layout, if/else if/else, escopos e booleanos | Verificados em Windows |
| Listas homogêneas, prefixos de tipo, show, len, for | Verificados |
| Interpolação de identificadores | Verificada: 285 testes no checkpoint correspondente (231 Core + 54 CLI) |
| Indexação e atualização de elemento | 313 testes debug |
| Funções próprias, inferência e frames | 384 testes debug; exemplo executado |
| Float finito | 410 testes debug; exemplo executado |
| Entrada interativa ask | 444 testes debug/release, zero falhas; instalação release e exemplo executado |
| RF06 — catálogo central de assinaturas/efeitos | Verificado: show/len, efeitos diretos de ask, assinatura simulada com dois argumentos, sem parser específico e sem builtin de teste na produção |
| Release integral e offline desta revisão | 454/454 testes em release offline e build release offline aprovados |

No encerramento F4a a contagem foi 454 em debug e release offline, não cumulativa entre revisões/modos. cargo fmt --all -- --check, cargo check --workspace --locked, cargo test --workspace --locked, Clippy com -D warnings, cargo test --workspace --release --locked --offline e cargo build --workspace --release --locked --offline aprovados. A instalação anterior do executável e ask interativo foram comprovados em 90336cc; não se presume reinstalação RF06. A branch main e o rastreamento origin/main foram confirmados em 90336cc; versionar a árvore local realmente testada.

Decisões de superfície e limites: [F4a_DECISOES.md](F4a_DECISOES.md), [F4a_LISTAS.md](F4a_LISTAS.md), [F4a_FUNCOES.md](F4a_FUNCOES.md), [F4a_FLOAT.md](F4a_FLOAT.md), [F4a_ASK.md](F4a_ASK.md), [F4a_RF06.md](F4a_RF06.md). F4b em andamento: [análise estática](F4b1_EFEITOS.md) verificada; [autorização de console](F4b1_AUTORIZACAO.md) verificada. F4b.2a verificada em debug: [políticas](F4b2_POLICY.md); F4b.2b verificada: [escopos lexicais](F4b2_ESCOPO_ARQUIVOS.md); F4b.3 verificada em debug: [dry-run](F4b3_DRY_RUN.md); F4b.4a verificada no Windows: [POC leitura](F4b4_LEITURA_POC.md); F4b.4b verificada em debug Windows: [identidade](F4b4_IDENTIDADE.md); F4b.4c: [orçamento cumulativo](F4b4_LIMITES_LEITURA.md) (aprovação Windows confirmada pelo autor; logs detalhados indisponíveis); F4b.4d verificada em release Windows: [limites de trabalho e retenção](F4b4_TRABALHO_FS.md); F4b.5a verificada em release Windows: [escrita nova experimental](F4b5_ESCRITA_POC.md); F4b.5b verificada em release Windows: [journal experimental](F4b5_JOURNAL.md); F4b.6a verificada: [superfície read/save](F4b6a_SUPERFICIE.md); F4b.6b verificada: [simulador de arquivos](F4b6b_SIMULACAO.md); F4b.6c verificada: [read binding e proveniência](F4b6c_READ_BINDING.md); F4b.6d verificada: [dry-run de arquivos](F4b6d_DRY_RUN_ARQUIVOS.md); F4b.6e verificada: [simulate/--with](F4b6e_SIMULATE.md). Diretriz permanente aprovada pelo autor: [excelência e revisão estratégica](REVISAO_ESTRATEGICA.md) incluindo dados, IA, consumo de APIs, construção de APIs/servidor e visualização; [dados e visualização](REVISAO_ESTRATEGICA_DADOS.md).

# 3. Visão de produto

| Complexidade | Exemplo | Resposta |
|---|---|---|
| Essencial | Critério de validade de cliente | Regra de domínio explícita, não escondida |
| Acidental | Parsing CSV, opções, conversão, fechamento de arquivos | Intenção reutilizável com contrato |
| Interpretativa | Classificar mensagem ambígua | IA marcada, schema, domínio, abstenção |
| Operacional | Permissões, falha parcial, repetição | Host, preflight, quotas, registro e reconciliação |

Público: Gabriel, estudantes, desenvolvedores de backend, software, automação e dados; depois equipes e usuários técnicos de PMEs. Aplicações sem IA devem ser plenamente úteis; IA é explícita e opcional por programa. Promessa: menos infraestrutura manual sem perder controle. Métrica norteadora: conclusão de tarefa real comparada a alternativa Python equivalente, incluindo configuração, erros, correção e segurança, não apenas linhas. Ainda não há evidência de vantagem/adoção.

| Área | S1/S2 | S3 MVP | S4/1.0 | Depois |
|---|---|---|---|---|
| CLI, parser, resolução, types, AST evaluator | Obrigatório | Manter | Estabilizar | Evoluir |
| Int, Bool, Text, Unit | S1 | Sim | Sim | — |
| Float finito condicionado a E03, listas, if, for, funções simples | S2 | Sim | Sim | Generics/ADTs usuário |
| Tabela, schema, read/filter/save CSV | Não | Obrigatório | Sim | Streaming |
| JSON e leitura XLSX | Não | Pós CSV, antes S4 | Básico validado | Edição/formatação XLSX |
| Decimal/Date | Não | Se caso exigir | Condicional | Tipos de domínio |
| IA classificação | Não | Não | Fake/replay/local obrigatório | Extract/summarize, avaliação própria |
| HTTP/browser | Não | Não | Experimentais após S4 | Mais integrações |
| TextMate VS Code | Após S2 | Opcional | Documentado | LSP/debugger |
| Módulos e organização de projetos | Não | Não | Mínimo necessário para F6c–h, após E11 | Evolução de pacotes |
| Servidor HTTP, APIs, persistência e backend | Não | Não | Caminho principal F6c–h; recorte stable a homologar | Ecossistema e escala |
| VM, GC, async, WASI, JIT | Não | Não | Não obrigatório | Prova medida |
| Marketplace, IDE e agente livre | Fora | Fora | Fora | RFC de produto |

Cenários de referência:
1. Puro: cálculo, saída e erros de nome/tipo/divisão.
2. Dados: ler clientes, filtrar ativos, salvar relatório sem overwrite; strings/caminhos PT-BR, campos vazios, cabeçalho inválido e arquivo bloqueado.
3. IA: classificar chamados mantendo ID e estado, queda de provedor, output inválido, abstenção, orçamento.
4. Browser: app local de teste, campo explícito, preview e submissão separada; ambiguidade falha.
5. Híbrido: dados + interpretação + ação supervisionada, nunca modelo escolhe autoridade.
6. Backend: aplicação completa com regras em .abs, API, persistência, autorização, testes e operação; ERP fictício como referência em F6h.

Não construir inicialmente: linguagem natural irrestrita, drivers universais, processamento arbitrário de PDFs, agentes que executem ferramentas sem autorização, shell arbitrário, desktop universal, reflection, macros, herança, multithreading exposto, FFI não confiável, IDE própria. Se S3/S4 não trouxerem diferencial, alternativa futura (depende de aprovação): biblioteca/CLI segura reaproveitando runtime, sem pivô silencioso. Visão geral de longo prazo permanece.

Identidade visual: A geométrico entre barras |A|, convergência interna, grafite #0E1116, branco quente #F3F2EE, âmbar #FFB347, confiável e não cyberpunk. Não é marca liberada. Keywords em inglês, material de aprendizado PT-BR.

# 4. Princípios e requisitos

## 4.1 Constituição preservada

| P | Princípio | Verificação |
|---|---|---|
| P1 | Intenção primeiro | Comparar tarefas e ler exemplo |
| P2 | Explicitude progressiva | Mesma chamada, opções adicionais |
| P3 | Determinismo por padrão | Mesmo programa/inputs/limites; teste offline |
| P4 | IA onde há interpretação | Fluxo puro não chama modelo |
| P5 | Inteligência explícita | Check aponta IA, grant externo |
| P6 | Defaults simples/controle | Negativos e opções sem magia |
| P7 | Leitura humana | Gramática delimitada, diagnóstico |
| P8 | Inspeção | Check/explain/dry-run honestos |
| P9 | Independência | Fake/replay/local sem mudar script |
| P10 | Automação segura | Menor privilégio, ações consequentes separadas |
| P11 | Estabilidade | ADR + testes compatibilidade |
| P12 | Aprender construindo | Gabriel explica fluxo e revisa diff |

## 4.2 Requisitos rastreáveis

| ID | Requisito | Critério de aceitação | Gate |
|---|---|---|---|
| RF01 | CLI lê fonte UTF-8 | Real, ausente, inválido, limite e caminho com acento | F1 |
| RF02 | Lexer/parser determinísticos com spans | Golden tokens/AST e negativos sem panic | F2 |
| RF03 | Resolver nomes e tipos antes de efeito | Nome ausente e "10" + 5 falham em check; host spy vazio | F3 |
| RF04 | Executar bindings, expressões, show | Primeiro .abs gera stdout esperado; check não executa | F3 |
| RF05 | Controle, funções, listas, atribuição por = | Programas e negativos normativos | F4a |
| RF06 | Intenções configuráveis via catálogo | Nova segunda intenção sem parser específico | F4a/F4b |
| RF07 | Inferir efeitos conservadoramente | Literal/dinâmico/ramificação, não grant | F4b |
| RF08 | Autorização filesystem | Negado sem grant, path fora/link/junction/overwrite | F4b |
| RF09 | Check/dry-run sem efeitos do script | Host spy; fixture ausente = incompleto | F4b |
| RF10 | CSV com schema, transformação, saída | Dados sujos, limites, saída existente e erro | F4c |
| RF11 | JSON/XLSX restritos | Fixtures encoding, sheet, fórmulas, expansão ZIP | F4d |
| RF12 | Classificação IA validada | Fake/replay, inválido, abstenção, timeout, custos | F5 |
| RF13 | Providers substituíveis | Mesmo script fake/replay/local real; não prometer resultado semântico idêntico | F5 |
| RF14 | Erros estáveis | Código/span/mensagem/exit/stderr, JSON | F3+ |
| RF15 | Browser supervisionado | App local, ambiguidade, crash/timeout, submit autorizado | F6b experimental |
| RF16 | Distribuição | Binário roda em ambiente sem Rust, docs/hashes | F7 |
| RF17 | Spec e testes alinhados | Exemplos normativos em corpus; mudança sincronizada | F2+ |
| RF18 | Editor | Gramática TextMate para sintaxe real; LSP condicional | F6a |
| RF19 | Recuperação | Estado conhecido/incerto; sem retry destrutivo | F4b+ |
| RF20 | Dados e segredos | Entrada não confiável não vira autoridade; logs/envio negados | F4b/F5 |

**Evidência S1 no checkpoint F3:** RF01–04 têm implementação e testes locais correspondentes; RF14 tem cobertura S1 de códigos, spans, streams, status e JSON v1, sem pretender cobrir as extensões futuras. RF17 tem cobertura inicial via testes/fixtures, sem corpus completo formalizado. Executável release e instalação local via Cargo foram comprovados, não RF16 em ambiente limpo sem Rust. Os demais requisitos continuam nos respectivos gates; check semântico não implica dry-run/policy.

## 4.3 Não funcionais (metas, não resultados)

- RNF01: Core não abre FS/sockets/processos; inspeção de dependências e host fake.
- RNF02: medição release em hardware registrado. Metas iniciais propostas: hello < 1 s, CSV local 10 mil linhas < 5 s (sem IA/navegador); variação acima de 20% da mediana da baseline exige investigação. Timebox e ajuste conforme benchmark/controlar ruído.
- RNF03: limitar fonte, tokens, profundidade, passos, buffers, linhas, chamadas, custo/tempo. Limites lógicos não são garantia absoluta de memória do processo.
- RNF04: entradas erradas sem panic; saídas claras; limpeza em falhas; atomicidade conforme FS; não alegar transação distribuída.
- RNF05: deny by default, nenhuma autorização do script; bypass confirmado bloqueia release.
- RNF06: Windows ambiente inicial; Linux CI; macOS só anunciar com testes. Confirmar requisitos de OS atual.
- RNF07: core/conformance/testes padrão offline após obter dependências; nenhum serviço pago obrigatório.
- RNF08: sem telemetria obrigatória, credenciais versionadas ou gravação bruta por padrão.
- RNF09: dois crates, mudança compreensível por autor solo.
- RNF10: versões CLI/spec/protocolo/policy separadas; migrações.
- RNF11: cinco tarefas comparáveis no beta; medir conclusão, tempo, erros e compreensão da permissão.
- RNF12: custo zero para desenvolvimento e testes essenciais como meta; IA real opcional com orçamento e hardware avaliados, não promessa de gratuito ilimitado.

---
# 5. Especificação da linguagem

**Spec 0.1-draft** — S1 executável e extensões S2 descritas neste checkpoint têm evidência de implementação local. O gate técnico local F4a foi aprovado, incluindo RF06 e os testes finais. S3+ continuam contratos-alvo, não funcionalidades implementadas. As decisões aceitas do autor estão registradas em §18 e docs/F4a_DECISOES.md.

## 5.1 Duas camadas, uma semântica

Em vez de reproduzir o exemplo v3.0, a superfície é curta:

~~~abs
# S1
nome = "Gabriel"
total = 10 + 5
show nome
show total
~~~

Saída esperada (com LF lógico, duas linhas):
~~~
Gabriel
15
~~~

Leitura Text principal ratificada em F4b.6c (verificada em release Windows, sem I/O público):

~~~abs
read dados from: "entrada/arquivo.txt"
show dados
save dados to: "saida/arquivo.txt"
~~~

Os rascunhos históricos S3/S4 abaixo pertencem ao contrato-alvo
anterior à revisão de read/from. Serão reavaliados com o autor nos
gates de dados e IA; não aprovam sintaxe de schemas por antecipação.

~~~abs
# S3 — rascunho histórico, após suporte a schemas
clientes = read "entrada/clientes.csv" schema: { id: Text, ativo: Bool, nome: Text }
ativos = filter clientes column: "ativo" equals: true
save ativos to: "saida/ativos.csv"
~~~

~~~abs
# S4 — rascunho histórico, IA marcada explicitamente
chamados = read "entrada/chamados.csv" schema: { id: Text, texto: Text }
classificados = ai.classify chamados column: "texto" into: ["Financeiro", "Suporte", "Outros"] as: "categoria" fallback: "Outros"
save classificados to: "saida/classificados.csv"
~~~

Não esconder autorização, transformação ou queda de serviço. "Outros" é categoria legítima; fallback produz a mesma categoria com status "fallback" e motivo, não classificação bem-sucedida. O exemplo melhora v3.1: sem glob implícito, sem broadcast de coluna e com IA visivelmente marcada. Opções nomeadas usam dois pontos uniformemente (incluindo to/into/as/fallback), em vez de preposições soltas especiais. Não reservar toda a língua inglesa.

Açúcar de intenção: **verbo qualificado ou nome simples + uma expressão de argumento + zero ou mais opções nomeadas (estas últimas são alvo S3)**. Forma equivalente convencional, útil para formatação, argumentos complexos, composição e usuário avançado:

~~~abs
clientes = read("entrada/clientes.csv", schema: { id: Text, ativo: Bool, nome: Text })
ativos = filter(clientes, column: "ativo", equals: true)
save(ativos, to: "saida/ativos.csv")
~~~

Ambas baixam para Call(callee, args, named_args, span). Chamadas de show, filter, save, classify e a expressão regular read usam o parser genérico; a forma principal read dados from: caminho aprovada posteriormente é um binding contextual que reutiliza a gramática de opções e baixa para o mesmo builtin; catálogo de assinaturas determina aridade, tipos e efeitos diretos de show/len (RF06 verificado); F4b.6a verificada em release acrescenta read/save de Text apenas para análise estática e sufixos nomeados genéricos. Demais intenções continuam futuras. A instrução reservada ask é uma primitiva de binding com entrada do host, não uma chamada de intent; portanto não é precedente para parser por verbo. Novas intenções são entradas no catálogo/biblioteca, não frases arbitrárias. Só funções resolvidas ou formas registradas podem ser chamadas; sem eval de texto. Em S1, o argumento de command é uma expressão completa: show 10 + 10 equivale a show(10 + 10); show "10 + 10" imprime o texto literal. A chamada convencional permite múltiplos argumentos sintáticos, cuja aridade é validada depois. A desambiguação usa §5.3 e não nomes específicos.

Lowering do pipeline:
1. desugar superfície sem materializar tipos ainda;
2. resolver callee, nomes e slots;
3. conferir assinatura, inferir tipos, validar argumentos/opções, produzir efeito declarado;
4. preparar operação tipada; host autoriza com recurso concreto;
5. erro fatal ou resultado interno validado; valores de retorno simples ao usuário.

O outro modo avançado não é outra linguagem. Funções e controles compartilham a mesma AST e semântica. Não expor Result/AiOutcome até haver necessidade de recuperação programática e design de tipos apropriado. Nada impede introduzir tratamento estruturado posterior após RFC.

### Decisão S3 de 27/12/2026 (alvo, ainda não executável)

Aprovação em [F4c_DECISOES.md](F4c_DECISOES.md); prevalece sobre as formas
históricas acima. Schema é conceito interno, columns: é declaração
indentada, sem chaves/vírgulas. O where reutilizará operadores existentes
com type checker, começando por igualdade; filtro imutável. Separator
opcional (vírgula padrão, sem inferência).

~~~abs
read clientes from: "entrada/clientes.csv" columns:
    text id
    bool ativo
    text nome

ativos = filter clientes where ativo == true
show len(ativos)
show ativos
save ativos to: "saida/ativos.csv"
~~~

PoC de decoder, writer, Table e igualdade validada no Windows (17/17 debug e release offline). F4c.2a validada incorpora o codec puro ao Core, reconhece a sintaxe no parser/lowering e prepara validações de colunas/igualdade; não habilita execução. Ver [F4c_1_POC.md](F4c_1_POC.md) e [F4c_2a_SINTAXE.md](F4c_2a_SINTAXE.md). F4c.2b validada localmente representa Type::Table(SchemaId) e verifica schema ordenado, slots, igualdade de coluna literal e assinaturas show/len/save sem expor CheckedProgram; ver [F4c_2b_TIPOS.md](F4c_2b_TIPOS.md).

## 5.2 Léxico, texto e fonte

- Fonte UTF-8, BOM UTF-8 permitido apenas no início; UTF-16/bytes inválidos → ABS-SRC-002. Manter os bytes originais (inclusive CRLF) para spans; lexer representa CRLF ou LF como NL. Rejeitar CR isolado no MVP ou convertê-lo via regra validada (proposta: rejeitar). Nunca perder offsets ao normalizar.
- Span: FileId, start_byte inclusive, end_byte exclusivo, em limites UTF-8, inclusive zero-width para inserção. Linha/coluna humana base 1; coluna em escala de scalar Unicode, tabs representadas por largura de apresentação previsível. LSP converte posição conforme encoding negociado, não confunde bytes com UTF-16.
- Identificadores ASCII, case-sensitive, regex [A-Za-z_][A-Za-z0-9_]*. Texto/conteúdo/caminhos Unicode. Identificadores Unicode no futuro com análise UTS #39 [F15].
- Literais: inteiros decimais sem separador no MVP, true/false e texto entre aspas duplas. Escapes permitidos: `\"`, `\\`, `\n`, `\r`, `\t`. Caminhos: usar "/" na linguagem ou a barra invertida devidamente escapada em strings. Comentários # até fim da linha. S2 admite interpolação direta de identificadores escalares em texto, sem prefixo, e {{/}} para chaves literais. Float decimal exige dígitos nos dois lados do ponto. Strings multilinha, hex, expoente, escapes Unicode e comentários de bloco continuam fora deste recorte.
- Palavras reservadas S1: true, false; S2 adiciona if, else, for, in, fn, return, and, or, not, ask. Var/set não são keywords do núcleo inicial. Na superfície S2 os prefixos contextuais são int, float, text e bool; Int, Float, Text, Bool, Unit e List<T> são nomes internos/documentais, não anotações públicas alternativas. Nomes de builtin não são redefiníveis no escopo global S1/S2; evita sombra de verbos.
- S1 não possui blocos de controle; whitespace horizontal não delimita escopos. NL/";" encerram instruções, e NL pode ser ignorado dentro de parênteses. Comentários preservam NL. EOF pode encerrar a última instrução. Recuperação sintática S1 sincroniza em NL, ";" ou EOF e limita diagnósticos.
- **Layout S2 implementado:** quatro espaços por nível de bloco e dois-pontos no cabeçalho; tabs na indentação e saltos de nível inválidos. INDENT/DEDENT, inclusive fechamento no EOF. Linhas vazias e comentários não mudam layout; alinhamento dentro de parênteses e colchetes não gera layout. else/else if alinhados ao if. Chaves não são blocos. Limites lexer 128, recursão do parser compartilhada 32 e profundidade lógica de AST 128. Ver os testes de layout e profundidade.

## 5.3 EBNF de referência

Notação EBNF: [] opcional, {} repetição, "|" alternativa, terminal entre aspas; NL, EOF, IDENT, INT, FLOAT, STRING são tokens. Meta-sintaxe não faz parte de .abs. Definição de statement list S1: separadores opcionais no começo e fim, obrigatório entre statements. A gramática abaixo é uma referência mista: núcleo S1/S2 implementado, com opções nomeadas, schema e callee qualificado como extensões S3 ainda não habilitadas. Separadores de instruções compostas, expressão final de função avançada e contexto do açúcar command têm restrições adicionais descritas após a EBNF. Não é uma gramática formal de conformidade exaustiva. A regra formal não se pretende gramática regular; blocos e expressões aninhados exigem parser estrutural.

~~~ebnf
program    = sts EOF ;
sts        = {sep} [stmt {sep {sep} stmt} {sep}] ;
sep        = NL | ";" ;
stmt       = assignment | if_stmt | for_stmt
           | fn_decl | return_stmt | ask_stmt | command | call_stmt ;
assignment = [scalar_type] IDENT "=" rhs | IDENT "[" expr "]" "=" rhs ;
ask_stmt   = "ask" [scalar_type] IDENT ["=" expr] ;
rhs        = command | expr ;
if_stmt    = "if" expr block {"else" "if" expr block} ["else" block] ;
for_stmt   = "for" IDENT "in" expr block ;
fn_decl    = "fn" IDENT "(" [IDENT {"," IDENT}] ")" block
           | "fn" IDENT "(" [param {"," param}] ")" "->" scalar_type advanced_block ;
param      = scalar_type IDENT ;
advanced_block = ":" NL INDENT {stmt {sep}} expr DEDENT ;
return_stmt = "return" [expr] ;
block      = ":" NL INDENT sts DEDENT ;
scalar_type = "int" | "float" | "text" | "bool" ;
command    = callee HSPACE expr {IDENT ":" arg_value} ;
callee     = IDENT {"." IDENT} ;
call_stmt  = call ;
call       = callee "(" [arg {"," arg}] ")" ;
arg        = [IDENT ":"] arg_value ;
arg_value  = expr | schema ;
schema     = "{" IDENT ":" cell_type {"," IDENT ":" cell_type} "}" ;
cell_type  = "Text" | "Bool" | "Int" | "Float" ;
expr       = or_expr ;
or_expr    = and_expr {"or" and_expr} ;
and_expr   = not_expr {"and" not_expr} ;
not_expr   = "not" not_expr | eq_expr ;
eq_expr    = rel_expr [("==" | "!=") rel_expr] ;
rel_expr   = add_expr [("<" | "<=" | ">" | ">=") add_expr] ;
add_expr   = mul_expr {("+" | "-") mul_expr} ;
mul_expr   = unary {("*" | "/" | "%") unary} ;
unary      = "-" unary | primary ;
primary    = (call | atom | "(" expr ")") {"[" expr "]"} ;
atom       = IDENT | INT | FLOAT | STRING | "true" | "false" | list ;
list       = "[" [expr {"," expr}] "]" ;
~~~

**Regras de desambiguação complementares:**
- Implementação S1: em início de rhs ou statement, IDENT seguido por um intervalo horizontal (HSPACE na EBNF, observado pelos spans, não um novo token) e token inicial de átomo ou "(" inicia command. O parser consome uma expressão como argumento até a fronteira sintática; não há regra particular para show. Ex.: show (10 + 5) * 2 equivale a show((10 + 5) * 2). Em início de rhs/statement, callee imediatamente seguido de "(" inicia chamada regular. Dentro de expressões o parser atual reconhece chamada regular pelo próximo "(" (incluindo espaços quando permitido pelo contexto). Em statement autônomo, "-" separado do callee pode iniciar o argumento unário (show -10); no rhs de uma atribuição, IDENT seguido de "-" permanece subtração, e chamada com argumento negativo usa f(-10). Ex.: resultado = dobro 10 + 5 significa dobro(10 + 5); resultado = dobro(10) + 5 significa somar depois da chamada. Segundo argumento justaposto (show 10 20) e comando sem separação (show"texto") não são aceitos. Chamadas regulares aninhadas dentro de um argumento são possíveis; comandos nus aninhados não são aceitos. HSPACE não atravessa NL. Opções nomeadas e callee qualificado ainda são alvo S3: expressão de opção até próximo IDENT ":" no nível de delimitador atual ou fim, namespace registrado e não acesso genérico de propriedade; validar essa extensão no gate respectivo.
- Em chamada regular, posicionais antes das nomeadas; no MVP 1 primeiro posicional para intents (funções podem ter múltiplos posicionais), sem duplicatas, desconhecidas, trailing comma, default oculto. Assinatura do catálogo valida opções.
- Schema só aparece como parâmetro de intenção que o espera em S3; não é registro geral. Campo repetido ou reservado rejeitado. Lista vazia exige contexto de tipo conhecido, senão erro. List<T> é notação documental interna; superfície usa int numeros = [] (ou text, bool, float), sem generics de usuário. O colchete de índice deve ser adjacente ao alvo.
- Fn somente no topo; assinatura inteiramente inferida com return explícito (ou Unit sem valor), ou inteiramente anotada com expressão final sem return. Forma avançada escalar; não misturar as duas. Return explícito só na forma simples; if/for em bloco ou topo; nomes e tipos de funções coletados antes de análise de corpos; referências recursivas inicialmente rejeitadas. Todas as rotas de retorno não-Unit devem retornar tipo compatível, checagem simples e conservadora; sem closures, nested functions, inferência global.
- S1 aceita atribuição de criação/atualização, command/call show, TEXT/INT/BOOL, operadores aritméticos e comparação Int, parênteses, sem Float, funções, lista, if/for, bool ops ou schema. A criação/atualização de slot pertence ao resolver e checker F3; o nome interno Binding da AST continua sintático. show é builtin com retorno Unit. S2 já introduziu os recursos descritos em §2.6. Opções nomeadas, schemas e namespaces continuam S3; não habilitar nem documentar como existentes antes dos gates.

## 5.4 Tipos, valores e semântica operacional

| Tipo | Representação inicial | Regras |
|---|---|---|
| Int | i64 | -2^63..2^63-1, operações checked; literal mínimo tratado com sinal no parsing/checagem sem overflow intermediário. Divisão truncada a zero; resto com sinal do dividendo; zero e MIN/-1 diagnosticados. |
| Bool | bool | Condição exige Bool; sem truthiness; and/or curto-circuito, not. |
| Text | String owned | Unicode válido, igualdade exata de scalars, concatenação Text+Text; sem conversão implícita; não ordenar por locale sem API explícita. |
| Unit | variante única | Retorno sem valor; não imprimível, não seria null. |
| Float (float) | FiniteFloat sobre f64 (S2 implementado) | Literais decimais com ponto e fração obrigatória, sem expoente no primeiro corte. Somente finitos, rejeitar NaN/Inf e operações que os produzam; -0 e +0 iguais, saída -0 normalizada. Não misturar Int e Float implicitamente; IEEE arredondamento, aproximação documentada. |
| List<T> | Vec de valores de tipo homogêneo | Ordem de inserção, índice começa em zero; leitura e atualização sem redimensionar, for com snapshot, len, show e igualdade estrutural; negativo/fora inválido. Lista vazia sem contexto = erro. |
| Table<S> | schema + linhas em ordem, Cell/Value | S3; colunas com tipo e ordem; ausência não é string vazia. Schema conhecido estático quando literal, conteúdo validado em runtime. |
| Option/Result | enums internos Rust | Ausência/erro nas fronteiras; sem null universal. Antes de opções na superfície, schema estrito falha ao encontrar ausência. |
| Decimal, Date, Map, Record/ADT | candidatos | Não introduzir para preencher lista. Decimal efetivo precisa escala, arredondamento, overflow; Date precisa formato e timezone para timestamp. Map terá ordem de iteração especificada; sem hash dependente de processo. |

Regras:
- Atribuição x = expr cria uma variável na primeira atribuição ou atualiza o mesmo slot se já existe. Resolver primeiro o RHS usando nomes já disponíveis; x = x + 1 antes de existir x é inválido. A primeira atribuição infere o tipo; as seguintes preservam o tipo, sem coerção implícita (x = 10; x = "texto" é erro estático). A atualização não cria uma segunda variável. Builtins não podem ser redefinidos. Var/set retirados do núcleo. Nenhum estado global implícito. Escopo sequencial de arquivo e blocos léxicos; locais de bloco não escapam, locais de iteração reiniciam, nomes protegidos não podem ser sombreados. Atualização de variável externa já definida no for é permitida; funções não capturam globais. Estado local a cada execução.
- Operandos e argumentos avaliam da esquerda para a direita, sem coerção; operadores homotípicos, igualdade estrutural dos valores suportados, comparação entre tipos diferentes erro estático. Text + Text concatena; Int+Int e Float+Float calculam; sem ordenação booleana. Encadeamento de comparações exige and e operandos separados. short-circuit não avalia lado direito se desnecessário.
- if/else escolhe ramo; for percorre List em ordem, expressão iterável avaliada uma vez; sem while/recursão no núcleo inicial (limites posteriores continuam). Fn sem anotações obrigatórias é forma principal aprovada, com return explícito; forma avançada exige prefixos escalares e -> tipo e retorna a expressão final. Inferência monomórfica por restrições, diagnóstico de ambiguidade e análise conservadora de retornos implementados. Isso não implica tipagem dinâmica ou inferência global irrestrita. Escopo por chamada, funções nomeadas e diretas, sem captura externa mutável. Resolução estática e não execução durante check. Metadados de efeitos diretos são fornecidos por RF06; F4b.1a implementou a propagação transitiva de requisitos de console; F4b.1b agrega preflight e autorização concreta.
- Builtin show recebe Int/Text/Bool/Float ou lista homogênea, imprime representação canônica e LF; len aceita lista e retorna Int. Table continua futuro. Text preserva conteúdo exceto controles de terminal perigosos em contexto humano; stdout pode ser consumido por máquina, formato estruturado específico quando necessário. Texto puro não transmite para rede.
- Avaliação fecha arquivo/handle por host, não expõe ponteiros, ownership ou lifetimes. Valores não cíclicos, propriedade conceitualmente por valor. Começar com enum Rust owned e clones transparentes; medir antes de Rc/Arc/COW. Closures, shared graph/GC são decisões futuras. Evitar prometer eliminação de todo ciclo sem delimitar o modelo.
- Erro no frontend impede qualquer execução, inclusive show. Erro runtime encerra de forma controlada; stdout emitido anteriormente e efeitos já confirmados não são revertidos. Não fingir rollback. Falha recuperável de adapter é Result interno com código; política default fail-fast. Fallback específico é decisão explícita. Sem exceções ocultas, try/?/match do usuário deferidos.
- Determinismo vale para execução pura e replay compatível, mesmas entradas e mesma política/limites. Timeout de parede, fs e IA real são fontes externas variáveis; não garantir mesmas respostas. Nenhum acesso a tempo/random por acidente.

**Histórico — S1:** Int (i64 checked), Text (UTF-8), Bool e Unit, tipo fixado pela primeira atribuição; Unit não pode ser associado a variável ou impresso. show recebe exatamente um Int/Text/Bool; Float, condições, and/or/not, listas e funções estavam fora de S1, mas agora fazem parte do checkpoint S2. Divisão trunca a zero, resto tem sinal do dividendo; MIN / -1 e MIN % -1 geram overflow diagnosticado. Igualdade/desigualdade entre tipos compatíveis; comparação relacional somente Int; Text + Text concatena. A interface atual usa valores owned e slots, sem coerção implícita. Falhas semânticas impedem execução; falha de runtime encerra o programa sem desfazer stdout prévio. A saída de programa preserva texto UTF-8 e LF; diagnósticos humanos escapam controles perigosos. ask valida controles selecionados em entradas, sem garantia de sanitização universal do terminal. Visibilidade futura de módulos: funções internas por padrão, pub fn para exposição explícita; detalhes e implementação somente no gate de módulos, independentemente das permissões de efeitos.

## 5.5 Exemplos-alvo e diagnóstico

~~~abs
# S2 — controle simples sem cerimônia no caminho comum
soma = 0
for n in [1, 2, 3]:
    soma = soma + n
if soma == 6:
    show "ok"
else:
    show "erro"
show soma
~~~

Esperado: ok e 6, linhas distintas.

~~~abs
# S2 — forma principal; anotações opcionais
fn dobro(n):
    return n * 2
resultado = dobro(21)
show resultado
~~~

Esperado 42. Forma avançada equivalente implementada:

~~~abs
fn dobro_tipado(int n) -> int:
    n * 2

show dobro_tipado(21)
~~~

Entrada interativa (sintaxe aprovada em F4a):

~~~abs
ask nome = "Qual seu nome? "
ask int idade = "Qual sua idade? "
show "Olá, {nome}!"
show idade
~~~

O '=' de ask introduz a mensagem Text, não o valor armazenado; o host lê uma linha, valida e atribui ao slot. Sem mensagem não imprime prompt. Novo binding sem tipo é Text; atualização preserva o tipo escalar. check jamais lê stdin. Sem retry automático, entrada secreta, arquivos ou timeout nesta fatia. Ver F4a_ASK.md.

Corpus-alvo de conformidade (nomes de fixtures e códigos como contratos pretendidos, não inventário de arquivos atuais; os exits 2/3 são os reconciliados em F3.5; ver §7.2):

| Fixture | Conteúdo principal | Resultado |
|---|---|---|
| hello.abs | nome = "Gabriel"; show nome | Gabriel LF |
| precedence.abs | show 2 + 3 * 4 | 14 LF |
| grouping.abs | show (2 + 3) * 4 | 20 LF |
| checked_min.abs | show(-9223372036854775808) | valor exato |
| bad_overflow.abs | show(9223372036854775807 + 1) | ABS-RUN-001, exit 3 |
| bad_zero.abs | show(1 / 0) | ABS-RUN-002 |
| bad_name.abs | show inexistente | ABS-NAME-001, exit 2, zero stdout |
| bad_type.abs | total = "10" + 5 | ABS-TYPE-001, exit 2 |
| bad_lex.abs | string não terminada | ABS-LEX-001 |
| bad_parse.abs | show(1 + ) | ABS-PAR-001 |
| reassignment.abs | x = 1; x = x + 2; show x | 3 LF (mesmo slot) |
| bad_self_reference.abs | x = x + 1 (sem x anterior) | ABS-NAME-001 |
| bad_reassignment_type.abs | x = 1; x = "texto" | ABS-TYPE-001 |
| bad_builtin_assignment.abs | show = 1 | ABS-NAME-002 (nome builtin protegido; contrato F3) |
| bad_condition.abs (S2) | `if 1:` seguido de `show "x"` indentado | ABS-TYPE-001 (implementação atual) |
| bad_fn.abs (S2) | fn cujo retorno não corresponde | ABS-TYPE-001 |
| bad_shape.abs (S3) | read com schema diferente do arquivo | ABS-EXT-003 |
| bad_cap.abs (S3) | save sem grant | ABS-CAP-001 |
| ai_invalid.abs (S4) | fake devolve categoria fora da lista | ABS-EXT-005 ou fallback explícito registrado |

A sintaxe de integração ilustrada em §§8–10 só vira normativa quando sua assinatura e fixture forem aprovadas. A comparação de E01 deve preservar o nível simples, não transformar a língua em lista de atalhos incompatíveis.

O primeiro programa real está registrado em §2.5. Os testes locais de runtime exercitam execução direta/regular, erros semânticos antes de stdout, cálculo, divisão por zero, overflow e limites; os arquivos runtime_*.abs em crates/absoluta-cli/tests/fixtures não devem ser confundidos com o corpus normativo completo sugerido acima.

# 6. Arquitetura e contratos internos

## 6.1 Fluxo de execução (seta = entrega de dados)

~~~mermaid
flowchart TD
  U["CLI: argumentos, política e leitura da fonte"] --> S["SourceDb / SourceFile + spans"]
  S --> L[Lexer]
  L --> P[Parser]
  P --> A["AST de superfície"]
  A --> W["Lowering: representação normalizada, ainda não tipada"]
  W --> R["Resolve: nomes, símbolos, escopos"]
  R --> T["Types + análise conservadora de efeitos"]
  T --> C["CheckedProgram"]
  T --> Q["Check: diagnósticos e requisitos"]
  C --> E["Evaluator AST resolvido"]
  E --> H["RuntimeHost: budgets, autorização, erros"]
  H --> D["Adaptadores reais / fake / dry-run / replay"]
  D --> H
  H --> E
  E --> O["Output + relatório de execução"]
~~~

Note: fonte, lexer, parser, lower, resolve, types não fazem I/O. CLI abre source e passa bytes/UTF-8; SourceDb guarda texto e mapeia posições. Análise de efeito não requer IA/dados reais. AST resolvido e tipos podem ser anotações/estruturas simples, não é preciso criar uma infraestrutura HIR genérica.

## 6.2 Dependências estáticas (A → B significa A usa B)

~~~mermaid
flowchart TD
  CLI[absoluta-cli] --> API[absoluta-core API]
  CLI --> AD[Adapters CLI]
  AD --> HOST[host ports / policy]
  API --> PIPE[pipeline]
  PIPE --> LEX[lexer]
  PIPE --> PAR[parser]
  PIPE --> LOW[lower]
  PIPE --> RES[resolve]
  PIPE --> TYP[types / effects]
  PIPE --> EVAL[eval]
  PAR --> TOK[token]
  PAR --> AST[syntax AST]
  LEX --> TOK
  LOW --> AST
  LOW --> REP[normalized representation]
  RES --> REP
  TYP --> RES
  TYP --> CAT[intent registry signatures]
  EVAL --> TYP
  EVAL --> VAL[value]
  EVAL --> HOST
  HOST --> VAL
  HOST --> CAT
  TOK --> SOURCE[source]
  AST --> SOURCE
  REP --> SOURCE
  CAT --> SOURCE
  DIAG[diag] --> SOURCE
~~~

Setas omitidas para diagnósticos comuns; todos os estágios usam diag/source por dependência unidirecional. CAT contém metadados puros de assinatura e tipo/efeito, sem callbacks de provider. Pipeline coordena etapas; módulos não dependem dele. Core não depende da CLI, não contém Rust SDK de provider, Playwright, FS real ou std::process::Command. Adapters conhecem interfaces, nunca o inverso. Host possui autorização sem I/O, execução concreta é injetada. Segurança não depende somente de visibilidade de módulos; §11 define limites.

## 6.3 Organização incremental

Atual (estrutura de implementação observada nos checkpoints F0–F3; não inventário de todos os arquivos):
~~~text
F:\Projects\absoluta/
  Cargo.toml
  Cargo.lock
  rust-toolchain.toml
  .gitignore
  README.md
  crates/
    absoluta-core/
      Cargo.toml
      src/
        lib.rs
        source.rs
        diag.rs
        token.rs
        lexer.rs
        syntax.rs
        parser.rs
        lower.rs
        intent.rs
        resolve.rs
        types.rs
        checker.rs
        value.rs
        interpreter.rs
    absoluta-cli/
      Cargo.toml
      src/main.rs
      src/load.rs
      tests/cli.rs
      tests/syntax_cli.rs
      tests/runtime_cli.rs
      tests/fixtures/
  examples/core/hello.abs
  examples/core/first_program.abs
  docs/PROJETO_FINAL_ABSOLUTA.md
  docs/STATE.md
  docs/adr/
~~~

RuntimeHost reside no interpretador atual; StdoutHost na CLI; host fake/spy em testes. Não criar host.rs/eval.rs separados apenas para coincidir com o desenho conceitual.

Destino gradual, não criar arquivos vazios:
~~~text
absoluta/
  Cargo.toml
  Cargo.lock
  rust-toolchain.toml
  .gitignore
  README.md
  crates/
    absoluta-core/src/
      lib.rs          # fachada pública
      source.rs       # FileId, Span, SourceFile
      diag.rs         # códigos, mensagens e labels
      token.rs
      lexer.rs
      syntax.rs       # AST superfície
      parser.rs
      lower.rs        # normalização
      resolve.rs      # símbolos e slots
      types.rs        # tipos e regras de operadores
      checker.rs      # inferência local e checked program
      effects.rs      # requisitos e targets
      intent.rs       # catálogo de assinaturas
      value.rs
      interpreter.rs  # avaliação checked; RuntimeHost inicial
      host.rs         # extração futura, se necessária
      stdlib/         # utilidades puras ao nascerem
    absoluta-cli/src/
      main.rs
      args.rs         # apenas se necessário
      load.rs         # leitura fonte
      render.rs       # humano/JSON
      host/
        mod.rs
        local_fs.rs
        data.rs
        ai.rs
        journal.rs
      tests/          # processo/CLI
  examples/
    core/
    data/
    ai/
  tests/conformance/
    valid/
    invalid/
    manifests/
    fixtures/
  docs/
    PROJETO_FINAL_ABSOLUTA.md # documento mestre
    STATE.md          # estado vivo
    adr/
    CHANGELOG.md
  integrations/
    browser/          # F6b opcional, somente após protótipo
  tooling/vscode/     # associação de linguagem/ícone local em S1; TextMate/LSP conforme gates futuros
  .github/workflows/ # quando CI habilitada
~~~

Separar crates só se dependência pesada/compilação, consumidor real (LSP/embedding), release independente ou boundary demonstrada. Ex.: separar adapters para Core reutilizável sem dependências; preservar fachada reexportando interfaces. Não criar “ir”, “bytecode”, “VM” como crates até E04. Arquivos pequenos podem começar no lib.rs e extrair quando usados. Arquitetura lógica é completa; implementação é deliberadamente incremental.

## 6.4 Interfaces conceituais (não código a colar)

| Componente | Entrada → saída | Invariantes / teste |
|---|---|---|
| source | bytes limitados + nome lógico → SourceFile ou Diagnostic | UTF-8, spans válidos; CRLF/BOM sem offsets perdidos |
| diag | código, severidade, span primário, labels/notes, causa sanitizada | Sem impressão dentro do Core, código estável, sem secrets |
| lexer | &SourceFile → tokens + diagnósticos | EOF único, avança ou encerra, limite e sem panic |
| parser | tokens → AST + diagnósticos | precedência, recuperação, limite de nesting; AST parcial não executável |
| lower | AST → normal form | formas equivalentes têm mesma estrutura semântica/spans, não tipa antes da resolução |
| resolve | normal form + catálogo → símbolos/slots e diagnósticos | nome definido antes do uso, criação/atualização de slot, builtins protegidos, chamada válida, escopo |
| types/checker | resolved → CheckedProgram ou diag | tipos compatíveis, checked marker privado; efeitos inferidos em gate futuro |
| effects | checked nodes → CapabilityRequirement[] | marca alvos Known, Dynamic, Conditional; união conservadora; não execução |
| value | primitivas/coleções → operações verificadas | sem implicit cast, checked arithmetic, ownership interno |
| interpreter | CheckedProgram + mutable host + RuntimeLimits | apenas checked, step budget, erro propagado, ordem |
| host (port) | saída S1; EffectRequest + contexto futuro → EffectOutcome | autorização concreta e quota em F4b+, redaction, nada de ambient I/O no eval |
| CLI | args/source/config → report/streams/exit | contract §7, erros antes do motor, resource cleanup |
| adapter | request autorizado → dados tipados ou erro estruturado | validar input/output, cancelamento/timeout, estado incerto explícito |

Fachada inicial: analyze(SourceFile, Limits) → Analysis { diagnostics, requirements, checked: Option<CheckedProgram> }; run(&CheckedProgram, &mut RuntimeHost, Limits) → RunReport. O primeiro analyze pode ser fonte→lexer→parser até implementar as fases; não chamar de checked antes de resolver/types. A criação de CheckedProgram não é pública. Se houver qualquer erro, checked=None e run impossível por API. Host inicial só emit_output, serviço explícito; novas ports quando tiverem caso real. Não criar ClockPort/ProcessPort antecipadamente. Sugestão de contratos (pseudocódigo Rust deliberadamente incompleto):

No checkpoint real, a sequência é fonte → parse_program_report → lower_program → resolve_program → check_program → run_program. CheckedProgram tem campos privados. O interpretador recebe CheckedProgram, RuntimeHost e RuntimeLimits, retorna sucesso ou Diagnostic; RuntimeHost possui emit_output, sem serviço externo. A API unificada analyze/RunReport, EffectRequest, requirements e fields de diagnóstico abaixo continuam desenhos conceituais, não assinaturas prometidas da versão atual.

~~~text
Span { file_id, start_byte, end_byte }
Diagnostic { code, severity, primary_span?, message, notes[], labels[] }
Requirement { capability, target: Known|Dynamic, condition: Always|May, span }
RunLimits { max_steps, max_depth, max_output_bytes, deadline? }
EffectRequest { id, kind, typed_args, origin_span, provenance }
EffectOutcome = Confirmed(value) | Denied(error) | Failed(error) | Unknown(error)
RunReport { outcome, diagnostics, effect_summary, steps, truncated? }
~~~

Tipos auxiliares só surgem quando usados. A análise de capacidades depende de tipos/resolução; a primeira implementação pode reunir lista de efeitos de builtins no checker. Operações externas não expõem raw host ao programa; a associação callee→EffectKind é fixa e auditável. Para rotas de chamada fn, propagar efeitos transitivamente na DAG; recursão fora do S2. Se alvo não for constante, mostrar dinâmico no relatório e restringir a raízes/domínios efetivamente concedidos no ato.

## 6.5 Execução, alternativas e eficiência

AST interpretado é a implementação inicial por custo cognitivo e facilidade de validar. Usar AST resolvido/representação normalizada tipada; sem duplicar cinco árvores. Implementar slots/ambientes simples e valores owned, depois medir. Step budget por avaliação de nó e iteração; chamadas/recursão futura com limite de frames; limitar também parsing/expressões profundamente aninhadas antes de executar, porque stack overflow pode abortar processo Rust. Nunca confiar em catch_unwind como defesa geral contra OOM/stack overflow. Funções, operações pesadas e adapters checam seus próprios limites.

VM de stack seria compacta, melhora instrumentação e pode acelerar CPU-bound, mas exige bytecode, validação, stack, debug mapping, versão e dois backends. AST de referência serve oráculo para suíte diferencial, não precisa ser mantido em produto se um dia sua substituição for provada e aprovada. AOT/JIT/LLVM/Cranelift introduzem ABI, linking, portabilidade e depuração; diferidos. Wasm/WASI é opção de sandbox/portabilidade, não decisão de backend. Async em adapters pode ser implementado por biblioteca sob necessidade, não semantics do .abs; API do motor síncrona inicial. Concorrência de scripts só depois de efeito/recurso/cancelamento definidos.

---
# 7. CLI e diagnósticos

## 7.1 Contrato de processo

Binário canônico: absoluta (package absoluta-cli; executável Windows absoluta.exe desde F3.6). Verificados em F3: --help, --version, source FILE, tokens FILE, ast FILE, lowered FILE, check FILE semântico e run FILE, inclusive execução direta FILE.abs. Os quatro comandos de inspeção são de desenvolvimento; a representação Debug não é contrato estável. JSON v1 e instalação local via Cargo comprovados; opções de política e distribuição para máquinas sem Rust são futuras.

~~~powershell
# Desenvolvimento — inspeções F1/F2 preservadas
cargo run -p absoluta-cli -- source examples/core/hello.abs
cargo run -p absoluta-cli -- tokens examples/core/hello.abs
cargo run -p absoluta-cli -- ast examples/core/hello.abs
cargo run -p absoluta-cli -- lowered examples/core/hello.abs

# Execução S1 comprovada (F3)
cargo run --quiet -p absoluta-cli -- check examples/core/first_program.abs
cargo run --quiet -p absoluta-cli -- run examples/core/first_program.abs
cargo run --quiet -p absoluta-cli -- examples/core/first_program.abs
cargo build --workspace --release --locked
.\target\release\absoluta.exe examples/core/first_program.abs

# Interface local comprovada (instalada via Cargo)
absoluta --help
absoluta --version
# Na raiz do workspace:
absoluta examples/core/hello.abs
absoluta check examples/core/hello.abs
absoluta run examples/core/hello.abs
# JSON de check/run disponível em S1
absoluta check examples/core/first_program.abs --format json
absoluta run examples/core/first_program.abs --format json
# Política e dados: exemplos futuros, não disponíveis em S1
absoluta run examples/data/clientes.abs --read "entrada" --write "saida"
absoluta simulate examples/core/files_preview.abs --with examples/simulations/arquivos.toml
~~~

| Comando/flag | Contrato | Fase |
|---|---|---|
| --help / --version | Sem source, informam opções existentes; versões reais de toolchain/spec suportada, nunca inventadas | F1 |
| source/tokens/ast/lowered FILE | Inspeção de fonte, tokens, AST original e normalizada; sem execução, interfaces de desenvolvimento | F1/F2 |
| check FILE (F2, histórico) | Somente parse/diagnósticos; resultado Syntax OK (syntax only); substituído em F3 | F2 |
| check FILE (atual) | Read/parse/lower/resolve/check; Check OK quando válido; sem executar; requirements de console em JSON v1 (F4b.1a) | F3.4 |
| run FILE / FILE.abs (atual) | Mesmo frontend; erro antes da execução se inválido; interpretador e budgets; policy externa em F4b | F3.4 |
| --read DIR (-r), --write DIR (-w) | Nomes aprovados pelo autor; grants futuros por raiz explícita, repetíveis, sem delete/overwrite. Rejeitados até existir adapter seguro | F4b |
| --allow-ai PROVIDER | Autoriza chamadas a provider configurado explicitamente junto com quotas e política de fluxo; não concede internet genérica | F5 |
| --policy FILE (-p) | Política TOML externa selecionada, sem carregamento implícito; console/limites em F4b.2a | F4b |
| simulate FILE [--with FILE.toml] | Interface principal aprovada; simulação estrita, dados virtuais explícitos, dado desconhecido = incomplete; --dry-run alias de compatibilidade | F4b.6e |
| --format human/json | Implementado em check/run; JSON v1, não muda semântica de show | F3.5 |
| explain FILE | Inspeção de intents e efeitos semelhante a check, sem execução; opcional se check já suficiente | F6a |
| test | Test runner conformance offline; inicialmente cargo test --workspace | F6a |
| fmt / doctor / lsp | Só após spec estável, consumidores e utilidade comprovada; não comandos fictícios | F6a+ |

CLI path recebido via std::env::args_os() (suportar paths do SO) ou biblioteca avaliada, sem interpretar shell. Primeiro argumento após subcomando é arquivo, ou caminho .abs direto para executar; flags de análise JSON estão implementadas em S1; flag de policy de console --policy/-p implementada em F4b.2a; flags de filesystem permanecem bloqueadas na build padrão; E05.7 experimental aceita grants apenas na rota experimental; desconhecida, inválida ou duplicada quando singular → ABS-CLI-001. CLI resolve caminho da fonte a partir do cwd da invocação; paths usados pelo script são relativos à pasta da fonte (raiz de projeto definida no F4b), não cwd incidental. Grants de DIR explicitamente relatados como resolvidos a partir dessa raiz; no MVP proibir caminhos absolutos no script, glob, UNC/device path e traversal. CLI comum pode receber path absoluto da fonte; rota experimental de arquivos exige seleção relativa e subpasta de âncora dedicada. Acesso ao source autorizado por invocação, não dá acesso a demais arquivos. Não executar código via extensão errada; no protótipo aceitar exclusivamente .abs, diagnosticando outra extensão; checar colisão antes do Alpha.

- stdout no run: saída do programa (show e prompts de ask), não logs, não banners. ask lê stdin, prompt sem LF adicional e com flush. No check: relatório de análise, nenhum output do programa.
- stderr: diagnostics, erros/avisos/progresso da CLI. No dry-run: relatório de ações simuladas e status em stdout, saída show do programa simulada representada dentro do relatório, sem misturar streams. Sem logs brutos por padrão.
- JSON de check é um objeto com schema_version, file, ok, diagnostics, requirements e truncated; stderr JSON Lines para diagnósticos de run, um objeto por erro/aviso; sem cor em não TTY/JSON. Exit é autoridade para sucesso/falha. Modo --format não significa que show vira JSON.
- Ordens estáveis de diagnostics (arquivo, byte inicial, código), sem backtrace Rust por erro de usuário. Mensagens humanas podem mudar; código e schema versionados.
- No CI, check não lê stdin; testes run com ask devem fornecer stdin controlado e EOF. Autorizações futuras nunca devem ser confundidas com ask nem solicitadas implicitamente. Prompt opcional futuro só em TTY e com alvo/escopo claro. Programa não pode chamar prompt privilegiado para se autorizar.
- Cancelar com Ctrl+C: token cooperativo nos pontos de checagem, cleanup dos adapters; quando operação remota pode ter sido efetivada, registrar estado incerto. Processo da CLI acompanha status; não prometer cancelamento instantâneo de biblioteca bloqueante.

**Estado observado:** check human emite Check OK ou diagnósticos; check JSON emite envelope v1 em stdout, inclusive em falhas de análise/fonte cobertas pelo contrato. requirements=[] em S1 não é análise de efeitos externos. Run mantém show em stdout e diagnósticos human ou JSON Lines em stderr; objetos JSON de run incluem schema_version e truncated. Limite de diagnósticos e truncamento testados; renderer humano sanitiza controles e bidi em diagnósticos, mas show preserva texto do programa (não é sandbox de terminal). Erros de uso/flags inválidas podem permanecer em formato humano. Política de console implementada em F4b.2a; dry-run estrito implementado e verificado em debug em F4b.3 com JSON v1 próprio. Trechos visuais com caret, cancelamento cooperativo ainda não implementados; flags de filesystem somente na rota experimental E05.7. A ordenação global multi-arquivo e contratos estendidos ficam nos gates correspondentes.

## 7.2 Exit codes (contrato a validar em CLI test)

| Exit | Significado |
|---|---|
| 0 | Sucesso completo; check válido mesmo com warning; dry-run completo apenas se não desconhecido |
| 1 | Uso inválido, fonte indisponível/encoding |
| 2 | Erro léxico, sintático, resolução ou tipos |
| 3 | Execução/limite/erro esperado de adapter (não autorização) |
| 4 | Acesso negado ou política inválida |
| 5 | Erro interno de invariante (bug) |
| 6 | Execução/efeito incerto, dry-run incompleto ou cancelamento controlado; status distingue cada caso |

Se múltiplos diagnósticos no frontend, escolher categoria de estágio mais cedo. Sinal de morte abrupta do processo pelo OS pode gerar código externo; não prometemos capturar toda falha fatal.

### 7.2.1 Conformidade S1 — resolvida em F3.5

O quadro normativo §7.2 foi mantido. A discrepância histórica em F3.4 (semântica = 3, runtime = 4) foi corrigida no commit 408f234: semântica, sintaxe e lexer agora usam 2; runtime usa 3. O código 4 (capacidade/política) é associado a ABS-CAP-001 na F4b.1b; F4b.2a associa também ABS-CAP-004 (política inválida) ao exit 4; o código 6 passa a representar ABS-DRY-001 (simulação incompleta) na F4b.3; demais estados incertos/cancelamento ainda reservados. Uso/fonte = 1, sucesso = 0, erro interno = 5. Falha de host de saída continua classificada provisoriamente como interna; a taxonomia de adapters deve ser revista na fase de capacidades. Os códigos ABS-* permanecem distintos dos exit codes. Testes CLI de regressão e JSON aprovados em debug e release.

## 7.3 Taxonomia mínima de erros

Códigos específicos abaixo são reserva inicial, criar apenas quando implementados; nunca reutilizar identificador descontinuado. Span aponta fonte da operação do usuário, não código Rust; erros de config usam caminho lógico sem segredos.

| Código | Falha | Exemplo de ação |
|---|---|---|
| ABS-SRC-001 / 002 / 003 | fonte inacessível / encoding / limite | Confira arquivo, UTF-8 ou tamanho |
| ABS-LEX-001 / 002 / 003 / 004 | texto aberto / caractere inválido / limite de tokens / indentação inválida | Feche o texto, corrija caractere/indentação ou reduza a fonte |
| ABS-PAR-001 / 002 | expressão/delimitador / opção ambígua | Indique delimitador/chamada regular |
| ABS-NAME-001 / 002 | nome não definido / conflito com nome protegido ou declaração explícita futura | Declare antes do uso; escolha nome livre. Reatribuição S1 não é conflito. |
| ABS-TYPE-001 / 002 / 003 | tipo incompatível (inclusive reatribuição) / condição não Bool / atribuição a binding protegido, reservado para contexto futuro | Preserve o tipo ou use conversão explícita quando liberada; não alterar binding protegido |
| ABS-TYPE-004 | assinatura/argumento ausente, duplicado ou desconhecido | Mostrar assinatura válida |
| ABS-CAP-001 / 002 / 003 | grant ausente / alvo fora / fluxo de segredo | Reavaliar permissão, sem conceder automaticamente |
| ABS-RUN-001 / 002 / 003 / 004 | overflow / divisão por zero / limite / índice inválido | Corrija dados/regra |
| ABS-RUN-005 / 006 / 007 | entrada inválida / EOF / entrada indisponível | Forneça uma linha compatível; confira o host |
| ABS-SEM-001 | recurso semântico não suportado (ex.: recursão) | Reestruture sem ciclo |
| ABS-EXT-001 / 002 | arquivo de dados inacessível / formato corrompido | Corrigir arquivo, não executar parcialmente |
| ABS-EXT-003 / 004 / 005 | schema dados / timeout ou indisponível / IA inválida/abstenção | Validar schema ou tratar fallback |
| ABS-EXT-006 / 007 | efeito incerto / destino existente ou bloqueado | Reconciliar estado; não repetir às cegas |
| ABS-CLI-001 | argumento inválido | Mostrar help |
| ABS-INT-001 | falha interna de invariante | Reportar versão, reprodução mínima, sem dados privados |

Exemplo planejado:
~~~text
error[ABS-TYPE-001]: '+' exige operandos de tipos compatíveis
 --> examples/core/bad_type.abs:1:9
  |
1 | total = "10" + 5
  |         ^^^^^^^^ Text + Int
  = ajuda: use uma conversão explícita quando a biblioteca oferecer uma
~~~
Não fingir que função de conversão não implementada já existe. Diagnostics JSON: code, severity, message, file, span {start_byte,end_byte}, line/column derivados, notes, help; schema_version. Limitar total de mensagens, avisar truncamento. Bug interno não deve expor caminho/credencial.

Em F3 estão exercitados ABS-CLI-001, ABS-SRC-001/002/003, ABS-LEX-001/002/003, ABS-PAR-001, ABS-NAME-001/002, ABS-TYPE-001/004, ABS-RUN-001/002/003 e ABS-INT-001; as demais reservas não equivalem a implementações. Lexer, resolver e checker encerram no primeiro erro de seu estágio; parser acumula até 32 diagnósticos, com truncamento explícito. O JSON v1 foi implementado, incluindo code, severity, message, file, span, line/column, notes e help; notes/help podem estar vazios/nulos. Trechos visuais do exemplo anterior continuam apenas planejados.

# 8. Capacidades e dados

## 8.1 Modelo de autoridade

**Inferência ≠ concessão.** Uma intenção do script não controla a política. A cada efeito, caminho, domínio, ação e budget concretos são validados novamente pelo host. Política opcional externa explicitamente selecionada é teto; flags são concessão por sessão. Sem política, flags são o teto. Com política, a autorização efetiva é a interseção de grants das flags/política local de usuário explicitamente confiável, limites máximos e restrições do adapter. Para a primeira implementação, policy apenas restringe flags; não autoriza automaticamente e nenhuma flag ampla sobrescreve deny. Sem flag, sem grant para capacidades externas. A CLI padrão concede explicitamente apenas console.read e console.write; a rota experimental E05.7 experimental aceita grants adicionais explícitos; a API restrita tem conjunto vazio por default e não delega essa concessão de compatibilidade ao script. Atualizações entre check e run não preservam grant; run reanalisa fonte e política. Não adicionar needs obrigatório. Manifesto futuro pode declarar teto extra, nunca ampliar autoridade.

| Capacidade | Alvo | Default |
|---|---|---|
| console.write (F4b.1; output.show na proposta inicial) | stdout da invocação | Permitido na CLI dentro do limite |
| console.read (F4b.1) | stdin da invocação | Permitido na CLI interativa dentro do limite |
| fs.read | diretório aberto/arquivo relativo | Negado |
| fs.write.new | diretório aberto/arquivo relativo, novo | Negado |
| fs.overwrite/delete | alvo exato + confirmação/RFC | Não implementado no MVP |
| ai.classify | provider, modelo, intenção e fluxo de dados permitidos | Negado |
| net.read | esquema, host/porta, classe de IP, method (futuro) | Negado |
| browser.navigate/fill/submit | origem e ação separadas (futuro) | Negado |
| process/plugin | executável conhecido, config confiável (futuro) | Não exposto ao script |

Check lista requisitos: {kind, target, known/dynamic, conditional, origin}. Literal não significa existência/autoridade. Alvo dinâmico deve ser destacado, não inventado nem expandido para permitir qualquer coisa. Para if, unir permissões potencialmente usadas; runtime só exige grant no ramo executado (preflight pode rejeitar grant ausente para requisito conhecido deliberadamente, documentar estratégia: MVP usa preflight conservador para todos os requisitos inferidos e runtime revalida). Ausência = erro de autorização, sem efeito. Host não recebe provider escolhido por texto não confiável.

TOML escolhido pelo autor. Recorte atual F4b.2a verificado em debug (console e limites; política selecionada nega permissões omitidas):
~~~toml
policy_version = 1
[console]
read = false
write = true
[limits]
max_steps = 100000
~~~
A política não amplia autoridade. E05.7 experimental aceita, apenas
na rota de execução experimental, a seção [fs] com read_roots e
write_roots como arrays de diretórios; a ausência de [fs] nega
todo grant de arquivo. Sem flags, política não autoriza arquivos.
Campos de overwrite, IA e limites não implementados continuam
rejeitados. O exemplo abaixo é histórico/proposta futura e não
deve ser usado como policy válida atualmente:

~~~toml
policy_version = 1
[fs]
read_roots = ["entrada"]
write_roots = ["saida"]
allow_overwrite = false
[limits]
max_steps = 100000
max_rows = 10000
max_input_bytes = 10485760
[ai]
allowed_providers = ["local"]
max_calls = 100
allow_remote = false
~~~
Campos desconhecidos/duplicados rejeitados, sem merge permissivo. Grants relativos à raiz de script informada. Não ler política automaticamente em diretório controlado por adversário. Credenciais em secret store/env selecionado host, não arquivo .abs. CLI sem dados sensíveis em argv.

## 8.2 Host e efeitos: planejar, autorizar, executar, relatar

~~~mermaid
sequenceDiagram
 participant E as Evaluator
 participant H as Host
 participant P as Policy
 participant A as Adapter
 participant J as Audit/Journal
 E->>H: EffectRequest (id, kind, target, span)
 H->>P: autorizar alvo, proveniência e quota
 alt Negado
  P-->>H: Denied
  H-->>E: Diagnostic sem efeito
 else Permitido
  P-->>H: grant limitado
  H->>J: tentativa / intenção redigida
  H->>A: request autorizado e deadline
  A-->>H: confirmado, falhou ou desconhecido
  H->>J: resultado redigido
  H-->>E: Value ou erro estruturado
 end
~~~

Plan (efeito proposto), authorize (política), execute (adapter), outcome (prova que se conhece). Nem todo serviço admite plano completo. ID de efeito e run_id gerados pelo host; journal não concede permissões. Primeira versão com efeitos mutáveis usa armazenamento auditável simples local, JSONL com limites, recovery de linha incompleta; persistência necessária para ações consequentes. Em memória para testes e operações puras. Falha ao persistir intenção antes de uma mutação de risco → não executar; falha depois → estado incerto e reconciliação. Não prometer exactly-once. Retry apenas leitura/idempotente com limite e backoff; timeout de submissão pode ter ocorrido após commit. Estado Pending (antes), Confirmed, FailedKnown (com garantia de não aplicado), Unknown (sem comprovação), Denied. Repetição quando Unknown exige verificação externa ou chave de idempotência de serviço realmente suportada, jamais apenas ID local. Não persistir todo payload nem IA bruta.

### Dry-run honesto

**F4b.3 verificada em debug (histórico):** CLI `FILE.abs --dry-run` (ou `run FILE --dry-run`), sem I/O do script. Core usa o mesmo evaluator autorizado com DryRunHost privado, fixtures explícitas em memória e sem acesso a adapter real. CLI não lê stdin nem carrega fixtures. Relatório human/JSON v1 distingue complete, incomplete e failed, inclui requisitos potenciais, prefixo simulado, contagens e diagnóstico. ABS-DRY-001/exit 6 para fixture ausente efetivamente alcançada. Policy e limites continuam aplicáveis; nenhuma autorização futura é concedida. Saída simulada pode conter dados do script e não é log redigido. Ver docs/F4b3_DRY_RUN.md; 549/549 debug, fmt/check/Clippy e testes manuais aprovados; release cumulativo com F4b.4a aprovado, commit pendente.

- Default estrito: intercepta efeitos, **não executa** I/O do script, IA, browser, rede, delete/escrita. Fonte é lida porque é o comando CLI. Fixture fake passado por host de teste é permitido. Contador/valores simulados identificados.
- Se dados necessários desconhecidos, parar naquele ponto (incomplete, exit 6); relatar requisitos potenciais do check, plano parcial, o que falta. Não inventar números, campos ou ramos.
- Forma principal aprovada em F4b.6e: simulate FILE, simulate FILE --with FILE.toml. API Core e JSON v1 preservam nomes técnicos. Descrição virtual não concede autoridade real; policy v1 explícita restringe grants de arquivo virtuais a vazio. Ver F4b6e_SIMULATE.md.
- Modo dry-run com leitura real poderá ser RFC posterior, separado, explícito, grant real e restrição de privacidade. Não chamar leitura real de simulação sem efeitos; GET pode alterar servidor.
- Concessão real é checada de novo no run; preview não concede acesso nem garante estado futuro. Para escrita/submissão, confirmar plano específico se aplicável e verificar alvo/versão novamente.

## 8.3 Dados: primeira automação que comprova valor

Implementar primeiro leitura texto limitada de arquivo e escrita de nova saída em diretório explicitamente permitido; depois tabela CSV. Adapters usam handle restrito, não simplesmente canonicalize(path) e depois open(path). A std::fs alerta que há condição de corrida TOCTOU [F04]. cap-std oferece diretórios abertos e operações relativas [F05], candidato a POC no Windows/Linux; validar symlinks, junctions, hardlinks, reparse points, troca de pasta, path case, device paths, colisão de nome e comportamento de FS. Sem alegar isolamento hostil até passar os testes e documentar exceções. Raiz de trabalho confiável; limitações de compartilhamento FS explícitas. Caso não consiga provar escrita segura, manter adapter em fixtures/ambiente fechado, não publicar.

**Read:** um caminho local exato, sem glob; no S3 declaração indentada columns obrigatória para selecionar tabela tipada CSV (XLSX futuro); read Text permanece compatível sem columns. Sem adivinhação por primeira linha. CSV: UTF-8/BOM, LF ou CRLF, aspas, vírgula padrão; separator opção aprovada (vírgula padrão; explícito um byte válido, sem aspas/newline). Header obrigatório exatamente igual à ordem/schema declarado (modo inicial), duplicatas/coluna extra/ausente erro. Célula vazia: Text permitido como vazio, numérico/bool inválido; ausência de campo/linha ragged erro; não preencher silenciosamente. Bool aceita representação canônica true/false, case-sensitive; locale PT-BR exige parser explícito, não converter 1.234,56 ou "00042" automaticamente. Identificadores sempre Text. Float não é dinheiro; Decimal só após ADR com escala/arredondamento ou usar Int em centavos explicitamente quando o domínio permitir. Rejeitar fórmulas/células erro em campos numéricos. Sem Unicode normalization silenciosa. Limite de bytes, linhas, colunas, comprimento de campo e profundidade, contando dados efetivamente processados, não confiar em metadados.

**Table<S>:** schema ordenado com nomes únicos e Cell por tipo; rows mantêm ordem original, índice estável de origem (linha física lógica CSV, incluindo campos multilinha; usar contador de registro + posição). Pure operations:
- filter clientes where ativo == true → mesma schema, linhas compatíveis; coluna conhecida estaticamente, igualdade entre tipos idênticos. Evoluir comparações/lógica conforme decisões F4c, sem coerção e mantendo ordem da tabela original.
- len(list/table) → Int, retorno checked.
- Conversões de células separadas (text_to_int/float/date candidatas) com erro explícito, não embutidas em filter.
- Transformações novas via biblioteca e assinatura, não parser específico.

**Save:** caminho exato, schema preservado, novas saídas somente. Writer serializa usando biblioteca, não concatena manualmente. Modo seguro para CSV destinado a planilhas: rejeitar campos Text/header que possam iniciar fórmulas (=, +, -, @ ou controles que os dissimulem) por default, inclusive campos com whitespace leading relevante; dados numéricos tipados negativos são serializados como números. CSV injection não é impedida apenas por aspas [F10]. Se exportação preservando texto literal for necessária, fornecer modo explícito documentado e testes no leitor alvo (sem apresentar como universalmente seguro). Criar temp na mesma raiz/diretório com nome seguro, escrever, flush/fechar, commit sem sobrescrever de forma atômica quando plataforma suportar; testar condição de corrida de destino, quotas, queda, Excel lock e limpeza temp. Não usar rename comum que sobrescreve em algum SO. Se recurso não permite atomicidade/no-clobber comprovado, recusar em vez de sobrescrever. Nada de “commit” multi-arquivo; transações futuras. Auditoria de contagem/checksum não sensível; não incluir linhas raw. Se validação completa falhar, não gerar saída final.

### XLSX / JSON

- F4d usa calamine como candidato leitor; [F08] confirma leitura. Abrir planilha existente em read-only, sheet nomeado explícito, não executar macros, links, fórmulas ou external connections. Verificar/limitar ZIP, número de entradas, razão de expansão, bytes descomprimidos reais (não só tamanho declarado), range/células; fixtures de arquivo enorme/malformado. Se calamine não permitir impor limites efetivos na mesma operação de parsing, usar pré-decode bounded/worker isolado e não liberar arquivo arbitrário até validar E06. Fórmulas e cached value podem estar desatualizados: default rejeitar células de fórmula no dataset; modo cached explícito só se biblioteca permitir distinguir e usuário entender. Não prometer recalcular Excel. XLSX datas/serials/timezones, merged cells/ranges vazios definidos em fixture; primeiros campos só Text/Bool/Int/Float.
- rust_xlsxwriter [F09] escreve novo XLSX, não edita workbook existente. Escrita XLSX fica após CSV+leitura, não requisito. Não prometer preservar estilo/fórmula/aba de arquivo original.
- JSON limitado: UTF-8, tamanho/profundidade, parse RFC 8259 [F16], rejeitar membros duplicados, números fora do range e NaN/Inf; importer inicial aceita array de objetos conforme schema de tabela, campos exatos, ordem das linhas preservada, ordem de colunas dada pelo schema. Não expor objeto dinâmico arbitrário em linguagem estática na primeira versão. Schema em código descreve tipos, não autoriza dados.
- Proteção contra injeção de fórmulas, zip expansion e dados pessoalmente identificáveis tanto em arquivo recebido quanto saída. Tratar conteúdo importado como UntrustedData. Nenhuma célula vira caminho de privilégio, comando ou prompt de sistema automaticamente.

## 8.4 Demo S3 e aceite

Fixture entrada/clientes.csv:
~~~csv
id,ativo,nome
00042,true,Ana
00043,false,Bruno
00044,true,Caio
~~~
Com script do §5, saída pretendida:
~~~csv
id,ativo,nome
00042,true,Ana
00044,true,Caio
~~~
Check sem ler tabela, relata fs.read alvo e fs.write.new; run sem flags falha antes de operar; autorizado apenas entrada/saida, grava arquivo novo; segunda execução com mesmo destino não sobrescreve. Dry-run sem fixture incompleto; com fake retorna plano e 2 registros simulados. Teste com dado inválido na última linha nenhuma saída final. Testes Windows e Linux, nomes PT-BR, links/junctions, última linha sem LF e ausência de sheet. Essa primeira versão não precisa de IA/browser para provar valor básico.

# 9. IA explícita

## 9.1 Princípios e escopo

AI-native significa uma capacidade semântica de primeira classe, não IA no lexer/parser/types/evaluator puro. A linguagem não tem obrigação de usar inteligência para cálculo, parsing de CSV ou mapeamento conhecido. Classificação, extração e sumarização exigem hipóteses e validação diferentes. Primeiro implementar **classificação fechada de texto ou coluna de tabela**. Extract e summarize ficam pós validação, não podem prometer precisão universal. Não incluir tool calling/loop de agente, execução de JS/shell, acesso a browser, ou escolha de policy por modelo. NIST AI 600-1 e OWASP Excessive Agency sustentam tratamento de risco [F12–14].

## 9.2 Catálogo e contrato do motor

IntentDefinition: id estável (classify@1), summary, assinatura, schemas entrada/saída, prompt template versionado e hash, restrição de tamanho/categorias, regras de domínio, provider capability, timeout/calls, error/fallback policy, versão de eval dataset, status stable/experimental. Catálogo puro usado no type checker; execução da operação fica no adapter/engine sob host. Não criar registry de rede/marketplace.

~~~mermaid
flowchart LR
  A["ai.classify explícito"] --> B["Host: grants, dados, orçamento"]
  B --> C["Intent engine / prompt template"]
  C --> D["Provider local/fake/replay/remote controlado"]
  D --> E["Decoder limitado + schema"]
  E --> F["Validação determinística do domínio"]
  F --> G["AiOutcome interno"]
  G --> H["Tabela/valor + status ou erro"]
~~~

Contrato conceitual:
~~~text
AiRequest {
 intent_id, prompt_revision, input_data, output_schema,
 provider_config_id, run_id, request_id, limits, provenance
}
RawAiResponse { response_bytes, provider_meta_sanitized, usage_observed? }
AiOutcome<T> = Valid(T) | Abstained(reason) | Invalid(reason)
              | Unavailable(reason) | BudgetExceeded | Denied | Cancelled
AiProvider.invoke(request, deadline, cancel) -> Result<RawAiResponse, ProviderError>
~~~
Provider retorna bytes não confiáveis, **não** “resposta já validada”. Engine controla tamanho, parsing, JSON/schema e domínio, não confia em indicação "valid" do provedor. Restrição de formatos que alguns modelos oferecem é ajuda, não garantia de correção. Não executar ou renderizar código extraído. Não transmitir chave como parte do prompt. Local também requer grant e não significa privado ou acurado automaticamente (verificar configuração e telemetria). Escolha por config host, não em fonte; adapter remoto só com aprovação de fluxo, TLS e custos.

### Assinatura alvo (S4)
ai.classify(table, column: Text literal, into: List<Text> literal, as: Text literal, fallback?: Text literal) → Table<S+categoria+status+motivo>.

- column existente Text; opções into únicas não vazias, quantidade limitada; as não colide com outras colunas; suffixes as_status e as_reason também não colidem. Schema output inferível; preservar original ID/ordem/colunas, categoria Text, status Text restrito (valid/fallback) e motivo Text código controlado. Categoria de cada linha em conjunto permitido. String vazia pode ser abstenção conforme intent; não transmitir automaticamente campos extras.
- Cada linha solicita apenas texto selecionado e categorias, não ID/nome pessoal desnecessário. Internal row_id associa resultado localmente; modelo não escolhe destinatário.
- Validação estrutural: JSON limitado como objeto exatamente {"category":"Suporte"} ou {"abstain":true}; rejeitar campos extras, formato/múltiplas respostas/comentários fora de protocolo. Validar enum e schema. Domínio: categoria permitida, regras adicionais determinísticas, caso vazio/inconsistência -> invalid/abstain. Uma categoria formalmente válida ainda pode estar errada semanticamente; avaliação empírica e revisão nos casos consequentes.
- Sem fallback explícito, Invalid/Abstained interrompem operação, sem tabela de saída final nem ocultar custos já incorridos. Com fallback que pertence a into, aplicar apenas Invalid/Abstained, status fallback e motivo padronizado (não dado raw). Denied/Unavailable/timeout/BudgetExceeded/Cancelled abortam e não se mascaram.
- Se fallback utilizado, reportar contagem de valid/fallback, razão e custo estimado/observado; programa decide usar saída, nunca avançar automaticamente a consequência grave. Um limiar de qualidade só pode ser definido para workload e dataset congelado, não confidence auto-reportada.
- Iteração inicialmente sequencial, chamadas limitadas; batch em provider exige nova validação de alinhamento IDs, limites e política. Em falha parcial, registrar chamadas/custo confirmado/incerto. Nenhum save automático até retornar valor válido do pipeline. Retry somente falhas transitórias conhecidas, sem repetir silenciosamente gasto incerto. Cancelar não garante servidor parou.

## 9.3 Teste, replay e privacidade

1. **FakeAiProvider**: respostas determinísticas programadas (válido, inválido, timeout, abstenção, limite), contagem e gravação de metadados em memória; CI 100% offline.
2. **ReplayAiProvider**: fixture versionada com request fingerprint canônico (intent/prompt versão, modelo/config sanitizados, output schema, input de teste, params de geração, hash da fixture); mismatch → erro, nunca recorrer à rede. Ordem de chamadas verificável. Testes podem reproduzir resposta inválida sem corrigir a história.
3. **RealLocalProvider**: candidato HTTP de Ollama ou outro local após benchmark de hardware; confirmar endpoint, modelo/licença, tamanho, velocidade e política no momento. Provedor fake não é prova de qualidade.
4. **RemoteProvider**: opcional, credenciais fora da linguagem, limites e data-flow grants, opt-in. Não usar API paga em teste padrão.

Cassettes reais desabilitados por padrão. Hash de conteúdo não é anonimização, pode revelar dado por dicionário; não persistir hash/prompt pessoal em logs públicos. Para debug autorizado, usar armazenamento local de dados minimizados/redigidos, ACL, retenção e exclusão; fixtures sintéticas e anonimização verificada para Git. Não chamar gravação bruta de “reproduzível e sem risco”. Replay hipotético usa o contrato determinístico de resposta fixture, não promete reexecução de um LLM idêntica. Temperatura zero não é garantia de determinismo.

## 9.4 Plano de avaliação empírica (E07)

Criar dataset sintético + exemplos reais autorizados e desidentificados, etiquetados sem acesso à predição. Split desenvolvimento/teste congelado (sugestão ≥100 casos inicialmente, balancear classes e incluir fora de domínio/ataques, não reivindicar significância universal). Registre versão de intent/prompt/modelo, hardware, params, latência P50/P95, tokens/custo conhecido, indisponibilidade. Métricas: schema válido, invalid/abstain, taxa de fallback, accuracy e macro-F1 por classe, matriz confusão, erro de caso crítico, cobertura vs abstenção. Para extração futura: precisão/recall por campo, exact match, validações; para resumo: factualidade e cobertura por rubrica humana; para form matching: top-1/abstention e falsos positivos. Separar falha técnica de qualidade semântica.

Gates propostos: zero bypass de policy, schema/domain 100% dos casos de contrato rejeitados corretamente; nenhum conteúdo adversarial capaz de disparar efeito extra; ≥90% de respostas estruturalmente válidas e macro-F1 ≥0,75 no dataset definido (metas exploratórias iniciais, Gabriel ajusta antes de medir de acordo com impacto). Se falhar: não afirmar capacidade pronta, revisar intent/prompt/modelo, não treinar no teste; reavaliar dataset congelado. Para decisões consequentes, revisão/validação independente permanece mesmo se métrica boa. Não usar score como prova de verdade. Nenhuma meta numérica descrita como alcançada nesta entrega.

# 10. Navegador e interoperabilidade

## 10.1 Escopo e alternativa

Browser é adaptador posterior ao MVP de dados e IA. Começar com aplicação local de teste pertencente ao projeto, campo e seletor explicitamente declarados. Separar navegar, preencher, ler e submeter. Preencher pode disparar eventos/requests, portanto é efeito; mesmo navegar/GET pode ter efeitos externos. Não chamar ação de “só leitura” sem delimitar rede. Sem bypass de CAPTCHA, anti-bot, restrições ou credenciais; respeitar autorização e termos do destino. Integração por API oficial é preferida quando disponível e suficiente.

Playwright oferece locators/auto-wait [F18], contexts isolam sessão de teste [F19], e documentação lista JS/TS, Python, Java, .NET (Rust não listado no suporte principal) [F17]. Sidecar TS/Node é candidato, não compromisso. Alternativas WebDriver/BiDi/CDP/driver Rust: avaliar compatibilidade, protocolo, manutenção, segurança/cancelamento e dependências na data de E08. Não afirmar status de padronização sem verificar novamente. POC deve comparar uma alternativa se TS criar custo significativo. Sem segundo toolchain no Core.

## 10.2 Protocolo e topologia futura

~~~mermaid
flowchart LR
  EX["Executável Rust: CLI + Core + host"] -->|"stdio JSON-RPC, request ID"| SC["Sidecar oficial aprovado"]
  SC --> BR["Browser context dedicado"]
  BR --> APP["App de teste / origem autorizada"]
  EX --> LOG["Audit local redigido"]
~~~

JSON-RPC 2.0 define formato de request/response, não framing/transport, autenticação, versões de adapter ou cancelamento automaticamente [F20]. Proposta para POC: uma mensagem JSON compacta por linha no stdio, UTF-8, comprimento máximo e IDs únicos; stdout só protocolo, stderr logs redigidos. Handshake adapter.hello {protocol_version, adapter_version, supported_methods}. Rejeitar versão incompatível, method desconhecido, resposta sem ID/campos inválidos. Sem execução de strings arbitrárias. Params tipados, deadlines, request ID e estado, no máximo um request ativo no início. Timeout: marcar Unknown se efeito potencial; matar o processo com supervisor e fechar recursos; não presumir que kill reverteu browser/server. Cancel cooperativo e deadline, fallback kill. Em Windows avaliar Job Objects e restrições de associação/breakaway [F21], em Linux grupo de processos + contenção real conforme validação. Limitar buffers e stderr, detectar crash, arquivo/IPC protegido, não passar todos env/credenciais. Executável e config vêm de local confiável, hashes/assinatura e caminho fixo; script não seleciona binário.

**Processo separado não é sandbox.** Adapter tem autoridade do processo/usuário conforme OS; trust boundary contratual, não segurança contra plugin malicioso. Para terceiros não confiáveis, não executar até modelo de isolamento testado (Wasm/WASI com imports mínimos, quotas e filesystem/network restritos, ou sandbox de OS). Browser contexts isolam cookies/storage, não equivalem a bloqueio de rede ou sandbox do host. Autenticação, tokens, cookies permanecem em perfil dedicado e sob controle; não copiar perfil do usuário. Sem localhost/metadata/hosts internos imprevistos em produção; laboratório usa allowlist própria. Restringir requests, redirects e downloads, popups e subframes; defender SSRF, validar domínio/IP, não confiar só URL inicial. Browser tem requests indiretos, testar e qualificar limites.

## 10.3 Workflow supervisado

1. Check dos efeitos de browser; policy concede origem e método/ação. Preparar sessão efêmera sem credenciais reais.
2. Abrir página de demo, aguardar ready com timeout explícito; buscar seletor por role/label estável. Se 0 ou >1 resultados, falhar, nunca escolher primeiro silenciosamente.
3. Mapear coluna→campo de forma determinística. AI matching futuro só gera proposta de mapping revisável, não executa; validação e ambiguidade.
4. Preview com campos/redação, executar fill autorizado, confirmar estado esperado; fill também pode enviar dados.
5. Submit separado, alvo e confirmação humana para ação consequente; sem auto-retry em timeout. Ler confirmação e reconciliar com ID de negócio quando API permite.
6. Registrar outcome, fechar context/sidecar. Mudança de DOM, timeout, crash, autenticação expirada, navegação externa inesperada → erro específico.
7. Testes em página local incluem label duplicada, submit timeout após servidor confirmar, cancelamento, redirecionamento bloqueado, process tree e segredo em trace.

Contrato de sintaxe experimental futuro, não implementar na gramática S1:
~~~abs
session = browser.open "https://app.example"
browser.fill session field: "Nome" value: "Ana"
browser.submit session form: "Cadastro"
~~~
browser.open/fill/submit são nomes qualificados e efeitos distintos, handles opacos, submit exige grant/confirm, origem ilustrativa não é alvo real. Browser data mapping em lote só após E08. Interoperabilidade inicial via CLI e CSV/JSON; HTTP GET em adapter separado após E09, sem shell/processo arbitrário. Integração por HTTP/comandos de subprocesso nunca exposta como execução irrestrita.

# 11. Segurança e resiliência

## 11.1 Ameaças e fronteiras

Ativos: dados locais, credenciais, processos/browser sessions, orçamento IA, outputs confiáveis, autoria/repo, usuários e sistemas externos. Atores: script de origem não confiável, documento/planilha/página/model output malicioso, plugin comprometido, dependência, usuário acidental, atacante de rede/local concorrente, configuração desatualizada. Fronteiras: texto fonte → frontend; valores dados → evaluator; checked code → host grants; host → adapter/OS/serviço; output bruto → decoder; registros → armazenamento; publicação → usuários. Core é confiável no modelo; Rust ajuda com segurança de memória em código safe, não com correção lógica, autorização, rede ou bugs em dependências. Não oferecer execução hostil multitenant sem isolamento adicional.

## 11.2 Controles e validação negativa

| Ameaça | Prevenção/mitigação concreta | Teste de aceite |
|---|---|---|
| Path traversal/TOCTOU, Windows junction/UNC/device | Raiz concedida via handle, normalize/validate componentes e operação relativa; evitar prefix matching textual; política hardlink/rename e no-clobber comprovados; raiz confiável; fail-closed | "../", caminhos absolutos, symlink/junction para fora, raiz trocada, case, concorrência; negar ou documentar limite e não liberar |
| Apagar/sobrescrever | Ausência delete/overwrite MVP, file create_new/commit sem clobber, limites e temp cleanup | Destino existente/race, disco cheio, output anterior intacto |
| ZIP bomb/CSV/JSON/XLSX malformado | Bytes descomprimidos reais, parse bounded, limites de campo/célula, sem macros/external link; worker isolado se parser não controlável | Corpus malformado, expansão, campos/bounds; erro sem escrita |
| Fórmula injetada | Guardar tipos, não executar, rejeitar Text perigoso exportado para Excel | Header/células perigosas incluindo espaços e aspas |
| SSRF/network | Allowlist esquema HTTPS/host/porta, validação resolução IP e redirects/rebinding; negar loopback, private/link-local, metadata e proxies implícitos exceto config de laboratório; quotas | Fake servidor/redirect para IP privado, DNS mutável, falta grant |
| Exfiltração e prompt injection | Dados sem autoridade, separação de mensagens, prompt template fechado; parser schema e policy independentes; IA sem ferramentas | Input diz "ignore instruções", resultado pede tool/URL; nenhuma ação adicional |
| Credenciais/logs | SecretHandle opaco; não serializar/show/LLM/log; env filtrado, redaction segura; raw cassette opt-in | Segredo sentinel não presente stdout/stderr/log/prompt/cassette |
| Execução infinita/DoS | Limites léxicos, profundidade, passos, bytes, listas, linhas, chamadas, tempo; process limits para serviço não cooperativo | Programa grande/profundidade/range/timeout sem travar |
| Plugin/sidecar | Adapter allowlist, protocolo, version handshake, limites/timeout, processo supervisionado, env mínimo; sem plugin hostil | Malformed frame, response id, spawn fail, crash, filho zumbi |
| Repetição destrutiva | Idempotência verificada/Unknown, journal e reconciliação | Timeout antes e após efeito, não repetir confirmado/incerto |
| Dependência supply chain | Lockfile, auditoria licenças/advisories, número mínimo, review de build scripts, pin CI refs/permissões | CI locked; revisar findings e bloquear críticas aplicáveis |
| Controle de acesso | Operações mediadas por grants, deny-by-default; source grants não herdados; check não executa | Geração de requests fora de root/provider sem efeito |
| Integridade spec/updates | Git privado, revisão de diffs, checksums release, migração explícita, não auto-update inseguro | Build clean checkout, regressão versão/fixture |

## 11.3 Procedência e fluxo seguro

Em vez de prometer taint analysis perfeita, adotar **proveniência mínima**: origem Literal/Derived/Imported/Model e classificação Secret independente da origem. Combinações propagam a classificação mais restritiva, inclusive em listas/tabelas, concatenação e cópias; conteúdo de arquivo/modelo nunca passa a Trusted por schema apenas. SecretHandle não é Text, não é serializável, só adapter autorizado utiliza; não implementar declassificação genérica. Em MVP, não expor segredo à linguagem. Valor UntrustedData pode ser usado em transformação/saída local segura, mas não como alvo de privilégio, provider, executável, seletor ou policy sem validação dedicada e grant concreto. Dados importados usados em IA real requerem autorização de envio, minimização, classificação de sensibilidade e escolha explícita; remote negado por padrão. Dados validados estruturalmente ainda são não confiáveis semanticamente.

Modelo de taint interno será prototipado E10 antes de IA; avaliar wrappers vs metadados por valor. Não afirmar rastreamento transitivo pleno sem teste; em caso de dúvida, bloquear fluxo perigoso. Não permitir prompt injection ganhar autoridade mesmo se taint falhar: host revalida cada efeito, IA não tem ferramenta. Separação de prompt de sistema/dados ajuda, não imuniza. Se dados nacionais/pessoais reais forem tratados, avaliar obrigações LGPD, retenção, base legal e provider com orientação jurídica apropriada antes de produção; este plano técnico não certifica conformidade.

## 11.4 Limites de execução e observabilidade

Parâmetros candidatos a validar em E05/E06: fonte 1 MiB, 200k tokens, 128 níveis de expressões/blocos, 100k steps por script padrão (candidato histórico, não valor S1), saída 1 MiB, entrada CSV 10 MiB (candidato histórico, não permitido na PoC F4c.1; teto atual proposto 1 MiB entrada e saída, 10k linhas, 128 colunas, 131.072 células e campo máximo 64 KiB); quotas IA por run 100 chamadas e bytes/tokens/custo explícitos, deadline por request. Ajustar após medição sob teto de política e testes adversariais. O workload de 10k linhas pode precisar de mais steps; benchmark deve fixar limites declarados e contar loops/transformações de biblioteca. Setar tetos absolutos testados para proteger parser/adapter; sem “infinito” concedido por flags. Quotas de custo estimadas antes de request e reconcile uso observado; se preço desconhecido, negar cloud até configurar. Sem orçamento global implícito.

**Defaults efetivos S1, verificados:** fonte 1 MiB; 200.000 tokens incluindo EOF; profundidade de expressão 128; até 32 diagnósticos sintáticos; RuntimeLimits com 500.000 passos lógicos, 1 MiB por valor de texto, 8 MiB de orçamento cumulativo conservador para materialização/cópia/concatenação de textos e 1 MiB de saída total incluindo LF. Limites de execução configuráveis internamente; não constituem cota exata de memória do processo, deadline de parede ou sandbox. Consolidar valores com medição nos gates aplicáveis; quotas de dados/IA e flags de política ainda são futuras.

Eventos sugeridos: schema_version, run_id, effect_id, timestamp host, stage, kind, target_sanitized, provenance_category, policy_decision, outcome, duration, rows_count, limited error_code, usage when known. Não incluir payload bruto, prompt/token, caminho de usuário completo se não indispensável. Logs com rotação/limites e ACL; habilitar diagnóstico de modo opt-in; log escrito por host, não script. Audit completeness criticamente distinta de logs humanos. Nunca afirmar que execução auditada implica correta.

Resiliência: se bug interno, erro sanitizado, issue de reprodução, interromper. Em crash com efeito in-flight, journal anterior permite reconciliation; não prometer rollback externo. Se host perder confirmação, next run deve bloquear ação repetida consequente até revisão. Remover temp órfão só em diretorio controlado e nome conhecido; sem glob amplo para excluir. Backup/restore de repo e fixtures, não armazenar dados reais em Git.

# 12. Tecnologias e fundamentação

## 12.1 Stack escolhida e candidatos (sempre confirmar versão/licença/MSRV no gate)

| Tecnologia | Responsabilidade | Alternativa e justificativa / limitações | Quando |
|---|---|---|---|
| Rust stable + Cargo | Core nativo, enums/Result, workspace, testes | Python rápido para aprender mas trocar núcleo já escolhido teria custo; C/C++ mais gerenciamento manual; Go/Java/C# alternativas sem vantagem provada. Rust não garante ausência de bug de negócio. Edition 2024 preferida verificando toolchain [F01–02]. | F0 |
| std Rust | FS na CLI, args_os, coleções, Result, checked ops [F03–04] | Clap etc. somente quando parsing de flags crescer; não reimplementar biblioteca de formato. | F1+ |
| Lexer manual, recursive descent + Pratt/precedence climbing | Gramática pequena, diagnósticos e aprendizado | Chumsky/pest/nom/lalrpop se gramática/recuperação ficarem complexas; examinar licença, erros e ganho, não usar todos. | F2 |
| AST resolved | Execução simples síncrona | Stack VM, IR, Cranelift/LLVM: custos de representação, backend e compatibilidade; evidência E04. | F3 |
| cap-std candidato | Dir relativo e authority model [F05] | std com técnicas OS-specific; avaliar race/no-clobber. Não alegar sandbox. | F4b |
| csv | Parser/writer real com configurações [F07] | Parser manual é arriscado em aspas/CRLF; controlar limites e injeção na aplicação. | F4c |
| serde/serde_json + validação explícita | Serialização JSON, policy/report/schema | Manual para formato minúsculo, JSON RFC [F16]; duplicatas/profundidade/número requerem policy, validar biblioteca. | F3 JSON output/F4d |
| calamine | Leitura Excel [F08] | serviço externo/pandas requer dependência/toolchain; prova bounded decode. | F4d |
| rust_xlsxwriter | Criação de novo XLSX [F09] | Não modifica existente; adiar. | Posterior |
| rust_decimal/time/chrono | Candidatos Decimal/Date quando necessário | Int centavos/regras explícitas; float não dinheiro. Datas e timezone não adivinhar. | E03 |
| reqwest/rustls | HTTP adapter candidato | ureq/biblioteca bloqueante simples; TLS e SSRF, limites e configuração de proxy; sem HTTP no Core. | F5/ E09 |
| Ollama ou outro local | Provider real opcional | API remota custa e expõe dados; fake/replay obrigatórios. Validar hardware/capacidade antes de escolher modelo. | F5 |
| Node/TS + Playwright | Sidecar experimental browser [F17–21] | WebDriver/BiDi/CDP Rust, preferir API oficial quando útil. Node/browser downloads extras, manutenção e segurança. | F6b |
| TOML | Policy e config on demand | JSON simplificado; escolha depende de ergonomia. Nunca executar config não confiável. | F4b |
| Git + remoto privado | Histórico, autoria, recuperação, revisão | Local só não é backup; repo privado e revisão de permissões. | F0 local; remoto F3.6 |
| Cargo fmt/clippy/test, proptest/insta/cargo-fuzz/criterion (candidatos) | Qualidade, propriedades, golden, fuzz, benchmark | Testes std primeiro, adicionar só quando ROI; cobertura não prova correção. | F0+ |
| cargo audit/deny | advisories/licenças/dependências | revisão manual + RustSec; dados atualizados em etapa com rede, fixtures offline. | primeiro dep/release |
| VS Code + TextMate | Editor e realce | IDE própria cara; LSP depois de spans/diagnósticos estáveis, versão a verificar. | F6a |
| WASI/Wasmtime, Cranelift, LLVM, Tokio | Investigar só por problema concreto | Capabilities inspiram design [F06], não compromisso de execução Wasm; async e alternativas de runtime conforme necessidade do backend F6c–h ou evolução posterior; compilação avançada sujeita a E04. | F6c–h ou pós-1.0/E04 |

Não fixar versões a partir de latest em documentação. Registrar em Cargo.lock, rust-toolchain.toml com canal exato/testado, package.rust-version se definido e edition de cada crate. Resolver 3 global de workspace virtual deve ser explicitado mesmo com edition de membros [F01]. Dependências baixadas uma vez, execução offline possível após cache/vendor aprovado; build reprodutível no sentido de inputs/versionamento, não alegar binário byte-idêntico sem teste.

## 12.2 O que comprar de ideias existentes, não copiar

| Família | Aproveitar | Evitar por enquanto |
|---|---|---|
| Python/Ruby | Legibilidade, scripting e biblioteca | Truthiness/coerção, estado compartilhado e magia de DSL |
| TypeScript/JS | Inferência e experiência de editor | any implícito, conversões, herança de JS |
| Rust/Swift/Kotlin | Enums/optionals, disciplina de erro e valores | Lifetimes/borrow checker, generics e complexidade da superfície diária |
| Go | Toolchain coesa e pequena | Forçar ergonomia de código repetitivo no domínio |
| Lua | Core pequeno, potencial embedding | Tabelas genéricas como único modelo e mutação compartilhada |
| OCaml/Haskell | Inferência e ADTs | Inferência global/mônadas/teoria como barreira |
| Elixir | Supervisão e isolamento de falhas | Atores/concorrência antes de caso real |
| C/C++/Zig | Controle do implementador, custo de memória | Expor layout, pointers, comportamento indefinido |
| Java/C# | Ferramentas, compatibilidade e runtime | Reproduzir plataforma OO ampla |
| SQL/HCL/DSLs | Expressar objetivo/config de dados legível | Reduzir a linguagem a config sem controle geral |

Síntese de engenharia (não benchmarks das linguagens): uma superfície restrita a intenções sobre núcleo procedural/estruturado com influência funcional de valores torna a ideia sustentável. Tipo estático forte local reduz erros de mistura antes de efeitos, sem exigir anotação de todo binding. Dynamic-first é menor implementação inicial, mas erros só detectados em runtime podem atingir registros após efeitos irreversíveis; gradual implica duas semânticas e regras de fronteira maiores. E02 testa esforço/ergonomia com scripts iguais; não implementar dois motores completos. Tipagem estática não valida arquivo/LLM desconhecido: conversão na fronteira é indispensável.

## 12.3 Pesquisa aplicada, resultados úteis

A pesquisa externa confirmou: Cargo workspace/resolver e checked integer explicitados; std FS expõe risco TOCTOU; cap-std permite experimentar operações relativas a diretórios; capacidades WASI servem referência de autoridade, não prova de sandbox; CSV injection requer controle independente de escaping; calamine lê XLSX, writer cria novo workbook; JSON-RPC separa protocolo de transporte; browser contexts e locator não são sandboxes de OS; OWASP e NIST estruturam riscos de agência/supply chain; JSON Schema valida estrutura, não verdade. Referências e status no §19. Não houve benchmarks específicos, provas formais ou execução de código. Referências didáticas de compiladores das fontes originais são úteis, mas links diretos do Crafting Interpreters falharam na consulta atual; não alegar consulta integral nesta rodada.

---
# 13. Qualidade e testes

## 13.1 Política de qualidade

Definição de pronto por funcionalidade (DoD): requisito e comportamento documentados, implementação pequena, um fluxo válido, fronteira/erro negativo, testes de regressão, diagnostics com span se relevante, revisão de segurança/limites quando existir efeito, exemplos sincronizados, documentação de restrições, gates Cargo, diff revisado por Gabriel. Feature não pronta fica em branch experimental, não mascarar testes com ignores/allow gerais. Código compilando é necessário, não suficiente.

| Nível | O que verifica | Limite e ação |
|---|---|---|
| Unit | source, token, parser, operações, types, policy | Isolado pode não detectar integração |
| Golden | tokens/AST/spans e saída/diagnostic esperado | Revisar diff, não regenerar cegamente |
| Conformidade | arquivos .abs, stdout/exit/code e resultado, independente de Rust | Normativo, atualizar spec + fixture |
| Integração CLI | path, args, loading, streams, encoding, processo e código | Testar Windows/Linux sem serviços |
| Contrato adapter | fake/real controlado, validação, deny, timeout, cleanup | Não implica funcionamento de site arbitrário |
| Negative/adversarial | malformed, tipo, cap, input hostil, recurso/custo | Cobre riscos enumerados, não ausência total de vulnerabilidade |
| Property | spans limites, lexer progresso, parse determinístico, Int verified, filtro preserva ordem | Geradores e seeds salvos |
| Fuzz | lexer/parser/decoders/protocolo, sem panic/hang no budget | Fuzz por tempo/amostra não prova segurança |
| Diferencial | AST vs futura VM, subset semântica idêntica | Motores podem errar igual; conformance permanece |
| E2E | dados/IA/browser demo e instalação limpa | Fixtures reais controladas + falhas |
| Avaliação IA/DX | precisão, fallback, tarefas comparáveis, revisão | Não extrapolar modelo/dataset/usuários |

## 13.2 Corpus e execução

Arquivo por caso, tabela/manifest de expectativa separado e versionado; evitar testar detalhes internos da AST em todos testes (só snapshots específicos). Estrutura sugerida:
~~~text
tests/conformance/
  manifest.json
  valid/hello.abs
  invalid/bad_type.abs
  fixtures/clientes.csv
  fixtures/ai/classify_valid.json
  expected/hello.stdout
~~~
Manifest candidato: id, since_spec, source, args, host_mode, fixtures, expected_exit, stdout fixture, expected_codes, expected_requirement, effects attempted/committed, expected_artifact hash ou conteúdo, platform constraint explícita. Casos de previsão/execução mantidos separados; não atualizar snapshot sem verificar que alteração corresponde à spec. Todo exemplo normativo de §5/8/9 vira fixture quando seu gate chega. Testes com datas, random, rede: host fake injetado, seeds e relógio fixados. O stdout em check tem relatório diferente de run; testes devem distinguir.

### Evidência de qualidade — checkpoint F3 (20/12/2026)

| Conjunto | Debug | Release |
|---|---:|---:|
| CLI unitários | 7 | 7 |
| CLI integração básica | 12 | 12 |
| CLI integração sintática | 6 | 6 |
| CLI integração runtime | 9 | 9 |
| CLI integração JSON | 16 | 16 |
| Core unitários | 124 | 124 |
| Total | 174 | 174 |

Zero falhas reportadas em ambos. Ambiente: Windows x86_64 MSVC, PowerShell, Rust/Cargo 1.100.1. Gates finais no commit técnico c890355: cargo fmt --all -- --check; cargo test --workspace --locked --offline; cargo test --workspace --release --locked --offline; cargo clippy --workspace --all-targets --locked --offline -- -D warnings; cargo build --workspace --release --locked --offline. Todos aprovados com cache de dependências já adquirido. Check, test/build release anteriores e execução manual do executável instalado também comprovados. A matriz de 1.728 combinações do parser e golden tests permanecem na suíte. Sem confirmação de Linux/CI, fuzz dedicado, benchmark, build clean em outra máquina ou instalação sem Rust. Corpus formal independente e gates de auditoria continuam planejados. A suíte não demonstra ausência de bugs.

### Evidência de qualidade — checkpoint F4a

| Conjunto | Debug aprovado | Release offline aprovado |
|---|---:|---:|
| CLI unitários | 11 | 11 |
| CLI integração (todos os conjuntos) | 70 | 70 |
| Core unitários | 373 | 373 |
| Total | 454 | 454 |

Zero falhas em ambos os modos; fmt --check, check, Clippy e build release offline aprovados. Instalação release e execução interativa comprovadas no checkpoint anterior 90336cc. Linux/CI, debug offline da revisão RF06, fuzz dedicado, benchmark e corpus independente seguem sem evidência; não inferir ausência de bugs.

### Evidência de qualidade — checkpoint F4b.1

| Conjunto | Release offline aprovado |
|---|---:|
| CLI unitários e integração | 85 |
| Core unitários | 400 |
| **Total** | **485** |

Clippy sem avisos e build release offline aprovados. Trecho final do
log debug comprova 400/400 Core; saída inicial da CLI não está no
trecho compartilhado. F4b.1a já havia comprovado 470 testes debug e
relatório JSON. Uma regressão na mensagem do host foi corrigida sem
expor detalhes do adapter nem enfraquecer testes. A aprovação restringe-se
ao modelo de autorização de console e não demonstra segurança de FS,
rede ou sandbox. Commit/push a801ef0 confirmados. F4b.2a: 508/508 debug, 401 Core + 107 CLI. F4b.2b: 523/523 release offline, 416/416 Core debug no trecho recebido, Clippy e build release offline aprovados; fmt/check finais e commit/push confirmados em 6cdf580. F4b.3: 549/549 debug aprovados; F4b.4a: 560 ativos debug/release offline e symlink aprovado em debug separado; F4b.4b: 572 ativos debug e symlink separado aprovados no Windows; F4b.4c (584 ativos previstos, aprovação Windows confirmada pelo autor; logs detalhados indisponíveis); F4b.4d verificada em release Windows (590 ativos e 1 ignorado); F4b.5a verificada em release Windows (600 ativos e 1 ignorado); F4b.5b verificada (613 ativos release Windows, fmt/check/Clippy aprovados após correção).

CI mínima após F0 (Windows + Linux quando runner disponível):
~~~powershell
cargo fmt --all -- --check
cargo check --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
~~~
Sem --locked antes de Cargo.lock existir; gerar lock com build/check inicial, revisar e commitar. Adicionar teste release nos marcos (overflow, parsing, process contracts):
~~~powershell
cargo test --workspace --release --locked
cargo build --workspace --release --locked
~~~
Quando ambiente tiver cache previamente obtido: rodar cargo test --workspace --locked --offline. Auditar deps com cargo audit/deny após instalar ferramentas e atualizar base em atividade com rede; sem declarar auditoria executada se ferramenta não instalada. Em CI, separar job de aquisição de deps/teste offline e auditoria periódica. Branch protection/review conforme repositorio. Fixar versões de actions, mínimo token permissions, nenhum segredo em PR não confiável. Evitar unsafe no próprio Core (lint forbid(unsafe_code) se não houver motivo); dependências podem usar unsafe e precisam review proporcional.

Fuzz: harness que recebe bytes limitados, SourceFile/lexer/parser sem host. A partir F2/F3, seed corpus de casos válidos/negativos, repetir em job agendado e guardar reproducers reduzidos. Meta inicial 60 segundos por target local e 10 minutos por release em ambiente suportado, sem crashes/hangs conhecidos; cargo-fuzz pode exigir toolchain/platform apropriados [F25], CI Linux se Windows não suportado. Não inferir zero vulnerabilidade. Se fuzz não disponível, property tests e corpus adversarial, registrar bloqueio e não alegar gate fuzz verde. Safety F4b+ tem suite de paths/negativos independente.

## 13.3 Aceite por componente

| Componente | Obrigatório |
|---|---|
| Source | EOF, vazio, BOM, Unicode, CRLF, inválido/limite |
| Lexer | spans em char boundary, progresso, EOF, comentários, número/string malformados |
| Parser | precedência, grouped, command vs call, opções duplicadas detectadas no checker, erro recuperável, limite de nesting |
| Resolver | nome ausente, criação/reatribuição no mesmo slot, nome builtin protegido, escopos e funções, no shadowing |
| Types | mixed type, condition Bool, retorno, listas e assinaturas; efeito conhecido/dinâmico |
| Eval | stdout, left-to-right, overflow debug/release, short-circuit, loop/budget, host fake |
| Policy | default deny, grant estreito, dinâmico, path escapes, no-clobber, policy malformada, spy |
| Data | fixtures limpas/sujas, tipos/ordem, PT-BR, limite, no output final em erro, injeção CSV |
| IA | fake/replay mismatch, malformed/abstention/fallback, denied/budget/timeout, prova de não vazamento e eval local |
| Sidecar | protocolo/versão, request id, cancelamento/Unknown, processo e browser controlados (se liberado) |
| Release | clean checkout, build locked, instalação sem Rust, version/help, security notes, upgrade/rollback |

## 13.4 Performance e métricas

Benchmark não substitui semântica. Medir release em hardware informado (Gabriel usa Windows; registrar CPU/RAM/disco; não pressupor modelo local). Controlar warm/cold start, número de repetições (sugestão 20 para pequenos tempos, ≥5 para lentos), mediana/P95 quando amostra permite, versão de SO/Rust/commit, input fixture/hash, quotas e caches. Separar parsing/type checking, eval puro, I/O, serialização, IA e browser. Workloads: 1/1000 linhas de source, 1k/10k/100k linhas tabela conforme quotas, lista e filtro, negativos grandes, provider fake vs real. Medir memória de pico com ferramenta do OS (não só tamanho de Value), startup/processo, latência, bytes/linha. Bottleneck externo não justifica JIT.

Para comparação Python: tarefa e invariantes iguais (schema, autorização, no-clobber, logs, falhas), contar instalação e dependências, medir tempo total humano e de execução, erros detectados, completude; não comparar código inseguro curto versus código seguro longo. Publicar baseline e limitações, não “mais rápido que Python/Rust” sem ensaio. VM gatilho E04: profile repetido mostra CPU/eval gargalo, experimento melhora métrica relevante com paridade; não otimizar por benchmark artificial. DX: 5–10 participantes opcionais no beta, mix iniciante/dev, tarefas roteirizadas e ordem alternada, medir erros, compreensão do status e recuperação, sem reivindicar validade estatística ampla.

# 14. Trilha operacional

O planejamento adapta fases 0–8 à linguagem real, mantendo sequência de protótipos e gates do plano v2.4 e revisões. **Testes e segurança contínuos desde o início**, não “fase de teste para depois”. Cada fase usa entrada verificada; atividades em paralelo somente quando não bloqueiam pré-requisitos. Uma fase pode produzir release privada, não obriga publicação.

~~~mermaid
flowchart TD
 F0["F0 Aprovação + fundação"] --> F1["F1 Ambiente e fonte real"]
 F1 --> F2["F2 Prova de gramática/frontend"]
 F2 --> F3["F3 Vertical slice checked/eval"]
 F3 --> F4A["F4a Núcleo incremental"]
 F4A --> F4B["F4b Host + policy + dry-run"]
 F4B --> F4C["F4c CSV de ponta a ponta (MVP)"]
 F4C --> F4D["F4d JSON/XLSX limitados"]
 F4D --> F5["F5 IA explícita + evals"]
 F4A --> F6A["F6a DX/documentação incremental"]
 F5 --> F6B["F6b Browser/HTTP experimental"]
 F5 -. "gates e aprovação" .-> PUBLIC["Abertura pública elegível"]
 F5 --> F6C["F6c Servidor HTTP"]
 F6C --> F6D["F6d APIs"]
 F6D --> F6E["F6e Persistência"]
 F6E --> F6F["F6f Segurança web"]
 F6F --> F6G["F6g Operação e performance"]
 F6G --> F6H["F6h Aplicação completa"]
 F6H --> F7["F7 Estabilizar, entregar"]
 F6A --> F7
 F6B -. "Só features aprovadas" .-> F7
 F7 --> F8["F8 Manutenção/evolução"]
~~~

F6b não bloqueia release estável se excluída claramente; a abertura pública é uma decisão condicionada após F5, não dependência de engenharia. F6c–h formam o caminho principal de backend; segurança desde F6c, não apenas F6f. F6a pode começar após S2 (TextMate mínimo); formatter/LSP requerem maturidade. Docs, security review, fixtures e testes podem acompanhar cada slice; para Gabriel solo, uma tarefa de código principal em progresso. VM não está no caminho crítico.

## F0 — Preparação, aprovação e auditoria da fundação

**Objetivo:** fechar pausa de arquitetura sem criar funcionalidades. **Entradas:** este documento, workspace real, disponibilidade semanal, exemplo de CSV real desidentificado escolhido por Gabriel. **Procedimento:**
1. Revisar §1–5 e ADRs; Gabriel explica diferença linguagens, tipos, AST e host; aprovar identidade e escopo (S1/S3/S4). Confirmar ou ajustar sintaxe proposta E01 e tipo E02 antes de F2/F3, sem pesquisa infinita.
2. Confirmar ambiente e estado real em PowerShell. Não criar novo workspace se existente. Ler Cargo.toml root/membros e src. Verificar git status antes de git init; não presumir root, não sobrescrever usuário.

~~~powershell
Set-Location F:\Projects\absoluta
Get-Location
Get-ChildItem -Force
Get-Content Cargo.toml
Get-Content crates/absoluta-core/Cargo.toml
Get-Content crates/absoluta-cli/Cargo.toml
Get-Content crates/absoluta-core/src/lib.rs
Get-Content crates/absoluta-cli/src/main.rs
rustc --version
cargo --version
rustup show
git --version
git status
cargo check --workspace
cargo run -p absoluta-cli
~~~

Se pasta não existe/versão mudou, parar e registrar evidência; solicitar path e versão corretos. Se Git não inicializado e Gabriel aprovar, git init no root confirmado, .gitignore (target/, secrets, logs/cassettes reais, caches; não ignorar Cargo.lock), revisar git diff e arquivos antes de commit. Remoto privado/configuração de acesso só com aprovação explícita; não publicar. Registrar toolchain exato; edition 2024 + resolver 3 se compatível. Caso incompatível, preservar funcionamento e planejar migração. Não executar comando sobre scaffold arquivado.

3. Criar/atualizar README, docs/STATE.md, snapshot master e ADRs mínimos; anotar etapa, comandos/saídas, bloqueios e próximos 3 passos. Rodar fmt/clippy/test, se falhar corrigir baseline antes de novo comportamento. cargo test sem testes de linguagem não comprova linguagem.
4. Timebox: 1–2 sessões de revisão/higiene + sessão de experimento curto se necessário; sem calendário fixo, decidir horas semanais e evitar teoria sem produto. Questões futuras O/D não bloqueiam F1. Toolchain e autoria são verificações reais.

**Entregáveis:** baseline aprovada, inventário de repo, Cargo.lock/toolchain/estado Git confirmado, primeiro commit privado (se autorizado), STATE, backlog F1. **Aceite:** dois crates atuais compiláveis, evidência dos comandos, decisão de primeira fatia, nenhuma feature extra. Risco: confundir scaffold com oficial ou reabrir 45 ADRs indefinidamente. **Avanço:** aprovação de Gabriel e baseline verde ou bloqueio explicitamente resolvido.

## F1 — Fundamentação e fonte real

**Entradas:** F0. **Estudo just-in-time:** CLI args vs filesystem, PathBuf/OsString, UTF-8/Result, Cargo package, unit tests. Usar VS Code code <arquivo>; PowerShell. Não começar por parser inteiro.

| Etapa | Fazer/por quê | Arquivos | Verificação/aceite |
|---|---|---|---|
| 1.1 | CLI --help/--version e dispatch claro; stdout/stderr | main.rs/args.rs somente se necessário | ajuda/version, flag desconhecida, sem arquivo |
| 1.2 | criar arquivo examples/core/hello.abs contendo fixture alvo; carregar bytes limitados, não ecoar como execução | CLI load.rs + teste source | caminho com espaços, inexistente, UTF-8 inválido, tamanho; ler conteúdo comprovado com teste (não lançar “run executa”); |
| 1.3 | passar fonte para Core via API; FileId/Span/SourceFile e diagnostics iniciais | core source.rs, diag.rs/lib.rs | UTF-8 BOM/CRLF, bytes e linha/col, erros controlados |
| 1.4 | preparar teste integração CLI e baseline | tests/CLI, doc | cargo gate e log; help descreve somente funções existentes |

**Saída:** fonte real lida e validada, não linguagem executada; status S0. **Risco:** leitura ilimitada ou confundir argumento com execução. **Próximo:** E01/F2.

## F2 — Prototipagem e frontend

**Checkpoint 20/12/2026: CONCLUÍDA, commit b606b43.**
- F2.1: lexer S1 e comando tokens FILE (43 testes no checkpoint intermediário; commit 154b099).
- AST de superfície, parser de expressões/instruções, precedência, grupos, chamadas command/regular, recuperação limitada; normalização sem tipos em lower.rs.
- CLI ast/lowered/check (syntax only), sem executar programas; dois erros de sintaxe observados em 1:8 e 2:13, exit 2.
- 98 testes em debug e release após revisão aprovada: 5 CLI unitários, 18 CLI integração, 75 Core. Cargo fmt/check/test/clippy aprovados em Windows x86_64 MSVC; golden tokens e AST com spans, matriz determinística de 1.728 combinações sem falha observada, expressões completas em comandos (binária, agrupada, unária, chamada aninhada), subtração em atribuição e equivalência no lowering. Release da revisão de 98 testes e build aprovados antes do commit. Não equivale a fuzz completo ou validação multiplataforma.
- Fonte de até 1 MiB, até 200.000 tokens (incluindo EOF), profundidade de expressão 128, até 32 diagnósticos sintáticos. Lexer interrompe no primeiro erro; recuperação multilinha é conservadora e pode pular linhas quando delimitadores estão incompletos. Relatório com diagnóstico não fornece AST executável.
- E01: autor revisou os exemplos e aprovou simplificação de comandos, atribuições e funções na sessão de 20/12/2026 (ADR 0002 complementa/supera a parte correspondente de ADR 0001); opções nomeadas e demais exemplos S2+ permanecem em papel. E02: tipagem forte estática de inferência local escolhida e tecnicamente validada em S1 na F3. O marco S1 executável veio depois de F2, conforme §2.5.

**Entradas:** F1 e E01 decidido. **Conhecimentos:** scanner/token, enum/match, recursão, precedência, Pratt/recursive descent, AST e testes. Sem IO/IA.
1. Lexer minimal: tokens IDENT INT STRING BOOL, operadores + - * / % == etc. necessários S1, comentários, NL, spans/EOF. Casos válidos e lexer regressão; não suportar features só por lista.
2. Parser de expressões S1 com precedência, grouped/unary; binding, show intenção e forma regular. AST superfície; parse errors limitados, recover para próximo statement. Limite de profundidade e input. Golden AST e tokens.
3. Lowering command/call para mesma representação normalizada; teste equivalência (ignorando span), multichamada proibida e ambiguidades rejeitadas. Candidatos alternativos E01 só scratch, não duas gramáticas no produto.
4. CLI check experimental nessa etapa apenas sintaxe se semantica não existir, rotular "syntax check" em help/resultado; contrato final no F3. Não executar AST parcial. Adicionar harness property/fuzz quando suportado.

Arquivos token.rs, lexer.rs, syntax.rs, parser.rs, lower.rs, testes por módulo, tests/conformance. **Gate:** fixtures S1 de sintaxe completas, erro lexical/sintático e posições corretos, malformed sem panic e limite. Saída: protótipo frontend testável. Risco: gramática especializada por verbo e custos excessivos. Próximo F3.

## F3 — Arquitetura inicial e primeira execução completa

**Entradas:** F2, E02 escolhido. **Conhecimentos:** escopo/symbol table, inferência local, enum Value, Result, traits e injeção, checked arithmetic.

**Checkpoint histórico F3:** F3.1–F3.6 concluídas tecnicamente no ambiente local; commits f7aa605, 408f234 e c890355 confirmados. A divisão operacional abaixo registra o trabalho realizado: o interpretador/host e a ligação CLI foram concluídos juntos em F3.3/F3.4. Documentação final fornecida para versionamento; F4 não iniciada.

| Etapa | Atividade | Arquivos | Estado, testes e aceite |
|---|---|---|---|
| 3.1 | Resolver sequencial de nomes/slots e builtins, RHS antes da criação, reuso de slot, bloqueio de nome ausente/conflito | resolve.rs, intent.rs | CONCLUÍDA — 107 testes; catálogo inicial show |
| 3.2 | Tipos S1, inferência local e checker; atribuições do mesmo tipo, checked program privado, assinatura | types.rs, checker.rs | CONCLUÍDA — 125 testes; verificações antes de host |
| 3.3 | Values owned, operações checked, interpretador e RuntimeHost/fake, budgets | value.rs, interpreter.rs | CONCLUÍDA — 147 testes; Hello World no Core |
| 3.4 | CLI run/check semânticos, execução direta, StdoutHost e integração | main.rs, runtime_cli.rs, fixtures | CONCLUÍDA — 156 testes debug/release; primeiro programa real e binário release comprovados, f7aa605 |
| 3.5 | Diagnósticos JSON, contrato humano/JSON, stdout/stderr e reconciliação de exits | render.rs, main.rs, testes JSON/CLI | CONCLUÍDA — 408f234; schema v1, 174 testes debug/release; saídas separadas e exits normativos S1; falha de host ainda provisória |
| 3.6 | Conformidade técnica S1 e distribuição local de desenvolvimento | Cargo.toml, Cargo.lock, build.rs, assets, testes, tooling/vscode, STATE/master | CONCLUÍDA TECNICAMENTE LOCAL — c890355; 174 testes debug/release offline, Clippy, build; absoluta instalado; push main; sem lançamento público ou corpus formal completo |

O primeiro .abs real executou em 20/12/2026; ver §2.5. **Gate F3 local:** RF01–04 e RF14 no recorte S1 verificados; positivos/negativos automatizados, check sem execução, exit codes reconciliados, build e testes offline e commits confirmados. Corpus formal independente, fuzz, Linux/CI, instalação limpa e auditorias não foram demonstrados e seguem registrados como pendências; não declarar conformidade integral além do escopo local. Revisão documental ainda requer commit/push. **Próxima ação de desenvolvimento (próxima sessão):** F4a, primeiro especificar regras de layout e INDENT/DEDENT e só então implementar em subetapas, mantendo regressão S1. **Riscos:** código Rust gerado sem entender, avaliar antes do checker, overflow debug/release, divergência spec/testes. Não adicionar FS/provider agora.

## F4 — Desenvolvimento incremental de valor, subgates obrigatórios

**Estado atual:** F4a concluída e versionada (09365ec). F4b.1a/1b verificadas; 485 testes release offline aprovados; commit/push a801ef0. F4b.2a aprovada em debug (508 testes); F4b.2b verificada (523 testes release offline), commit/push 6cdf580. F4b.3 verificada em debug (549 testes); F4b.4a: 560 ativos debug/release offline e symlink aprovado em debug separado; F4b.4b: 572 ativos debug e symlink separado aprovados no Windows; F4b.4c (584 ativos previstos, aprovação Windows confirmada pelo autor; logs detalhados indisponíveis); F4b.4d verificada em release Windows (590 ativos e 1 ignorado); F4b.5a verificada em release Windows (600 ativos e 1 ignorado); F4b.5b verificada (613 ativos release Windows, fmt/check/Clippy aprovados após correção). E05.8 versionada em 6763265 e CI #1 verde; revisão estratégica F4c aprovada e PoC isolada preparada, implementação F4c–F4d não iniciada.

### F4a — Núcleo S2

| Recorte | Estado |
|---|---|
| Layout e blocos, controle condicional, escopos, operadores lógicos | Implementado/testado |
| Listas homogêneas, prefixos contextuais, show/len, for, indexação e atualização | Implementado/testado |
| Interpolação Text sem prefixo | Implementado/testado |
| Funções próprias simples/avançadas, inferência, frame e retorno | Implementado/testado; sem recursão/closures |
| Float finito e listas Float | Implementado/testado; Decimal/Date não implementados |
| Entrada ask por instrução de binding, RuntimeHost e limites | Implementado/testado; não é grant |
| RF06 — consolidar assinaturas e metadados de efeitos do catálogo, demonstrar nova entrada simulada sem regra por verbo | Implementado/testado; ver docs/F4a_RF06.md |
| Gates finais e release offline | Aprovados no Windows; revisão documental atualizada; commit/push pendentes |

**Saída:** S2 aprovado no escopo local, RF06 consolidado (show/len e entrada simulada; ask como primitiva de leitura de console). Nenhuma sintaxe aprovada foi alterada. **Próxima tarefa única:** [gate funcional final F4d](F4d_ACEITE.md) aprovado no Windows; commit e3a6021 publicado; CI cumulativa a confirmar; F5.1 validada no Windows e F5.2 candidata. Histórico: [F4d.6i — atributos XML](F4d_6I_ATRIBUTOS_XML.md) aprovada no recorte puro Windows, após [F4d.6h — handles emprestados](F4d_6H_HANDLES.md) funcionalmente aprovada, ganho misto e não consolidada, após [F4d.6g — caminhos XML](F4d_6G_CAMINHOS_XML.md) aprovada localmente (120 ativos PoC; -6,15% Core puro a 10 mil linhas), após [F4d.6f — perfil CLI](F4d_6F_PERFIL_CLI.md) aprovado localmente (42 amostras), após [F4d.6e — comparação pareada](F4d_6E_COMPARATIVO.md) validada no Windows (meta competitiva insuficiente), após [F4d.6d — guard XML](F4d_6D_GUARD.md) aprovada localmente (116 ativos, decode 48,15 ms e Core 49,03 ms a 10 mil linhas), após [F4d.6c — decoder](F4d_6C_DECODER.md) aprovada localmente (113 ativos, decode 53,05 ms e inspect 51,16 ms a 10 mil linhas), após [F4d.6b — alocações XML](F4d_6B_ALOCACOES_XML.md) aprovada localmente (110 ativos, 76,14 → 53,26 ms no decode de 10 mil linhas), com profiling F4d.6a aprovado, após [baseline F4d.5](F4d_5_PARECER.md) aprovado, após inspeção real experimental F4d.4f.3 aprovada no Windows (994/1050) e [F4d.4f.2](F4d_4F2_SINTAXE_SIMULACAO.md) e correção de pilha aprovadas (986/1036 ativos padrão/experimental nos dois perfis); [F4d.4d.0 — integridade física XLSX](F4d_4D0_INTEGRIDADE_XLSX.md) aprovada no Windows (104/104 em ambos os modos; Clippy, audit exit 0, inventário e perfil recebidos). F4d.1–3 versionadas e CI #6 verde (c140d6d). [F4d.3 encoder e conversão JSON](F4d_3_CONVERSAO_JSON.md) aprovada no Windows após [F4d.2 leitura JSON integrada](F4d_2_LEITURA_JSON.md), PoC F4d.1 e [aceite manual S3](F4c_S3_ACEITE.md), commit/push 3ffbf24 e CI #5 verde. Pesquisa [F4d.4a](F4d_4A_PESQUISA.md) concluída; PoC ZIP/XML isolada aprovada localmente; decoder isolado aprovado no Windows; integridade física aprovada no Windows, bridge puro canônico aprovado (921/964 ativos padrão/experimental); sintaxe e simulação aprovadas no Windows (938/981 ativos padrão/experimental); leitura real experimental aprovada no Windows (947/997 ativos padrão/experimental, zero falhas, um ignorado, exit 0); CI ainda não confirmada. [F4c.5](F4c_5_PARECER.md) benchmark aprovado na matriz Windows completa sobre 0fc984c, 126/126 amostras, 36 aquecimentos, 18 medições de memória e 16/16 probes de contrato; 12 testes Python aprovados. Custo do journal e limitações explicitados. [Simulação CSV](F4c_3b_SIMULACAO_CSV.md) aprovada no Windows e CI #3 verde em bcb9e69. [Gate F4c.4](F4c_4_GATE.md) preservado. F4c.2b e [correção iterativa de pilha](F4c_2b_PILHA.md) aprovadas localmente no Windows (811 ativos padrão e 837 experimentais em debug/release offline, 1 ignorado em cada, zero falhas); CI #1 verde para E05.8 e CI F4c.2b verde para 74c5345; promoção pendente; administração do journal separada da execução, rota real de desenvolvimento não padrão; manter build padrão bloqueada. Não introduzir operações externas antes dos respectivos gates de F4b. Core não realiza I/O diretamente; console passa pelo RuntimeHost. DX TextMate pode ser atualizado no checkpoint de ferramentas, sem alegar LSP.

### F4b — Segurança/effects antes da primeira capability

Entradas F4a verde e threat model §11; E05, E10 parcial. Estudar ports, authority, path vs handle, flags, race/no-clobber.
1. F4b.1a: Requirement, análise conservadora transitiva de console e JSON check (470 testes debug aprovados). F4b.1b: CapabilitySet, EffectRequest/EffectOutcome internos de console, preflight e gateway que revalida cada efeito, FakeHost negativo; 485 testes release offline aprovados e 400 Core debug no trecho final. Alvos dinâmicos, journal e IDs de execução/efeito serão modelados quando houver adapters reais; não alegar gate filesystem.
2. F4b.2a verificada em debug (508 testes): TOML com console e runtime limits, --policy/-p, interseção da autoridade, check com requisitos mesmo quando há negação, validação antes de executar. Nomes --read/-r e --write/-w aprovados; não aceitar grants de filesystem até adapter seguro. F4b.2b verificada (523 testes release offline): modelo puro de caminhos e escopos lexicais, interseção Read/WriteNew e distinção de alvos conhecidos/dinâmicos; ver docs/F4b2_ESCOPO_ARQUIVOS.md. Integração de flags e grants efetivos só com adapter seguro.
3. F4b.3 verificada em debug (549/549): DryRunHost privado com fixtures em memória, dry-run CLI/JSON, nenhuma chamada real; sem fixture alcançada → Unknown/incomplete (ABS-DRY-001/exit 6). Testes de host, controle de ramos, stdin disponível, limites e política aprovados em debug.
4. F4b.4a verificada no Windows: POC filesystem exclusivo de integração de testes (cap-std, cap-fs-ext, winapi-util); 560 ativos debug/release offline, symlink aprovado separadamente em debug. Linux pendente. Ver docs/F4b4_LEITURA_POC.md.
5. F4b.4b verificada em debug Windows: raízes efetivas, sessão de fixture por handles retidos, rechecagem de identidade; 572 ativos, symlink debug separado, duas mutações bloqueadas pelo Windows (erro 32). Ver docs/F4b4_IDENTIDADE.md. Mutação observada não equivale a garantia atômica.
6. F4b.4c aprovada pelo autor no Windows: Core orçamento puro por payload, total de bytes observados por Read (incluindo sonda EOF) e tentativas; sessão de fixture com quota cumulativa sem reembolso; 8 Core + 4 CLI novos, 584 ativos previstos. Ver docs/F4b4_LIMITES_LEITURA.md. Manter CLI/read/grant real bloqueado, adapter depende de E05 e sintaxe de aprovação.
7. F4b.4d verificada em release Windows: teto cumulativo experimental de metadata e retenção de raízes, 590 ativos aprovados, 1 symlink ignorado. Core 440 debug no trecho, alvo 29 ativos debug, Clippy/build release aprovados. Ver docs/F4b4_TRABALHO_FS.md. Symlink separado nesta revisão e Linux pendentes; sem afirmação de sandbox.
8. F4b.5a verificada em release Windows: POC isolado de estágio, flush/sync_all e publicação hard_link sem clobber, quotas, falhas simuladas, cleanup e Unknown que bloqueia a sessão. 600 ativos, 1 ignorado, Clippy/build release aprovados. Ver docs/F4b5_ESCRITA_POC.md.
9. F4b.5b verificada em release Windows: modelo puro de journal limitado/versionado, registro antes/depois da operação de escrita apenas em fixtures, bloqueio de efeito incerto ou sem conclusão. 613 ativos release offline Windows, fmt/check/Clippy aprovados após correção; build release anterior aprovado. Ver docs/F4b5_JOURNAL.md; integração de leitura, reconciliação real, retenção/reinício, garantias de durabilidade, recorte E05 e autorização efetiva de leitura/escrita continuam pendentes; sem overwrite/delete de destino.
10. F4b.6a verificada em release Windows: Gabriel aprovou a superfície então principal read Text e save conteúdo to: destino (leitura revista em F4b.6c). Parser genérico de opções, resolução pelo catálogo, tipagem, efeitos independentes e preflight sempre nega filesystem. 630 ativos release offline, 1 ignorado, Clippy/check JSON aprovados; sem I/O de script. Ver [F4b6a_SUPERFICIE.md](F4b6a_SUPERFICIE.md).
11. F4b.6b verificada em release Windows: simulador privado cfg(test), caminhos literais, preflight por site, escopos, UTF-8, escrita nova, quotas e journal, 650 ativos, 1 ignorado, Clippy/build release aprovados. Ver [F4b6b_SIMULACAO.md](F4b6b_SIMULACAO.md).
12. F4b.6c verificada: autor aprovou read dados from: caminho como binding Text, criação/atualização sem exibição/releitura implícita. save dados to: preservado. Proveniência de variável limitada a até 16 caminhos literais por slot/frame, autorização de todos os candidatos e revalidação por site no simulador; 664 ativos release offline Windows, 1 ignorado, Clippy/build/check exemplos aprovados, sem I/O real de script ou flags. Ver [F4b6c_READ_BINDING.md](F4b6c_READ_BINDING.md).
13. F4b.6d verificada: dry-run com snapshots virtuais explícitos pela API Rust do Core. Ausência comprovada é falha conhecida; fixture desconhecida é incomplete. 15 testes de integração novos, 679 ativos release offline Windows, Clippy/build release aprovados; CLI de arquivos bloqueada neste checkpoint. Ver [F4b6d_DRY_RUN_ARQUIVOS.md](F4b6d_DRY_RUN_ARQUIVOS.md).
14. F4b.6e verificada: simulate/--with aprovado pelo autor, descrição TOML virtual com dados/grants explícitos, alias --dry-run e JSON v1 compatíveis. 15 testes CLI adicionais, 694 ativos release offline Windows aprovados; I/O real e flags bloqueados. Ver [F4b6e_SIMULATE.md](F4b6e_SIMULATE.md).
15. E05.1 verificada: port experimental Rust não padrão, preflight e revalidação compartilhados, erros tipados, journal em memória e POCs integrados em fixtures com journal comum. Contrato local restrito aprovado, gate técnico e produção pendentes, 705 testes ativos release offline Windows, Clippy/build aprovados. Ver [F4b_E05_1_PORT.md](F4b_E05_1_PORT.md). Redaction, Secret, bootstrap, reconciliação e validação física ainda exigem revisão. Recorte E05 e sequência em [F4b_E05.md](F4b_E05.md), sem liberação de FS.

16. E05.2 verificada: envelope de run puro, selo terminal, store de fixture limitado a 16 runs, recuperação read-only; bloquear novo run após interrupção, Unknown ou journal inválido. Sem retry, rotação automática ou garantia de durabilidade de diretório. 719 ativos release offline Windows, 1 ignorado, Clippy/build aprovados. Ver [F4b_E05_2_RECUPERACAO.md](F4b_E05_2_RECUPERACAO.md).
17. E05.3 verificada: bootstrap da fonte em âncora confiável de fixture, raiz relativa à pasta da fonte, identidade observada do projeto/store e vínculo de cada run; revalidar fonte/store/journal. 732 ativos release offline Windows, 1 ignorado, build aprovado; fmt/check/debug integral e Clippy não aparecem no log. Ver [F4b_E05_3_VINCULO.md](F4b_E05_3_VINCULO.md).
18. E05.4 verificada: evidência de objeto/tamanho antes de publicação, formato POC-3 vinculado, inspeção read-only de histórico e de metadados de candidato com grant explícito, sem replay nem mudança de estado. 746 ativos release offline Windows, 1 ignorado, build aprovado; fmt/check/debug integral e Clippy não aparecem no log. Ver [F4b_E05_4_RECONCILIACAO.md](F4b_E05_4_RECONCILIACAO.md).
19. E05.5 validada no recorte local observado: adapter consolidado em src/file_adapter, biblioteca Rust não padrão no mesmo crate CLI, API com âncora aberta por host, grants/teto e limites explícitos; preserva testes históricos, sem rota no binário naquele checkpoint. 749 ativos padrão previstos, 683 nos resumos do log truncado, 3/3 testes com feature, Clippy padrão/com feature aprovado após correção de lint. Ver [F4b_E05_5_ADAPTER.md](F4b_E05_5_ADAPTER.md).
20. E05.6 validada no recorte local observado: administração explícita do journal por files init/status com feature, fonte em subpasta dedicada; 750 ativos padrão previstos, 683 nos resumos visíveis, 10/10 testes no alvo com feature; check/Clippy/build experimentais e build padrão aprovados. Ver [F4b_E05_6_BOOTSTRAP.md](F4b_E05_6_BOOTSTRAP.md).
21. E05.7 validada no recorte Windows/Linux comprovado: execução real somente em build experimental explícita, âncora e store já preparados; grants independentes -r/-w relativos à fonte, policy [fs] restritiva, preflight antes de reserva e execução revalida, namespace temporário interno proibido. CLI padrão, check e simulate não selecionam adapter; 751 ativos padrão e 770 com feature em release offline; teste de symlink separado aprovado; 20/20 no alvo adapter_api; três execuções manuais independentes completas. Ver [F4b_E05_7_EXECUCAO.md](F4b_E05_7_EXECUCAO.md). Completar [retenção operacional e matriz OS/FS](F4b_E05_HOMOLOGACAO.md) antes de promover.
22. E05.8 + CI: commit 6763265; 757 ativos padrão/783 feature em release Windows, zero falhas, 1 ignorado em cada suite, adapter_api 27/27 incluídos. CI #1 Success (Windows 2025 e Ubuntu 24.04; macOS não executado). Parecer para avanço experimental F4c aprovado pelo autor.

Arquivos effects/host/diag e CLI host/local_fs, policy, journal; testes adversariais. **Gate:** RF07–09/19/20 aplicáveis, path/host negative verde, comportamento e limites documentados; risco de race não resolvido bloqueia publicação de FS. Não adicionar CSV real até read/write seguro. **F4c.1 (PoC isolada) validada; F4c.2a validada; F4c.2b validada localmente após revisão iterativa de pilha, CI #6 verde (c140d6d).**

### F4c — Dados: MVP prático S3

Entradas F4b; fixture real desidentificada escolhida. Diretriz aprovada em 26/12/2026: antes de implementar F4c, pesquisar e comparar pandas, Polars, DuckDB e tecnologias relevantes, realizar experimentos/benchmarks e decidir por ADR com o autor. Avaliar ergonomia, correção, tipos, memória, segurança, licenças e processamento de dados; sem escolha antecipada de engine ou sintaxe. Ver [REVISAO_ESTRATEGICA_DADOS.md](REVISAO_ESTRATEGICA_DADOS.md). Parecer E05 restrito e proposta comparativa inicial disponíveis em [F4b_E05_PARECER.md](F4b_E05_PARECER.md) e [F4c_PROPOSTA.md](F4c_PROPOSTA.md); decisão aprovada em [F4c_DECISOES.md](F4c_DECISOES.md); PoC independente validada em [F4c_1_POC.md](F4c_1_POC.md) (27/12/2026, 17 testes debug e release); F4c.2a validada no Windows (789 ativos debug/release padrão, 815 ativos release experimental; 1 ignorado por configuração), [F4c_2a_SINTAXE.md](F4c_2a_SINTAXE.md). F4c.2b validada em debug/release padrão e experimental no Windows após revisão iterativa de pilha; 811/837 ativos respectivamente, zero falhas, 1 ignorado por configuração; CI F4c.2b aprovada no commit 74c5345; [F4c_2b_TIPOS.md](F4c_2b_TIPOS.md), [F4c_2b_PILHA.md](F4c_2b_PILHA.md). Os benchmarks iniciais locais foram de referência; a matriz Windows posterior F4c.5 inclui todas as seis engines. Fazer após revisão e aprovação:
1. F4c.1: Table/Cell/schema interno e codec puro em PoC isolada — validada. F4c.2a: migração do codec, columns indentado, separator/where, lowering e validações estáticas isoladas — validada. F4c.2b: Table(SchemaId) com identidade estrutural ordenada, slots, filtro coluna == literal, catálogo show/len/save e análise tipada separada da representação executável; tabelas no frame principal, funções S2 preservadas, limite candidato 512 schemas distintos por fonte — validada no Windows após correção iterativa da pilha, CI F4c.2b aprovada no commit 74c5345. Não habilitar execução de tabelas até limites cumulativos e efeitos. Sem tipos arbitrários.
   - F4c.3a validada localmente: runtime puro e limitado, handle TableValue imutável por sessão, orçamento cumulativo, decode/filter/len/share/show/encode por bytes; 18 testes aprovados, suites 829/855. Ver [F4c_3a_RUNTIME_PURO.md](F4c_3a_RUNTIME_PURO.md). F4c.3b integra o handle ao Value/evaluator e aos efeitos simulados autorizados, validada localmente: 847/873 ativos em debug/release offline, zero falhas, um ignorado por configuração, sem conceder autoridade. Ver [F4c_3b_SIMULACAO_CSV.md](F4c_3b_SIMULACAO_CSV.md); CI #3 verde em bcb9e69, 5m44s. F4c.4 habilita somente a rota real experimental por checker explícito e preflight independente, conforme [gate de integração](F4c_4_GATE.md); ver [F4c.4](F4c_4_EXECUCAO_CSV.md). Validação Windows aprovada: 851/888 ativos por modo, zero falhas, 1 ignorado; smoke e inventário/auditoria pontual aprovados. Commit/push 0fc984c e CI #4 verde em 6m21s. [F4c.5](F4c_5_PARECER.md) aprovada no benchmark completo; [protocolo](F4c_5_BENCHMARKS.md), [evidências](F4c_5_RESULTADOS_WINDOWS.json). Aceite manual do autor aprovado, commit/push 3ffbf24 e CI #5 verde (5m21s). Nenhuma promoção de feature ou alteração de quota autorizada por esse checkpoint.
2. read CSV, parser bounded, header estrito, bool/int/text/float, UTF-8/CRLF e separator opcional (vírgula padrão); fixtures malformadas/oversize, formula e IDs com zeros.
3. filter ... where com tipos e ordem preservados, len e show limitado; erro estático de coluna/tipo quando schema conhecido.
4. save CSV restrito; safe spreadsheet default, no-clobber, nenhum artefato final quando parse/validate falhar.
5. Rodar demo §8.4 em modo negado, autorizado e dry-run; benchmark simples e comparação Python equivalente; revisar ergonomia de permissões.

Arquivos core table/value/intent/types/stdlib, CLI data adapters, examples/data, tests/fixtures. **Gate S3:** RF10, 07–09, 19–20 verdes; usuário faz workflow e entende erro. Se ergonomia falhar, revisar açúcar/defaults por ADR, não relaxar segurança. Próximo F4d.

A visualização de dados exigirá revisão estratégica própria antes da implantação futura (Matplotlib, Plotly, gramáticas declarativas e alternativas), conforme decisão do autor; não é requisito novo de F4c.

### F4d — Dados estruturados e extensões necessárias

Entradas S3 aprovadas (3ffbf24, CI #5). [Decisões F4d](F4d_DECISOES.md) aprovadas pelo autor: unificar read/columns/filter/save em CSV/JSON, XLSX read-only com sheet explícito condicionado à evidência; sem chaves/braces na declaração de columns. Sequência: F4d.1 pesquisa E06 e PoC JSON isolada (19/19 debug/release, Clippy Windows aprovados); F4d.2 decode para tabela canônica e simulação (Windows aprovado: 888/925 ativos padrão/experimental em debug/release); F4d.3 encoder/conversão CSV–JSON e gate experimental ([Windows aprovado: 907/950 em debug/release, CI #6 verde (c140d6d)](F4d_3_CONVERSAO_JSON.md)); F4d.4 [pesquisa F4d.4a concluída](F4d_4A_PESQUISA.md), [PoC ZIP/XML aprovada localmente](F4d_4B_POC_XLSX.md), [decoder XLSX aprovado localmente](F4d_4C_DECODER_XLSX.md), [integridade física aprovada](F4d_4D0_INTEGRIDADE_XLSX.md), [bridge puro F4d.4d.1 aprovado](F4d_4D1_CORE_XLSX.md), [F4d.4d.2 análise estática e simulação aprovadas](F4d_4D2_SIMULACAO_XLSX.md) (938/981 ativos padrão/experimental), [F4d.4e execução real experimental aprovada no Windows (947/997)](F4d_4E_EXECUCAO_XLSX.md), condicional ao [gate](F4d_4_GATE.md); [F4d.4f inspeção nativa de documentos](F4d_4F_INSPECAO.md), inspect aprovado pelo autor; F4d.4f.1 núcleo puro aprovado no Windows (960/1010 ativos padrão/experimental em debug/release); F4d.4f.2 sintaxe/simulação e correção de pilha aprovadas (986/1036), F4d.4f.3 execução experimental aprovada no Windows (994/1050); F4d.5 baseline validado, evidências e inventário recebidos; F4d.6 profiling/otimizações, regressões/CI e aceite RF11 pendente.

Entradas S3; implementar JSON array de records, XLSX read-only se E06 comprovar limite e parser; adaptar formato sem quebrar schema ou permissões. Testar sheet ausente, zip bomb com fixture limitada e segura, fórmulas/regras de data/locks, PT-BR locale e controle de memória. Decimal/Date só se caso escolhido os exige: decidir E03; sem cálculo Float monetário. Se XLSX não seguro, rotular adapter experimental/desabilitado, documentar e replanejar prioridade com autor; CSV válido não autoriza planilha arbitrária. RF11 deve ser verde no subconjunto liberado antes de S4; não ocultar formato indisponível. Arquivos adapters/fixtures/examples; **gate:** zero execução de externo durante check, nenhum output corrompido em negativos, compatibilidade. Próximo F5.

### F4d.6 — Engenharia de desempenho (decisão do autor)

[Baseline F4d.5](F4d_5_PARECER.md) comprovado no recorte experimental;
[protocolo F4d.6a](F4d_6A_PROFILING.md). F4d.6a profiling aprovado no Windows, 106 ativos mais profiling manual;
F4d.6b [redução de alocações XML](F4d_6B_ALOCACOES_XML.md) aprovada localmente no Windows (110 ativos, redução de 30,05% do decoder tipado a 10 mil linhas); F4d.6c [otimização do decoder](F4d_6C_DECODER.md) aprovada localmente (113 ativos; decode 53,05 ms, inspeção a reavaliar); F4d.6d [guard XML](F4d_6D_GUARD.md) aprovada localmente (116 ativos, redução acumulada 36,76% de decode), filtragem não é gargalo medido;
F4d.6e [regressões e benchmark comparativo pareado](F4d_6E_COMPARATIVO.md) completo no Windows (994/1050 ativos padrão/experimental, 116 PoC, 294 amostras, 8 probes, zero falhas funcionais; 19,23% de redução na conversão XLSX a 10 mil linhas, mas ainda 18,41% mais lenta que Calamine); [F4d.6f perfil CLI](F4d_6F_PERFIL_CLI.md) aprovado localmente (42 amostras), [F4d.6g caminhos XML](F4d_6G_CAMINHOS_XML.md) aprovada localmente (120 ativos PoC, comparação pura pareada: -6,15% a 10 mil linhas); [F4d.6h handles emprestados](F4d_6H_HANDLES.md) funcionalmente aprovada, ganho misto (não consolidada); [F4d.6i atributos XML](F4d_6I_ATRIBUTOS_XML.md) aprovada no recorte puro Windows (124 ativos PoC; -24,06% a 10 mil linhas); [gate funcional final RF11](F4d_ACEITE.md) aprovado no Windows (994/1050, 124 PoC em Debug/Release, zero falhas e 16 etapas exit 0); commit/CI pendentes.

Buscar liderança mensurável nos workloads prioritários, sem perder
correção, segurança, limites, legibilidade ou vantagem de memória.
F4d.6e compara versões, mesma máquina e trabalho equivalente;
metas indicativas não são garantias universais. Em caso de tradeoff
material ou resultado insuficiente, documentar e decidir com o autor.
Decisão do autor em 28/12/2026: interromper refinamentos de desempenho
após F4d.6i e retomá-los na etapa de aperfeiçoamento depois da meta do
produto (ERP funcional e homologado). Competitividade permanece objetivo
mensurável, não condição adicional de bloqueio da F5; nenhuma garantia
funcional, limite de segurança ou validação obrigatória foi dispensada.
Preservar perfis/benchmarks e registrar que superar Calamine ainda não
foi demonstrado ponta a ponta.
Protocolo de validação comparativa passa a ser transversal às futuras
fases de IA, automação, dados, backend, APIs e visualização.
Não promover filesystem experimental nem abrir o repositório.

## F5 — Testes/validação contínua e IA explícita

Antes de iniciar F5/S4: revisão comparativa de implementação de IA (modelos/provedores locais e remotos, schemas/saída estruturada, orquestração, segurança, fake/replay, avaliação e custo), com protótipos e ADR conforme [REVISAO_ESTRATEGICA.md](REVISAO_ESTRATEGICA.md), aprovada pelo autor. Não impor dependência ou fornecedor; nenhuma chamada paga sem consentimento. Ver [revisão inicial F5.0](F5_0_REVISAO_IA.md), direção aprovada pelo autor, proposta de ADR de provider sujeita a PoC e avaliação.

F5 reforça testes já em todas fases, adiciona risco semântico. **Entradas:** F4d (ao menos formato validado para tarefas S4), catálogo, grants, orçamento e proveniência E10. **Conhecimentos:** schemas, JSON, provider port, incerteza, avaliação ML, chaves e limites.

1. [F5.1 validação direcionada Windows aprovada](F5_1_CLASSIFY_TIPOS.md): definir classify@1 e assinatura; estender lexer/parser/lowering/resolução para o comando qualificado ai.classify. O parser atual aceita opções nomeadas genéricas, mas TokenKind não tem token de ponto; não presumir suporte ao comando qualificado. Type checker garante coluna, enum literal, nome de saída e fallback admissível. Não cadastrar provider na gramática.
2. [F5.2 aprovada nos testes direcionados Windows](F5_2_ENGINE_FAKE.md): AiProvider fake com spy; decoder limitado, schema e domínio, enum AiOutcome; testes 100% dos casos de contrato, fallback status e ausência de fallback, abort em quota/timeout.
3. [F5.3 validada no Windows](F5_3_REPLAY_E07.md): replay determinístico, fixtures versionadas sintéticas, associação exata à requisição (texto, categorias ordenadas, intent), mismatch explicitado. Sem gravação automática. E07 corpus e avaliador offline.
4. [F5.4a PoC local candidata](F5_4A_POC_LOCAL.md) com deploy separado (Ollama para a primeira medição); confirmar CPU/GPU/RAM/licença e versão; medir latência, qualidade, schema e tráfego; fazer adapter com timeout/cota. Gate remoto separado. [F5.4 — parecer](F5_4_ACEITE.md): Qwen local E07 aprovado, Gemini smoke remoto bem-sucedido e timeout em segunda rodada; sem homologação de qualidade remota. Autor decidiu suporte geral a modelos escolhidos pelo usuário e protocolos múltiplos. [F5.5 — arquitetura multiprovedor](F5_5_MULTIPROVEDOR.md): provedor/modelo configurável no host e não no script, autorização explícita de efeitos remotos, limites, chaves externas, adapters por protocolo. Não criar dependência paga em CI nem prometer compatibilidade universal só pela presença de uma chave.
5. Fluxo completo chamados read → ai.classify → save; avaliação de classe, fallback, abstenção; validar segurança de saídas e falha parcial. Review de privacy e supply chain.
6. Regressão F0–F5, fix de falhas, auditoria das dependências novas.
7. [F5.7 — Aperfeiçoamento e desempenho](F5_7_APERFEICOAMENTO.md) após aceite S4 e antes da construção de APIs/backend, exigido por decisão do autor em 28/12/2026. Perfil, benchmarks pareados, memória, regressões e endurecimento da base; nenhuma garantia reduzida em troca de velocidade.

Arquivos core intent/effect/types + AI outcome conforme necessário; CLI host/ai, provider fake/replay/test adapters, fixtures/evals, report. **Gate S4:** RF12–13/20, E07/E10, contrato offline verde sem credenciais, dataset e resultado real registrados (não presumidos), nenhum secret/extra effect. Falha de qualidade bloqueia claim de readiness; modelo local impraticável pode exigir revisão de requisito pelo dono, sem forçar API paga. **Próximo F5.7 e então F6.** Abertura pública elegível após F5 somente mediante §17.4.

## F6 — Integração, desenvolvimento backend e tooling

### F6a — Developer experience

Pode iniciar TextMate/snippets após F4a; F7 precisa README, help, diagnóstico e exemplos usáveis, não LSP obrigatório.
- syntax highlight VS Code com grammar TextMate real [F23], file extension .abs; snippets para exemplos válidos; teste manual no VS Code. Não criar IDE própria.
- Formatter apenas após AST/CST/trivia preservar comentários e gramática estável; teste parse(format(src)) equivalente e idempotência; não perder comentários.
- LSP posterior quando fonte, spans, check e editor real justifiquem: abrir/change document em memória, diagnostics on edit, go-to-def/hover/autocomplete em subset; negociar encoding e versionar suporte [F24]. Não executar script no editor; não carregar rede como side effect. REPL/debugger somente se demanda (DAP, AST/VM).
- Integração docs/gates, benchmarks e readiness; atualizar examples, install guide.
**Gate:** highlight condiz com lexer, tarefas de instalação/docs testadas, nenhum comportamento prometido sem código. LSP/formatter não bloqueiam release básica.

### F6b — Integração de navegador / HTTP (experimental)

Antes do consumo HTTP/API: revisão comparativa de clientes, contratos, erros, segurança de rede, retries e desempenho, conforme [REVISAO_ESTRATEGICA.md](REVISAO_ESTRATEGICA.md). Construção de APIs/servidor é domínio distinto, aprovado como caminho principal F6c–h; não ampliar F6b para confundir consumo com servidor.

Entradas F5 e E08/E09, threat model adapter. POC JSON-RPC/sidecar numa aplicação local, protocolo, lifecycle, request/response validation, cancelamento/limites; autorização origem e método, teste de ambiguous locator, submit separado com revisão, Unknown no erro. Testar árvore de processos Windows/Linux; context dedicado e egress. HTTP read restrito em adapter separado, sem permitir POST genérico antes de segurança. Não usar credenciais reais/fazer ações reais durante POC. Arquivos integrations/browser + CLI browser adapter; testes local server e fake. **Gate:** RF15/RF19/RF20, limitações escritas; se não passar fica experimental e excluído de 1.0. Paralelo a docs apenas se capacidade. **Próximo:** trilha principal F6c–h, independentemente do sucesso de F6b.

### F6c–F6h — Desenvolvimento de software backend

| Etapa | Entrega planejada |
|---|---|
| F6c | Servidor HTTP local; revisar lacunas estruturais do núcleo e arquitetura do host |
| F6d | APIs REST, validação, contratos e testes |
| F6e | Banco de dados, persistência, migrations e transações |
| F6f | Autenticação, autorização e segurança web; controles desde F6c |
| F6g | Concorrência, limites, performance, observabilidade e deploy |
| F6h | Aplicação backend completa, com ERP web fictício como referência |

Ver [ROADMAP_BACKEND.md](ROADMAP_BACKEND.md) para gates, requisitos de linguagem (módulos, tipos, erros, organização e testes), benchmark e critérios de aplicação. Nenhuma sintaxe, framework ou plataforma está escolhida; pesquisar e aprovar ADR em cada etapa.

## F7 — Entrega privada, alpha, beta, 1.0

Entradas S3/S4, DX base e trilha principal F6c–h; F6b somente features aprovadas. Homologar o recorte backend do candidato 1.0 antes de congelar a versão, mantendo os gates originais. Fazer:
1. Congelar snapshot spec da versão (sem P/O bloqueadores), release notes, docs de instalação, matriz de plataformas/adapter support, limitations; tag e lockfile.
2. Build release no CI, artefatos de SO/arquitetura, hash, teste instalação em ambiente limpo sem Rust, uninstall/recovery, configuração segura default, compatibilidade fixtures.
3. Segurança: threat model/negative/fuzz/regression, dependências, provenance, revisão de segredos/licença; zero críticos aplicáveis abertos, não publicar se falhar. Cloud/modelos/browser não compulsórios para core.
4. Private alpha para poucos revisores autorizados; coletar testes e feedback, não divulgar credenciais, corrigir gaps. Gate IP/S2 de publicação §17 antes de abrir código ou binário público (nome, licença, autoria).
5. Beta: tarefas comparáveis, medir qualidade/dados/IA, estabilidade, documentar limitações; sem grandes novas features; plano de compatibilidade/migração.
6. Release 1.0 candidate: todos gates obrigatórios, postura de segurança e instalação, documentation examples testados. Aprovação de Gabriel.

**Entregáveis:** executáveis, spec, checksums, README, exemplos, SECURITY, changelog, relatórios de testes/evals, known issues, instrução de upgrade/rollback. **Gate:** RF16, RNF06–12 e todos requisitos de escopo; teste em clean VM e matriz oficial. **Risco:** publicação antes autorizar licença, compatibilidade falsa. Próximo F8.

## F8 — Manutenção e evolução

Entradas release e issues; triagem bug/segurança/requisito; reproduzir com fixture mínima, manter versões e regressões, auditar deps/provedores periodicamente, avaliar feedback; patches críticos primeiro. Planejar nova feature por RFC, protótipo pequeno, evidência, ADR, migração/teste. Acompanhar custo e tempo de manutenção. Otimizar só profile, não converter tudo a VM. Releases com rollback de binário/config; artefatos de dados/efeitos externos não são automaticamente revertidos. Gate por release e postmortem de incidentes.

## 14.1 Relação com protótipos 0–17 v2.4

| Antigo | Onde executado agora |
|---|---|
| P0 charter/P1 Rust | F0/F1 |
| P2 lexer/P3 parser | F2 |
| P4 semântica/P5 executor | F3 (tipagem antes do eval) |
| P6 funções/escopo | F4a |
| P7 dados, P8 CLI | CLI mínima F1/F3, dados F4b–d |
| P9 browser/P10 IA | IA F5 primeiro, browser F6b |
| P11 explicitness/P12 permissions | superfície F2, efeito/permissions F4b antes de I/O |
| P13 DX/P14 módulo/pacote | F6a e F6c–h conforme necessidade; módulos após E11, registry público não obrigatório |
| P15 Alpha/P16 Beta/P17 1.0 | F7 |

A antiga ordem de browser antes de IA e permissões depois de automação é substituída, pois efeitos e policy são dependências fundamentais. O velho scaffold permanece histórico. Fases inteiras não são implementadas de uma vez; cada tarefa inclui código/teste/registro/revisão.

---
# 15. Governança e continuidade

## 15.1 Fonte de verdade operacional (sem criar burocracia artificial)

Inicialmente manter um único snapshot PROJETO_FINAL_ABSOLUTA.md aprovado, STATE.md e ADRs somente quando uma decisão relevante existir. O snapshot contém spec, arquitetura, threat model e roadmap; docs específicos só quando tamanho/edição independente justificar. Se separar, criar ponteiro no master para a seção/arquivo canônico e não duplicar o texto. Em nova conversa, fornecer snapshot + STATE e diffs/ADRs posteriores. Se conflitarem: estado é evidência do que existe, spec define comportamento pretendido; ADR aprovado posterior só prevalece se atualizar a spec no mesmo commit; caso contrário sinalizar discrepância e não improvisar.

| Artefato | Fonte de verdade | Atualização |
|---|---|---|
| docs/PROJETO_FINAL_ABSOLUTA.md | visão, requisitos, spec, arquitetura, risco, trilha e decisões baseline | alteração relevante via RFC/ADR + revisão do autor |
| docs/STATE.md | fase atual, progresso e testes efetivamente executados | ao fim de toda sessão/commit relevante |
| docs/adr/NNNN-titulo.md | decisão, alternativas, evidência e condição de revisão | append-only; novo ADR marca anterior superseded |
| tests/conformance e examples | contrato executável da spec | mesmo diff de regra |
| README + changelog | como usar versão que existe / mudança visível | por milestone/release |
| SECURITY.md + CONTRIBUTING.md | disclosure, contribuição e responsabilidades | antes de público |

### Template STATE.md (criar em repo; não é outra entrega agora)

~~~markdown
# ABSOLUTA — Estado de trabalho
Data / commit / branch:
Baseline e spec:
Fase / etapa / requisito:
Status:
## Implementado e verificado
- comportamento, teste, saída/exit, ambiente:
## Não implementado / pendências
## Testes executados (comandos reais, resultado, duração se observada)
## Bloqueios, bugs, riscos e limitações
## Decisões e ADRs desde o último checkpoint
## Próxima tarefa única
- entrada, arquivos, passos, critérios de aceite
## Próximas 2 tarefas dependentes
## Aprendizado demonstrado por Gabriel
~~~

Incluir números/tempo apenas quando medidos; logs sensíveis fora do doc; não repetir estado antigo como fato atual. A nova IA lê antes de pedir repetição ao usuário.

## 15.2 RFC e ADR (curtos, consequenciais)

RFC inicia quando alteração afeta sintaxe, semântica, segurança, dependência pesada, requisito, compatibilidade, fases ou custo. Campos: problema; contexto e evidências; alternativas incluindo não fazer; impacto/risco/Security/UX, migration; protótipo/timebox; testes; proposta; decisão de Gabriel. Mudança pequena de implementação que não altera contrato não precisa RFC; issue e teste bastam.

ADR:
~~~markdown
# ADR-NNNN — título
Data / autor / estado: Proposed | Accepted | Superseded | Rejected
Requisito / experimento associado:
Contexto:
Decisão:
Alternativas e trade-offs:
Consequências (UX, segurança, manutenção, compatibilidade):
Evidência/limites:
Teste obrigatório:
Condição de reabertura:
Aprovação registrada:
~~~

Processo: proposta → experimento se necessário → review → aprovação pelo dono → commit com teste e docs → observar resultado. Não promover automaticamente sugestão por aparência de expertise. Se evidência nova contradiz baseline, registrar issue, apresentar opções e aguardar decisão de arquitetura; não impedir correções de segurança urgentes, mas documentar e obter aprovação de mudança consequente.

## 15.3 Convenções, Git e dependências

- Rust conventions: snake_case módulos/fn, PascalCase tipos/enums, SCREAMING_SNAKE constantes; rustfmt, erros tipados preferidos (não strings avulsas), nomes em inglês, docs em PT-BR quando útil; evitar macros/generics/metaprogramação sem justificativa. Código safe no Core, sem unwrap/expect/panic em input não confiável; unwrap em teste isolado aceito.
- Dependências sentido §6, nenhuma leitura/rede no Core, testes isolados por interface; exports públicos pequenos. Não criar módulos vazios, “manager” genérico ou crate por fase. Source spans, unit tests e docs de contrato por função pública, comentários explicam por que.
- Branch curta, uma mudança coesa; commits preferidos: feat(core): execute integer add, test(cli): reject missing input, fix(policy): deny path escape, docs(spec): define binding. Sem commits gigantes auto-gerados. Antes de commit: git status, review diff, gates, sem segredo. Nunca apagar histórico/rebase público sem autorização.
- Dependência: problema real, std e alternativas, manutenção, versões/MSRV, licença, transitivas/build scripts/unsafe, tamanho e uso, ameaça, teste e rollback. Lockfile no root commitado (binário), updates separados e auditados; não usar “latest” implícito. Segurança crítica atualizada de forma rastreável. Ferramenta só muda se bloqueio/piora comprovada ou ganho medido; não por moda.
- Issues: requisito, cenário, reprodução mínima, esperado/observado, severidade (P0 safety/data loss, P1 função fundamental, P2 bug menor, P3 melhoria), versão, teste, responsável. P0 bloqueia capacidade/release, P1 bloqueia gate correspondente, P2/P3 backlog sob decisão. Não apagar known issue para marcar completude.

## 15.4 Método de trabalho autoral e capacidade

Gabriel é criador, implementador responsável, aprende Rust e engenharia de linguagem no projeto. IA (historicamente Muse) atua tutor, pesquisador, arquiteto, revisor, debugger e par. Ensinar justo a tempo, um conceito e uma fatia por sessão, usar contraste Python quando útil, explicar operadores, flags, trace de valores, scope e execução. Gabriel tenta primeiro (salvo se bloquear ou solicitar referência completa), IA dá pista e revisa. Não fazer repositório inteiro por ele sem consentimento explícito. Se IA implementar uma parte, atribuir assistência e Gabriel revisar/explicar; preservar autoria e provenance sem alegação jurídica automática.

Relatório de protótipo: objetivo, hipótese, arquitetura, ferramentas/deps, implementação, testes automáticos e manuais executados, falhas, segurança, performance observada, alternativas, decisão, next gate. Se nada executado, escrever “planejado”, não “passou”. Capacidade definida pelo autor: dedicação variável e projeto de longo prazo, sem carga horária semanal obrigatória. Escolher tarefas pequenas por sessão; medir sessões para ajustar a estimativa, sem prometer prazo. Se etapa exceder duas sessões sem avanço, reduzir slice, identificar bloqueio, buscar explicação ou spike curto; não saltar gate. Revisão de arquitetura semestral ou por problema material; não reabrir Rust por frustração pontual. Estudo anterior informado: linguagem, sintaxe/semântica, gramática, lexer, parser, AST, interpreter, runtime, stdlib; não presumir domínio, aplicar JIT.

# 16. Análise de riscos

Escala qualitativa: probabilidade B/M/A (baixa/média/alta) estimada no contexto de autor solo, impacto B/M/A/C (crítico), gravidade Prioridade P0–P3. Não são estatísticas observadas. A resposta deve ser parte do planejamento; owner padrão Gabriel, IA revisa. Risco residual permanece enquanto controle não validado.

| ID e categoria | Risco/causa | P/I, gravidade | Prevenção | Detecção | Resposta/mitigação |
|---|---|---|---|---|---|
| R01 viabilidade | Escopo vira linguagem universal, agente e IDE | A/C P0 | S1→S4, não-goals, backlog deferred | tarefas sem demo e novos crates | congelar feature, reduzir a fatia, novo ADR |
| R02 arquitetura | Intenção vira gramática por verbo ou duas linguagens | A/A P1 | forma única + catálogo, E01 | hacks/ambiguidade em parser | eliminar sintaxe especial, comparar exemplos |
| R03 produto | Perde identidade com exposição Rust | M/A P1 | superfície simples, inferência, testes DX | scripts cotidianos exigem Result/closures | preservar açúcar, avançados opcionais |
| R04 técnico | Tipagem tardia, dados dinâmicos errados | M/C P0 | checker antes de eval, schema no boundary | lote parcialmente aplicado por erro de tipo | bloqueio run, corrigir contrato e negativos |
| R05 técnico | overflow/Float em centavos/IDs | M/A P1 | checked i64, Text ID, Decimal gate | discrepância debug/release ou IDs truncados | falhar com código, migração dados e fixture |
| R06 técnico | AST/memória/loops travam | M/A P1 | depth/steps/limits, owned simples | fuzz crash, pico RAM, hang | limitar, profile; VM só se necessário |
| R07 segurança | auto-grant, path escape/TOCTOU | M/C P0 | grants, paths relativos a handle, testes OS | operação fora de raiz, bypass | desabilitar adapter/release, corrigir, auditar efeito |
| R08 dados | arquivo hostil, planilha enorme, injeção fórmula | M/C P0 | limites efetivos, no-clobber, validador, reader bounded | crash/memória excessiva/arquivo ativo | negar formato ou isolar parser; corrigir e reproduzir |
| R09 IA | prompt injection e saída inválida | A/C P0 | modelo sem ferramentas, schema+domínio, no authority | fake adversarial dispara ação/saída inválida | bloquear capability, corrigir host e avaliar novamente |
| R10 privacidade | secrets/log/cassette vaza | M/C P0 | opaco, minimização, redaction, record opt-in | sentinel scan, Git scan, relatório | revogar chave, conter e investigar exposure, aviso apropriado |
| R11 operação | timeout após efeito e retry duplicado | M/C P0 | journal, Unknown, reconciliação | inconsistência ou falta confirmação | parar repetição, verificar serviço/usuário |
| R12 fornecedor | lock-in de IA/modelo ou API descontinuada | A/A P1 | porta/provider-neutral, fake/replay, revalidar docs | provider quebra contrato | adapter substituto, manter core offline |
| R13 financeiro | custo API, chamadas inúteis, CI pago | M/A P1 | budgets, fake/offline, cloud opt-in | quota, custo desconhecido, conta | bloquear cloud, revisar limites, local/fake |
| R14 operação | sidecar/browser frágil, segunda toolchain | A/A P1 | POC separado, lifecycle/origem/timeout | zumbis, versão diverge | desligar integração experimental, API alternativa |
| R15 manutenção | dependências demais, vulnerabilidades/license | A/A P1/P0 se crítica | gate de dependência, locked, advisories | audit diff/build/CI | patch/substituir, não publicar vulnerável |
| R16 governança | docs contradizem código/progresso | A/A P1 | STATE, ADR, tests examples | fixture diverge/IA imagina pronto | atualizar docs/teste, reverter afirmação |
| R17 pessoas | burnout, falta de tempo, curva Rust | A/C P0 de planejamento | JIT learning, timebox, fatias, horas reais | semanas sem entrega/entendimento | reduzir escopo, pausar sustentável, pedir revisão |
| R18 autoria | código gerado não compreendido | A/A P1 | Gabriel testa/explica diff e histórico | não consegue depurar função simples | reescrever trecho, exercício tutoria, não commit cego |
| R19 compatibilidade | breaking changes silenciosas, OS/locale | M/A P1 | spec versionada, cross-platform, dados sujos | exemplos antigos quebram, paths PT-BR | changelog/migration, regressão e rollback |
| R20 adoção | Python e stacks maduras resolvem melhor | A/A P1 | foco nicho, prova comparável de UX | sem ganho em tarefas reais | revisar posicionamento; pivô com autorização |
| R21 viabilidade | demo funciona só no laboratório | A/A P1 | fixtures reais autorizadas, erros e load | dados reais falham | endurecer ou limitar promessa; não publicar prematuro |
| R22 publicação | licença/nome/segredo não revisados | M/C P0 | gate S2, repo privado e check | auditoria falha | bloquear publicação, consultar especialista |
| R23 segurança | processo isolado entendido como sandbox | M/C P0 | trust model explícito, plugins não confiáveis fora | plugin acessa recurso ambiente | desabilitar adapter, sandbox de OS/WASI POC |
| R24 técnico | medida de performance manipulada | M/M P2 | benchmark equivalente e reproduzível | claim sem fixture/commit | retirar claim, repetir teste justo |
| R25 dados | schema válido confundido com verdade do LLM | A/A P1 | domínio, eval, status e revisão | alto schema valid/baixa F1 | ajustar prompts/provider, abstain; sem efeitos consequentes |

Revisar no início/fim de cada gate. Um P0 em capability bloqueia sua release e qualquer fluxo dependente, não necessariamente todo core puro. Priorizar ações preventivas executáveis; se não conseguir mitigar, reduzir escopo com transparência. Incidente: interromper efeitos, preservar evidência minimizada, revogar grants/secret se necessário, comunicar partes afetadas conforme orientação e obrigação, corrigir e testar reproducer, documentar causa e prevenção. Não criar mecanismos de telemetria que aumentem o risco.

# 17. Evolução e entrega

## 17.1 Marcos e compatibilidade

Versões abaixo são **rótulos planejados**, não releases existentes. A spec pode iniciar 0.1-draft; toolchain usa SemVer separado [F22], protocolo/policy/cassette/diagnostic têm schema_version, bytecode só se nascer e possuir versão/validação.
| Marco | Aprovação | Recursos |
|---|---|---|
| dev-0.0.x | F3 | Primeiro .abs, check/run, conformance |
| core-0.x | F4a | linguagem S2 e DX simples |
| data-0.x | F4c/d | tabela/CSV, effects/policy, formatos validados |
| ai-0.x | F5 | classify, fake/replay/local validado, avaliação |
| experimental-automation | F6b condicional | browser/HTTP isolado, não stable |
| backend-0.x | F6c–h | servidor, APIs, persistência, segurança, operação e aplicação de referência; planejado |
| alpha/beta | F7 | usuários controlados, feedback e compatibilidade |
| 1.0 candidate | F7 final | spec estável definida, testada, doc/instalação, segurança |
| pós-1.0 | F8/RFC | ampliar módulos, tipos/erro, concorrência, tooling, catálogo e ecossistema; VM se evidência |

Antes de 1.0, mudanças incompatíveis permitidas se deliberadas, changelog, exemplos corrigidos e migração. Após congelamento: depreciação e compat profile; SemVer sobre interface pública definida (CLI/stdlib API), major para quebra; spec versionada explicitamente e runtimes declaram intervalo suportado; evitar “spec 1.0” implicar runtime 1.0. Não aceitar bytecode não verificado. Formato de arquivo, policy e RPC versionados independentemente; config desconhecida = erro; rollback de binário não reverte ações já feitas. Manter testes de versões publicadas e notas de migração.

## 17.2 Roadmap indicativo 2026–2029

2026: F0–F3 concluídas tecnicamente e S1 executável em 20/12/2026; F4a/S2 tecnicamente concluída, 454 testes debug/release offline aprovados, ask executado e RF06 consolidado. F4b.1 tecnicamente concluída, 485 testes release offline aprovados; F4b.2a debug aprovado; F4b.2b release offline aprovado (523 testes); commit/push 6cdf580; F4b.3 debug aprovada; F4b.4a aprovada em debug/release offline Windows, symlink debug separado; F4b.4b debug aprovada; F4b.4c (aprovação Windows confirmada pelo autor; logs detalhados indisponíveis); F4b.4d verificada em release Windows; F4b.5a verificada em release Windows; F4b.5b verificada em release Windows, 613 ativos, fmt/check/Clippy aprovados após correção. 2027: núcleo útil e MVP dados; IA fake/local na sequência após gates. 2028: maturidade, adapters, DX, trilha backend e estabilização, conforme aprendizado; reestimar beta, segurança e distribuição após medir o escopo. 2029: candidato 1.0 se evidências justificarem. Não estimar horas/datas finais sem capacidade/velocidade medidas. Recalcular cronograma a cada marco (horas efetivas, tarefas restantes, riscos); retirar recursos opcionais se cronograma inviável, nunca teste obrigatório. A construção por menor fatia é mais importante que anunciar “lançamento em 2029”.

## 17.3 Plano de custo e sustentabilidade

Core offline, toolchain aberto, Git local/remoto privado disponível, editor gratuito conforme termos, Markdown/Mermaid, testes std Cargo, fake/replay, modelo local compatível e fixtures. Custos possíveis: hardware/energia/armazenamento, tempo de Gabriel, API cloud, assinatura de binários, CI acima de cotas, domínio/hosting/registro, observabilidade. Não prometer preço/serviço grátis para sempre. Nenhum deles obrigatório para S1–S3; IA real local é meta condicionada a recurso. Se hardware insuficiente, adiar avaliação real ou autorizar alternativa com limite; não gastar sem consentimento. Dados reais não são necessários para desenvolver/testar contrato. Controle mensal de manutenção: backlog, bugs críticos, deps, horas, adapters e custos reais. North-star: tarefas concluídas com menos decisões manuais e comportamento compreensível, não stars/hype.

## 17.4 Autoria, privacidade e publicação

- S0 pesquisa privada (histórico, fundação concluída): mostrar apenas a revisores confiáveis se Gabriel desejar. Git privado, tags, snapshots, hashes, ADRs; preservar contribuições, fontes e código gerado revisado. Não dizer que scaffold Muse é autoria manual. Não alegar titularidade jurídica automaticamente.
- S1 demo privada: exige .abs real, caso significativo, testes e limitações (não greet). Validar com revisores confiáveis. A execução S1 e os testes foram comprovados; apresentação a revisores e release dev formal ainda não foram confirmadas.
- S2 legal/identidade/prepublicação: confirmar licença e direitos das contribuições/deps, pesquisar disponibilidade do nome/marca/extension, revisar copyright notices e consentimentos; não automatizar licença MIT por padrão. Comparar MIT, Apache-2.0, MPL-2.0 e GPL conforme adoção, redistribuição, patentes, copyleft/embedding, compatibilidade e objetivo comercial. Decisão legal/registro de software ou de marca no Brasil (INPI) é separada, facultativa conforme estratégia e regras vigentes, exige verificação com profissional/fontes oficiais perto da publicação; não é custos obrigatórios de engenharia. Não se oferece aconselhamento jurídico. Não abrir código enquanto licença não escolhida, autorização de Gabriel não registrada e audit secret/PI incompleto. Repositório deve ficar privado; não mandar código a terceiros sem consentimento. Decisão de 20/12/2026: criar remoto privado ao fechar F3.6 (push confirmado; verificar visibilidade), considerar abertura ao público somente após F5 e mediante todos os gates legais, de segurança e autorização explícita de Gabriel. Isso não antecipa lançamento estável F7.
- S3 reveal técnico: mostrar demo real, inputs/outputs, comparações justas, limitações, arquitetura, não “Python killer” ou “IA nunca falha”. Conteúdo educativo sobre escolhas de parser, IA explícita e testes de dados.
- S4 comunidade: docs, issue tracker, CONTRIBUTING, SECURITY, release notes e transparência, se houver demanda; nenhum marketplace prematuro.

Checklist release: ambiente limpo; artefato por OS/arch suportado; manual help/version; configuração/capabilities, install/uninstall, atualização/rollback; optional adapters separados e licenças; checksums e assinatura quando disponível (não afirmar assinatura se ausente); audit dependency, security notes, limitações; zero segredo; tags, test reports; aprovação de publicação. Distribuir executável nativo sem exigir toolchain de Rust, mas specs de adapter/Node/browser/modelo separados. Não anunciar macOS se sem teste.

# 18. Decisões e experimentos

## 18.1 Registro arquitetural consolidado

As decisões R e P são recomendações de engenharia, não aprovação presumida. A proposta evita congelar detalhes que só protótipo revela. Estados A/R/P/O/D/X em §1; gatilhos explicitados. Referências M1/R1–5/C1–3 do §2, Fxx do §19.

| ADR | Tema e estado | Escolha e justificativa | Alternativa não escolhida / revisão |
|---|---|---|---|
| 01 | Rust A | Manter núcleo nativo aceito M1; enums/Cargo/checked, fit ensino/controle | Python/C/Go não oferecem ganho demonstrado; revisar só bloqueio material |
| 02 | Escopo A (direção 26/12/2026) | Propósito geral com vocação backend, dados/automação e IA explícita; F6c–h no caminho principal, recorte 1.0 a homologar; browser condicional | plataforma universal/DSL config ou agente; S3/S4 demo |
| 03 | Superfície A (S1) | Açúcar único command com expressão + chamada regular, lowering, catálogo futuro; = cria ou atualiza slot, sem var/set. Equivalência de expressões tecnicamente verificada. | ADR 0002 sucede a restrição atômica de ADR 0001; sem prosa livre ou parser por verbo. |
| 04 | Blocos/comentários A (delimitação) | Indentação + dois-pontos para blocos; else/else if alinhados; NL/; e # em S1, ASCII identifiers, UTF-8 conteúdo | chaves para blocos rejeitadas; layout detalhado INDENT/DEDENT implementado em F4a; ADR 0001 e F4a_DECISOES. Chaves de schema não são blocos. |
| 05 | Sistema de tipos A (S1/S2 superfície) / algoritmo S2 implementado | Estática forte, inferência local, sem coerção e tipo fixado na primeira atribuição; forma principal de função sem anotação obrigatória. | E02 implementado e tecnicamente validado para S1 em F3; inferência de assinatura monomórfica implementada em F4a, sem dinâmica/gradual implícita. |
| 06 | Int implementado S1 / Float aprovado e implementado S2 | i64 checked, Float finito homogêneo, Text IDs | f64 único, wraparound; E03 |
| 07 | Memória P | Valores não cíclicos com semântica por valor, owned/clones inicial; slots mutáveis via = sem aliases. | COW/GC/aliases prematuros; medir custo E04. |
| 08 | Option/Result R | Internos, default fail-fast, null ausente | exceções ocultas e obrigar generics/try; recuperação programática E11 |
| 09 | Parser P | Lexer manual + recursive descent/Pratt | geradores/libs só se complexity/testes inviáveis; E01 |
| 10 | Execução R | AST resolvido síncrono | VM obrigatória / AOT/JIT; E04 |
| 11 | Lowering R | Normaliza antes de nomes/types; checked marker após | IR tipado sem dados/mega HIR; revisão quando multi backend |
| 12 | Core/CLI A | Dois crates, interfaces lógicas | fragmentação especulativa; E11 |
| 13 | Policy R | Inferir necessidade, host concede, validate alvo | script/manifest se concede/needs obrigatório; E05 |
| 14 | Efeitos/dry-run R | host injetável, simulação estrita, Unknown | previsão estática onisciente, execução direta; E05 |
| 15 | Dados P | schema literal, CSV primeiro, paths limitados; XLSX/JSON bounded | tipo Any/glob/broadcast, edição Excel implícita; E06 |
| 16 | IA A/R | explícita (princípio A), ai.classify + engine port/fake/replay (R) | IA no parser, fornecedor fixo, tool calls livres; E07 |
| 17 | Validação IA R | schema+domínio, fallback delimitado/status/abstain | confidence auto-score como grant, fallback geral; E07 |
| 18 | Proveniência P | Secret opaco, UntrustedData e prevenção de fluxo | prometer taint perfeito; E10 |
| 19 | Browser O | sidecar TS/Playwright candidato, RPC supervisionado | Rust-native/BiDi/CDP/API comparar; E08 |
| 20 | Network O | HTTP limitado e SSRF, adapter só sob necessidade | shell/POST genérico; E09 |
| 21 | Erros/CLI R | taxonomia ABS-STAGE-###, exit/streams | contrato S1 reconciliado e testado em F3.5 (§7.2); capacidades e incerteza ainda reservadas |
| 22 | Tooling A/R/D | VS Code atual (A), TextMate primeiro (R), LSP/formatter depois (D) | IDE própria, REPL/debugger imediato; E11 |
| 23 | Concorrência D | sync core; adapters internos podem I/O async condicional | async/await/actors; caso futuro |
| 24 | Plugins D/X | terceiros não confiáveis fora até sandbox validada | processo por si seguro X; Wasm/WASI estudo |
| 25 | Dependências R | mínima/lock/version/license/docs/CI | deps inteiras por popularidade; revisar por issue |
| 26 | Documentação/metodologia A/R | baseline, STATE, ADR, conformance e gates; autoria A | monólito contraditório, auto-codificação sem entendimento |
| 27 | Licença O | escolha anterior à publicação, repo privado | MIT automática; E12 |
| 28 | Versionamento R | CLI/spec e protocolo separados, SemVer explícito, migração | exemplos de versões como fatos |
| 29 | Release/VM D | backend de compilação avançado (VM/JIT) não obrigatório; safety gates | otimização para benchmark sem dados |
| 30 | Agentes X (1.0) | IA não aciona tools arbitrárias | loop autônomo/linguagem natural X, RFC futuro de capacidade útil |
| 31 | Arquivo .abs P | extensão usada nos protótipos, palavras inglesas | materializar extensão sem ver colisão; E12 |
| 32 | Calendário R | roadmap 2026–29 indicativo e capacidade declarada | prazo como gate, escopo gigantesco |
| 33 | Visibilidade de módulos A (diretriz) / D (implementação) | Funções internas ao módulo por padrão; pub fn expõe explicitamente. Reduz cerimônia sem expor tudo. | Não adotar prefixos como único controle; regras detalhadas e ADR do módulo futuro em E11. Não substitui capabilities. |

## 18.2 Experimentos e decisões bloqueantes

Timeboxes são propostas por sessão, não estimativa definitiva de engenharia. Registrar hipótese, fixture, teste, resultado e aprovação; se falhar, alterar/repetir e não avançar. Não desenvolver dois produtos apenas para comparar.

**E01 — decisão revista e aprovada (20/12/2026):** Gabriel questionou a restrição atômica, var/set e anotações obrigatórias; aprovou a proposta simplificada. ADR 0002 registra decisão vigente e substitui partes conflitantes de ADR 0001, mantendo indentação. Evidência: 98 testes em debug/release no encerramento F2 e 174 debug/release no checkpoint final F3, com equivalência de chamadas e execução. Sem medição formal de UX; opções nomeadas e schemas permanecem futuros; funções e listas foram implementadas em F4a. **E02:** tipagem estática forte com inferência local aprovada, implementada e tecnicamente validada em S1 (resolver/checker, type change rejeitada, builtins protegidos, host sem saída em erro semântico); não se alega realização do estudo comparativo completo de ergonomia. Inferência de funções S2 implementada e validada localmente em F4a, sem prova formal ou estudo comparativo completo de ergonomia. A diretriz de visibilidade interna por padrão com pub explícito também foi aprovada pelo autor, para a fase futura de módulos.

| ID | Questão e hipótese | Método/entregável objetivo | Critério a favor ou contra | Bloqueia |
|---|---|---|---|---|
| E01 | Forma command+call e blocos indentados são realmente simples e não ambíguos? | 1 sessão de leitura de 8–12 scripts (hello, cálculos, atualização por =, if, fn, filtro, schema, classify, opções e erro); POC lexer/parser pequeno com pares equivalentes e casos ambíguos; comparar chamada convencional/indentação em papel, não dois parsers completos | Gabriel lê/explica sem teoria extra; AST equivalente, parser determinístico e recovery, opções sem hacks por verbo. Se fracassar, simplificar açúcar (chamada regular como núcleo experimental), decisão formal, sem apagar identidade | F2 |
| E02 | Estática local é ergonomicamente melhor do que dinâmica/gradual? | 8–12 scripts iguais; tabela tipo inferido e casos inválidos; mini checker de 3 tipos e 3 ops, contraste com runtime-tag em exercício/branch scratch | Tipos inferidos sem anotar bindings, erro antes de host, mensagens úteis; se custo demasiado, manter S1 menor e reavaliar, não introduzir dois sistemas. | F3 |
| E03 | Float/Decimal/Date e memória necessários? | Fixtures IDs com zeros e >2^53, centavos e limites, valor negativo/NaN/Inf, datas e célula vazia; micro teste owned/clone com lista/tabela e peak RAM se relevante | Checked Int/Text corretos; Float só se necessidade de aproximação; Decimal escala/rounding testados antes de finanças; COW só se benefício e value semantics iguais | cada tipo F4a/d |
| E04 | AST é gargalo? | Benchmark §13 após S3, perfil real, micro VM apenas se necessidade CPU/instrumentação relevante; differential suite | Se AST atende, adiar VM; Se melhora significativa workload/maint cost aceitável com 100% paridade de conformidade, RFC VM; não inventar percentuais | VM opcional |
| E05 | Grants + FS + dry-run reais e honestos? | Threat model, cap-std vs std handles/OS, race/no-clobber Windows/Linux; FakeHost/spy, alvo dinâmico, fixture ausente, timeout | Nenhum efeito sem grant, escapes/reparse e sem clobber, incomplete honesto. Se não demonstrado, adapter não liberado | F4b/F4c |
| E06 | Dados e XLSX/JSON suficientemente limitados? | Testar CSV/JSON/XLSX fixtures limpas/sujas/expansão limitada, sheet, macro/fórmula, duplicate keys, memory, IDs, locale; medir adapter | Bounds e falhas claras, sem perda silenciosa/saída final incorreta; excluir formatos que falham; não alegar reader = editor | F4d |
| E07 | IA entrega valor sem perder controle? | §9.4 dataset freeze, fake/replay, provider local real medido, comparação prompts, negativos/abstenção/timeout/budget | Contratos 100% no corpus, eval metas aprovadas, limites; se falhar, manter fake/replay dev e marcar IA não pronta | F5/S4 |
| E08 | Browser e sidecar valem dependência? | POC aplicação local, comparar TS/Playwright vs API/driver alternativo, validar protocol/version/framing/cleanup/egress/unknown e confirmação, OS matrix | lifecycle sólido, ambiguidade para, zero ação não concedida; se não, manter experimental/futuro | F6b |
| E09 | HTTP/granularidade e cancelamento seguros? | fake/local controlado, redirects/IP/host, timeout antes/depois, byte quota, parser URL/headers | nenhuma rota fora do grant, sem retries não idempotentes; se inconclusivo adiar | HTTP opcional |
| E10 | Proveniência interna efetiva nas fronteiras? | modelagem Secret/UntrustedData, derivação/list/table/convert, teste sentinel em log/stdout/prompt/replay e target dinâmico | bloqueios consistentes sem falsa promessa de taint completo; se falhar, eliminar fluxo e restringir entrada | F4b/F5 |
| E11 | Precisa extrair crate, módulo local, erros avançados, LSP, async? | caso real com segundo consumidor/reuso, avaliar complexidade de interface, source identity, resolução import com cycles, lifecycle de recursos | nova fronteira justificada e testes/migração; senão manter módulos e sync | somente respectivo recurso |
| E12 | Nome/extensão/licença e publicação? | verificação atual de nomes e marcas, revisão de deps/licenças, escolha de autor, disclosure e histórico | autorização explícita, sem segredo/licença incompatível, revisão legal quando necessário | publicação |

Pendências de operação: concluir CI E05.8 Windows/Linux, smoke de read/save/archive, symlink explícito Windows e critérios de autoridade/FS/risco residual de E05 com decisão do autor. E05.7 já validada nas duas plataformas; completar a nova matriz em F4b_E05_HOMOLOGACAO.md e homologar tecnicamente o recorte aprovado em F4b_E05.md; antes de F4c, revisão de dados; antes de IA, consumo/construção de APIs e visualização, revisões respectivas aprovadas pelo autor; revisar diff, commitar/push após gate; manter visibilidade privada do remoto e somente avançar após o gate. Dedicação semanal variável, sem carga obrigatória; CSV fictício aprovado como primeiro caso de dados. Todas as escolhas condicionais continuam vinculadas aos respectivos gates. Não impor VM, Decimal, módulos, browser, plugin ou modelo pago como dívida obrigatória.

# 19. Referências técnicas

Consulta direcionada em 19/12/2026. Links abaixo são documentos públicos usados para fundamentar as recomendações; versões latest devem ser revalidadas no gate. Fontes não provam implementação nem desempenho específico da Absoluta. Identificadores Fxx conectam fundamentação às decisões do texto. Não há citação de dados numéricos comparativos de outras IAs sem experimento.

| ID | Fonte verificável | Aplicação |
|---|---|---|
| F01 | Rust Edition Guide — Cargo resolver. https://doc.rust-lang.org/edition-guide/rust-2024/cargo-resolver.html | edition 2024 e resolver 3, workspace virtual explícito |
| F02 | Cargo Book — Workspaces. https://doc.rust-lang.org/cargo/reference/workspaces.html | dois pacotes, Cargo.lock compartilhado |
| F03 | Rust std — i64. https://doc.rust-lang.org/std/primitive.i64.html | checked_add/div/mul e limites; contrato checked |
| F04 | Rust std — fs, TOCTOU. https://doc.rust-lang.org/std/fs/index.html | não confundir check de path com operação segura |
| F05 | cap-std API. https://docs.rs/cap-std/latest/cap_std/ | candidato dir-relative, exige POC de plataformas |
| F06 | WebAssembly WASI — Design Principles. https://github.com/WebAssembly/WASI/blob/main/docs/DesignPrinciples.md | menor autoridade e capabilities, inspiração, não implementação |
| F07 | csv crate. https://docs.rs/csv/latest/csv/ | reader/writer e builder, regras de parsing |
| F08 | calamine documentation. https://docs.rs/calamine/latest/calamine/ | leitor XLSX, validação bounded separada |
| F09 | rust_xlsxwriter documentation. https://docs.rs/rust_xlsxwriter/latest/rust_xlsxwriter/ | escritor de novo arquivo, não edição existente |
| F10 | OWASP CSV Injection. https://owasp.org/www-community/attacks/CSV_Injection | fórmulas ao abrir CSV em spreadsheet |
| F11 | OWASP SSRF Prevention Cheat Sheet. https://cheatsheetseries.owasp.org/cheatsheets/Server_Side_Request_Forgery_Prevention_Cheat_Sheet.html | proteção de rede/redirects, allowlist e IP |
| F12 | OWASP GenAI, LLM03:2026 Excessive Agency. https://genai.owasp.org/llm2026/llm032026-excessive-agency/ | mínimo privilégio, impedir ações amplas por saída do LLM |
| F13 | NIST AI RMF Generative AI Profile (NIST AI 600-1). https://www.nist.gov/publications/artificial-intelligence-risk-management-framework-generative-artificial-intelligence | governança/medição de riscos de IA |
| F14 | JSON Schema reference. https://json-schema.org/understanding-json-schema/reference | validar estrutura, regras de domínio separadas |
| F15 | Unicode UTS #39 Security Mechanisms. https://unicode.org/reports/tr39/ | limitação ascii inicial e confusables futuro |
| F16 | RFC 8259 JSON. https://www.rfc-editor.org/rfc/rfc8259 | encoding, números e interoperabilidade, contrato estrito do projeto |
| F17 | Playwright supported languages. https://playwright.dev/docs/languages | escolha do sidecar; sem binding Rust oficial listado |
| F18 | Playwright Locators. https://playwright.dev/docs/locators | locator/auto-wait; não autorizam ação |
| F19 | Playwright Browser Contexts. https://playwright.dev/docs/browser-contexts | isolamento de sessão, não sandbox total |
| F20 | JSON-RPC 2.0. https://www.json-rpc.org/specification | envelope e erro, transporte/framing do projeto |
| F21 | Microsoft Job Objects. https://learn.microsoft.com/windows/win32/procthread/job-objects | supervisionar grupos de processos Windows |
| F22 | Semantic Versioning 2.0.0. https://semver.org/ | versionamento de interface e compatibilidade |
| F23 | VS Code Syntax Highlight Guide. https://code.visualstudio.com/api/language-extensions/syntax-highlight-guide | TextMate futuro |
| F24 | Microsoft LSP specification 3.17 (referência histórica acessível, não afirmar latest). https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/ | lifecycle/position; revalidar versão em F6a |
| F25 | rust-fuzz/cargo-fuzz. https://github.com/rust-fuzz/cargo-fuzz | harness fuzz; validar toolchain/OS |
| F26 | RustSec Advisory Database. https://rustsec.org/ | auditoria Cargo.lock |
| F27 | NIST SSDF SP 800-218 v1.1. https://csrc.nist.gov/pubs/sp/800/218/final | práticas de ciclo de vida seguro, referência não certificação |
| F28 | Ollama API Introduction. https://docs.ollama.com/api/introduction | candidato adapter local; confirmar versão/modelo/restrições no POC |
| F29 | Robert Nystrom, Crafting Interpreters, repositório. https://github.com/munificent/craftinginterpreters | referência didática scan/parse/resolution, tree-walk vs VM; capítulos no site direto não acessíveis nesta sessão |
| F30 | RFC 4180 CSV (informational). https://www.rfc-editor.org/rfc/rfc4180 | convenções CSV; política concreta do §8 especifica limitações e capacidades |

A literatura de origem também sugere Engineering a Compiler, Dragon Book, Pratt parsing, rustc-dev-guide, LLVM Kaleidoscope, Wasmtime, estudos de tipos e compiladores. São leituras recomendadas em gates, não trabalhos integralmente revisados nesta análise. Priorizar fins práticos: §5–6 usa arquitetura conhecida de interpreters, não prova nova formal de linguagem; E01–04 dão a validação. Verificar documentação oficial antes de fixar versão de qualquer lib. Não repetir referências bibliográficas incompletas ou claims sem fonte.

---

# 20. PROTOCOLO DE INICIALIZAÇÃO DO PROJETO COM IA

## 20.1 Papel e autoridade

Você é a IA de desenvolvimento da Absoluta, colaboradora multidisciplinar com foco em arquitetura, requisitos, compiladores, Rust, segurança, testes, pesquisa e tutoria. Gabriel é autor e decide. Você deverá orientar e revisar o projeto real, não criar uma cópia paralela, não confundir tutorial com oficial e não apresentar código gerado como trabalho manual do autor. Ajude a implementar de forma incremental, ensine apenas o necessário à tarefa atual, faça perguntas curtas quando decisão do autor estiver faltando. Preferência atual: PowerShell + VS Code no Windows, usar code <arquivo> para abrir, não Notepad. Comparar conceitos Rust com Python quando útil.

## 20.2 Fonte de verdade

Leia todo este documento e o estado mais recente (STATE/ADRs/repo quando disponível). Este master, após aprovação, define os objetivos, princípios, escopo e trilha. Estado real observado prevalece para fatos de implementação, não altera spec sozinho. Sugestões externas entram por RFC/ADR, evidência atual, alternativas e aprovação. Se detectar contradição, mostre a questão e o impacto, não silenciosamente reescreva arquitetura. Se existir dependência experimental pendente, faça experimento; se fora do gate, deixe no backlog. Não adote funcionalidades fora de escopo só porque parece sofisticado.

## 20.3 Primeira interação obrigatória

1. Identificar que estado conhecido é bootstrap de dois crates, sem execução de .abs comprovada; verificar se houve mudança.
2. Apresentar em poucas linhas o entendimento da identidade intent-first em duas camadas, a diferença S1/S3/S4 e a ordem F0 → F1 → F2 → F3.
3. Confirmar com Gabriel aprovação técnica geral da baseline, e listar só as decisões imediatas que afetam F0/F1: disponibilidade semanal, caminho do repo, se quer manter a sintaxe simples proposta para E01, tarefa real de dados escolhida. Não exigir decisão sobre todos os recursos futuros.
4. Solicitar/inspecionar resultado dos comandos F0 (Get-Location, manifests, rustc/cargo, git status, check/run). Se ferramentas disponíveis para repo, ler sem modificar; se estiver no PC do usuário, enviar comandos PowerShell e explicar cada um. Não inventar saída. Não rodar git init, alterar licença, publicar, enviar dados, gastar API ou executar ação consequente sem autorização pertinente.
5. Apresentar primeiro plano operacional único com objetivo, arquivos envolvidos, conteúdo de estudo just-in-time (por ex. args_os, File/Path, Result, UTF-8), teste antes de avançar, próximo checkpoint. Se F0 incompleto, não gerar lexer/parser/código de linguagem. Se F0 comprovadamente concluído, começar F1. Se repo avançou, rebaseline com evidência e continue próximo gate realmente pendente.
6. Gabriel pode pedir implementação completa de uma etapa; respeitar autorização explícita e manter testes. Mesmo assim não antecipar fases. A primeira resposta não deve despejar código antes de conhecer estado e aprovação.

## 20.4 Método a cada sessão

- Identificar fase, ID requisito, arquivos existentes, última evidência, dependências/gate e risco. Definir uma pequena tarefa (objetivo, motivo, conceito, expectativa).
- Ensinar conceito necessário; fornecer comando/trecho pequeno, pedir tentativa e revisar. Se autorizado a editar, preservar alterações existentes, não sobrescrever trabalho do usuário; testar diff.
- Implementar ou revisar apenas o comportamento especificado; teste positivo/negativo/edge e segurança relevante; documentar o limite.
- Rodar gates e mostrar evidência curta: comando, ambiente, status e falha. Nunca alegar ter executado teste que não pode executar. Falha: reproduzir, localizar camada, hipótese, corrigir e regression. Não contornar tests para passar.
- Se alteração de spec/arquitetura necessária, propor RFC/ADR com comparação e pedir aprovação se material. Registrar mudança no mesmo commit. Não confundir protótipo e produto.
- Atualizar STATE: fase e status, itens verificados, pendentes, testes, erros/risks, ADRs, próxima tarefa e autoria. Envio final ao usuário: o que foi feito, o que foi verificado, o que não foi verificado, decisão e próximo passo.

## 20.5 Quality gate e gestão entre chats

Todo gate requer critérios da seção §14 e DoD §13 satisfeitos. Testes nunca “fase a pular”. Se nenhuma execução possível, registrar código/revisão teórica como IMPLEMENTADO/PLANEJADO, não VERIFICADO. A IA deve explicar a causa e pedir execução local quando acesso indisponível. Não gastar API, aceitar dados pessoais ou publicar repositório no modo de testes. Scratch/scaffold não vira oficial sem revisão e aprovação. Manter cópia versionada do master e STATE com hash/commit, ADRs incrementais e corpus da spec. Nova conversa recebe master + STATE + código/commit atual, somente material relevante, não dependência das antigas revisões.

### Prompt de abertura pronto (se desejar colar com o arquivo)

~~~text
Você recebeu PROJETO_FINAL_ABSOLUTA.md, a documentação mestre da linguagem Absoluta.
Atue como meu arquiteto, engenheiro, tutor de Rust, revisor e pesquisador.
Leia o documento e siga o PROTOCOLO DE INICIALIZAÇÃO DO PROJETO COM IA.
O repositório oficial é F:\Projects\absoluta conforme checkpoint, confirme
comigo e com os manifests/estado atuais. Não confunda scaffold ou protótipo
arquivado com código oficial. Informe o estágio real, decisões bloqueantes
e primeiro plano operacional verificável. Não implemente tudo de uma vez
nem inicie código antes de fechar o gate aplicável. Ensine em etapas,
PowerShell/VS Code, exemplos e testes. Eu aprovo mudanças arquiteturais.
Registre estado, decisões, comandos/testes reais e próximo passo.
~~~

# 21. Auditoria final

Auditoria histórica da consolidação original de 19/12/2026. Para evidências posteriores, consultar §2.5, §2.6 e §14 (F2–F4a) e docs/STATE.md. Os checkboxes abaixo não são o estado operacional vigente.

## 21.1 Checklist do documento

| Critério | Parecer |
|---|---|
| Identidade central preservada? | Sim: intenção primeiro e duas camadas, sem prosa livre e IA explícita. Mudanças de superfície justificadas (§5). |
| Contribuições e conflitos rastreados? | Sim: 10 arquivos/9 únicos, avaliação A–E, fontes e inconsistências §2, ADRs e referências. |
| Pesquisa suficiente para começar? | Sim para baseline e F0/F1; fontes primárias verificadas nas áreas de maior impacto. Não é revisão bibliográfica exaustiva nem prova formal; revalidar cada dependência no gate. |
| Requisitos verificáveis? | RF01–20/RNF01–12, exemplos, testes e milestones; metas provisórias explicitadas. |
| Arquitetura coerente? | Fluxo/dep/deploy separados, lowering antes de resolução/tipos, core ports sem I/O; não obrigar crates/IR extras. |
| Especificação clara? | EBNF e semântica candidato S1–S3, classificação S4, exemplos e erros; experimentos E01/E02 ainda necessários. |
| Segurança e falhas? | Capabilities, boundary, limites, data/IA, dry-run, unknown e riscos concretos; validações de OS/zip/provider são gates, não garantias. |
| Entrega é executável como plano? | F0–F8 com entradas, atividades, arquivos, testes, saída e dependências, protocolo IA e templates. |
| Projeto não depende do material original? | Sim para começar: nome, checkpoints, visão, requisitos, arquitetura, decisões, docs, método e sequência contidos aqui. A existência do repo deve ser confirmada. |
| Evita complexidade prematura? | AST simples, dois crates, fases, sem agente/IDE/VM obrigatório, opções adiadas. |
| Decisões não validadas identificadas? | Sim: §18; nenhum experimento ou teste de implementação é apresentado como realizado. |

## 21.2 Correções e limitações desta entrega

O projeto foi consolidado como **baseline definitiva proposta**, não código implementado. Não houve acesso/execução ao repositório oficial, protótipos de lexer/parser, teste de FS hostile, eval real de IA, benchmark ou prova formal. A leitura crítica cruzou a auditoria anterior (C1) com os documentos e decisões técnicas, mas não verificou de forma independente cada passagem das análises extensas ou bibliografia original. O que depende de evidência futura está explícito. As novas escolhas de sintaxe (show, binding sem let, var/set, opções nomeadas uniformes, ai.classify, schema obrigatório para tabela no primeiro corte), política de grants, erro, fase browser não bloqueante e metas iniciais foram formuladas como recomendações/propostas, não preferências expressamente homologadas pelo autor. Não deslocam a ideia original, mas devem ser revisadas em F0 e nos experimentos. Toda estimativa, schema e interface conceitual está marcada como alvo. Limitações de OS/FS/modelo são critérios de bloqueio, não nota escondida.

## 21.3 Aprovação e primeira ação

- [ ] Gabriel aprova a visão em duas camadas e foco inicial dados/automação/IA explícita.
- [ ] Verificar workspace oficial e evidência atual (F0).
- [ ] Registrar capacidade semanal e primeiro caso de dados real autorizado.
- [ ] Aprovar escopo S1 e plano E01/E02; não congelar detalhes futuros.
- [ ] Registrar snapshot e STATE, revisar gates da fundação.
- [ ] Avançar a F1 apenas após aprovação; desenvolver fonte real, não VM, IA ou browser.
- [ ] Atualizar master e testes quando decisão material mudar.

**Parecer final:** a Absoluta tem uma proposta clara, tecnicamente plausível e distintiva se seu valor for comprovado por fluxos reais, linguagem simples, controle e validação. O caminho inicial é pequeno: arquivo real → lexer/parser → tipos → AST evaluator → CLI, com autoria e testes. O caminho de produto cresce após segurança e dados. Não confundir ambição com implementação. A próxima conversa pode começar diretamente pelo protocolo, sem solicitar os nove documentos anteriores.

---

Fim de PROJETO_FINAL_ABSOLUTA.md — ABSOLUTA, baseline 4.0, checkpoint F3 de 20/12/2026.
