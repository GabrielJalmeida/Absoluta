# F6c.3h / E4.3a — Codec escalar JSON limitado

**29/12/2026. Base:** `9fae831fdc75835154de59280597dc1ed2eb3379`.
E4.2b integrada no [PR #33](https://github.com/GabrielJalmeida/Absoluta/pull/33),
[CI #121](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52661568492)
e [distribuição #51](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52661568483)
verdes em Windows/Linux (macOS opcional pulado); pós-merge E4.2a CI #120
e distribuição #50 verdes.

## Fechamento E4.2b

Dois ZIPs de evidência do merge sintético
`c0e80723a5d34ea719e33263724b9f614642b046` conferidos contra hashes de
upload, CRC, metadados, resumos e JSONL. 20/20 processos válidos,
2.760 registros, 1.001 leituras RSS/HWM, 1.240/1.240 cancelamentos
ativos e 620/620 deadlines ativos; 620/620 batches com overlap total.
[Resultados e hashes versionados](evidence/E4_2B_RESULTS.json);
artefatos brutos retidos temporariamente pelo Actions.

| Série (p50/p95 em µs) | Linux | Windows |
|---|---:|---:|
| Text cancel idle | 4,913 / 10,509 | 10,500 / 55,900 |
| Text cancel neighbor | 4,926 / 10,287 | 12,000 / 61,700 |
| Text deadline | 41,651 / 73,050 | 8,700 / 61,800 |
| Frames cancel idle | 1,242 / 1,831 | 2,300 / 7,000 |
| Frames cancel neighbor | 1,135 / 1,714 | 1,800 / 3,000 |
| Frames deadline | 1,061 / 1,674 | 1,800 / 2,900 |

Referências completas: texto 268.697.600 bytes de carga lógica, resultado
512; frames 24.577 frames entrados e pico 13, resultado 24.577. Máximo
cancel neighbor de texto Windows 102,700 µs; máximo deadline de texto
Linux 100,080 µs. Caudas preservadas; sem p99 (amostra insuficiente),
ranking entre hosts, SLO, throughput HTTP ou teto físico demonstrado.
G3a ainda não fechado.

## Finalidade

Uma futura requisição deve fornecer **dados**, nunca fonte .abs,
identidade de função, grants ou código de um cliente. A assinatura
já verificada determina os valores aceitos. Antes de considerar
transporte HTTP, validar a fronteira de bytes em memória. O codec
é uma PoC Rust independente, sem decisão de gramática ou API pública.

Exemplo fictício **de teste**, não contrato de transporte aprovado:

```abs
fn multiply(int a, int b) -> int:
    a * b
```

`[6,7]` (JSON positional de ensaio) → valores Int 6 e 7 → invocação
da raiz previamente allowlistada → JSON escalar `42`.
Nenhum source loader, rota, nome de símbolo, chamada de rede, DB ou
efeito é criado pelo codec. Não estabilizar o formato externo.

## Recorte e limites da PoC

- Novo módulo experimental `backend_codec`. Entrada é uma única
  array JSON plana, aridade e tipos exatos do ScalarContract. Rejeitar
  objetos/arrays aninhados sem recursão, argumentos ausentes/extras,
  null como argumento, dados após fechamento, JSON inválido. Sem
  coerção Int/Float/Text/Bool. Sintaxe .abs e evaluator preservados.
- Int: token decimal inteiro JSON no intervalo i64 (inclui -0).
  Float: token JSON com ponto decimal ou expoente, parse f64 Rust,
  finitude, zero canônico. Inteiros não são convertidos implicitamente
  em Float, e overflow de Int nunca vira Float. Arredondamento
  binário usual de f64, inclusive underflow, não decimal exato.
- Mini scanner separa somente tokens e delimitadores; proíbe
  containers antes de análise interna. Usa serde_json já presente
  para validar strings/bools e RawValue para validar léxico numérico;
  não constrói DOM. Limites lógicos UTF-8 por argumento e cumulativos
  existentes aplicados antes de reter cada Text. Scratch da biblioteca
  de escape permanece limitado pelo corpo, não um limite de heap.
- Tetos **de ensaio**, lowerable pelo operador: request 64 KiB,
  resposta 256 KiB, 64 argumentos. Valores maiores informados pelo
  caller não elevam esses tetos. Não são limites definitivos de produto.
  O corpo já é um slice materializado; acquisition, fila, framing,
  decompression, ingress e limite entre processos são tarefas separadas.
- Encoder verifica tipo do resultado e limites Text antes de codificar;
  Unit vira null somente no ensaio. Saída usa writer com limite de
  bytes efetivamente serializados (aspas e escapes inclusos), preflight
  mínimo de texto e estado de erro latched. Nenhum buffer parcial
  é retornado em falha. Vec pode reservar capacidade extra; não
  confundir tamanho de saída com uso físico.
- Controle cooperativo: checkpoint inicial, por argumento, a cada 1 KiB
  avançado no scanner, após parse e na conclusão. Encoder observa
  controle a cada write e antes/depois de serializar. Uma operação
  interna da biblioteca ou uma cópia pode bloquear até o próximo
  checkpoint. Borrow de InvocationControl não cria scheduler; teste
  usa mesmo token/deadline absoluto na engine e no codec,
  sem estender o prazo. Sem garantia de preempção/entrega de resposta.
- Erros tipados e redigidos, sem mensagens serde_json, payloads ou
  caminhos do usuário. Ordem de rejeição é local à PoC, não status HTTP.
  O ScalarContract não concede autoridade; PureBundle continua
  validando handle, allowlist, contrato e efeitos antes de execução.

## Testes e gate

11 testes de integração e 2 unitários privados: escalares/UTF-8,
escapes inválidos, i64 extremos/não coerção, roundtrip f64 subnormal
e máximo, zero canônico, aridade, profundidade, tipo, documento
trailing, tetos de request/argumentos/resposta, texto decodificado
cumulativo, Unit, cancel/deadline, writer sem retorno parcial,
checkpoint de scanner e teste decode → invoke → encode com handle
estrangeiro ainda negado. Nenhum dado real.

```sh
cargo test -p absoluta-core --test backend_codec --locked
cargo test -p absoluta-core backend_codec::tests --locked
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo test --workspace --release --locked
```

Rust/Cargo indisponível no executor desta sessão. Testes serão
compilados e exercitados no CI integral Windows/Linux padrão e
experimental, distribuição preservada. Nenhuma promoção de release,
sintaxe, dependência, efeito real ou servidor. Depois do gate:
caracterizar custo/lag do codec e fronteiras físicas/processos; E3
comparará modelos de concorrência. Não avançar rede antes de G3a/G3.
