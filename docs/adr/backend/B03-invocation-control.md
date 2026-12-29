# B03 — Controle e execução limitada

**Status: F6c.3a / E4 integrada no PR #27; F6c.3b em validação.** 29/12/2026.
Não homologa API pública, scheduler, I/O, quotas globais nem isolamento.
Base: `8a95c556`. [Relatório de controle](../../backend/F6C_3A_INVOCATION_CONTROL.md).
[Ledger lógico e relatório de uso](../../backend/F6C_3B_BUDGET_LEDGER.md).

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

## Próximas evidências

E4: medidas de latência de cancelamento (p50/p95/p99), limites físicos/
lógicos, cargas vizinhas e teste fake não cooperativo. E5a: recibos e
controle de efeitos em simulação, sem porta externa. E3: comparar A
(workers síncronos limitados), B (bridge) e C (yield) sob protocolo
pré-registrado; só escolher executor por resultado e gates. Não
adotar Tokio/Axum ou outra dependência como decisão definitiva aqui.
