# F6c.3g / E4.2b — Perfil temporal de texto e frames

**29/12/2026. Base:** `0b8b97d7945d572b45745e97dbf46724940a1ed8`.
E4.2a integrada no [PR #32](https://github.com/GabrielJalmeida/Absoluta/pull/32).
[CI #119](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52659173398)
e [distribuição #49](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52659173390)
verdes em Windows/Linux, cinco novos testes. Pós-merge E4.1
[CI #117](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52658473091)
e distribuição #47 verdes. macOS opcional pulado.

## Pergunta e protocolo pré-registrado E4.2b-v1

A E4.2a varreu checkpoints de texto/depth de forma determinística.
Agora medimos atraso real de observação de cancel/deadline em cargas
maiores. Não alterar runtime, gramática, autoridade, wire protocol ou
dependências. Não usar dados reais, rede, DB ou efeitos externos.

- **Text:** argumento Text UTF-8 de 256 KiB, caractere fictício é repetido.
  Dois loops 16 × 32, 512 comparações `payload == payload`, resultado
  matemático 512; cópias cobradas pelo ledger. Limite cumulativo textual
  de 512 MiB de carga lógica somente para o experimento, valor máximo
  256 KiB. Não significa reservar 512 MiB físicos.
- **Frames:** 12 helpers acíclicos que incrementam um inteiro, chamados
  32 × 64 vezes; função raiz soma os retornos a 1. Resultado esperado
  24.577, profundidade máxima 13 com a raiz. Teto de passos 2 milhões
  somente no ensaio, demais limites existentes preservados.
- Por OS e workload, cinco processos release independentes, cada um
  com uma execução integral de referência (resultado e ledger corretos),
  3 warmups e 31 observações por cenário. Preparação do CheckedProgram,
  bundle e materialização do argumento fora da janela medida.
- Cada rodada executa batch isolado de 64 chamadas benignas; alterna
  cancel idle/neighbor; deadline por último. Worker sinaliza pronto
  antes de entrar no evaluator; controle espera 2 ms nominais e
  cancela, após batch benigno nos casos neighbor. Deadline absoluto de
  2 ms para esse cenário, watchdog de contingência 5 s nas demais
  invocações e timeout de processo 30 s. Nunca converter esses valores
  em SLO de produto.
- Classificações: `active` exige confirmação de trabalho-alvo no ledger
  (texto cobrado acima dos bytes do argumento ou peak depth >= 12).
  `early_active`: passos aceitos sem evidência de trabalho-alvo;
  `before_work`: sem passos; `completed`: retorno correto com ledger
  integral; `unexpected`: falha. Só o primeiro entra em p50/p95 de
  lag, com denominadores dos demais preservados. Isso comprova trabalho
  anterior à observação, não exatamente qual instrução ocupava a CPU
  no instante do sinal. Nenhuma promessa de preempção.
- Neighbor elegível para latência concorrente apenas quando todo batch
  esteve dentro do intervalo observado da invocação. Overlap não é
  prova de saturação de CPU. Guarda todos os resultados, inclusive
  não elegíveis. p99 omitido para n < 10.000.
- Sem gate de tempo: o gate funcional rejeita resultado/ledger incorreto,
  falha, processo incompleto, JSONL inválido e classificação contraditória.
  Série vazia de active/overlap indica falta de evidência, não sucesso
  de latência. Comparar apenas cenários medidos; hosts e clocks
  diferentes não fundamentam ranking das plataformas.
- Coletar raw JSONL e stderr, hashes fixture/lock/binário/coletor,
  commit efetivamente testado, ambiente e RSS/HWM a intervalo nominal
  5 ms. RSS é process-wide e pode subestimar picos. Agregar apenas
  processos válidos completos; preservar raw dos inválidos. Sem
  isolamento físico, quota global, kill seguro de thread ou concorrência
  HTTP demonstrados.

## Implementação e validação

- `crates/absoluta-core/examples/backend_boundary_profile.rs`:
  harness isolado que usa apenas a API Rust experimental existente;
  exemplo E4.1 e produção intactos.
- `scripts/ci/backend_boundary_profile.py`: coletor offline stdlib,
  reutiliza leitura RSS e quantis do coletor E4.1 sem alterá-lo.
  Valida identidade de workload, protocolo, contagem/IDs e warmups,
  referência, ledger parcial, grupos e classificações.
- `test_backend_boundary_profile.py`: cinco testes Python aprovados
  localmente, incluindo processos sem amostra elegível e dados
  incoerentes. Rust/Cargo indisponível no executor, validação compilada
  depende do CI integral.
- Novo job matricial Windows/Linux, E4.1 e matriz anterior preservados;
  artefatos retidos por 14 dias, inclusive falhas. Nenhum resultado
  medido declarado antes de inspecionar os artefatos.

```sh
cargo build -p absoluta-core --example backend_boundary_profile --release --locked --offline
python -B -m unittest discover -s scripts/ci -p test_backend_boundary_profile.py -v
python -B scripts/ci/backend_boundary_profile.py --output tooling/backend-bench/results/e4_2b
```

Após CI: validar ZIPs/contagens/resumos e preservar evidências. Ainda
faltam a fronteira de codec limitado, contenção física/processos e os
gates de fila/overload/E3. Não fechar G3a nem escolher executor antes
desses gates. F6a permanece incremental; ferramentas de perfil e
evidência também favorecem diagnóstico do desenvolvedor, mas não
representam aceite formal de DX.
