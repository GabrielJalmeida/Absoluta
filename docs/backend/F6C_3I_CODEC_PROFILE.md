# F6c.3i / E4.3b — Perfil experimental do codec escalar

**29/12/2026. Base:** `976aa1a36204d99e1d56c1e8b64e7e3dee35bb7e`.
F6c.3h / E4.3a integrada no [PR #34](https://github.com/GabrielJalmeida/Absoluta/pull/34):
[CI](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52663945854) e
[distribuição](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52663945843)
verdes em Windows/Linux, macOS opcional pulado; 13 testes do codec incluídos
na validação integral. Pós-merge F6c.3g/E4.2b
[CI](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52662674461)
e [distribuição](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52662674483)
verdes.

## Pergunta

Quanto custa a fronteira de bytes da PoC E4.3a sozinha e como ela
observa cancelamento/deadline sob chamadas repetidas? Não confundir
codec com evaluator, servidor, rede, concorrência de requests,
persistência, ou limite físico de heap.

## Protocolo E4.3b-v1 (pré-registrado)

Quatro fixtures fixas. O contrato escalar é obtido de uma função
`.abs` verificada localmente, criada fora da medição, mas NÃO executada.
As operações são independentes (não medir encode como consequência
de decode). Bytes de Int abaixo são largura lógica de i64, não layout
de objeto nem alocação medida.

| Workload | Entrada | Saída |
|---|---:|---:|
| decode_int | 4 B JSON [42] | Int 42 (8 B lógicos) |
| encode_int | Int 42 (8 B lógicos) | 2 B JSON 42 |
| decode_escaped | 65.536 B JSON (10.922 escapes NUL) | 10.922 B UTF-8 |
| encode_escaped | 43.690 B UTF-8 NUL | 262.142 B JSON com escapes |

Nenhum payload vindo de fora do programa. A fixture de encode aproxima
o teto de 256 KiB sem ultrapassá-lo; a de decode atinge exatamente o
teto de 64 KiB. Cada sucesso deve ser idêntico ao valor/bytes esperados.

- Rust release padrão e lockfile, execução offline após fetch;
  cinco processos independentes por workload/SO (Linux e Windows).
- Cada processo: três warmups + 31 amostras, três grupos por amostra:
  lote de 16 chamadas bem-sucedidas, cancelamento de chamadas consecutivas
  com o mesmo token, deadline absoluto compartilhado de 2 ms.
- 40 processos esperados no total, 4.120 linhas de protocolo/amostra,
  2.480 tempos por workload/OS (sem warmups), 155 tentativas de cada
  interrupção por workload/OS. Não combinar séries de hosts diferentes.
- Janela temporal exclui criação do contrato, materialização da fixture,
  validação do resultado após a chamada e destruição da saída bem-sucedida.
  Inclui lógica e alocações internas do codec, inclusive destruição interna
  na rota de erro. Não subtrair overhead da leitura de relógio.
- Cancel em thread independente após sleep nominal de 2 ms, registrando
  instantes imediatamente antes e depois de publicar o token. Deadline:
  instante monotônico absoluto igual nos campos before/after.
  Até 2.000.000 chamadas por tentativa e guard de 5 s; watchdog de processo
  30 s por subprocesso. Falha/protocolo inválido retém evidência e reprova
  o job; não há gate de meta de latência.
- Medir o intervalo da chamada que **observou** o erro tipado esperado.
  O coletor classifica estritamente como `during_call` se o bracket
  completo do sinal estiver dentro da chamada, `before_call` se já
  publicado antes dela e `boundary_or_clock_tie` caso contrário.
  Não converter ausência de overlap em sucesso de cancelamento ativo,
  nem esconder casos de fronteira. Lag ativo: intervalo inferior
  max(0, fim - depois), superior fim - antes; no deadline coincidem.
  Operações anteriores podem ter terminado normalmente; contar
  sucessos prévios, não chamar isso de preempção.
- Raw JSONL + stderr + RSS/HWM por processo a cada 5 ms; processo
  inclui fixture, checker e runtime Rust, não heap por chamada nem
  medição exata de pico. RSS ausente fica explícito. Metadados de
  host, git, hashes binário/lock/fixture/coletor/helpers e toolchain.
- Validação de protocolo, tipos, aridade dos lotes, identidade da
  amostra, cronologia e motivo de saída; somente processos completos e
  válidos em agregados. p50/p95 por nearest rank; p99 somente 10.000+
  observações. Série ativa vazia = evidência insuficiente, não zero lag.
- O CI mantém artefatos por 14 dias inclusive quando o job falha.
  Revisão posterior deve conferir hashes, registros e agregados antes
  de fechar a etapa e versionar resultados.

## Verificação

```sh
python3 -B -m unittest discover -s scripts/ci -p test_backend_codec_profile.py -v
cargo build -p absoluta-core --example backend_codec_profile --release --locked --offline
python3 -B scripts/ci/backend_codec_profile.py --output /tmp/backend-codec-profile
```

Coletor: nove testes Python locais verdes; fixture Rust e perfis
aguardam CI, Rust/Cargo não disponíveis neste executor. Nenhum
resultado temporal declarado antes da execução. Job matricial separado
do E4.1/E4.2b e do CI integral; não altera runtime ou dependências.

## Limites e próxima decisão

Escopo de benchmark, não uma configuração de produto. Não estabelece
SLO, throughput HTTP, justiça entre vizinhos, limite RSS, isolamento,
ranking entre SOs, formato público de API ou mudança à sintaxe.
Corpus de pior caso restrito a escapes e Int simples; outros tipos,
formas e aquisição do corpo não caracterizados. O G3a permanece aberto.
Após a revisão dos dados, avaliar contenção física/processos e preparar
protocolo comparativo E3, sem selecionar executor antes dos gates.
