# F6d.1f — Assinaturas nominais de funções

## Escopo homologado

```abs
model Produto:
    int id
    text nome

fn consultar(Produto produto) -> Produto:
    return produto

fn ler(Produto produto) -> text:
    produto.nome

Produto produto:
    id: 7
    nome: "Notebook"

show ler(consultar(produto))
```

Autor homologou parâmetros e retornos nominais explícitos, mantendo
a construção por indentação e campos imutáveis. O retorno de model usa
`return`; funções tipadas de retorno escalar/lista mantêm a forma anterior
de expressão final. A resolução da anotação ocorre no módulo da função
e preserva identidade nominal exata; o solver não infere tipos nominais
para assinaturas sem anotação. Model continua fora de Type::ALL.

## Engenharia e segurança

- A representação nominal de F6d.1e passa por argumentos e retornos.
  A cópia do valor inteiro valida seus campos, cobra passos, textos e
  itens de lista no mesmo ledger; alocação limitada ao esquema, com
  checkpoints e limpeza cooperativa. Cada frame tem seu próprio slot.
- O checker compara identidade de esquema, rejeita model de outro tipo
  mesmo com campos idênticos, atribuição de instância inteira, impressão,
  escrita em campo e demais operações não homologadas. Construção segue
  a ordem e as regras de escopo da etapa anterior.
- O contrato de domínio pode representar a assinatura nominal, mas a
  fronteira anterior de invocação escalar/lista não admite model. Chamadas
  internas autorizadas entre módulos transferem valores; não há nova
  autorização de exportação, efeito ou formato HTTP.
- O AST experimental separa anotações de assinatura e de dados. Nomes
  desconhecidos em assinaturas agora são diagnosticados na resolução
  em vez do parser. Não é uma nova sintaxe válida.

## Evidência pretendida

Oito testes de integração dirigidos: sintaxe e tipo checked; passagem de
model e retorno; criação em frames repetidos; identidade nominal; casos
negativos; limites de cópia; metadados e rejeição do host escalar; chamadas
entre módulos com entrada escalar autorizada. CI Windows/Linux 52913710494 (15/15), E3 52913710426 (2/2) e distribuição 52913710400 (3/3) verdes; PR #58 integrado em `5ae370b`. Pós-merge CI 52946941444 em execução e distribuição 52946941399 verde.

## Fora do escopo

Listas de models (já homologadas), atribuição de retorno a novo binding,
wrappers de primeira classe, modelos aninhados, entrada/saída nominal no
host, contrato HTTP composto, CRUD e deploy permanecem pendentes. Sem
fechamento de F6d.1/G1/G2/G5a, nova dependência ou release.
