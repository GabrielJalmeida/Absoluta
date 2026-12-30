# F6c.4b / E3-A — Executor síncrono limitado (protótipo)

O autor aprovou em 30/12/2026 a calibração apresentada no checkpoint
F6c.4a: dois workers, quatro clientes sintéticos, espera fake 5/50 ms
e promoção de modelo mais complexo somente mediante ganho repetível
de pelo menos 25% no cenário misto, preservando a execução pura e
invariantes de segurança. O protocolo detalhado em
[F6C_4A_EXECUTION_CONTRACT.md](F6C_4A_EXECUTION_CONTRACT.md)
continua sendo referência; congelar trace, amostragem e análise antes
da primeira medição. Não existe SLO de produção nem escolha definitiva.

## Implementação

Módulo Rust de integração `tests/support/e3_sync.rs`, usando o mesmo
contrato funcional, duas raízes verificadas, budget de passos 7+9
(cobrança real do segundo argumento e slot), estado possuído e
recibos simulados. Ticket sequência u64 para permitir ensaios grandes.
Não adiciona API pública, sintaxe, dependência, rede ou efeito real.

- Coordenador único com dois workers dedicados `thread::scope`,
  caixas postais de capacidade 1 e canal de conclusão de capacidade 2.
  Cada worker recebe uma requisição possuída e devolve esse mesmo
  objeto após compute/espera/compute; o coordenador publica uma só vez
  após o retorno e checkpoint final. Nenhum worker é destacado.
- Quatro principais fixos do operador; 4 reservas ativas (incluindo
  ready e espera simulada) e 4 pendentes, até 1 ativa e 1 pendente
  por principal. Fila FIFO entre elegíveis; principal inelegível não
  bloqueia outro. Refusa identidade desconhecida, sequência não
  crescente, saturação e controle já observado. Sem retry automático.
- Dois permits físicos de compute do ensaio; cada espera fake de A
  mantém o worker ocupado. Máximo implícito 2 esperas fake simultâneas.
  O payload real deste fixture é um inteiro de 8 bytes; contabilização
  conservadora limitada pela quantidade reservada (8 x 8 = 64 bytes
  de payload no máximo, abaixo de 512 KiB); não é limite de memória
  real, heap, tamanho de Rust Job ou transporte. Nenhum body livre.
- Deadline de 2 s definido antes de submit nos ensaios 5/50 ms.
  Testes gateados de interleaving usam watchdog de 15 s independente
  para tolerar agendamento de CI, sem reivindicar SLO. Poll de controle
  no fake e na fila, liberação sem worker após cancelamento/expiração,
  conservação do recibo desconhecido após cancelamento em espera.
  Resultados e refusas separados; nenhum efeito externo.
- Contadores verificados após cada admissão/poll. O retorno do Job pelo
  worker é a fronteira de cleanup interno; a reserva é liberada só após
  receber esse retorno. Escopo de threads faz join; Drop sinaliza
  cancelamento se o chamador abandona o teste. Panics e falhas de canal
  reprovam o ensaio; nenhum isolamento de processo, tratamento de
  falha de worker de produção, quota física ou supervisão de I/O real.

## Gate

Três novos testes com threads reais e fake exclusivamente local:
1. Dois workers gateados, saturação global e por cliente, rejeições
   sem dispatch e progresso de vizinhos quando uma vaga fica livre;
   8 respostas corretas, nenhuma duplicada, todas as reservas zeradas.
2. Cancelamento antes de dispatch em ready, expiração em pending,
   cancelamento de worker em espera com recibo incerto, recuperação e
   recusa pré-admissão. Verificar worker/receipt/steps nos resultados.
3. Esperas fixas 5/50 ms e caminho puro com respostas e orçamento
   idênticos ao contrato. Não medir desempenho nesta fatia.

CI integral Windows/Linux e distribuição verdes, incluindo as
oito provas anteriores. Rust/Cargo indisponível na sessão de escrita,
portanto nenhuma compilação ou teste local alegado. A não foi promovido
como executor de produção; próximos: modelos B e C com invariantes
equivalentes e, então, comparação controlada. Não ampliar a autoridade
dos roots nem reutilizar este harness como servidor público.
