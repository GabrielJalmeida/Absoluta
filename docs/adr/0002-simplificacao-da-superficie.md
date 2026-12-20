# ADR-0002 — Simplificação da superfície e atribuição

Data: 20/12/2026
Autor e autoridade: Gabriel José de Almeida
Estado: Accepted (decisão de design). Implementação parcial: chamadas S1 verificadas; atribuição semântica e tipos F3; funções e layout F4a.
Relacionamento: substitui as decisões conflitantes de ADR-0001 e mantém a decisão de blocos indentados. ADR-0001 permanece histórico.
Experimentos: E01 (decisão de superfície consolidada) e E02 (tipagem S1 escolhida, validação F3).

## Contexto e aprovação

Na revisão E01, Gabriel questionou por que show 10 + 10 exigiria parênteses, por que var/set seriam necessários e por que funções deveriam exigir anotações. Em seguida aprovou expressamente a proposta de simplificar a linguagem. Não foram solicitadas mudanças de arquitetura Core/CLI, segurança, capabilities, IA explícita, limites ou ordem das fases.

## Decisão 1 — Comandos aceitam expressões

A sintaxe simples recebe uma expressão completa como argumento; a chamada convencional continua disponível. Ambas são normalizadas para Call não tipado, sem regras particulares por verbo.

| Código | Interpretação |
|---|---|
| `show 10 + 10` | show(10 + 10), espera-se 20 |
| `show "10 + 10"` | imprime o texto literal |
| `show (10 + 5) * 2` | show((10 + 5) * 2), espera-se 30 |
| `show -10` | show(-10) |
| `show dobro(21)` | show com chamada regular aninhada; dobro é alvo S2 |
| `resultado = dobro 10 + 5` | resultado = dobro(10 + 5) |
| `resultado = dobro(10) + 5` | resultado = resultado da chamada + 5 |
| `total = total - 10` | subtração, não comando |
| `resultado = dobro(-10)` | forma convencional para argumento negativo em RHS |
| `show 10 20` | erro sintático: segundo argumento justaposto |

Regra técnica S1: em início de instrução ou RHS, callee seguido por espaço horizontal e começo de átomo ou grupo inicia comando; o argumento é processado pelo parser de expressões. Em instrução independente, um "-" separado também pode iniciar argumento unário; em RHS preserva-se a subtração. Parêntese imediatamente adjacente ao callee inicia chamada convencional. Em outras posições de expressão o parser existente reconhece chamadas regulares pelo próximo parêntese. Comandos nus não podem ser aninhados por justaposição. Chamadas com argumentos múltiplos usam a forma convencional (por exemplo f(1, 2)). Não introduzir opções nomeadas, namespace, listas ou schemas nesta revisão.

Evidência local: novos testes de expressão binária, grupo com multiplicação, argumento negativo, chamada aninhada, subtração na atribuição e equivalência no lowering; 98 testes debug aprovados, Clippy sem avisos. Não se alega execução de show ou dobro.

## Decisão 2 — Uma única atribuição (=), tipos estáticos

Forma principal:

```abs
total = 10
total = total + 5
show total
```

Resultado futuro esperado: 15.

- A primeira atribuição cria um slot sequencial com tipo inferido; a próxima atribuição reusa esse slot.
- Resolver o RHS antes de criar ou atualizar o slot. Uso de total antes de existir é ABS-NAME-001.
- Atribuição posterior deve manter o tipo estabelecido. total = "quinze" após total numérico é ABS-TYPE-001.
- Nomes de builtins são protegidos da atribuição. ABS-NAME-002 reservado ao conflito com nome protegido/declaração explícita futura, não a uma reatribuição ordinária.
- Não há var/set no núcleo inicial. O nó Binding existente é superfície sintática de atribuição; resolver F3 decide criação ou atualização.
- Escopo S1 é sequencial de arquivo. Escopos/definite assignment em ramos e iterações são F4a. A atualização de uma variável já definida deverá ser possível em bloco de controle, como no exemplo de soma por for.

Tipagem estática forte com inferência local e nenhuma coerção implícita foi escolhida para S1. O checker deverá provar esses contratos antes de executar efeitos do script. O algoritmo de inferência de funções não faz parte desta decisão.

## Decisão 3 — A forma simples de funções é principal

Exemplo-alvo S2 (não implementado):

```abs
fn dobro(n):
    return n * 2

show dobro(21)
```

Forma explicitamente anotada também deve existir:

```abs
fn dobro(n: Int) -> Int:
    return n * 2

show(dobro(21))
```

As anotações são opcionais; inferência e validação de assinaturas precisam ser definidas em F4a, inclusive ambiguidades e conflitos entre chamadas. Não significa usar tipagem dinâmica nem prometer inferência de todo programa. Blocos usam indentação e dois-pontos, else/else if alinhados; intacta a decisão de ADR-0001. Chaves de schema continuam alvo de dados de S3, não delimitadores de bloco.

Exemplo-alvo de iteração:

```abs
soma = 0
for n in [1, 2, 3]:
    soma = soma + n
show soma
```

## Alternativas e trade-offs

- Manter argumento atômico, var/set e assinaturas obrigatórias: rejeitado para o núcleo por ergonomia.
- Adotar tipagem dinâmica: não escolhido; inferência local dá simplicidade sem permitir mudança arbitrária de tipo.
- Criar exceções de parser para show: rejeitado; regra única de chamadas.
- Parênteses obrigatórios para tudo: não escolhido; permanecem para expressividade e desambiguação.
- Mudança de escopo/efeitos, VM, IA e capabilities: fora desta decisão.

## Gate e próximos testes

F2: validar release da revisão e registrar commit. Debug já comprovado: 98 testes. Release anterior à revisão: 92 testes aprovados e build aprovado. Não extrapolar esse resultado para o código novo sem repetir.

F3: resolver criação/atualização de slot, nome indefinido, autorreferência inicial, proteção de builtin; tipos compatíveis e incompatíveis; aridade/assinatura; check sem efeitos; eval checked; primeira saída real. Testes de conformidade antigos para reatribuição duplicada devem ser substituídos por casos de reatribuição válida e erro de tipo.

F4a: especificar layout e inferência de funções, testar ambas as formas, escopos e definite assignment. Opções nomeadas/dados/IA permanecem em seus gates.

## Condição de reabertura

Somente com reprodução de ambiguidade real, problema de ergonomia ou segurança e aprovação do autor. Manter um único modelo semântico. A decisão é registrada, não uma prova de execução ou avaliação formal de UX.
