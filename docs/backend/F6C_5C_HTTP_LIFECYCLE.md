# F6c.5c / E7a — Admissão HTTP observável e prova de ciclo de vida

30/12/2026. Base: PR #45 integrado em `5d4948961cfe962488660b89637a6ea6d2e55ea7`.
CI pré-merge 52769608736 (15/15), distribuição 52769608641 (3/3),
preview 52769608648 (4/4) e E3 52769608652 (2/2) verdes.
Smoke do processo 52769745917: health 200, multiply 200/42, exit 0.

## Incidente pós-merge (não ocultado)

[CI 52771522930](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52771522930)
falhou nas validações Linux e Windows; distribuição pós-merge
52771522944 passou. Auditoria e os outros 13 jobs obrigatórios da CI
passaram. Os logs dos jobs 163337225104 (Linux) e 163337225058
(Windows) mostram **o mesmo panic do helper hold_body**: "held
request never obtained its single admission permit". Em Linux,
falhou shutdown_reclaims_worker_and_incomplete_connections; em
Windows, admitted_body_is_bounded_health_is_responsive_and_worker_recovers.
Cada suite local_http teve 4/5 testes aprovados; os 2 unitários de
sockets e 7 de gateway passaram em ambas. A etapa de release não
foi executada nesse job porque debug falhou. Não atribuir falha
ao runtime sem evidência: os probes de POST competiam com a
conexão que pretendiam observar, sem sincronização causal, e o
limite arbitrário de 30 tentativas podia falhar.

## Reparação e novos invariantes

- Cliente de teste usa HTTP/1.1 `Expect: 100-continue`: envia apenas
  os headers, consome uma resposta interina limitada a 256 bytes
  e só então envia parte do body. Hyper envia 100 quando o body é
  polled, e o handler só faz isso após obter a reserva. A segunda
  chamada com Expect deve receber 503 final sem enviar body e
  sem resposta 100. Eliminar retries de POST que concorriam
  por admissão. Não alterar timeout, capacidade, runtime, código
  de produção ou semântica .abs para acomodar o teste.
- Teste real de **8 ciclos de desconexão e recuperação**: após
  confirmação de admissão, desconectar com body incompleto e
  observar recuperação limitada; 503 temporário permitido até
  cleanup, resposta correta obrigatória depois. Não prometer
  detecção imediata de desconexão ou hard deadline físico.
- Cinco testes unitários novos no crate HTTP: cancelamento do
  consumidor não devolve antecipadamente a reserva do job;
  shutdown recusa late enqueue com retorno do permit;
  worker ausente recusa readiness e job; fixture inteira de
  mapeamento redigido de status/erro/Content-Type/Allow;
  worker real recusa jobs cancelados/expirados, recupera o
  resultado 42, devolve a reserva e é recolhido.
- Mapeamento redigido registrado por teste para cada variante de
  DispatchError. É uma caracterização interna, não estabilização
  de API/wire, não RFC 9457 ou OpenAPI público.

## Plano de evidência

Branch independente de preflight com workflow temporário (não
integrado à main): cargo fmt + Clippy, suite full local-http
em debug, cinco repetições independentes da suite HTTP real
em debug, suite full em release por Windows/Linux. Sem
mudança do Cargo.lock ou de dependências. Merge condicionado à
matriz principal e distribuição verdes no head exato. Nunca
reexecutar apenas a falha até ficar verde: validar o candidato
corrigido e preservar o incidente.

A fatia permanece experimental, dados fictícios, loopback,
sem alteração de sintaxe, host/effects reais, deployments,
autenticação, manifesto estável, DB ou release. Não conclui
G3/E7a integral: ainda revisar protocolo de erros/manifesto externo
e contenção na fronteira de rede (incluindo framing do transporte,
limites físicos e shutdown de runtime abortado, sem prometer sandbox).
