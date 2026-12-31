# F6d.1b.1 — Declaração de modelos e valores internos

Checkpoint em desenvolvimento, 30/12/2026. O PR #52 integrou as listas
explícitas à main `8ef811d`, após preflight 52851417830, CI
52851989471 (15/15), E3 52851989453 (2/2) e distribuição 52851989445 (3/3).

## Escopo

O autor homologou a palavra `model`, campos tipados com prefixo de tipo,
construção por campos nomeados sem parênteses, acesso por ponto e campos
inicialmente imutáveis. Este checkpoint implementa somente a declaração:

```abs
model Produto:
    int id
    text nome
    int quantidade
    list text etiquetas
```

O cabeçalho é contextual (não transforma `model` em token reservado
global); a declaração não é uma função nem uma instância e não tem
efeito de execução. Lexer existente, parser, AST, lowering, registro
de nomes e checked metadata mantêm o esquema. A anotação de campo é
exata, sem a exceção legada de bindings escalares/listas. Campos
escalares das quatro famílias e listas homogêneas escalares são o
recorte inicial; não aceita default, aninhamento nem tipos ainda não
implementados.

## Identidade e limites

- Registro por programa, nome único, sem conflito com função, builtin
  ou prefixos de tipos. Variáveis/argumentos/iteração não sombreiam os
  modelos declarados no mesmo programa.
- Declarações no topo; nomes de campo únicos no respectivo modelo.
- Limites técnicos iniciais: 256 modelos por programa, 64 campos por
  modelo; mantêm trabalho e alocações previsíveis. Não são política de
  produção definitiva.
- Metadados somente leitura. ModelId é índice local, não identidade
  global; objetos internos vinculam-se por referência ao esquema de
  origem, não por coincidência de nome ou shape.

## Preview Rust-only

`backend_model::ModelValue::construct_named`: valores owned,
fornecidos por nome, reordenados pelo esquema. Falha fechada por
duplicação, ausência, campo extra ou tipo incompatível. Valida também
cada item de listas, limites individuais e agregados de texto/listas
em todas as entradas, e cancellation/deadline via o mesmo DataBudget.
Nenhum conteúdo de campo no Debug ou nos erros; leitura por
referência, tipo de origem preservado. Não há execução do modelo, codec
de models ou integração HTTP.

## Gates e próximos passos

Testes cobrem persistência dos metadados, rejeições, ordem, tipos,
isolamento nominal, limites, cancelamento e regressões da linguagem.
Preflight 52867056249: Windows e Linux verdes, 1865 execuções aprovadas por SO (3730 no total), dois ignorados preexistentes por SO. Testes default e experimental, release direcionado, fmt e Clippy verdes. Os SHA256 dos dez arquivos formatados coincidiram nos dois SOs e nos arquivos preparados para publicação. CI/distribuição/E3 integral ainda necessários antes do merge.

A construção por código `.abs`, `produto.nome` no avaliador,
`list Produto`, passagem/retorno de tipos nominais e optional/result
continuam não implementados. Type::ALL e o solver de inferência
permanecem inalterados neste checkpoint. Próximo: especificar a forma
exata da construção com o autor (ele solicitou mais discussão antes de aprová-la, em especial coerência com a linguagem); implementar integração nominal no
checker e runtime em fatias, depois listas de modelo e os demais tipos.
Módulos locais e contratos HTTP compostos aguardam suas etapas.
G1/G2 compostos e G5a permanecem abertos; nenhuma alteração de grants,
wire, estado público, dependências ou efeitos externos.
