# F6d.6d — execução do topo do arquivo raiz em projeto multiarquivo

Decisão D aprovada pelo autor em 31/12/2026. Nenhum comando, flag, palavra ou
função de entrada nova: nada de `iniciar`/`main`.

## Superfície

```abs
use estoque

show estoque.total() + 2
```

- `absoluta run app.abs` executa somente as instruções de topo do arquivo
  raiz, que pode chamar funções públicas dos módulos importados diretamente.
- `use estoque` nunca executa código do módulo importado. Módulo importado
  continua somente com declarações (`model`, `fn`, `pub fn`); topo executável
  em módulo importado continua rejeitado antes de qualquer execução.
- `absoluta check app.abs` aceita e confere o topo válido da raiz sem
  executar, incluindo análise de efeitos e, com `--policy`, o teto da policy.
- `absoluta run app.abs --policy policy.toml` confere efeitos/capabilities do
  topo e das funções chamadas antes de executar; `pub fn` é só visibilidade e
  não concede efeito nem capability.
- A contenção filesystem da F6d.5 permanece: imports só de
  `<identificador>.abs` irmãos da raiz, nome exato, sem symlink/reparse,
  hardlink ou objeto inseguro, com diagnósticos por nome de arquivo, sem
  caminho absoluto.
- Ciclo, módulo ausente, função privada, identidade nominal, limites e ledger
  seguem as regras existentes. Simulação de projeto não foi aprovada nesta
  fatia e continua rejeitada explicitamente.

Exemplo versionado: `examples/projects/modulos/app.abs` imprime `12` em
`run` e apenas `Check OK` em `check`.

Com A, B, C e D implementados, resta a revisão final E dos gates antes de
qualquer declaração de fechamento da F6d ou atualização do site público.
