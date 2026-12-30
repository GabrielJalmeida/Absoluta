# F6c.3f / E4.2a — Fronteiras de texto e profundidade

**29/12/2026. Base:** `750b7c07bdacad45d38ab12ed4dd9b6d0f1486e0`.
E4.1 integrada no [PR #31](https://github.com/GabrielJalmeida/Absoluta/pull/31),
[CI #116](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52656610389)
e [distribuição #46](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52656610128)
verdes. macOS opcional pulado. Pós-merge #117/47 em andamento na abertura desta fatia.

## Fechamento E4.1 no recorte medido

A evidência foi extraída do merge sintético de PR
`679ada90a3802defef45827c004ec6346d12a7eb`, que o Actions testou,
não do head isolado da branch ou do merge definitivo. Conferimos ambos
ZIPs (SHA-256 dos logs e CRC), conteúdo de 5 processos por SO, 140 linhas
por processo, IDs e warmups, quotas, classificação/overlap, RSS, stderr
vazio e recomputamos os resumos a partir dos JSONL com o coletor original.
Registro durável de metadados, resumos por processo/agregado e digests:
[evidência E4.1](evidence/E4_1_RESULTS.json). Os ZIPs brutos permanecem
em Actions por 14 dias; o JSON versionado não substitui os JSONL brutos.

| Métrica | Linux | Windows |
|---|---:|---:|
| Processos válidos | 5/5 | 5/5 |
| Cancelamento idle ativo | 155/155 | 155/155 |
| Cancelamento com vizinho ativo | 155/155 | 155/155 |
| Deadline ativo | 155/155 | 155/155 |
| Batches benignos com overlap integral | 155/155 | 155/155 |
| Chamadas benignas medidas por cenário | 9.920 | 9.920 |
| Fake não cooperativo (bloqueou até release e observou cancel) | 5/5 | 5/5 |
| Probes de quotas cumulativas (steps/list) | 10/10 | 10/10 |
| Leituras RSS/HWM | 221 | 234 |
| Maior HWM observado (bytes) | 3.608.576 | 5.419.008 |

| Latência (µs, p50 / p95) | Linux | Windows |
|---|---:|---:|
| Cancelamento idle: após sinal até retorno | 1,778 / 2,991 | 2,800 / 6,800 |
| Cancelamento com vizinho: após sinal até retorno | 1,741 / 2,828 | 2,100 / 3,400 |
| Deadline: excesso até retorno | 1,451 / 2,483 | 1,700 / 2,400 |
| Benigno isolado | 0,712 / 1,012 | 1,000 / 1,100 |
| Benigno com overlap integral | 0,722 / 1,011 | 1,100 / 1,600 |

Todos os processos completaram sem timeout, erro de parsing ou falha de
classificação. Percentis nearest-rank, sem p99 por amostra insuficiente.
Há caudas: maior atraso observado no deadline Linux 301,321 µs e
maior latência benigna com overlap Linux 1.011,831 µs. Não omitir
outliers nem extrapolar para capacidade de servidor. A janela de
cancelamento começa no sinal, não no início da execução.
Hosts e clocks diferentes, quatro CPUs lógicas por runner; hashes de
fixture/lockfile por SO diferem nos bytes do checkout (possível CRLF;
não foi normalizado nesta revisão). Sem ranking entre plataformas,
sem SLA, sem throughput HTTP e sem teto físico. Os dados são apenas
sintéticos. E4.1 não valida G3a integralmente.

## Nova fatia E4.2a — Probes determinísticos

A E4.1 mediu loops numéricos e quotas de steps/list. Complementamos
com testes de texto UTF-8 de 256 KiB, contabilidade de cópias e
argumentos, profundidade de 12 frames e concorrência. Nenhuma regra
de produção é alterada. Cinco testes novos, sem dependências:

1. Fronteira de texto grande: limite de valor rejeita antes do evaluator
   (uso ausente), limite cumulativo um byte abaixo da cópia rejeita
   no evaluator (uso parcial e denied_charge), valor exato resulta.
2. Dois argumentos grandes: soma excedente rejeitada no índice 1
   antes da execução, com uso ausente; cobrança de ambos e retorno
   dentro do teto exato.
3. Cadeia acíclica de 12 frames: falha determinística no limite 11,
   sem falsa negação cumulativa; chamada seguinte no limite 12 retorna
   resultado e pico exatos.
4. Seis chamadas simultâneas de texto distinto com barreira: três
   negadas no orçamento cumulativo, três corretas, sem mistura de dados.
5. Teste unitário privado: cadeia acíclica de oito frames com 64 KiB
   UTF-8. Contar checkpoints da execução de referência e repetir
   interrompendo em cada ordinal, para Cancelled e DeadlineExceeded.
   Verificar motivo tipado, latch no ordinal, carga parcial limitada
   à referência e recuperação; exigir que exista interrupção com
   quatro ou mais frames e carga textual efetiva.

O sweep injeta sinal lógico pelo hook privado já existente, não
um relógio artificial na API pública. Não é medida de wall-clock,
nem verifica preempção dentro de uma operação de cópia isolada.
A validação de argumento atua após o chamador materializar os bytes;
não é decoder de rede e não impede alocação antes da fronteira.
Os 60 s usados nos testes de reports são apenas deadline de
contingência; nenhuma latência vira critério de aprovação.

## Gate e próximos passos

```sh
cargo test -p absoluta-core --test backend_boundary_containment --locked
cargo test -p absoluta-core scalar_control_sweep_covers_large_text_and_nested_frames --locked
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo test --workspace --release --locked
```

Rust/Cargo indisponível no executor atual; CI integral e distribuição
Windows/Linux pendentes. A matriz padrão/experimental permanece intacta.
Sem alteração de sintaxe, runtime de produção, API, dependências,
release, serviços de rede/DB ou efeitos reais.

Próxima fatia E4.2b: perfil de lag em cargas de texto e frames longos
e avaliar fronteira de codec limitada em memória; continuar gates de
contenção/recibos antes de E3. Não declarar isolamento físico, não
escolher executor definitivo e não iniciar HTTP prematuramente.
