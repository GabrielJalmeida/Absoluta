# F6d.3a — Transições puras de lista

31/12/2026. Fatia aprovada pelo autor após a integração dos PRs #63, #64 e
#65. O modelo aprovado é: o host Rust guardará o snapshot entre requisições;
uma função `.abs` pura receberá o snapshot e devolverá
`result list Produto text`. Se o resultado for `ok`, o host poderá publicar o
novo snapshot inteiro; se for `fail`, o snapshot anterior permanece. Esta
fatia implementa somente a parte pura. Estado HTTP, lock, publicação atômica e
rotas CRUD ficam para F6d.3b.

## Operações

```abs
append(lista, item)
replace(lista, indice, item)
remove(lista, indice)
len(lista)
```

- `append`, `replace` e `remove` são builtins puros e devolvem uma lista
  nova. A lista recebida nunca é mutada e não há aliasing observável.
- As operações aceitam listas homogêneas escalares e listas nominais. Tabelas
  não são listas de transição.
- O retorno preserva exatamente o tipo da primeira lista, inclusive a
  identidade nominal: `list Produto` continua `list Produto`, nunca vira uma
  lista estruturalmente parecida de outro model.
- O item de `append`/`replace` precisa ter exatamente o tipo do elemento.
  Não há coerção implícita.
- O índice de `replace`/`remove` precisa ser `int`, é zero-based e não aceita
  índice negativo. Índice fora do intervalo gera `IndexOutOfBounds`, sem
  panic.
- `len` agora também aceita lista nominal, além de lista escalar e tabela.
  Contar um binding nominal não copia o snapshot inteiro.
- Um binding nominal já existente pode receber o resultado direto de uma
  transição, por exemplo
  `list Produto novos = append(produtos, produto)`. Isso não habilita
  atribuição de lista inteira, mutação por índice nem alias de variável.

Listas vazias continuam precisando de tipo conhecido pelo contexto existente.
Esta fatia não infere o elemento de `append([], item)` a partir do item.

## Limites e ledger

- Avaliar uma variável de lista materializa uma cópia owned pelo caminho já
  existente e cobra itens, campos, texto e passos no ledger compartilhado.
  A transição transforma essa cópia; o valor original permanece intacto.
- `append` rejeita resultado acima de `max_list_items` antes de avaliar o
  item e cobra uma unidade adicional do orçamento cumulativo de itens para o
  novo slot, além da cópia do item avaliado.
- `replace` valida o índice antes de avaliar o item. `remove` cobra os passos
  dos elementos deslocados. Itens nominais substituídos/removidos são
  liberados com checkpoints cooperativos.
- Limites de passos, texto, saída, tamanho de lista e itens cumulativos
  continuam valendo. Nenhuma operação cria um caminho para furar o ledger por
  cópia.
- As três operações não têm efeito de console, arquivo, rede ou IA. Efeitos
  presentes nos argumentos continuam sendo analisados normalmente.

## Prova em `.abs`

`examples/core/produto_transitions.abs` define `Produto` com `id int`,
`nome text` e `quantidade int`, além de:

- `criar(list Produto, Produto) -> result list Produto text`;
- `atualizar(list Produto, Produto) -> result list Produto text`;
- `excluir(list Produto, int) -> result list Produto text`;
- `consultar(list Produto, int) -> optional Produto`;
- `listar(list Produto) -> list Produto`.

Validações desta fatia:

- `id` positivo;
- `nome` diferente de `""` — sem inventar trim de espaços;
- `quantidade >= 0`;
- criação duplicada retorna `fail`;
- atualização/exclusão de id inexistente retorna `fail`;
- capacidade máxima de 1.000 produtos na criação;
- falha de domínio não altera o snapshot recebido.

Os erros continuam `text`. Códigos estáveis separados da mensagem humana e
erro nominal não foram adicionados.

## Evidência pretendida

Onze testes de integração em `crates/absoluta-core/tests/list_transitions.rs`
cobrem listas escalares e nominais, imutabilidade, identidade exata, tipos de
item/índice, bounds, limites de tamanho e cumulativos, `len` nominal sem
cópia, efeitos puros, o exemplo `Produto`, duplicado, inexistente, validações
e capacidade de 999 → 1.000 e rejeição em 1.000. CI pendente nesta fotografia.

## Fora do escopo

Sem HTTP, estado entre requisições, lock, compare-and-swap, REST, persistência,
autenticação, capability de armazenamento, estado global mutável, mutação por
índice em lista nominal, atribuição de lista inteira, trim, Decimal, erro
nominal, novos grants, dependências ou release. F6d.1, G1/G2 composto e G5a
continuam abertos até revisão com evidência própria.
