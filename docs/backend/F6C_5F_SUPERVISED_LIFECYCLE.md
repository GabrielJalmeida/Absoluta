# F6c.5f / E7a — Ciclo de vida supervisionado e contenção de conexão

30/12/2026. Base: PR #48 integrado em
`1cf48d0cd1e9c3e91adce7c6d009795ad2be1513`.
CI pré-merge 52791977050 (15/15), distribuição 52791976979 (3/3);
preflight 52791467664 (196 execuções de testes, incluindo repetições).
Pós-merge [CI 52793393671](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52793393671)
15/15 e [distribuição 52793393504](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52793393504)
3/3 obrigatórios verdes. Preview macOS opcional pulado.

## Situações corrigidas e invariantes

- A tarefa pública serve_fixture é dona de um sinal oneshot privado e
  aguarda uma tarefa supervisora. Se a future do caller for perdida ou
  abortada, Drop do sender sinaliza abandono. Com o runtime Tokio ainda
  ativo, a supervisora independente fecha admissão, drena transporte e
  recolhe o worker pela mesma via de shutdown normal. O abort da tarefa
  pública **não** é prova de conclusão do cleanup; para observar o resultado
  e eventuais falhas é necessário sinalizar shutdown e aguardar a future.
  Encerramento abrupto do processo, runtime inteiro derrubado, panic da
  supervisora ou trabalho não cooperativo não são homologados.
- Antes de publicar readiness, a espera do boot dá prioridade a sinais
  de stop já observados. Se ocorrer stop antes do boot, solta listener e
  channel, recolhe o worker e não anuncia endereço. Se o consumidor de
  ready já estiver ausente, solta listener/fecha admissão/recolhe worker
  e retorna erro fixo. Não alegar ausência de corrida física entre o
  envio de ready e a chegada de um stop simultâneo.
- Gate de admissão possui exclusivamente o sender em Mutex<Option<_>>.
  Fechar o mesmo gate remove o sender; clones de AppState vivos no router,
  body collectors ou conexões não mantêm o canal aberto. Readiness e
  late enqueue falham fechados sob o mesmo lock. Fechamento idempotente;
  jobs já admitidos permanecem com suas reservas/deadlines, o worker
  consome o canal e encerra. Corpo parcialmente recebido continua
  limitado pelo deadline original e não pode entrar no worker após a
  linearização do fechamento. Não interromper à força trabalho em execução
  nem liberar permit antes de sua propriedade efetivamente terminar.
- O deadline absoluto de IO também se aplica a poll_shutdown, além
  de read/write/flush; não renova por atividade. O socket continua
  ocupando permit até Drop; contar 8 sockets aceitos (inclui reserva
  para accept), não backlog/limite físico de kernel ou heap. Nenhuma
  mudança de 64KiB, 2s request, 5s connection, 8 sockets, 1 invocação,
  roteamento, JSON, wire, dependências ou feature flags.

## Evidência planejada e validação

Cinco testes unitários novos: todos os oito slots + nono pendente,
expiração nos quatro caminhos de IO, fechamento de canal com clones
retidos e job já admitido, perda do owner durante boot sem ready e
shutdown supervisionado com socket/body admitido por Expect:100-continue
e observação do join. Dois TCP reais novos: abort do caller mantendo
sender de shutdown vivo, fechamento de conexões/porta e nova instância
saudável, e Drop do sender normal com await. Teste anterior de late
enqueue agora espera Disconnected ao invés de Empty, pois o gate também
fecha o canal. Não relaxar testes de erros de transporte, JSON ou
admissão existentes.

Gate: preflight separado com rustfmt, Clippy, debug/release e três
repetições TCP adicionais em Windows/Linux; aplicar o diff exato de
formatação, CI e distribuição obrigatórias verdes do head antes de merge.
A atividade continua experimental, somente IPv4 loopback, dados
fictícios/fixture pure, sem efeitos reais, mudança de sintaxe, authority,
rede externa, OpenAPI, DB, manifesto público, deployment ou release.
G3/E7a/G4/G6 ainda abertos; revisão final de gate F6c após validação
e inventário de requisitos remanescentes, sem transferir garantias do
harness de subprocessos ao servidor HTTP.

## Pré-verificação

[Preflight 52823980316](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52823980316)
em branch independente, com workflow temporário excluído deste PR.
Linux: 118 execuções verdes (41 testes distintos em cada modo, 36
repetições TCP adicionais); Windows: Clippy, debug e repetições TCP
verdes, release em andamento no momento da preparação. Aguardar sucesso
dos dois jobs e CI integral. O diff rustfmt do job Linux 163516563471
foi aplicado com verificação de contexto/contagem e hashes SHA-256 LF:
http.rs `7722e891b1ab83b2cfc1c2b16a33d4c4a29d0fc93f605d5391b73776f46af387`;
local_http.rs `cd235bd8a5cffe5f147eb3d3815fbaea72a4a34900c4022e9f9bd93a767d0645`.
Não integrar o workflow temporário de ensaio. Conferir Windows e
head final antes de merge.
