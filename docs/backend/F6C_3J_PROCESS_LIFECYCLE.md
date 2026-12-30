# F6c.3j / E4.4a — Ciclo de vida de processo filho (PoC)

**30/12/2026. Base:** `891c1f4ed22e1cd46678013813adae22b72f13e3`.
F6c.3i / E4.3b integrada no [PR #35](https://github.com/GabrielJalmeida/Absoluta/pull/35);
[CI](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52667607101) e
[distribuição](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52667607124)
verdes Windows/Linux, macOS opcional pulado. Pós-merge E4.3a
[CI](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52666901929) e
[distribuição](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52666901934) verdes.

## Fechamento E4.3b

[Resultados conferidos e hashes](evidence/E4_3B_RESULTS.json):
40/40 processos, 4.120 registros, 2.817 amostras RSS/HWM, 19.840
medidas de latência pós-warmup, 1.240 cancelamentos e 1.240 deadlines
tipados; 728 cancelamentos e 927 deadlines coincidentes estritamente
com a chamada. Demais amostras preservadas como pré-chamada/fronteira.
ZIPs, CRC, metadados, hashes de fontes e recomputação independente
dos agregados conferidos. Artefatos brutos retidos temporariamente no CI.

| Série (p50/p95 ns) | Linux | Windows |
|---|---:|---:|
| decode_int | 161 / 235 | 200 / 300 |
| encode_int | 105 / 111 | 200 / 200 |
| decode_escaped | 96.775 / 108.450 | 152.700 / 202.800 |
| encode_escaped | 1.275.092 / 1.305.200 | 1.570.700 / 1.629.800 |

A codificação com escapes é uma candidata a investigação. Nenhuma
seleção de executor, ranking de sistemas, SLO, p99 (amostra
insuficiente), quota física ou G3a homologada por esses números.

## Hipótese e recorte

O cancelamento cooperativo no mesmo processo não interrompe uma
operação que nunca retorna ao checkpoint. Antes de comparar
modelos de concorrência, experimentar o limite de vida de um
**filho direto confiável** separado do supervisor. Não é sandbox
para código hostil, runtime de produção, scheduler, loader, ABI,
API HTTP, implantação, nem decisão sobre Python no backend final.

- Um exemplo Rust `backend_process_worker` usa a função fixa
  `fn multiply(int a, int b) -> int: a * b` (corpo em linha
  indentada na fixture), verificada e allowlistada pelo PureBundle.
  Apenas dados JSON pela stdin, sem escolha de código, path, modo,
  símbolo, host, grants ou comando pela entrada. Top level da
  fixture não executado. A saída de sucesso é JSON escalar,
  nenhum diagnóstico do evaluator/payload em falhas.
- Quatro modos locais selecionados exclusivamente pelo operador:
  invoke (fixture real), hang (marca sintética, não lê stdin,
  dorme no máximo 30 s), fail (bytes parciais + exit não zero),
  overrun (exatamente 256 KiB + 1 byte de saída deliberada;
  espera finita se não houver erro no pipe). Não são comandos CLI
  de produto e não ficam expostos ao usuário da futura API.
- Supervisor experimental em Python stdlib, sob scripts/ci: cria
  um filho por ensaio, pipes stdin/stdout, stderr descartado,
  shell=False e close_fds=True. Comando fixo vem apenas do operador.
  Entrada materializada máx. 64 KiB verificada antes de spawn;
  worker também lê apenas teto + sentinela.
- Reader separado lê no máximo teto de resposta + um byte
  sentinela, 256 KiB ou menor limite do operador. Writer separado
  lida com escrita parcial e pipe bloqueado. Buffer retido mais
  chunk/cópia transitória e memória do SO não equivalem a quota
  física. Stderr não é capturado em memória.
- Deadline monotônico do supervisor recebido antes de spawn;
  cancel por Event monotônico usado só no ensaio. Não estende
  o deadline e não serializa Instant entre processos. Guard
  interno Rust de 30 s independente do prazo externo.
- Após falha, overflow, cancel/deadline: kill do filho direto
  se ativo, wait com janela de limpeza separada (3 s no ensaio),
  join de threads de I/O; não close de pipe em thread bloqueada.
  Retorna estado tipado sem resposta parcial, sem mensagem do
  SO ou erro com caminho. Sucesso exige exit zero, EOF, input
  escrito, threads encerradas, sem overflow/erro/prazo observado
  na última checagem. Falha de cleanup é explícita, nunca ok.
  Não garante tempo de parede de spawn/kill, nem atomicidade
  entre última checagem e entrega. Poll nominal 2 ms, sem SLO.
- O protocolo pressupõe **filho sem descendentes** e sem
  transferência de handles. Não mata árvores de processos.
  A futura política deve tratar falha de cleanup como bloqueio
  de admissão; o harness falha o job. Sem cgroup, Job Object,
  limite CPU/RSS, UID/rede/filesystem, namespaces, ou isolamento
  de autoridade host. Processo separado não implica sandbox.

## Testes

15 testes Python locais com subprocessos reais independentes:
entrada no teto/acima, resposta no teto/acima/zero, teto não
elevável, pré-cancel/expiração antes de spawn, saída parcial em
falha, deadline com stdin bloqueada, cancel após marcador de
atividade, vizinho independente e recuperação, falha de spawn
redigida, falha injetada na segunda thread de I/O com reap,
opções inválidas e ausência de dados da entrada em falha.

CI Windows/Linux adiciona **oito cenários com o worker Rust**:
sucesso (6×7=42), argumento inválido, falha parcial, overflow,
deadline com input de 64 KiB bloqueado, vizinho (3×5=15)
após marcador do worker bloqueado, cancel/reap desse worker,
recuperação (4×4=16). Registrar status, contagem de bytes
observados, spawn/reap/exit e tempo de ciclo completo sem payload.
Não chamar essa duração de latência do evaluator ou de preempção.
Relatório JSON com SHA do commit/binário/supervisor e host;
artefato retido inclusive em falha após início do protocolo.

```sh
python3 -B -m unittest discover -s scripts/ci -p test_backend_process_probe.py -v
cargo build -p absoluta-core --example backend_process_worker --release --locked --offline
python3 -B scripts/ci/backend_process_probe.py --output /tmp/backend-process-probe/report.json
```

Python local: 15/15 aprovados. Rust/Cargo ausentes no executor local;
CI valida compile/lint e ensaios reais em Windows/Linux, além dos
gates integrais de distribuição. Nenhuma nova dependência, sintaxe,
autoridade, modo CLI, mudança em core ou release.

## Próximos gates

E4.4b: avaliar contenção de recursos do SO, com provas de quotas
e limites de autoridade; não tratar este ensaio como sandbox.
Depois, protocolo E3 dos modelos de concorrência, mantendo G3a
aberto até evidência exigida. Não escolher runtime, executor ou
plataforma de produção sem o processo de decisão já acordado.
