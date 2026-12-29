# F6c.3b / E4 — Ledger lógico e relatório de uso por invocação

**29/12/2026. Base:** `10bf19d5f1b868cf41ef380ff48def7fd79c6751`.
F6c.3a integrada no [PR #27](https://github.com/GabrielJalmeida/Absoluta/pull/27),
[CI](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52631039536)
e [distribuição](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52631039517)
aprovadas (seis novos testes, Windows/Linux). Pós-merge da E2b também verde.
Este checkpoint é simulado/local, perfil A, dados fictícios.

## Alterações

- `backend_usage.rs`: ledger **possuído por evaluator**, com cinco
  contadores cumulativos (passos, bytes de texto, itens de lista,
  console input/output). Cada carga aceita usa subtração verificada;
  carga recusada marca a categoria, sem descontar o saldo. Os limites
  originais por valor, depth, steps, texto/lista e console permanecem.
- `interpreter.rs`: mesmos pontos e ordem de cobrança usam o ledger
  em vez dos cinco campos independentes. Nenhuma cobrança nova de
  steps ou alocação de contadores por evento; só contagem de frames
  efetivamente entrados e pico de profundidade.
- `PureBundle::invoke_controlled_report`: outcome e snapshot opcional
  de uso, usando os mesmos contadores que impõem o limite, sem um
  medidor paralelo. Rejeições antes do evaluator (handle, controle,
  input contract) têm uso ausente; erros e cancelamentos durante
  execução incluem contabilidade parcial. A API Rust experimental
  existente retorna o outcome como antes; CLI/diagnósticos preservados.
- Contexto, orçamento e slots são independentes por chamada; host
  deny-all, ausência de grants, efeitos e código de topo preservadas.
  Não expor o relatório como wire público. O operador deve registrar
  apenas usage, não o resultado que pode conter dados.

### Semântica e limites da medição

`charged` é a carga lógica aceita: não equivale a heap, RSS, bytes
físicos ou trabalho realmente concluído. Reserva cobrada antes de
tentativa de alocação continua contabilizada se a alocação falhar.
`denied_charge` refere-se a uma cobrança **cumulativa** recusada; pode
ser falso em RuntimeLimit de tamanho individual, profundidade,
alocação, saída renderizada acima do teto etc. Não altera classificação
do diagnóstico. Console input/output não são bytes de API decodificada
ou resposta serializada. Valores de entrada já vêm materializados pelo
host; decoder, quotas de fila/tenant, reservas/release e memória física
ainda exigem controle independente. Sem alteração de sintaxe/dependência,
scheduler, HTTP, DB ou efeitos reais.

## Testes

Oito testes novos: dois unitários do ledger, seis de integração,
mais teste E4a de cancelamento adaptado para verificar uso parcial.
- subtração segura, limite efetivo do console e pico de frames;
- passos exatos e sem duplo débito; texto UTF-8 de entrada e cópia
  compartilham teto; limite de lista cumulativo vs individual;
- profundidade, falhas aritméticas, rejeição prévia, recuperação;
- oito chamadas concorrentes com budgets distintos, quatro negadas e
  quatro bem-sucedidas; prova funcional de isolamento, não benchmark.

```sh
cargo fmt --all -- --check
cargo test -p absoluta-core --test backend_usage --locked
cargo test -p absoluta-core --test backend_usage --features experimental-files --locked
cargo test --workspace --locked
cargo test --workspace --features absoluta-cli/experimental-files --locked
cargo test --workspace --release --locked
cargo test --workspace --features absoluta-cli/experimental-files --release --locked
```

Gate: CI e distribuição Windows/Linux com todos os checks, incluindo
baseline. Rust/Cargo indisponível na sessão; nenhum teste local declarado.
O aumento de metadata por evaluator e a contagem de frames precisam
ser medidos no hot path; não se alega ganho nem ausência de regressão
quantitativa. O protocolo E4 deve medir latência de cancelamento e
vizinhos benignos, E5a validar host fake/receipts, E3 comparar A/B/C
com cargas equivalentes. Não avançar rede real ou escolha definitiva
antes desses gates.
