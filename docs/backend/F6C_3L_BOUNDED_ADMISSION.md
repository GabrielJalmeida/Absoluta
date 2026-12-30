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
