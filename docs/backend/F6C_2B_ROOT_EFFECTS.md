# F6c.2b / E2b — Efeitos por raiz de invocação

**29/12/2026. Base:** `1bc1ace6eaac295a0457c1607274d89e516a43a7`.
PoC local em memória, Perfil A, fixtures fictícios. E2a integrada no
[PR #25](https://github.com/GabrielJalmeida/Absoluta/pull/25);
[CI](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52603453186)
e [distribuição](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52603453503)
aprovadas, incluindo 18 novos testes (17 integração + 1 defesa interna).
Pós-merge CI 52627900168 e distribuição 52627900105 iniciadas.

## Objetivo

A E2a negava uma função pura mesmo quando uma declaração independente
usava console ou arquivos. Este checkpoint restringe o relatório à
raiz allowlistada pelo operador e ao fechamento transitivo das chamadas
potenciais. A CLI mantém a análise de topo e os grants existentes.

## Mudanças

- `effects.rs`: uma única travessia exaustiva com raiz opcional. Sem raiz,
  começa pelo topo (comportamento legado). Com a declaração checked
  pertencente ao programa, inicia a fila nessa função com Condition::Always.
  Ramos, laços, argumentos, curto-circuito e código após retorno são
  conservadores; o algoritmo continua a promover May para Always.
  IDs/referências estrangeiras são rejeitados. Sem avaliação de código.
- `backend_invoke.rs`: valida contrato e proveniência antes do relatório;
  exige relatório vazio para **cada** declaração allowlistada. A construção
  do bundle é atômica: uma raiz efetiva rejeita o bundle todo, em qualquer
  ordem. Não são instalados grants, hosts externos ou portas.
- Topo e funções não alcançáveis não integram o relatório da raiz e não
  são executados. Handles permanecem vinculados ao próprio bundle;
  chamadas externas só usam a allowlist. O loader futuro deverá rejeitar
  código de topo executável: este é um ensaio da engine, não um loader.
- `require_non_table_execution` continua global. Mesmo se a raiz for pura,
  tabelas/documentos/IA em artefatos de simulação não são admitidos.
  Host inerte, capability none, budgets, execução/slots e validação de
  retorno de E2a permanecem intactos.

A análise por raiz ocorre apenas na admissão confiável com artefato
imutável, nunca a cada invocação. O custo pode crescer com o número de
raízes e o grafo; não se alega melhoria de throughput. Medir antes de
introduzir cache/summary compartilhado. Não há sandbox de código hostil,
API pública estável, autorização de operação real ou nova sintaxe.

## Testes

Três novos testes (dois unitários e um de integração), mais dois testes
E2a atualizados para caracterizar a transição:
- raiz direta Always, rota condicional May, upgrade transitivo e
  separação do relatório de topo; raiz estrangeira rejeitada;
- raiz pura admite declaração de console/arquivo independente, mas
  nega a declaração efetiva, inclusive combinada na allowlist;
- efeitos em argumentos, após return, condicionais e transitivos negados;
- topo efetivo ignorado pela engine, sem grants. Teste separado de defesa
  do evaluator, testes de origem, limites e isolamento mantidos.

```sh
cargo fmt --all -- --check
cargo test -p absoluta-core --test backend_invoke --locked
cargo test -p absoluta-core --test backend_invoke --features experimental-files --locked
cargo test --workspace --locked
cargo test --workspace --features absoluta-cli/experimental-files --locked
cargo test --workspace --release --locked
cargo test --workspace --features absoluta-cli/experimental-files --release --locked
```

Gate: CI integral Windows/Linux e distribuição, sem reduzir checks.
Rust/Cargo não está instalado no executor desta sessão; não se declara
teste local. Sem alterações de manifests, lockfile, CLI, gramática,
interpreter ou operações externas.

## Próxima ação

Após validação e merge: documentar G2 no estado real; preparar E3/E4
para execução limitada, cancelamento e budgets, com experimentos antes
de escolher scheduler ou runtime. Nenhum HTTP/DB/efeito real neste gate.
