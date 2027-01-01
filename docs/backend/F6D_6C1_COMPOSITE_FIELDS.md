# F6d.6c1 — campos compostos finitos

Checkpoint da decisão C aprovada pelo autor em 31/12/2026, primeira subfatia.

## Superfície aprovada

```abs
model Pedido:
    int id
    Cliente cliente
    list Produto itens
    optional text observacao
    optional Produto produto_principal
    optional list Produto brindes
```

Construção continua somente indentada, com nome, em `return Pedido:` ou
`pedidos.add Pedido:`:

```abs
Pedido pedido:
    id: 100
    cliente: ana
    itens: [caderno, caneta]
    observacao: "Entregar cedo"
    produto_principal: caderno
    brindes: none
```

Leitura encadeada é somente leitura:

```abs
show pedido.cliente.nome
show pedido.itens[1].nome
show len(pedido.itens)
for item in pedido.itens:
    show item.id
show has(pedido.observacao)
show value(pedido.produto_principal).nome
```

## Regras

- Identidade nominal exata, inclusive entre módulos: mesmo nome em outro módulo é outro tipo.
- Cópia e reatribuição por valor da F6d.6b continuam profundas e sem aliasing para valores compostos.
- Campos continuam imutáveis; `pedido.cliente.nome = ...` e `pedido.itens.add(...)` são rejeitados.
- Profundidade de composição de models limitada a 32; cópia cobra passos, textos e itens de lista no ledger existente.
- Fora desta subfatia: `optional optional`, `list list`, `result` como campo, recursão direta/indireta de model, propagação automática, construção parentizada e igualdade estrutural.
- Backend domain/codec/OpenAPI/cliente para tipo composto e erro nominal em `result` são subfatias seguintes da decisão C.
- F6d continua aberta; site público da documentação intocado.
