# F6d.1a.2 — Anotações explícitas de listas

Autor confirmou `list int numeros = [10, 20, 30]`, preservação da
sintaxe anterior e prefixo em assinaturas. Ver
[decisões de superfície](F6D_1_SURFACE_DECISIONS.md).
Esta entrega usa exclusivamente tipos de elemento já existentes.

## Uso

```abs
list int numeros = [10, 20, 30]
list text nomes = ["Ana", "Pedro"]
list float precos = [1.25, 2.5]
list bool flags = []
int legado = []
inferida = [1, 2]

fn somar(list int valores) -> int:
    total = 0
    for n in valores:
        total = total + n
    total

fn eco(list int valores) -> list int:
    valores

fn vazia() -> list int:
    []

show somar(numeros)
show eco([])
show vazia()
```

Saída esperada: 60, [], []; o comportamento anterior de listas,
cópias, indexação, for e limites é preservado. As regras de funções
avançadas continuam as mesmas (parâmetros todos anotados, seta e
expressão final). `list` é prefixo contextual, não novo token reservado
globalmente; `list = 7` e funções de nome list existentes continuam
possíveis. Na declaração explícita não aceitar escalar em vez de lista,
tipo de elemento incorreto ou coerção. Listas aninhadas, modelos,
optional e result não entram nesta entrega.

## Implementação

- AST, lowering e resolução transportam TypeAnnotation::Scalar/List,
  enquanto ask e tipos de colunas continuam ScalarType. TypeAnnotation
  é representação de anotação, não um tipo novo do runtime.
- Parser reconhece list ELEMENT NAME = e list ELEMENT em assinaturas;
  conserva prefixo escalar contextual e diagnósticos por span.
- Inferência aplica exatamente o domínio List<Scalar> para list e
  mantém a regra legada scalar-ou-list para a antiga anotação de binding.
  O universo de nove tipos de assinatura não cresce; não há novo solver.
- Checker fornece contexto de elemento à lista vazia, aceita somente
  lista do elemento anotado, mantém regras anteriores de atribuição
  e verificação de argument/return. O avaliador e ledger não sofrem
  alterações nesta fatia.
- A função lista anotada pode ser verificada e invocada por
  CompoundBundle e pelo codec interno de F6d.1a mesmo sem chamada de
  inferência no topo. Não promove a lista para HTTP; ScalarContract
  continua recusando a lista na fronteira escalar.

## Gate

Sete testes novos: quatro famílias, lista vazia e inferida, compatibilidade
do identificador list, declaração e assinatura explícitas, roundtrip
codec/compound, coerção e tipos/retornos errados, construções futuras
recusadas. Preflight em Windows/Linux: core debug integral, Clippy,
regressões default/experimental debug/release; CI integral, E3 e
distribuição antes do merge.

## Próximo checkpoint

Modelos nominais, construção por campos nomeados sem parênteses e
`list Produto`: exigem projeto de extensão do sistema de tipos além
do universo finito atual. Não introduzir Type::Model em uma bitmask
de tamanho fixo sem projeto de IDs, inferência e recursos. Optional
e result não foram implementados; a representação de ausência/erro,
construção e tratamento precisam de decisão própria. Módulos locais
mantêm `use estoque` como decisão de superfície, sem efeito nem
importação externa implícita.
