# F6d.3b — CRUD de Produto em memória no fixture local

31/12/2026. Fatia aprovada pelo autor sobre a F6d.3a. O host Rust guarda um
snapshot `list Produto` por instância do gateway/fixture; as regras e a
transição continuam em `.abs`. Nenhuma sintaxe, palavra protegida, método,
operador ou vocabulário novo da linguagem foi adicionado.

## Arquitetura

- Estado inicial: lista vazia, isolada por instância.
- Escrita: o host entrega uma cópia do snapshot atual e o comando a uma
  função `.abs` pura que devolve `result list Produto text`.
- `ok(nova_lista)`: depois de validar e codificar a resposta completa e de
  confirmar cancelamento/deadline, o host substitui o snapshot inteiro pelo
  candidato.
- `fail(texto)`: resposta de domínio HTTP 200; snapshot anterior intacto.
- Erro de JSON, execução, cancelamento, deadline ou codificação/limite de
  resposta: nenhuma publicação parcial.
- Leitura: a função `.abs` `listar` recebe uma cópia do snapshot consistente;
  o retorno é codificado sem publicar estado.
- Concorrência: o gateway exige acesso exclusivo (`&mut self`) e o fixture
  HTTP mantém o gateway em um único worker síncrono atrás de um único permit
  de voo. Ler snapshot → executar transição → codificar → publicar é
  serializado; conexões excedentes recebem o `503 {"error":"busy"}` já
  existente e podem tentar novamente. Não há lost update entre transições
  aceitas nem leitura de snapshot parcial.
- As rotas stateless anteriores da fixture de domínio continuam no mesmo
  worker e com os mesmos limites.

O manifesto Rust distingue rotas stateless, transições e listagem de
snapshot somente como fiação do host. Para transição, a assinatura checked é
`(list Produto, comando) -> result list Produto text`; para listagem,
`(list Produto) -> list Produto`. O cliente nunca fornece o snapshot, nome de
função ou orçamento. Todas as rotas stateful precisam compartilhar exatamente
a mesma identidade nominal do model da lista; forma divergente reprova o boot.

## Rotas e contratos

Todas são `POST`, `Content-Type: application/json`, argumentos posicionais no
codec JSON estrito existente. Não é REST, OpenAPI ou contrato público estável.

| Rota | Corpo | Resposta de sucesso |
|---|---|---|
| `POST /produtos/criar` | `[{"id":1,"nome":"caderno","quantidade":4}]` | `{"ok":[{"id":1,"nome":"caderno","quantidade":4}]}` |
| `POST /produtos/listar` | `[]` | `[{"id":1,"nome":"caderno","quantidade":4}]` |
| `POST /produtos/atualizar` | `[{"id":1,"nome":"caderno","quantidade":7}]` | `{"ok":[{"id":1,"nome":"caderno","quantidade":7}]}` |
| `POST /produtos/excluir` | `[1]` | `{"ok":[]}` |

Falha de domínio nas escritas:

```json
{"fail":"produto duplicado"}
```

Validações em `.abs`, sem trim inventado:

- `id` positivo;
- `nome` diferente de `""`;
- `quantidade >= 0`;
- criar com id duplicado retorna `fail`;
- atualizar/excluir id inexistente retorna `fail`;
- capacidade máxima de 1.000 produtos;
- limites existentes de corpo, resposta, texto, lista, passos e ledger.

JSON com campo ausente, extra ou duplicado, tipo/coerção errada, aridade
errada ou variante inválida continua rejeitado pelo codec estrito, sem mutar
o snapshot e sem ecoar dados do cliente no erro.

## Evidência

Testes novos:

- gateway stateful: CRUD entre requisições, isolamento entre instâncias,
  duplicado, inexistente, validações, JSON inválido, capacidade
  1.000 → rejeição do 1.001º, cancelamento, deadline, limite de resposta,
  falha de execução e boot com forma stateful errada;
- HTTP com TCP real em loopback: CRUD ponta a ponta, persistência na mesma
  instância, isolamento entre servidores, falhas sem mutação e escritas
  concorrentes serializadas sem lost update, com retry somente do `busy`
  já existente;
- regressões das rotas stateless de domínio, codec, transições puras e
  servidor `local-http`.

## Fora do escopo

Sem persistência, autenticação/autorização, listener externo, capability de
armazenamento, estado global mutável na linguagem, REST/OpenAPI/Problem
Details, Decimal, erro nominal, novas dependências, grants ou release. O
snapshot vive só na memória da instância e some no shutdown. F6d.1, G1/G2
composto e G5a continuam abertos até revisão com evidência própria; esta
fatia não fecha F6d inteira.

## Execução local

```powershell
cargo run -p absoluta-server --features local-http --example domain_http --locked
```

Use somente a porta efêmera de loopback impressa. Enter encerra com drain e
join do worker.
