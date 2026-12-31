# F6d.4 — Contrato candidato sobre o RPC local

31/12/2026. O autor escolheu seguir o plano mestre/roadmap/B06 pelo caminho
A: contrato candidato sobre o RPC local atual, sem REST agora e sem redefinir
G5a para fechar no papel.

Esta fatia **não** declara contrato público estável, não autoriza listener
externo, autenticação, persistência ou deployment e não adiciona sintaxe,
palavra reservada/protegida, método, operador, attribute, DSL ou vocabulário
novo à Absoluta. Attributes/DSL aparecem abaixo somente como comparação
documental.

## Fonte única de verdade

O manifesto Rust confiável que já era conferido no boot saiu de
`crates/absoluta-server/src/http.rs` para
`crates/absoluta-server/src/contract.rs`, sem mudar rotas, assinaturas ou
semântica. O gateway continua rejeitando manifesto incompatível com as
assinaturas checked e com a identidade nominal exata de `estoque.Produto`.

Desse mesmo manifesto são gerados:

- `contracts/f6d4-candidate/openapi.json` — OpenAPI 3.1.0 candidato;
- `contracts/f6d4-candidate/client.ts` — cliente TypeScript candidato.

Regeneração:

```powershell
cargo run -p absoluta-server --example candidate_contract --locked -- openapi
cargo run -p absoluta-server --example candidate_contract --locked -- client
```

Os testes em `crates/absoluta-server/tests/candidate_contract.rs` comparam os
artefatos versionados byte a byte, normalizando apenas CRLF de checkout, com
a geração atual. Mudar rota, schema, variante ou status sem regenerar e
revisar os artefatos quebra o teste.

A geração usa `serde_json = "=1.0.157"`, versão exata já presente no
workspace/lockfile, para o OpenAPI nascer como JSON válido por construção em
vez de concatenação manual de chaves.

## Escopo e fronteira

Versão candidata: `0.1.0-candidate.1`  
ID: `f6d4-produtos-rpc-candidate-1`  
Estado: `candidate-unstable`

Operações candidatas:

| Operação | Corpo posicional | Sucesso HTTP 200 |
|---|---|---|
| `POST /produtos/criar` | `[Produto]` | `{"ok":[Produto]}` ou `{"fail":"..."}` |
| `POST /produtos/listar` | `[]` | `[Produto]` |
| `POST /produtos/atualizar` | `[Produto]` | `{"ok":[Produto]}` ou `{"fail":"..."}` |
| `POST /produtos/excluir` | `[id]` | `{"ok":[Produto]}` ou `{"fail":"..."}` |
| `GET /health` | sem corpo | `{"status":"ok"}` |

As rotas stateless `/produto`, `/catalogo`, `/consulta`, `/resultado` e
`/estoque` continuam existindo na fixture como probes internos do codec e da
ponte checked, mas **ficam fora** do contrato candidato. Publicá-las agora
congelaria instrumentos de teste como se fossem API de produto. É nessas
probes, e não no CRUD candidato, que `optional Produto`/`null` aparece hoje;
por isso `optional` não vira operação candidata nesta fatia.

Binding desta fatia: somente corpo JSON posicional, como tupla
`prefixItems` com `items: false` e aridade exata. Path, query e header não
são contrato ainda. O primeiro parâmetro checked das transições é o snapshot
do host e nunca aparece no wire nem pode ser fornecido pelo cliente.

`Produto` é objeto fechado (`additionalProperties: false`) com `id` inteiro
`int64`, `nome` texto e `quantidade` inteiro `int64`. O codec estrito
continua rejeitando campo ausente, extra ou duplicado, coerção, aridade
errada e variante inválida sem mutar o snapshot.

## Erros

Há duas famílias distintas:

1. **Falha de domínio**: HTTP 200 com `{"fail":"texto"}` nas escritas. O
   snapshot anterior permanece intacto. As mensagens `text` atuais são
   exemplos do comportamento da fixture, **não códigos estáveis**; cliente
   não deve fazer branch por texto exato como se fosse contrato final.
2. **Erro de transporte/execução**: corpo redigido `{"error":"codigo"}`.
   Códigos/status atuais documentados no OpenAPI: `local-only`/`input` 400,
   `route` 404, `method` 405, `request-limit` 413, `media` 415,
   `execution` 422, `internal` 500, `busy`/`not-ready` 503 e `deadline`
   504.

Nenhum código novo de domínio, Problem Details ou mudança de wire foi
inventado nesta fatia. REST, binding path/query/header, códigos estáveis e
Problem Details continuam decisão separada antes de API pública.

Limites e segurança permanecem os da fixture: IPv4 loopback efêmero, corpo
de requisição até 64 KiB, resposta até 256 KiB, um permit de voo, sem auth,
sem CORS/TLS, sem persistência e sem grants novos. O cliente candidato
recusa base URL que não seja `http` em loopback sem credenciais, para não
transformar um contrato local sem autenticação em convite a exposição
externa.

## Cliente TypeScript

`client.ts` exporta `Produto`, `Result<T>`, `ProdutoListResult`,
`TransportError`, `ProdutoClientOptions` e `ProdutoClient` com
`criar/listar/atualizar/excluir`. Ele valida em runtime a forma de
`Produto`, lista e variante exclusiva `ok`/`fail`; `fail` de domínio volta
como valor, enquanto HTTP não-2xx, rede e resposta fora do schema viram
`TransportError` separado.

`contracts/f6d4-candidate/client.test.ts` roda contra a fixture real em
loopback, não contra mock: listar vazio, criar, duplicado como `fail`,
atualizar, listar, excluir inexistente, excluir, JSON inválido como erro de
transporte 400/`input` sem mutação e recusa de base URL externa.

O teste Rust `candidate_client`, na feature `local-http`, sobe a fixture
real em loopback e executa o teste TS com Node; assim a validação existente
da CI cobre o cliente sem mock. `scripts/ci/test_candidate_client.py` é o
atalho manual equivalente a partir do exemplo `domain_http`. O cliente usa
apenas sintaxe TypeScript apagável executável pelo Node 24; não há pacote
npm, dependência de runtime nem promessa de API estável. Limitações
explícitas: a versão do Node segue o ambiente de execução e ainda não há
`tsc` pinado no repositório, portanto a prova atual é execução real +
validação runtime, não uma checagem completa do TypeScript compiler.

## Comparação DX: manifesto × attributes × DSL

Evidência usada: o manifesto Rust atual já é conferido contra assinaturas
checked no boot; a fixture `.abs` atual não tem attributes de rota nem DSL
de API; B06 exige comparação antes de congelar wire público e reserva
sintaxe/versão final ao aceite do autor.

| Critério | Manifesto externo/Rust | Attributes na linguagem | DSL de API |
|---|---|---|---|
| Legibilidade para autor iniciante | Rota e assinatura ficam juntas no host, mas fora do `.abs`; exige ler Rust para mudar exposição | Rota perto da função pode ser mais local, se a forma for simples; risco de virar decoração mágica | Pode ler como declaração de produto, mas cria uma segunda linguagem para aprender |
| Fonte única de verdade | Forte nesta fatia: mesmo manifesto gera boot, OpenAPI e cliente | Forte se checker derivar tudo do attribute; fraco se host também mantiver tabela | Forte se DSL gerar manifesto; fraco se virar arquivo paralelo mantido à mão |
| Risco de divergência | Baixo com geração + snapshot test; boot rejeita assinatura divergente | Baixo/médio: parser, checker, formatter e docs precisam concordar | Médio/alto: gramática, semântica e tooling próprios podem divergir do núcleo |
| Segurança/capabilities | Melhor fronteira atual: cliente não escolhe função, snapshot, orçamento ou grant; operador expõe explicitamente | Attribute não pode virar grant implícito; precisaria provar que só declara, não autoriza | DSL não pode esconder capability, auth ou limite; risco de declaração parecer permissão |
| Tooling | Reusa Rust, testes e geração atuais; editor da linguagem não precisa entender rota ainda | Exige parser/diagnósticos/formatter/LSP e migração de exemplos | Exige parser, diagnósticos, formatter, LSP e versionamento próprios |
| Geração OpenAPI/cliente | Provada nesta fatia a partir do manifesto | Viável depois de sintaxe homologada e AST estável | Viável, mas só depois de a DSL provar que não duplica tipos do núcleo |
| Versionamento | Versão candidata externa pode mudar sem tocar gramática | Attribute vira superfície da linguagem e pede compatibilidade longa | DSL vira produto versionado separado, com custo de compatibilidade próprio |
| Custo de implementação | Menor agora: mover manifesto, gerar artefatos e testar | Médio/alto: sintaxe, parser, checker, docs, exemplos e aprovação do autor | Alto: linguagem nova dentro do projeto |
| Impacto em sintaxe | Nenhum | Direto: exige aprovação prévia de Gabriel | Direto ou indireto: nova gramática/vocabulário exige aprovação |
| Reversibilidade | Alta: candidato pode ser substituído antes de API pública | Baixa depois de usuários escreverem attributes | Baixa depois de projetos dependerem da DSL |

Recomendação desta fatia: **manifesto externo/Rust como fonte do candidato**.
Ele cumpre B06 sem inventar sintaxe, preserva a fronteira de segurança e
produz evidência real de OpenAPI/cliente. Isso não homologa manifesto como
forma final para sempre, nem rejeita attributes/DSL no futuro; qualquer uma
dessas superfícies continua dependendo de proposta concreta e aprovação de
Gabriel.

## Compatibilidade do candidato

Enquanto o estado for `candidate-unstable`, não há promessa pública de
compatibilidade. Mesmo assim, para revisão, são breaking changes do
candidato: remover/renomear rota ou operação, mudar aridade/ordem da tupla,
mudar campo/tipo de `Produto`, trocar variante `ok`/`fail`, mudar status ou
código de transporte, ou passar a aceitar snapshot/binding novo sem nova
versão candidata. Adicionar exemplo ou descrição sem mudar wire não é
breaking. Qualquer breaking exige nova versão candidata e regeneração dos
artefatos no mesmo PR.

## Veredito G5a após esta fatia

| Item G5a | Estado |
|---|---|
| Comparação DX manifesto × attributes × DSL | **Provado documentalmente** nesta fatia, sem homologar sintaxe nova |
| Manifesto público/candidato | **Provado no recorte CRUD**: manifesto Rust é fonte geradora e artefatos são versionados |
| Schema consumível | **Provado**: OpenAPI 3.1.0 com Produto, lista, tuplas, result e erros |
| Versionamento | **Parcial**: versão candidata instável e regra de breaking existem; política pública final não existe |
| OpenAPI candidato | **Provado** para CRUD + health; probes stateless fora por decisão documentada |
| Cliente TS testado | **Provado contra fixture real** em loopback; sem `tsc` pinado ainda |
| Binding/erros canônicos | **Parcial**: corpo posicional e erros atuais estão canônicos para o candidato; path/query/header, códigos de domínio estáveis e Problem Details seguem fora |
| Contrato público estável | **Ausente por desenho**; exige decisão posterior do autor |

Portanto G5a sai de “ausente” para **parcial forte/provado no recorte
candidato**, mas a F6d **não fecha automaticamente**. Ainda faltam revisar
G1/F6d.1, adapter filesystem/CLI de módulos com segurança, composição fora
da família finita homologada e a decisão de contrato público/REST antes de
exposição externa. O site público da documentação continua intocado até a
F6d fechar de verdade.
