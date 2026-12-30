# F6c.4c / E3 — Executores A/B/C e comparação pareada

30/12/2026. Base integrada: PR #40 (CI 52754649831, distribuição
52754649844) e PR #41 (CI 52755567226, distribuição 52755567158),
main 9f68f8de10572fdc754210f0ff19e84a820557a3. CI de ambos 15/15
obrigatórios e distribuição 3/3. G3a estrito para simulação.

## Modelos

Mesmo coordenador, raízes checked do fixture, entradas Int, ledger
7+9 passos, deadline contado antes de submit, receipts fake e
publicação única depois de retorno ao coordenador e checkpoint final.
4 reservas ativas + 4 pendentes, 4 principais fixos, 1/1 por
principal, 2 compute workers, 2 slots fake I/O. 8 bytes de entrada
por job, não é memória física. Os trabalhadores são threads reais,
escopados e unidos pelo scope. Não é server, auth, sandbox ou
scheduler de produção. Nenhum efeito real, dependência ou nova sintaxe.

- **A:** worker síncrono processa prefixo, espera fake e sufixo.
- **B:** o worker entrega o Job possuído a uma ponte de I/O de
  capacidade fixa (2 threads, mailbox 1 por slot, resposta 1 por
  worker) e bloqueia enquanto aguarda a devolução; mesmo evaluator.
- **C:** após prefixo, worker entrega Job possuído ao coordenador.
  Se ambos os slots de I/O ocupados, fica Prepared sem recibo nem
  dispatch, com reserva de invocação. Quando elegível e controle
  válido, único dispatch fake; bridge devolve Job Resumable ou
  Terminal, e compute worker disponível executa o sufixo sem refazer
  prefixo/recarregar budget. Não é suspensão geral do evaluator.
- Cancelamentos na fila de compute/I/O liberam só a reserva
  correspondente; em espera fake preservam recibo Unknown; depois
  da resposta preservam Known. Controle cooperativo, não preempção.
  Não existe retry automático, escrita/efeito externo nem exactly-once
  distribuído. Panics invalidam ensaio; não são recuperáveis em
  produção por este fixture.

Provas funcionais novas: B ocupa worker e recupera após cancelar;
C permite vizinho puro enquanto ambos os I/Os gateados, recusa
dispatch de terceiro após cancelar, libera reserva e retoma sem
reiniciar steps; lote idêntico misto de 16 respostas por modelo.
Preservar oito testes do contrato e três de A. Sem benchmark se
qualquer invariável falhar.

## Protocolo congelado antes do primeiro benchmark

Usuário aprovou 2 workers, 4 clientes fictícios, 5/50 ms fake e
promoção condicional com >=25% de ganho repetível no misto e sem
piora material no puro/segurança. Ajustes técnicos de amostragem
sem mudança de gramática: cinco trincas de processos independentes
por workload e host, ordem ABC/BCA/CAB/CBA/ACB e ordem dos workloads
alternada; compilação release única no host. Runners Linux e Windows
independentes: jamais parear OSs diferentes.

Cada processo: aquecimento 24 sucessos (6 por cliente), depois
200 sucessos medidos (50 por cliente, sequências 7..56); 1.000 por
modelo/workload/host, 6.000 por OS. Trace por principal fechado
(depth 2, reenvio de *novo* ticket após terminar anterior, não retry).
Puro sempre duas contas checked; misto determinístico 50% puro,
25% espera fake 5 ms e 25% 50 ms, intercalados por principal/seq.
Tempos monotônicos, deadline 2 s; mesma lógica e poll de 1 ms em
todos os modelos, inclusive no coordenador. A chegada efetiva
depende do término no closed-loop; não mede carga aberta ou rede.
Receipts, valor, steps, identidade, ordem, unicidade e contadores
verificados; qualquer recusa, falha, duplicata, timeout ou ausência
de amostra invalida o processo. Quatro cancelamentos gateados
adicionais por processo, medidos depois do lote, não entram no
throughput. 45 s watchdog por processo; CI job 15 min.

Medir latência end-to-end (fila + execução + espera + publicação),
p50/p95/p99 empíricos nearest rank dos 1.000 sucessos, throughput
útil mediano por processo, ocupação de worker (inclusive espera A/B)
e slot I/O como soma de tempos dividida por 2 x wall, RSS/HWM
amostrado por stdlib Python a cada 5 ms (inclui aquecimento/cancel),
lag de cancelamento descritivo (20 amostras por modelo/workload/OS;
sem p99). Timings não equivalem a CPU time. Wall inclui o drain e
verificação do lote, exclui aquecimento, stdout e provas de cancel.
Nenhuma alegação de latência garantida ou consumo de produção.

Comparação: ganho de throughput misto por par (A/modelo - 1 em
tempo de lote), média e IC bootstrap pareado de 10.000 reamostragens
(seed 601), 5 pares implicam incerteza material; não interpretar IC
como garantia. Screen numérico requer média >=25%, IC inferior >0,
e p95 puro agregado <=10% de regressão vs A em cada host. Inspecionar
pares, p99, cancel, RSS e testes; não promover B/C só por screen.
Se não houver ganho consistente/dependente apenas de polling
artificial, manter A ou não selecionar até carga representativa;
respeitar gate de manutenção, diagnóstico, consumo e invariantes.
Não adotar três runtimes de produção. Sem SLO de produção.

## Evidência e gate

Workflow separado E3 comparison (Windows/Linux, filtro de código)
compila o mesmo teste Rust e executa 30 processos/host, armazena
logs brutos e JSON com SHA, host, toolchain, hashes, resultados e
amostras; CI integral e distribuição continuam obrigatórios.
Não alegar validação antes de resultados. Rust/Cargo não disponível
no sandbox local de escrita; parser Python validado localmente.
Revisar artefatos do head e base exatos, registrar resumo e limitações
no repositório. Nenhuma promoção de produção nesta mudança.

### Incidente de amostragem, sem mudança de calibração

Run 52759146517: Linux completou 30/30 processos (ZIP SHA-256
`3636cb0ce8bf42f05fa564d28b08836dcb9cbb209747fc7fcbe212296dd519ac`).
Windows passou 14/14 testes funcionais release e completou o primeiro
processo puro A (200 respostas + 4 cancelamentos) mas o coletor recusou
uma leitura de RSS/HWM ausente ou inválida; ZIP parcial SHA-256
`29c5d78a49fa927e2117e9383aa75bb9746ec1cdd3b9839ef8ea1e6d292d6418`.
Não usar esse run para decisão cross-host. A revisão registra leituras
invalidas (RSS zero ou HWM menor que RSS), faltantes e válidas separadamente,
exige pelo menos uma válida por processo e preserva contagens/amostras
para revisão. Não converter leitura inválida em zero nem eliminar o
gate de memória. Repetir a matriz inteira no head corrigido, sem alterar
carga, limites, número de amostras, modelos, thresholds ou método de análise.
