# F6d.6c3 — erro nominal em `result`

Última subfatia da decisão C aprovada pelo autor em 31/12/2026.

## Superfície aprovada

```abs
model ErroProduto:
    text codigo
    text mensagem

fn buscar(int id) -> result list Produto ErroProduto:
    if id <= 0:
        ErroProduto invalido:
            codigo: "id_invalido"
            mensagem: "id deve ser positivo"
        result list Produto ErroProduto resposta = fail(invalido)
        return resposta
    ...
```

- `result Produto ErroProduto` e `result list Produto ErroProduto` preservam a
  identidade nominal exata do erro; outro model estruturalmente igual não serve.
- `error(resposta).codigo` e `error(resposta).mensagem` usam a leitura
  encadeada somente leitura da F6d.6c1.
- A forma legada `result ... text` continua válida ao lado da nominal.
- Construção do erro usa somente construção indentada com nome e as formas da
  decisão A; nenhuma construção parentizada nova.
- Sem propagação automática: quem recebe o `result` decide com `is_ok`,
  `value` e `error`, como antes.

## Fronteira de domínio e JSON

- Export de domínio aceita parâmetro/retorno com erro nominal.
- Codec JSON estrito usa a variante exclusiva existente:
  `{"fail":{"codigo":"sem_estoque","mensagem":"Sem estoque"}}`.
  `fail` como texto é rejeitado quando o erro declarado é nominal, e campo
  extra/ausente/duplicado ou tipo errado no erro também são rejeitados.
- A fixture HTTP local ganhou a rota stateless de probe `/resultado-erro`,
  fora do contrato candidato.
- Manifesto/OpenAPI/cliente sabem gerar schema/interface do erro nominal
  quando ele entrar no contrato candidato. O candidato atual continua só o
  CRUD de `Produto` com falha `text`, instável; nenhuma rota candidata nova
  foi publicada e nenhum contrato público estável foi declarado.

Com C1, C2 e C3, a decisão C fica implementada no recorte aprovado. A F6d
continua aberta até D e a revisão final E; o site público da documentação
permanece intocado.
