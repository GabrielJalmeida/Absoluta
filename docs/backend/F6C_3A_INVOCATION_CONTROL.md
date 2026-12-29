# F6c.3a / E4 — Controle cooperativo de invocação pura

**29/12/2026. Base:** `8a95c55608798916a672a10de302d7bb213ac8fe`.
E2b integrada no [PR #26](https://github.com/GabrielJalmeida/Absoluta/pull/26).
[CI](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52628485933)
e [distribuição](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52628485955)
verdes em Linux e Windows, incl. os três novos testes (+ dois adaptados).
Pós-merge de E2a: 52627900168 e 52627900105 verdes. Este checkpoint
reutiliza o evaluator no contexto Perfil A e dados fictícios.

## Mudanças

- `backend_control.rs`: token monotônico, clonável e thread-safe
  (Arc/AtomicBool com Release/Acquire); contexto não clonável com
  deadline absoluto de `std::time::Instant`. Não inicia thread/timer.
  Cancelamento observado quando ambos os sinais estão ativos tem
  precedência sobre deadline.
- `backend_invoke.rs`: `PureBundle::invoke_controlled` consome o contexto.
  Rejeita handle estrangeiro primeiro; checagem de controle antes da
  validação/conversão de argumentos já materializados, runtime e devolução de resposta. A API anterior
  continua com `invoke` sem controle. Nenhum host externo admitido.
- `interpreter.rs`: os checkpoints existentes de passos passam a
  observar o controle; pontos adicionais em entrada e preparação de
  frames, cópia de listas, conclusão de cadeia binária, cleanup de
  slots e retorno da raiz. Sem mudar cobranças ou limites. O código
  interno retém a primeira razão observada e a converte para saída
  tipada na fronteira; mensagens e spans internos não saem para o
  cliente. Falhas de aritmética/orçamento existentes não são reclassificadas.
- As quatro invariantes de E2 permanecem: artefato verificado, raiz
  sem efeito potencial, allowlist/handle opaco, host inerte deny-all.
  Nenhuma dependência nova, alteração de gramática/CLI, efeito ou rede.

A checagem por passo poderá ter custo no hot path; regressão e baseline
de CI serão observadas, comparação controlada E3/E4 ainda necessária.
Não se promete preempção, hard timeout, limite de memória física ou
cancelamento de uma chamada externa bloqueada. Uma operação unitária
(ex.: cópia/concatenação de texto, comparação e destruição de valores)
pode terminar antes de um checkpoint seguinte. Cancelamento após o
último checkpoint pode concorrer com o retorno; futuro transporte
deve distinguir entrega/execução. O token é externo ao programa e não
altera a semântica de scripts. A API Rust permanece experimental.

## Testes

Seis novos testes (cinco integração + um em evaluator); defesa interna
de deny-all preservada e adaptada ao erro tipado:
- token de uma via, clone em thread, independência e Send+Sync;
- expiry determinístico e cancelamento já sinalizado, precedência;
- retorno sob controle, aritmética, RuntimeLimit e contrato inalterados;
- handle estrangeiro precede controle; isolamento em chamadas paralelas;
- sondagem determinística privada cancela no 12º checkpoint durante
  loop sintético, sem sleeps/relógios falsos na API pública; chamada
  seguinte completa com novo estado.

```sh
cargo fmt --all -- --check
cargo test -p absoluta-core --test backend_control --locked
cargo test -p absoluta-core --test backend_control --features experimental-files --locked
cargo test --workspace --locked
cargo test --workspace --features absoluta-cli/experimental-files --locked
cargo test --workspace --release --locked
cargo test --workspace --features absoluta-cli/experimental-files --release --locked
```

Gate: CI integral e distribuição Windows/Linux. Rust/Cargo não disponível
no executor; testes locais não declarados. Este PR não fecha G3: depois
da CI, E4 deve medir comportamento e ampliar controle/ledger, E5a avaliar
efeitos fake e E3 comparar execução limitada. Não adiantar HTTP, DB
ou efeito real. Sem nova sintaxe ou nova autoridade.

