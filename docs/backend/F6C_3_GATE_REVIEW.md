# F6c.3 — Revisão de G3a para E3 simulado

30/12/2026. Base aceita F6c.3m: PR #39, main `d41c73c76031be8bea1ebc1f7b46f0d18c59d67d`. CI 52749477781 (15/15 obrigatórios) e distribuição 52749477861 (3/3), head `406d901c70734ef70b7668342181d0b6d16fcf14`. Seis ZIPs, hashes, CRC, SHA e contadores conferidos; [evidência E4.4d](evidence/E4_4D_RESULTS.json). G2/E2a-E2b já integradas nos PRs #25/#26, com contratos escalares e somente raízes puras admitidas.

## Matriz de evidências

| Critério G3a (plano mestre H.1, E4+E5a) | Evidência aceita | Limite |
|---|---|---|
| Controle por request/negativos | PR #27, F6C_3A_INVOCATION_CONTROL; token, deadline absoluto, rejeição prévia e checkpoint | Cooperativo, não preemptivo |
| Ledger por chamada | PR #28, F6C_3B_BUDGET_LEDGER; cargas cumulativas, independência, falhas com uso parcial | Lógico, não RSS/heap |
| Efeito fake por raiz e recibos | PR #29, F6C_3C_FAKE_OUTPUT; deny-by-default, sem topo, stdout simulado só com grant explícito, recibo redigido, conhecido/incerto, sem fallback/retry | Sem host real, auth, journal ou exactly-once |
| Replay negativo/read-only no recorte simulado | PR #30, F6C_3D_STRICT_FAKE_REPLAY; fixture emprestada imutável, mesmo root, ordem/bytes exatos, divergência sem dispatch | Não replay durável/portável, persiste zero dados reais |
| Lag/contabilidade e vizinhos | PR #31/#32/#33/#34/#35, E4.1/E4.2b/E4.3b; hashes/contagens/artefatos versionados, cancel/deadline e cargas de texto/frames/codec | Sem SLO, p99 não homologado, RSS amostrado |
| Contenção de filho direto | PR #36, 16/16; E4_4A_RESULTS.json | Não cobre árvore, privilégios ou startup |
| Quotas físicas do filho direto pós-gate | PR #37 histórico e #38 revisão; E4_4B_CPU_REGRESSION.json e E4_4BC_RESULTS.json; Windows monitor observou 1 s user / exit 97, Linux SIGXCPU; 26 cenários totais e 20 filhos recolhidos na revisão integrada | VA vs commit; CPU vs user-time; não hard aggregate cap ou garantia de overshoot |
| Admissão global/fila e cleanup | PR #38 revisão; 7 cenários/4 filhos por host, picos 2/2, recusas pré-spawn, zero final | Caller threads fixas, materialização antes da admissão; não scheduler real |
| Limites por cliente/ausência de head-of-line do cliente inelegível | PR #39; 16/16 cenários, 10 filhos recolhidos, seis recusas sem spawn; picos 2 ativos/2 pendentes/16 bytes, contador final zero em ambos os SO | Identidade fictícia, não auth/fairness global ou isolamento de dados |

## Aceite restrito

Full CI+distribuição e conferência dos ZIPs de #39 satisfeitos.
G3a é aceito exclusivamente para **habilitar E3 simulado**, com operadores e fixtures
confiáveis, efeitos fake e nenhuma porta externa. Não é autorização
para serviço público, código hostil, deploy ou adapter de efeitos reais.
Não transferir conclusões do harness Python para o scheduler Rust.
Registrar residual de startup/árvore, limites físicos globais, privileges,
filesystem/rede, transport body e threads, isolamento por tenant real,
I/O longo, auth e persistência nos gates posteriores (G3/E7a/G4/G6);
bloquear uso externo se não resolvidos. Qualquer regressão nesses invariantes reabre o gate experimental.

## E3 — Protocolo a calibrar com o autor antes de executar

**Não é decisão do modelo nem mudança de sintaxe.** Referência:
arquitetura mestre F.2/H.1. A é baseline provisório, B/C concorrentes,
D e JIT/AOT adiados. Sem Tokio/Axum, DB, rede ou I/O real neste ensaio.

- A: threads de compute fixas, evaluator síncrono; efeito fake mantém
  a thread ocupada, deadline monotônico, polling cooperativo.
- B: evaluator síncrono e ponte para fake I/O com fila/threads limitadas;
  mede ocupação real da thread que aguarda resposta; sem block_on.
- C: subconjunto retomável de fixture com frame/continuation possuídos
  entre duas operações puras verificadas, dispatch fake exatamente uma
  vez no ensaio e retoma sem recomputar prefixo. Não implementar
  transformação geral do evaluator nem prometer exatamente uma vez real.

Mesmo contrato/espaço de estados: input escalar fictício, operação pura
via núcleo checked, efeito fake com atraso/controlado, etapa pura após
efeito; mesmo trace de chegadas e cancelamento, limites separados para
invocações retidas, fila, compute e fake I/O, slots por principal,
deadline contado antes de fila e contabilidade da continuidade.
A/B/C não podem ampliar autoridade, aceitar resultado após controle
observado, reiniciar budget ou reenviar efeito. C pode liberar permit de
compute enquanto mantém a reserva de invocação e efeito pendente. O
limite de invocações e permits deve ser calibrado igual nas três variantes,
sem impedir artificialmente C de usar o compute desocupado.
Comparar um recorte puro, misto curto/longo fake, saturação e
cancel/deadline antes de dispatch/ao aguardar/depois de resposta.
Valores de workers, leases, I/O, bytes, número de repetições e carga serão
pre-registrados de maneira comum; não publicar ranking antes de
aprovação da calibração e execução. Isolar cada processo do benchmark,
supervisionar wall timeout, manter metadata de host/commit/lock/fixture,
alternar ordem das variantes, parear processos no mesmo host, validar
todas as respostas, não comparar hosts diferentes como se fossem pares.
Medir latência end-to-end (fila + execução + cleanup), p50/p95/p99
apenas com amostragem suficiente, throughput útil (sem recusas), taxa
de recusa/classificação, ocupação compute/I/O/fila, memória amostrada,
lag cancel e resultados esperados. Sem inventar SLO.

**Regra de seleção proposta pelo plano mestre, ainda a calibrar:**
rejeitar variantes com deadlock, resposta errada/duplicada/perdida,
efeito iniciado depois de cancel observado, vazamento de estado,
starvation cross-tenant no cenário ou divergência. Entre as válidas
selecionar a mais simples que atende a meta; B/C somente se melhora
repetível relevante (proposta >=25% em cenário misto, IC de diferença
exclui zero) sem regressão material do pure path (proposta >10% p95),
cancel/diagnósticos/consumo/manutenção. Não escolher por número isolado.
Se A falhar e B/C não maduras, reduzir perfil da MVP em vez de afrouxar
invariantes. Nenhuma decisão sobre gramática, wire ou runtime definitivo.
