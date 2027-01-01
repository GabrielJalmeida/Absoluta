# F6d.6a — Construção de model em bloco indentado

Data: 31/12/2026  
Estado: fatia aprovada pelo autor; F6d continua aberta.

## Decisão

A construção indentada com nome continua sendo a forma principal:

```abs
Produto caderno:
    id: 1
    nome: "Caderno"
    quantidade: 4
```

Somente dois contextos novos foram aprovados, ambos com o mesmo bloco
indentado de campos:

```abs
fn novo_produto() -> Produto:
    return Produto:
        id: 1
        nome: "Caderno"
        quantidade: 4
```

```abs
produtos.add Produto:
    id: 1
    nome: "Caderno"
    quantidade: 4
```

Não existe construção parentizada como `Produto(id: 1, ...)` nem
`produtos.add(Produto(...))`. Também não foi liberada construção em bloco
como argumento genérico, item de lista literal, payload de `ok(...)` ou
inicializador de `optional`.

## Semântica

- O tipo escrito precisa ser exatamente o tipo de retorno ou o elemento da
  lista receptora. Identidade nominal não é substituída por igualdade de
  formato.
- Todos os campos são obrigatórios. Campo ausente, extra, duplicado ou com
  tipo errado é rejeitado antes da execução.
- Inicializadores são avaliados uma vez, na ordem escrita, com os mesmos
  efeitos, limites e ledger da construção nomeada.
- Em `produtos.add Produto:`, a capacidade da lista continua sendo conferida
  antes de avaliar os inicializadores, preservando a ordem existente de
  `produtos.add(novo)`.
- Campos continuam imutáveis. Esta fatia não cria sistema genérico de
  métodos nem palavra nova.

## Evidência

`crates/absoluta-core/tests/model_block_construction.rs` cobre retorno,
`add`, uso dentro de `if` e `for`, CRLF, forma dos campos, identidade
nominal, indentação, contextos não aprovados, ordem/efeitos dos
inicializadores, limite de texto e capacidade da lista.

## Limites restantes

Cópia/reatribuição por valor, composição adicional de tipos, execução de
projeto e fechamento da F6d são decisões/fatias separadas. O site público da
documentação permanece intocado até o fechamento real da F6d.
