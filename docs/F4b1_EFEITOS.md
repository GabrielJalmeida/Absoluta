# F4b.1a — Análise estática de efeitos

Data: 25/12/2026.
Base confirmada: 09365ec (main e origin/main), F4a/RF06 concluída
tecnicamente, 454 testes debug e release offline aprovados no Windows.

Estado: F4b.1a verificada localmente: 470 testes debug, fmt, check e
Clippy aprovados, relatório JSON confirmado. Release desta revisão separada não executado; incorporada na F4b.1b, com 485 testes release offline aprovados. A F4b.1
foi subdividida para testar a descoberta de efeitos antes de conectar
a autorização ao runtime. Sem novas sintaxes ou operações externas.

## Contrato desta subetapa (RF07 parcial)

analyze_effects(&CheckedProgram) -> Result<Vec<Requirement>, Diagnostic>
analisa somente nós já verificados; não recebe RuntimeHost, não avalia
expressões, não lê stdin e não faz I/O de programa.

| Efeito | Alvo conhecido | Origem |
|---|---|---|
| console.read | stdin | ask |
| console.write | stdout | show, prompt de ask |
| Nenhum | — | len, operações de cálculo e armazenamento local |

Os efeitos das expressões (por exemplo, a chamada de uma função no
argumento de len ou no prompt de ask) também são analisados. Os efeitos
diretos são provenientes do catálogo RF06. Os nomes console.read/write
são identificadores do relatório de efeitos; não são flags ou grants.

Requirement contém Effect, EffectTarget, Condition e um Span de origem.
O alvo de console é fixo. Não se introduz alvo de arquivo/rede fictício;
a representação de alvos literais/dinâmicos deve ser definida quando
houver o primeiro adapter correspondente. O resultado é um resumo, não
uma lista de todas as possíveis operações ou suas quantidades.

## Alcance e condições

- Always: existe uma rota sintaticamente incondicional até o efeito.
  Não promete execução se um erro/limite anterior interromper o script.
- May: efeito potencial em um ramo, loop, RHS de curto-circuito, chamada
  condicional ou depois de um possível return.
- Inclui todos os ramos, inclusive aqueles com condição literal false.
  Não avalia condições, não prevê entrada e não faz propagação de constantes.
- A expressão da primeira condição if e a expressão iterável de for
  são analisadas no contexto do comando; condições else if posteriores
  e corpos são condicionais.
- Funções não alcançáveis a partir das instruções de topo são excluídas,
  embora tenham sido verificadas semanticamente pelo checker.
- Chamadas transitivas são seguidas por fila iterativa. Cada função
  pode ser visitada no máximo duas vezes (May e Always); repetir a mesma
  chamada não expande todas as rotas de execução.
- Há no máximo um requisito por efeito/alvo atual, ordenado leitura
  antes de escrita. Uma rota Always substitui a classificação May.
  O span é um representante da classificação mais forte, escolhido
  deterministicamente pela ordem de descoberta; não é uma lista de
  ocorrências e não representa uma ordem de execução.
- Mesmo efeitos após return podem aparecer como May. O resumo
  deliberadamente admite falsos positivos, para não subestimar requisitos.

## Interface CLI

`absoluta check FILE.abs --format json` mantém schema_version=1
e passa a preencher o array requirements, que até F4a estava vazio.
Cada objeto contém kind, target, target_kind="known", condition e origin
(span inicial/final e linha/coluna). Não são incluídos valores de entrada,
textos de prompt ou resultados de funções.

Exemplo de um requisito esquemático:

    {
      "kind": "console.read",
      "target": "stdin",
      "target_kind": "known",
      "condition": "may",
      "origin": { "start_byte": 18, "end_byte": 54, "line": 2, "column": 5 }
    }

Offsets acima são ilustrativos; o código calcula os spans reais.
Quando ok=false ou truncated=true, requirements=[] não significa que
o programa é puro: a análise não está completa. O check humano continua
retornando Check OK, preservando o contrato anterior. O run não muda
nesta entrega. A autorização posterior deverá reanalisar o próprio
CheckedProgram, nunca confiar em um JSON produzido anteriormente.

## Testes propostos e gates

A revisão contém 16 testes novos: 12 Core e 4 CLI. Total esperado:
470 (385 Core + 85 CLI), comprovados em debug pelo log do autor.

Cobertura: programas puros, leitura/escrita, prompt, ramos, loops vazios,
curto-circuito, funções transitivas e não chamadas, promoção de May para
Always, chamadas aninhadas em expressões, return, falhas de execução
não avaliadas, DAG longa e compartilhada, JSON e ausência de prompts
durante check. Não constitui prova formal de ausência de omissões.

    cargo fmt --all
    cargo fmt --all -- --check
    cargo check --workspace --locked
    cargo test --workspace --locked
    cargo clippy --workspace --all-targets --locked -- -D warnings

Teste manual sem execução do script:

    cargo run --quiet -p absoluta-cli -- check crates/absoluta-cli/tests/fixtures/effects_conditional.abs --format json

Esperado: ok=true, dois requisitos May (console.read e console.write),
sem prompt ou leitura de stdin.

## Subetapa seguinte: F4b.1b (verificada)

Implementar o modelo de capacidades e autorização explícita do host
com preflight conservador e revalidação antes de cada efeito real.
Definir CapabilitySet, EffectRequest/EffectOutcome quando conectados ao
runtime e testes com host espião de rejeição/ausência de efeitos.
Preservar a execução de console já existente conforme §8.1 e definir
explicitamente as regras de grants. Não liberar adapters externos antes
das verificações de segurança previstas pelo plano mestre.

Nesta subetapa ainda não havia autorização. A implementação verificada
da F4b.1b consta em [F4b1_AUTORIZACAO.md](F4b1_AUTORIZACAO.md). Ainda
não há policy externa, dry-run, filesystem, alvo dinâmico ou sandbox.
Os relatórios não concedem autoridade.
