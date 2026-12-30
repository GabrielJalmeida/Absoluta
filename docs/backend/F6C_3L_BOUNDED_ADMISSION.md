# F6c.3l / E4.4c — Admissão concorrente limitada (PoC)

Data: 30/12/2026. Base: E4.4b integrada no PR #37.
[Evidência verificada de E4.4b](evidence/E4_4B_RESULTS.json).

## Pergunta experimental

É possível limitar as invocações concorrentes e a fila antes de criar
filhos, preservar o deadline original e não reutilizar uma reserva cujo
processo/IO/controle do SO não foi comprovadamente limpo? Este ensaio
compõe os supervisores E4.4a/b, sem escolher o executor definitivo.

## Contrato experimental pré-registrado

- Dois slots ativos e dois tickets pendentes FIFO; 128 KiB de bytes de
  requests retidos somados (ativos + pendentes), com 64 KiB por request.
  Valores de ensaio, não defaults da linguagem, SLO ou política pública.
- A decisão é atômica sob condição/lock; novo pedido não fura a fila.
  Capacidade esgotada: recusa imediata, sem spawn, sem retry ou fallback.
- Deadline monotônico absoluto criado pelo operador antes de entrar na
  fila e entregue sem reset ao supervisor; cancelamento/expiração na fila
  removem ticket e bytes sem iniciar filho. Acordar por condição/poll
  10 ms é recorte experimental, não garantia temporal.
- Reserva ativa permanece até o runner voltar após kill/wait/join,
  readback e fechamento da quota. Falha de limpeza, resultado com filho
  não recolhido ou exceção de estado incerto: reserva retida, pool
  envenenado, fila drenada por recusa, novas admissões bloqueadas.
  Falha conhecida sem spawn libera slot. Sem recuperação automática.
- Cada filho gateado recebe as quotas de E4.4b (Linux VA/CPU, Windows
  commit/user CPU); no máximo duas reservas simultâneas. O produto
  2 × 96 MiB é contabilização de tetos individuais pós-gate, **não**
  quota física agregada do host e não equivale a RSS.

## Evidência exigida

1. Oito testes locais/CI: FIFO, saturação, bytes ativos+pendentes,
   pré-recusas, cancelamento/expiração em fila, recuperação conhecida,
   resultado não recolhido, exceção e falha de limpeza (pool bloqueado).
2. Windows/Linux: dois filhos Rust gateados e marcadores reais provam
   ocupação; saturar fila, recusar sem spawn, cancelar/expirar pendentes,
   liberar uma reserva e concluir a invocação Absoluta (6 × 7 = 42)
   enquanto o outro filho ainda ocupa sua reserva; cancelar e recolher
   ambos, executar nova recuperação (4 × 4 = 16).
3. Artefato JSON com hash do worker, supervisor/coletor/quota e SHA,
   status redigidos, readback individual, picos de reservas, bytes e
   threads reunidas; exigir 7 cenários, 4 filhos recolhidos por host,
   pico de 2 ativos, 2 pendentes, 16 bytes retidos; estado final zero.
   Revisar ZIPs e CI/distribuição do head exato antes de merge.

## Fora do escopo

Não é servidor ou agendador de produção. Threads dos chamadores são
externas e fixas no fixture: não demonstra limite de conexões/threads
de transporte, alocação antes da entrada, fairness por tenant, limites
globais de CPU/RSS, isolamento de árvore e startup, ou sandbox de
autoridades (rede, filesystem, privilégios). Python é apenas harness
reutilizado; nenhum contrato externo, nova dependência ou sintaxe.
Sem efeitos reais, DB, HTTP ou release. G3a permanece aberto; E3
comparará A/B/C apenas após evidência de controle suficiente, conforme B03.

## Incidente de CPU do Windows e revisão E4.4b-v2 (30/12/2026)

O CI 52678700531 falhou no fixture CPU Python no Windows, sem diagnóstico
contábil. Após trocar o alvo de wall-clock por tempo de CPU de processo
com guard finito e separar as etapas de CI (sem ignorar falhas), o CI
52679736779 produziu evidência independente: [incidente verificado](evidence/E4_4B_CPU_REGRESSION.json).
E4.4c passou 7/7 cenários e 4/4 filhos recolhidos por host nesse head,
mas E4.4b Windows falhou: o worker Rust saiu normalmente com 4,96875 s de
CPU user apesar do readback de 1 s, sem término por limite. O motivo do
comportamento do mecanismo nativo não foi determinado; não homologar o
limite somente por readback ou pela rodada verde anterior.

A revisão E4.4b-v2 mantém os controles nativos sem afrouxá-los. No
Windows, todas as invocações CPU-limited consultam a contabilidade do
Job Object próprio durante o loop do supervisor. Ao observar ≥1 s
user-time enquanto o filho está ativo, solicitam TerminateJobObject
com código de saída reservado 97 e confirmam a saída. Falha de consulta,
status inválido, corrida sem prova ou término não confirmado não é
aceite; bytes de sucesso acima do limite são descartados no fechamento.
A prova CPU só aceita término nativo com contagem de limite ou término
pelo monitor com amostra e código confirmado, filho recolhido, zero
saída e CPU contabilizada entre 1 e 2 s. O teto de 2 s é critério de
aceite experimental, **não garantia física**. Poll nominal 2 ms não
limita o atraso de escalonamento nem o overshoot; medir no CI. Linux
continua exigindo SIGXCPU, sem fallback. Quotas de admissão usam a mesma
camada. Monitor de teste falhando resulta em cleanup/rejeição, nunca
sucesso. O relatório v2 diferencia as duas atribuições; artefatos v1
históricos não são substituídos.

36 testes Python locais aprovados no Linux (incluindo fakes de API
Windows e negativos de overshoot), Windows real e novo CI pendentes.
Sem mudança de gramática, core, dependências ou escolha de executor.
A integração continua bloqueada até CI/distribuição e revisão dos quatro
artefatos; G3a continua aberto.

Referência: [Microsoft — Job Object basic limit information](https://learn.microsoft.com/windows/win32/api/winnt/ns-winnt-jobobject_basic_limit_information) e [TerminateJobObject](https://learn.microsoft.com/windows/win32/api/jobapi2/nf-jobapi2-terminatejobobject).

## Aceite experimental (30/12/2026)

PR #38 integrado em `09b562228bbf65b2073c07c3bea7c72289e1842f`. CI 52716408163 e distribuição
52716408155 verdes. [Resultados revisados](evidence/E4_4BC_RESULTS.json):
26/26 cenários, 20/20 filhos recolhidos, seis recusas sem spawn,
quatro ZIPs/hash/CRC/SHA e readbacks conferidos. Linux SIGXCPU;
Windows monitor confirmou saída 97 e 1,000 s de CPU user; contagem
nativa de término por limite zero, não prova enforcement nativo.
Pool final zero em ambos. G3a/E3 pendentes, sem garantia física global.
