# ADR-0001 — Superfície de chamadas e blocos por indentação

Data: 20/12/2026\
Autor e autoridade: Gabriel José de Almeida\
Estado da decisão: Accepted (superfície S1 e delimitação de blocos); revisão experimental E01 ainda pendente de confirmação integral.\
Requisito/experimento: RF02, RF17, E01; layout S2 em F4a.

## Contexto

A baseline 4.0 propunha blocos entre chaves e duas superfícies para chamadas sobre a mesma semântica. Na sessão de design, o autor comparou exemplos de precedência, if, for e fn; aprovou explicitamente blocos por indentação em vez de chaves. Demonstrou preferência por permitir funções sem anotações obrigatórias; essa segunda decisão ainda requer desenho e validação em S2.

## Decisão

- Uma única linguagem e semântica. Comando simples e chamada convencional convergem para a mesma representação por lowering não tipado.
- Em S1, `show nome` equivale a `show(nome)`; command aceita um argumento atômico, não expressão composta. A forma `show(10 + 5)` é válida; `show 10 + 5` é rejeitada.
- Parser reconhece chamadas genéricas, sem tratamento sintático especial para show; assinatura/aridade/resolução pertencerão ao checker e ao catálogo.
- A partir de S2, blocos de if/else if/else, for e fn usam dois-pontos e indentação; não chaves. else e else if alinham com o if correspondente.
- Regras exatas de layout (tabs, dedent, linhas vazias, comentários, multiline e EOF), INDENT/DEDENT e inferência de funções ficam abertas até F4a.
- Schema literal de S3 usa chaves como delimitadores de dados, não de bloco; a sua sintaxe continua um contrato-alvo.

## Alternativas e trade-offs

| Alternativa | Parecer |
|---|---|
| Somente chamadas convencionais | Parser menor, mas menor expressividade da superfície intent-first. |
| Comandos especiais por verbo | Rejeitada: escalabilidade e ambiguidades piores. |
| Chaves para bloco | Menor sensibilidade a whitespace; rejeitada pelo autor em favor da leitura mais natural. |
| Indentação e chaves simultâneas | Rejeitada: multiplica a gramática e convenções. |
| Indentação | Escolhida: menos delimitadores; exige disciplina de layout, diagnósticos e testes dedicados. |

## Evidência técnica atual e limites

- 92 testes automatizados aprovados no Windows (20/12/2026), 69 Core, 5 CLI unitários e 18 CLI integração.
- Lexer/parser S1, golden tokens/AST com spans, casos ambíguos rejeitados, equivalência das chamadas atom/regular, recuperação limitada, inspeção CLI, matriz de 1.728 entradas.
- Nenhum parser de indentação implementado na F2. Opções nomeadas, namespaces, schemas, funções e controle são alvos futuros. Não tratar exemplos em papel como testes executados.

## Roteiro de leitura E01 — 11 exemplos

Revisar as formas abaixo sem presumir suporte de execução. 1–4 são sintaxe S1 implementada; 5–10 são propostas/contratos-alvo sem implementação; 11 é caso negativo sintático S1.

### 1. Hello

```abs
nome = "Gabriel"
show nome
```

### 2. Precedência e agrupamento

```abs
show(10 + 5 * 2)
show((10 + 5) * 2)
```

### 3. Duas formas, uma interpretação

```abs
show "Olá"
show("Olá")
```

### 4. Comparação

```abs
idade = 20
show(idade >= 18)
```

### 5. Estado mutável (S2)

```abs
var total = 10
set total = total + 5
show total
```

### 6. Condicional indentada (S2)

```abs
idade = 20
if idade >= 18:
    show "Maior de idade"
else if idade >= 16:
    show "Adolescente"
else:
    show "Menor de idade"
```

### 7. Iteração indentada (S2)

```abs
var soma = 0
for n in [1, 2, 3]:
    set soma = soma + n
show soma
```

### 8. Função indentada (S2; forma de referência anotada)

```abs
fn dobro(n: Int) -> Int:
    return n * 2

show(dobro(21))
```

Preferência de superfície a avaliar em F4a: `fn dobro(n):`, sem tornar anotações obrigatórias quando inferência for viável. Não é uma gramática paralela confirmada.

### 9. Leitura e filtro de dados fictícios com schema (S3)

```abs
clientes = read "entrada/clientes.csv" schema: { id: Text, ativo: Bool, nome: Text }
ativos = filter clientes column: "ativo" equals: true
save ativos to: "saida/ativos.csv"
```

Operações sujeitas a autorização externa no futuro.

### 10. IA explícita e opções nomeadas (S4)

```abs
chamados = read "entrada/chamados.csv" schema: { id: Text, texto: Text }
classificados = ai.classify chamados column: "texto" into: ["Financeiro", "Suporte", "Outros"] as: "categoria" fallback: "Outros"
```

Classificação e uso de fallback são contratos futuros; não executados.

### 11. Caso de ambiguidade rejeitado (S1)

```abs
show 10 + 5
```

A forma inequívoca já implementada é `show(10 + 5)`.

## Aceite e reabertura

Aprovação de indentação e dos exemplos simples já registrada na conversa. Confirmar a leitura integral desta lista pelo autor para fechar E01; registrar eventuais dúvidas e propostas futuras sem reabrir decisão aprovada sem causa.

Testes obrigatórios em F4a: bloco válido, indentação/dedent inválido, else if, else, níveis aninhados, múltiplos blocos, EOF, comentários/linhas vazias, CRLF e recuperação. Testar sintaxe e semântica separadas.

Reabrir somente se ambiguidade real, ergonomia demonstravelmente ruim ou impossibilidade técnica justificar alteração. Mudanças materiais exigem decisão de Gabriel e atualização simultânea de spec/testes.

## Aprovação registrada

Delimitação por indentação: explicitamente aprovada pelo autor na sessão de design. Chamadas S1: aprovadas no fluxo de implementação, com validação local da equivalência. Revisão integral dos 11 exemplos acima: pendente; não inventar resultado.
