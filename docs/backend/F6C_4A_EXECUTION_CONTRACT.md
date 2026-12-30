# F6c.4a / E3 — Contrato funcional comum de execução

30/12/2026. Base: PR #39 integrado, [revisão de G3a](F6C_3_GATE_REVIEW.md)
restrita à simulação. O objetivo é obter uma referência funcional comum antes
de implementar e comparar os executores. Nenhum scheduler escolhido.

## Fixture Rust

`crates/absoluta-core/tests/backend_execution_contract.rs`: duas raízes
puras verificadas pelo lexer/parser/resolver/checker e admitidas no mesmo
PureBundle. O prefixo calcula 2n, o sufixo soma 3. Topo não executado,
nenhum efeito .abs admitido. No caminho puro não há espera; no misto há
uma conclusão fictícia entre as raízes. Não contém timer, rede, DB,
processo externo ou host de efeitos; o simulador em Rust não é um novo
grant do evaluator.

A máquina de estados possui Ready, Prepared, Waiting, Resumable, Computed
e Terminal. A continuação é exclusivamente um estado Rust pertencente
a uma requisição; o evaluator não é pausado. Ticket sintético inclui
principal e sequência; conclusão de outro ticket não avança a requisição.
Cada transição é de uso único, sem fallback/retry. Recibo fake pending,
known ou unknown é conservado no erro. Computação bem-sucedida só vira
resultado publicável após checkpoint final. Token independente e deadline
monotônico original são passados a cada invocação real. A carga lógica
de passos é subtraída do saldo comum, inclusive na falha; os demais
tetos cumulativos são zero, pois as duas raízes usam somente inteiros.
O harness verifica essa hipótese. Não é uma solução geral de ledger
para um evaluator retomável, nem garantia atômica contra cancelamento
menos de um checkpoint depois, nem receipt durável ou auth.

Oito testes funcionais: equivalência puro/misto e orçamento, cancelamento
antes de compute/dispatch, cancelamento pendente, cancelamento após
recibo/compute, deadline original em fila/espera, conclusão alheia/duplicada
e progresso independente, budget esgotado após o prefixo, aritmética
inválida sem dispatch. Tempo injetado nas fronteiras para evitar sleeps
e flakiness; o núcleo usa o mesmo Instant monotônico real. Não confundir
teste de interleaving determinístico com teste de concorrência real,
medida de SLO ou isolamento. O código não é exposto na CLI nem integrado
à API de produção.

## Gate

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test -p absoluta-core --test backend_execution_contract --locked
cargo test --workspace --locked
cargo test --workspace --release --locked
```

CI e distribuição obrigatórios em Linux e Windows, incluindo os
experimentos anteriores. Rust/Cargo ausentes no ambiente de preparação;
compilação e testes reais pendentes até CI. Nenhuma alteração de sintaxe,
dependência, wire, efeito externo ou release.

## Próxima etapa: calibração com o autor, antes de medir

Proposta técnica (não aprovada, não executada):
- duas threads de compute, duas vagas fake I/O;
- 4 invocações reservadas (incluindo espera fake), 4 pendentes, 4
  principais fictícios com 1 ativo e 1 pendente cada; 64 KiB por
  pedido e 512 KiB combinados de retenção lógica, sem promessa RSS;
- deadline experimental 2 s contado antes da fila, caminho puro e
  espera fake de 5/50 ms; mesma distribuição e trace nas variantes;
- 5 pares/trincas independentes por workload e host, ordem alternada,
  aquecimento fixo, pelo menos 1.000 sucessos por variante/workload/host
  para reportar p99 descritivo; dimensionar carga antes da medição;
- throughput útil e p99/ocupação, p95 puro, lag, recusas, RSS amostrada;
  evitar comparar hosts diferentes.
- promoção B/C somente com ganho repetível relevante (proposta >=25%
  no misto, IC pareado de diferença exclui zero), sem piora >10% p95
  puro nem regressões de invariantes/diagnósticos/consumo/manutenção;
  escolher o executor válido mais simples. Sem SLO de produção.

A: worker síncrono retido durante espera. B: bridge limitado de fake I/O,
avaliador síncrono ainda ocupado. C: continuação de fixture dona do
estado e da reserva de invocação, libera compute durante espera. As três
devem reutilizar os mesmos cálculos e a mesma referência de controle.
Antes do benchmark, implementar e validar gates de concorrência, fila,
cancelamento/deadline em cada fronteira, I/O e cleanup dos três modelos.
Se não satisfizerem invariantes, corrigir/reduzir escopo sem afrouxar
gates. Não implementar três runtimes de produção.
