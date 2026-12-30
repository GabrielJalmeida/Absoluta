# B03 — Controle e execução limitada

**Status: F6c.3a / E4 integrada no PR #27; F6c.3b integrada no PR #28; F6c.3c / E5a.1 integrada no PR #29; F6c.3d / E5a.2 integrada no PR #30; F6c.3e / E4.1 integrada no PR #31; F6c.3f / E4.2a integrada no PR #32; F6c.3g / E4.2b integrada no PR #33; F6c.3h / E4.3a integrada no PR #34; F6c.3i / E4.3b integrada no PR #35; F6c.3j / E4.4a integrada no PR #36; F6c.3k / E4.4b integrada no PR #37; F6c.3l / E4.4c integrada no PR #38; F6c.3m / E4.4d integrada no PR #39.** 30/12/2026.
Não homologa API pública, scheduler, I/O, quotas globais nem isolamento.
Base: `8a95c556`. [Relatório de controle](../../backend/F6C_3A_INVOCATION_CONTROL.md).
[Ledger lógico e relatório de uso](../../backend/F6C_3B_BUDGET_LEDGER.md).
[Porta fake de saída e recibos](../../backend/F6C_3C_FAKE_OUTPUT.md).
[Replay estrito fake](../../backend/F6C_3D_STRICT_FAKE_REPLAY.md).
[Protocolo E4.1 de contenção](../../backend/F6C_3E_CONTAINMENT_PROFILE.md).
[Resultados E4.1 e probes E4.2a](../../backend/F6C_3F_BOUNDARY_CONTAINMENT.md).
[Protocolo E4.2b de texto e frames](../../backend/F6C_3G_BOUNDARY_PROFILE.md).
[Codec escalar E4.3a e resultados E4.2b](../../backend/F6C_3H_SCALAR_JSON_CODEC.md).
[Protocolo E4.3b de perfil do codec](../../backend/F6C_3I_CODEC_PROFILE.md).
[Ciclo de vida do filho direto E4.4a](../../backend/F6C_3J_PROCESS_LIFECYCLE.md).
[Quotas de recursos do SO E4.4b](../../backend/F6C_3K_OS_RESOURCE_PROBE.md).

## Problema

O limite de passos do evaluator já contém trabalho lógico, mas não
representa cancelamento de uma requisição ou deadline contado desde
antes da fila. Timeout de transporte, sozinho, não encerra um worker.

## Recorte experimental da PoC local

- `CancellationToken`: sinal atômico de uma via, compartilhável por
  clones, sem reset. Contexto `InvocationControl` possuído, não Clone;
  deadline `Instant` absoluto, definido pelo operador antes da fila.
- `invoke_controlled` separado da rota Rust experimental anterior e da
  CLI; handle/proveniência e contrato continuam verificados. Canal
  `ControlExit` tipado e sem mensagens/payload.
- Driver privado de checkpoints do mesmo evaluator; verificação por
  passo e fronteiras de frame, lista copiada, cleanup e conclusão.
  Nenhuma mudança nas quantidades de passos ou demais limites.
- Invocação só pura, host deny-all. Não permitir injeção de host,
  grants, fonte ou código arbitrário. Contexto não é entrada .abs.
- Cancelamento é cooperativo: operações unitárias, alocações, cópias ou
  destruição de objetos podem levar tempo antes do próximo checkpoint.
  Não existe abort de thread, garantia de tempo de parede nem limite RSS.
  O deadline não autoriza efeito ou retorno após cancelamento observado.
- `RuntimeLimit` legado ainda representa limites/erros de alocação;
  não confundi-lo com deadline/cancelamento. F6c.3b centraliza os
  contadores lógicos existentes em um ledger possuído, snapshots de
  carga aceita e indicador de cobrança cumulativa negada. Não declara
  limites físicos, não redefine erros por-value/alocação como falta de
  orçamento cumulativo. Reservas/release, input/decode e resposta serão
  fatias próprias.

## E5a.1 — Experimento de efeitos fake

Rota experimental separada para um root de stdout local e grant
explícito, sem alterar PureBundle ou a CLI. Port concreto exclusivamente
em memória, fixtures de classificações limitadas, recibos redigidos e
quota experimental independente. Checkpoint no dispatch e após recibo;
rejeição antes da execução não gera recibo, falha depois preserva os já
confirmados/incertos. Sem fallback ou retry. A próxima fatia deve
validar replay estrito, não confundir a fixture de outcomes com replay
ou reconciliação real. Não homologar policy, wire, efeitos reais ou G3a.

## E5a.2 — Replay estrito local de stdout fake

Fixture sintética v1 vinculada por borrow à mesma raiz admitida, com
sequência e bytes renderizados exatos, limites experimentais e
classificação terminal. Rejeitar divergências antes de dispatch e
sucesso com fixture restante. Separar status de replay de resultado da
invocação; preservar recibos em todo erro posterior. Sem fallback, sem
hash/registro durável, sem dados reais, sem garantia de equivalência
integral da execução. A operação/scope é fixada pelo tipo de fixture;
identidade portável e escopos multi-tenant permanecem fora do ensaio.

## E4.1 — Protocolo de medição

Harness release em memória: cancel/deadline ativo vs pré-work/completo,
vizinho benigno com overlap registrado, quotas steps/list e fake
não cooperativo. Cinco processos independentes por OS, raw JSONL,
RSS/HWM amostrados, metadados e percentis descritivos; p99 somente com
amostra suficiente. Sem hard SLO e sem seleção de runtime. Não
considerar G3a fechado antes da evidência e das cargas restantes.
E4.1: ambos os runners, 5/5 processos, 155/155 observações ativas
por cenário, 155/155 batches com overlap e 5/5 fakes por SO. Resumos
e hashes retidos; resultados descritivos, sem teto físico.

## E4.2a — Fronteiras de texto e profundidade

Probes determinísticos de texto grande UTF-8, soma de argumentos,
contabilização de cópias, depth 12, chamadas simultâneas, sweep de
cancel/deadline em cada checkpoint de cadeia de oito frames. Hook
privado, sem alteração de semântica ou medição de tempo no sweep.
Não cobre cancelamento dentro de uma única operação de cópia nem
alocação antes da fronteira. E4.2a integrada com CI integral verde.

## E4.2b — Perfil temporal de texto e frames

Duas cargas sintéticas e independentes: comparações UTF-8 de 256 KiB e
cadeias acíclicas de 12 helpers. Cinco processos por workload/OS, referência
integral, cancel/deadline, vizinho e overlap, ledger por amostra e RSS.
Separar trabalho-alvo ativo de trabalho inicial, pré-work e completo;
sem meta de lag, sem ranking Windows/Linux, sem teto físico. E4.2b
integrada com ambos os perfis válidos; 20 processos, 2.760 registros;
resumos/hashes versionados. G3a permanece aberto.

## E4.3a — Fronteira experimental de codec

JSON posicional plano escalar por ScalarContract; sem objetos/listas
aninhados, null como argumento ou coerção. Tetos de ensaio de 64 KiB
request, 256 KiB resposta e 64 argumentos, bytes UTF-8 decodificados
validados separadamente; entrada materializada. Writer limitado por
bytes serializados e sem retorno parcial, controle cooperativo no
scanner e writer. Erros redigidos. Sem wire público, runtime/loader
novo, efeito ou servidor. Medição física/lag e G3a ainda pendentes.

## E4.3b — Perfil do codec

Quatro fixtures independentes (decode/encode Int e Text com escapes
nos tetos experimentais), cinco processos por workload/OS. Custo
isolado por chamada, cancelamento com bracket temporal e deadline
absoluto em chamadas consecutivas, classificação conservadora de
overlap da chamada interrompida, raw + RSS/HWM e metadados. Não
atribuir um sinal entre chamadas à preempção interna. Sem SLO,
teto físico, ranking de hosts ou conclusão G3a. E4.3b integrada;
40/40 processos válidos, 4.120 registros, 2.817 amostras RSS/HWM;
[resultados e hashes](../../backend/evidence/E4_3B_RESULTS.json) conferidos e versionados.

## E4.4a — Ciclo de vida de filho direto

Um worker Rust fixo com PureBundle e codec já validados, supervisão
experimental Python stdlib sem shell. Entrada por pipe limitada,
leitor retém no máximo teto + sentinela, threads de I/O separadas,
deadline absoluto do operador, kill/wait/join e resposta apenas
em sucesso completo. Ensaios de falha parcial, excesso, filho
não cooperativo com stdin bloqueada, vizinho e recuperação.
Nenhuma fonte/símbolo/grant/comando vindo dos dados. Somente filho
direto confiável sem descendentes/handles transferidos; sem
quota RSS/CPU, Job Object/cgroup, isolamento de autoridade ou
garantia de wall-clock, e falha de cleanup explícita. Não define
executor de produção. G3a aberto; contenção de recursos do SO
e comparação E3 ainda pendentes.

E4.4a integrada; [resultados conferidos](../../backend/evidence/E4_4A_RESULTS.json)
16/16 cenários e filhos recolhidos, Linux/Windows. Não extrapolar para sandbox.

## E4.4b — Quotas de recursos do SO

Admissão confiável antes de enviar input ao worker bloqueado; falha
impede trabalho e recolhe filho. Linux prlimit de espaço de
endereçamento e CPU (não elevar herdados, core dump zero no teste
CPU); Windows x64 Job Object próprio de commit e CPU user-time,
readback e contabilidade. Teto experimental memória 96 MiB,
CPU Linux soft 1/hard 2 s, Windows user 1 s. Sem equivalência
RSS, CPU rate ou wall-clock. Pares com controle não limitado por
esta PoC, carga abaixo/acima e recuperação real com ambas quotas.
Não cobre startup pré-admissão, árvores, quotas agregadas,
privilégios/filesystem/rede, nem sandbox; G3a aberto.

E4.4b integrada; [resultados conferidos](../../backend/evidence/E4_4B_RESULTS.json):
12/12 cenários em Linux/Windows, 12 filhos recolhidos, CI e distribuição verdes.

CI 52679736779 posteriormente mostrou [regressão Windows comprovada](../../backend/evidence/E4_4B_CPU_REGRESSION.json): 4,96875 s user-time
com quota nativa 1 s e término normal; readback não basta.
E4.4b-v2 mantém controle nativo, acrescenta monitor de contabilidade
sempre ativo para CPU Windows, TerminateJobObject com código confirmado
e verificação final, sem aceitar estouro ou evidência ambígua.
Aceite experimental 1–2 s contabilizados, não garantia física. Ver
[revisão no protocolo](../../backend/F6C_3L_BOUNDED_ADMISSION.md).
G3a continua aberto; validação real pendente.

## E4.4c — Admissão concorrente limitada

[Protocolo](../../backend/F6C_3L_BOUNDED_ADMISSION.md): dois slots,
dois tickets FIFO, bytes retidos limitados, deadline absoluto antes
da fila, cancelamento/expiração sem spawn, recusa sem retry.
A reserva só é liberada após limpeza conhecida; incerteza envenena
o pool experimental. Quotas individuais compostas, não quota física
global, sem threads de transporte, isolamento de árvore/startup,
sandbox ou escolha de executor. G3a/E3 ainda abertos.

E4.4b-v2/E4.4c integradas; [evidência conferida](../../backend/evidence/E4_4BC_RESULTS.json):
26/26 cenários, 20 filhos recolhidos, seis recusas sem spawn.
Windows watchdog com saída 97 e CPU user de 1 s; sem prova
de enforcement nativo. Estado final zero nos dois SO.

## E4.4d — Admissão por cliente

[Protocolo](../../backend/F6C_3M_TENANT_ADMISSION.md) experimental:
identidades fictícias fixas do operador, cap global e por cliente,
FIFO entre tickets elegíveis; cliente no teto ativo não bloqueia
vizinho elegível. Sem autoridade, cadastro, autenticação ou
isolamento de dados. Sem garantia de fairness global. E4.4d integrada; [evidência verificada](../../backend/evidence/E4_4D_RESULTS.json): 16/16 cenários, 10 filhos recolhidos, seis recusas sem spawn, CI/distribuição verdes. [G3a](../../backend/F6C_3_GATE_REVIEW.md) aceito apenas para E3 simulado; G3/G4/G6/E7a continuam exigências futuras, não há autorização de uso externo.

## E3 — Próximas evidências

E4: medidas de latência de cancelamento (p50/p95/p99), limites físicos/
lógicos, cargas vizinhas e teste fake não cooperativo. E5a: recibos e
controle de efeitos em simulação, sem porta externa. E3: comparar A
(workers síncronos limitados), B (bridge) e C (yield) sob protocolo
pré-registrado; só escolher executor por resultado e gates. Não
adotar Tokio/Axum ou outra dependência como decisão definitiva aqui.

## Revisão final — F6c.6 (30/12/2026)

[Comparação E3](../../backend/F6C_4_E3_RESULTS.md): 60 processos,
12.000 sucessos, 240 cancelamentos. B misto -0,42% Linux/-1,17%
Windows; C +3,86%/+5,39%, aquém do limiar ≥25% pré-aprovado e com
p99 misto pior. **A permanece baseline do recorte de servidor
local**, 1 worker síncrono, sem promoção de B/C ou I/O longo.
[Fechamento F6c](../../backend/F6C_6_GATE_REVIEW.md) vincula seleção,
cancelamento, budget, resultados, saturação e lifecycle ao aceite
G3 restrito a Perfil A puro e loopback, condicionado ao preflight,
CI+distribuição e merge. G3 ampliado permanece bloqueado para I/O
real, agregação, quotas físicas, scheduler/pool, runtime teardown
e produção. Reavaliar E3/E4 após carga representativa, sem relaxar
invariantes. Sem nova sintaxe, dependências ou autoridade.
