# F6c.3e / E4.1 — Protocolo de contenção in-process

**29/12/2026. Base:** `1d0fa09387f1e51c47962c7cf972f0e7e16cf0f4`.
F6c.3d integrada no [PR #30](https://github.com/GabrielJalmeida/Absoluta/pull/30),
[CI](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52638724283)
e [distribuição](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52638724385)
verdes Windows/Linux. Dez novos testes; pós-merge #29 verde.
Dados sintéticos, sem rede, DB, grants ou efeitos reais.

## Protocolo pré-registrado v1

Hipótese funcional: uma invocação longa com limites próprios pode
observar cancel/deadline sem contaminar resultado ou ledger de um vizinho
benigno. Hipótese falsificável: nenhuma falha de classificação, resultado
errado, bypass de quota ou retorno antes de release no fake não cooperativo.
Não impor limite de latência sem baseline, não inferir isolamento hard.

- Compilar uma vez em release, default flags, lockfile fixo. Cinco
  execuções independentes do binário em cada OS. Em cada processo:
  3 warmups e 31 amostras medidas por cenário. Cada par idle/neighbor
  alterna ordem; sem comparar runtimes diferentes.
- `heavy`: três loops de 100 inteiros (1..100) sobre código checked,
  resultado matemático esperado 50.500.001 para argumento 1; 20M steps e
  2M itens cumulativos apenas para ensaio. Cada workload possui budget
  independente; deadline de contingência 5 s, watchdog do processo 30 s.
- Cancelamento idle: sincronizar início via canal, esperar 2 ms nominais,
  sinalizar token e medir até o retorno observado no worker; classificar
  ativo (uso com steps positivos), antes de trabalho, completo ou falha.
  Excluir resultados não ativos do percentil de lag, preservar todos
  os denominadores e sinais reais. Tempo anterior ao signal não é lag.
- Cancelamento/neighbor: mesmo workload, mas executar batch de 64
  invocações benignas (double) no controlador antes de cancelar. Medir
  cada latência in-process; comparar com batch isolado. Considerar
  comparação somente quando todo o batch esteve no intervalo observado
  da heavy; conservar amostras excluídas e contagens. Overlap não prova
  saturação simultânea de CPU; o cancelamento ocorre após o batch.
- Deadline: Instant absoluto de 2 ms, medir excesso observado até retorno
  apenas em DeadlineExceeded ativo. Não prometer timer de precisão.
- Probes determinísticos de steps e itens de lista com quota insuficiente:
  erro RuntimeLimit, cobrança negada, charge <= limit, vizinho válido após
  falha. Fake não cooperativo espera release por canal, não observa
  cancel durante espera; sinal por si só não libera worker, após release
  observa cancel. Não é adapter real, teste de I/O ou mecanismo de kill.
- Coletor Python stdlib: cinco processos, 30 s por processo; salvar raw
  JSONL, stderr, status, séries de RSS a intervalo nominal 5 ms (Linux
  /proc VmRSS/VmHWM, Windows working set/peak via GetProcessMemoryInfo),
  metadados SHA/lock/binário/fixture, Rust/Cargo/OS/CPU e timestamps.
  RSS é do processo todo, amostrado, não memória de uma invocação;
  ausência de leitura fica explícita, pico pode ser subestimado. 
- Nearest-rank p50/p95 apenas descritivos; p99 omitido se menos de
  10.000 observações na série. Reportar cada rodada e agregado com
  denominadores (inclusive falhas), mediana dos p50 por rodada válida.
  Sem SLO de latência ou alegação de capacidade HTTP. Os números medidos
  são do runner hospedado, não previsão para Vercel/produção.

## Implementação e execução

- `crates/absoluta-core/examples/backend_control_profile.rs` usa o
  PureBundle/InvocationControl/ledger existentes, sem alterar runtime,
  contrato, sintaxe ou dependências.
- `scripts/ci/backend_control_profile.py` executa/retém evidências;
  `test_backend_control_profile.py` valida filtros/quantis e ausência
  de métricas em conjuntos vazios (3 testes Python).
- Job matricial separado E4.1 no workflow existente, Windows/Linux,
  artefatos por OS com 14 dias de retenção. Mantém CI anterior e
  distribuição. Probes funcionais/código de saída/completude são gate;
  números de latência/RSS não são gate. Se não houver amostra ativa
  ou batch elegível, registrar evidência insuficiente, não inventar.

```sh
cargo build -p absoluta-core --example backend_control_profile --release --locked --offline
python -B -m unittest discover -s scripts/ci -p test_backend_control_profile.py -v
python -B scripts/ci/backend_control_profile.py --output tooling/backend-bench/results/e4_1
```

Checklist pendente até resultados: confirmar cinco processos por OS,
resultados funcionais, amostras ativas, sobreposição, logs e RSS
observado. Rodar em host fixo para comparações A/B/C; o E4.1 não
completa G3a sozinho. Faltam cargas de texto/depth/codec longas,
budget físico/process containment, fila/overload e E3 workers comparados.
Não escolher scheduler/HTTP sem gates. Sem novos defaults de produção.
