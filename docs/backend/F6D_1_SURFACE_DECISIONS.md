# F6d.1 — Decisões de superfície do autor (30/12/2026)

## Decisões confirmadas em conversa

| Tema | Decisão |
|---|---|
| Tipo de domínio | `model Produto:`, em vez de record; campos com tipo prefixado, como `int id` e `text nome`. |
| Import | `use estoque`, arquivo local `estoque.abs`, `pub fn` para exportação, `estoque.consultar(...)` para chamada; autor aprovou explicitamente as três formas. Sem import remoto ou execução automática. |
| Lista | `list int numeros = [10, 20, 30]`, `list text nomes = ["Ana", "Pedro"]`, futuramente `list Produto produtos = []`. |
| Compatibilidade | Preservar `int numeros = []` e lista inferida `numeros = [1, 2]`. Novo prefixo `list int` também nas assinaturas. |
| Ausência | `optional text telefone = none` ou `optional text telefone = "123"`; `has(telefone)` e `value(telefone)`; erro controlado ao extrair ausente. Autor aprovou. |
| Sucesso/falha | `result int text resposta = ok(10)` ou `result int text resposta = fail("Sem estoque")`; tipos sucesso, erro; `is_ok`, `value`, `error`. Autor aprovou. |
| Construção de model | Opção C aprovada: `Produto produto:` seguido de campos nomeados indentados, um por linha (`id: 1`, `nome: "Notebook"`), sem igual, parênteses, chaves ou vírgulas delimitadoras do bloco. Acesso por ponto; campos inicialmente imutáveis. |

Os conceitos discutidos são distintos: um model define o formato de um
valor; uma fn executa comportamento; optional descreve ausência
esperada; result descreve desfecho de operação com sucesso ou erro
esperado de domínio. Não equivale a return nem a exceção do runtime.

O autor preferiu nomes intuitivos mesmo ligeiramente mais longos.
Preservar prefixo de tipo, indentação e compatibilidade. Comparar a
ergonomia posteriormente com tarefas reais (tempo de compreensão,
erros, correção, escrita), sem assumir superioridade ou desprezar
custos de complexidade.

## Entrega incremental

Primeira aplicação: anotação contextual escalar de lista. As formas
`list int`, `list float`, `list text`, `list bool` são para os quatro
tipos que o checkout já suporta; a anotação exige lista do elemento
exato, sem coerção, e permite vazio tipado. O prefixo nas assinaturas
expande somente a anotação, não o universo finito do solver.

```abs
list int quantidades = [10, 20, 30]
list text nomes = []

fn total(list int valores) -> int:
    soma = 0
    for valor in valores:
        soma = soma + valor
    soma

fn vazia() -> list int:
    []
```

`list Produto` depende da implementação de models e de coleções de
model; esta aprovação de sintaxe não significa que esteja implementada.
A fronteira HTTP permanece escalar e não recebe nova autoridade.

## Decisões pendentes

- Valores nominais de primeira classe: as assinaturas e as formas de lista
  abaixo foram homologadas em 31/12/2026; construção em posição de
  expressão, cópia por atribuição e eventual reatribuição ainda pendentes.
  [Construção local por indentação](F6D_1_MODEL_INSTANCES.md) tem recorte
  próprio; nenhuma forma alternativa de construção foi aprovada.
- Optional/result: sintaxe local homologada acima; composição nativa com
  listas/models, campos, parâmetros e retornos inteiros e demais formas de
  construção/propagação ainda não implementadas.
- Módulos: superfície homologada acima; integração de filesystem/CLI,
  manifesto e gates de produção ainda abertos.
- Contratos e JSON compostos públicos, política de estado em memória,
  bindings HTTP e gate de segurança.

A aprovação das palavras-chave não homologa automaticamente operadores,
novos efeitos, mutabilidade, acesso externo, sintaxes de construção
ainda não decididas ou política pública. G1/G2 compostos e G5a continuam
abertos até as entregas e gates correspondentes.

Atualização do autor: `fail` substitui integralmente `err` na construção de
`result`; `ok`, `is_ok`, `value` e `error` permanecem. Não há alias legado.

## Decisões adicionais — 31/12/2026

O autor aprovou expressamente parâmetros e retornos de model inteiro:

```abs
fn consultar(Produto produto) -> Produto:
    return produto
```

A construção continua exclusivamente por bloco indentado, e campos
continuam imutáveis. O autor também aprovou as seguintes formas de lista:

```abs
list Produto produtos = []
list Produto catalogo = [produto1, produto2]
catalogo[0]
for produto in catalogo:
    show produto.nome
```

Aprovação da forma não significa execução já implementada. O solver,
o runtime e os contratos precisam preservar a identidade nominal,
inclusive de listas vazias; rejeitar tipos incompatíveis e não ampliar
a autoridade. Não se homologou mutação, escrita por índice, construção
inline nem import de tipos nominalmente qualificados.

## Decisões adicionais — assinaturas de listas e bindings de retorno

Autor aprovou expressamente em 31/12/2026:

```abs
fn listar(list Produto produtos) -> list Produto:
    return produtos

Produto outro = consultar(produto)
```

A atribuição acima é criação de um binding imutável a partir de um retorno
de função, não construção de campos por expressão nem reatribuição de um
binding existente. A construção nova continua exclusivamente indentada.
A lista nominal em assinatura exige anotação explícita, identidade exata
e retorno nominal com `return`. Sem mutação ou inferência nominal implícita.
