# F6d.1h — Assinaturas de listas nominais e bindings de retorno

**Estado verificado em 31/12/2026:** PR #60 integrado: merge `9fdeb1b`, CI 52966862061 (15/15), E3 52966862108 (2/2), distribuição 52966862092 (3/3); pós-merge verde. Veja o [checkpoint de retomada](F6D_HANDOFF_2026-12-31.md); referências a CI pendente abaixo são históricas.

31/12/2026. Base PR #59 integrada à main `b45719b`, CI 15/15,
E3 2/2, distribuição 3/3, pós-merge verdes. Autor aprovou estas duas formas.

```abs
model Produto:
    int id
    text nome

fn consultar(Produto produto) -> Produto:
    return produto

fn listar(list Produto produtos) -> list Produto:
    return produtos

Produto produto:
    id: 1
    nome: "Notebook"

Produto outro = consultar(produto)
list Produto catalogo = [produto, outro]
```

## Engenharia

- O parser separa assinatura de lista nominal de lista escalar. O
  resolvedor consulta o modelo no módulo da declaração, e o checker
  valida identidade exata; o solver continua sem inferir assinaturas
  nominais não anotadas. Type::ALL conserva os tipos iniciais.
- Um parâmetro de lista nominal habilita leitura estática por índice e
  iteração imutável sobre o binding. Retorno da lista usa `return`, sem
  modificar a gramática de retorno escalar/lista escalar.
- Cópia de lista inteira apenas na transferência entre frames/retorno,
  cobrando itens externos, campos, listas internas, texto e passos no
  ledger único. Indexação de retorno temporário move o item e libera os
  demais com checkpoints. Indexação local e iteração continuam diretas.
- `Produto outro = consultar(produto)` recebe um valor de função já
  construído, com identidade exacta e publicação após sucesso. Não
  habilita alias de variável, mutação, atribuição inferida ou construção
  inline. Campos, bindings e parâmetros nominais continuam imutáveis.
- Contrato de domínio checked representa a lista nominal, inclusive vazia.
  A fronteira CompoundBundle/HTTP anterior continua recusando novos tipos.

## Evidência

Sete testes de integração para identidade em assinatura/contrato,
transferência de listas, iteração, lista vazia, modelo retornado,
limites agregados e rejeição de formas/tipos não aprovados. CI pendente.

## Fora do escopo

Sem novos formatos HTTP, grants, dependências, release ou fechamento de
F6d.1/G1/G2 composto/G5a. Wrappers compostos, entrada/saída nominal do host,
mapeamento de contrato HTTP e CRUD ainda separados.
