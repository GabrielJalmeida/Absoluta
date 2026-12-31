# F6d.3a — Transições puras de lista

31/12/2026. Fatia aprovada pelo autor após a integração dos PRs #63, #64 e
#65. O modelo aprovado é: o host Rust guardará o snapshot entre requisições;
uma função `.abs` pura receberá o snapshot e devolverá
`result list Produto text`. Se o resultado for `ok`, o host poderá publicar o
novo snapshot inteiro; se for `fail`, o snapshot anterior permanece. Esta
fatia implementa somente a parte pura. Estado HTTP, lock, publicação atômica e
rotas CRUD ficam para F6d.3b.

## Superfície homologada

O autor consultou e homologou exatamente esta forma:

```abs
produtos.add(novo)
produtos[0] = atualizado
produtos.remove(0)
len(produtos)
```

- `produtos.add(novo)` adiciona exatamente um item no final.
- `produtos[0] = atualizado` altera o item da posição indicada. Não existe
  palavra ou método `replace`.
- `produtos.remove(0)` remove exatamente um item pela posição zero-based,
  não por id, nome ou valor.
- `add` e `remove` são ações internas de lista, somente como instrução
  completa. Não têm retorno utilizável, não encadeiam e não podem ser
  atribuídas, retornadas ou usadas dentro de outra expressão.
- O receiver é somente uma variável ou parâmetro nomeado de lista. Lista
  temporária, retorno de função, campo de model e receiver aninhado são
  rejeitados nesta fase.
- Não há sistema genérico de métodos, métodos definidos pelo usuário nem
  métodos em outros tipos. Qualquer palavra protegida ou método novo exige
  consulta prévia ao autor.
- As ações aceitam listas homogêneas escalares e listas nominais. Tabelas não
  são listas para essas ações.
- O item adicionado ou atribuído precisa ter exatamente o tipo do elemento,
  inclusive identidade nominal: `list Produto` só aceita `Produto`, nunca um
  model estruturalmente parecido. Não há coerção implícita.
- O índice de atribuição e remoção precisa ser `int`, é zero-based e não
  aceita índice negativo. Índice fora do intervalo gera
  `IndexOutOfBounds`, sem panic.
- `len` também aceita lista nominal, além de lista escalar e tabela. Contar
  um binding nominal não copia o snapshot inteiro.
- `append`, `add(lista, item)`, `remove(lista, indice)`,
  `produtos = add(...)`, `produtos = remove(...)` e qualquer forma de
  `replace(...)` não são aliases aceitos.

Por dentro, cada ação troca o snapshot guardado na variável nomeada. Uma cópia
anterior continua com o valor anterior: não há aliasing observável nem
referência escondida. Dentro de uma transição, o parâmetro é local; o host só
publica o snapshot devolvido em `ok`.

## Limites e ledger

- `add` rejeita resultado acima de `max_list_items` antes de avaliar o item e
  cobra uma unidade do orçamento cumulativo de itens para o novo slot, além
  dos custos já existentes para avaliar/copiar o item.
- Atribuição indexada valida o índice antes de avaliar o novo item.
- `remove` cobra os passos dos elementos deslocados. Itens nominais
  substituídos ou removidos são liberados com checkpoints cooperativos.
- Limites de passos, texto, saída, tamanho de lista e itens cumulativos
  continuam valendo. A instrução não copia o receiver inteiro apenas para
  atualizar a variável, mas também não cria caminho para furar o ledger.
- As ações não têm efeito próprio de console, arquivo, rede ou IA. Efeitos
  presentes nos argumentos continuam sendo analisados normalmente.

## Prova em `.abs`

`examples/core/produto_transitions.abs` define `Produto` com `id int`,
`nome text` e `quantidade int`, além de:

- `criar(list Produto, Produto) -> result list Produto text`, usando
  `produtos.add(novo)`;
- `atualizar(list Produto, Produto) -> result list Produto text`, usando
  `produtos[indice] = atualizado`;
- `excluir(list Produto, int) -> result list Produto text`, usando
  `produtos.remove(indice)`;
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

## Evidência

Quinze testes de integração em
`crates/absoluta-core/tests/list_transitions.rs` cobrem listas escalares e
nominais, parâmetro e variável local, cópia anterior intacta, identidade
exata, tipos de item/índice, bounds, limites de tamanho e cumulativos, `len`
nominal sem cópia, rejeição das formas antigas e de `replace`, uso como
expressão/atribuição/encadeamento, receiver temporário e de campo, campos de
model chamados `add`/`remove`, o exemplo `Produto`, duplicado, inexistente,
validações, CRLF e capacidade de 999 → 1.000 e rejeição em 1.000.

## Fora do escopo

Sem HTTP, estado entre requisições, lock, compare-and-swap, REST, persistência,
autenticação, capability de armazenamento, estado global mutável, atribuição
de lista inteira, trim, Decimal, erro nominal, novos grants, dependências ou
release. F6d.1, G1/G2 composto e G5a continuam abertos até revisão com
evidência própria.
