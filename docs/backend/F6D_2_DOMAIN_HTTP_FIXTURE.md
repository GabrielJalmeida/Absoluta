# F6d.2b — contrato HTTP local de domínio

Fixture opt-in separado; não é API pública estável, servidor de produção ou acesso externo. O operador inclui estoque fictício em .abs, as requisições trazem exclusivamente dados JSON posicionais. Manifesto independente verifica nome exato, identidade e campos/tipos dos modelos, variantes e aridade dos exports checked antes de publicar endereço. Gateway escalar anterior continua separado.

Rotas POST: /produto (model), /catalogo (lista), /consulta (optional), /resultado (result de lista), /estoque (decisão real do código .abs fictício: ok do produto se quantidade positiva, fail com texto caso contrário). GET /health. Campos id int, nome text, quantidade int. JSON estrito conforme homologação; erros de ingresso redigidos. `fail` é resultado de domínio HTTP 200, distinto de falha de execução. Na fatia original não havia mutação de inventário nem DB; a [F6d.3b](F6D_3B_MEMORY_CRUD.md) acrescenta snapshot em memória e rotas CRUD locais sem alterar estas rotas stateless.

O mesmo supervisor existente possui listener IPv4 loopback efêmero, uma permissão de execução, oito conexões, deadline original e controle, framing/headers e encerramento com join. Nenhuma dependência, grant, limite maior ou executor novo. Cinco testes novos (manifesto, dispatch e TCP real); CI pendente. Sem autorização para deployment, autenticação, efeitos externos ou CRUD persistente.

## Execução local (após CI verde)

```powershell
cargo run -p absoluta-server --features local-http --example domain_http --locked
```

Use somente a porta efêmera informada. Envie, por exemplo, `[{"id":1,"nome":"caderno","quantidade":4}]` para POST /estoque com Content-Type application/json. Enter encerra o servidor após drain e join. Este exemplo não recebe código ou endereço de bind por parâmetros.
