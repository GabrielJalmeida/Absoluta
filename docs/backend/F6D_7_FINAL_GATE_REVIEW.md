# F6d.7 — revisão final dos gates e fechamento local da F6d

Data: 31/12/2026
Decisão E aprovada pelo autor em 31/12/2026, depois das decisões A–D.

Veredito: **F6d fechada no recorte local aprovado.** Este fechamento não
declara contrato público estável, não autoriza exposição externa e não apaga
as fronteiras abaixo. Contrato público/REST, binding de path/query/header,
códigos de erro estáveis, Problem Details e versionamento final continuam
bloqueando exposição externa e exigem decisão própria antes de qualquer API
pública.

## O que A–D entregaram

- **A — construção em bloco indentado:** somente `return Produto:` e
  `produtos.add Produto:`, mantendo a construção indentada com nome como forma
  principal. Construção parentizada, posicional ou escondida em outro contexto
  continua rejeitada.
- **B — cópia e reatribuição por valor:** `Produto copia = caderno`,
  `list Produto outra_lista = produtos` e reatribuição do valor inteiro, sem
  aliasing, sem `.copy()`, com tipo nominal exato, campos imutáveis e custo no
  ledger.
- **C — composição finita:** campo model, `list` de model, optional de
  escalar/model/lista, leitura encadeada somente leitura, erro nominal em
  `result` (`result list Produto ErroProduto`, `error(r).codigo`), domínio e
  codec JSON estrito aninhados. Fora do recorte, por decisão: `optional
  optional`, `list list`, `result` como campo, recursão de model, propagação
  automática e igualdade estrutural de model/lista.
- **D — topo da raiz:** `absoluta run app.abs` executa somente o topo do
  arquivo raiz; `use` nunca executa módulo importado, que continua só com
  declarações; `check` confere sem executar; policy/efeitos/capabilities são
  preflight. Nenhum comando, flag, palavra ou função de entrada nova.

## Matriz final

| Critério | Evidência | Estado |
|---|---|---|
| G1 tipos de domínio | Models, listas nominais, optional/result, campos compostos finitos, erro nominal, construção A, cópia B e identidade nominal entre módulos executam com testes positivos/negativos e CRLF | **Provado no recorte finito aprovado** |
| G2 contrato checked e codec | Dispatch nominal, JSON estrito sem coerção em todos os níveis, campo extra/ausente/duplicado e variante inválida rejeitados, optional como `null`, result como variante exclusiva, orçamento/ledger aninhados | **Provado no recorte finito** |
| CRUD em memória | Criar/listar/atualizar/excluir Produto; `fail` não publica snapshot; capacidade e validações em `.abs` | **Provado** |
| Estado/concorrência/isolamento | Worker único, um permit de voo, `busy`, isolamento entre instâncias, cancelamento/deadline/limite sem publicação parcial | **Provado para fixture local** |
| Módulos e CLI | Adapter filesystem contido F6d.5, `check` sem executar, `run` só do topo da raiz, importado só com declarações, privado/ciclo/ausente rejeitados, policy preflight | **Provado no recorte local contido** |
| G5a contrato candidato | Manifesto Rust conferido no boot gera OpenAPI 3.1 candidato e cliente TS testado contra a fixture; geração sabe emitir campo composto e erro nominal quando entrarem no candidato | **Provado como candidato instável** |
| Rotas/parâmetros/erros públicos | Candidato é RPC local posicional só no corpo JSON; probes stateless ficam fora; falha de domínio do candidato continua `text` | **Bloqueia exposição externa** |
| Segurança da fronteira | Loopback IPv4 efêmero, sem listener externo, autenticação, persistência ou grants novos | **Provado para fixture; não autoriza exposição** |

## Fronteira que continua bloqueando exposição externa

Nada nesta fase homologa:

- contrato público estável ou versionamento final;
- REST, binding de path/query/header ou Problem Details;
- códigos de domínio estáveis no contrato candidato;
- autenticação/autorização, persistência, deploy ou tráfego não confiável;
- simulação de projeto multiarquivo;
- composição além da família finita aprovada em C.

Esses itens pertencem às fases/decisões seguintes (F6e persistência, F6f
segurança web, F6g operação/deploy e decisão separada de contrato público),
não a um fechamento silencioso da F6d.

## Evidência executada

Com Rust 1.100.1, sobre a árvore final A–D:

- Core direcionado A–D: construção em bloco 6, cópia/reatribuição 4, campos
  compostos 6, domínio/codec composto 4, erro nominal 3, wrappers nominais 6
  e projeto de módulos 11 testes aprovados.
- CLI de projeto: 8 testes aprovados, incluindo `run` do topo da raiz,
  `check` sem executar, importado com topo rejeitado, privado, policy sem
  console negada antes de executar e CRLF.
- Servidor `local-http`: HTTP de domínio 5, contrato candidato 3, cliente TS
  contra fixture real 1 e CRUD stateful 6 testes aprovados.
- `cargo fmt --all -- --check`, `git diff --check`, Clippy workspace
  `--all-targets -D warnings` e `cargo test --workspace` aprovados em cada
  subfatia; CI do head exato verde em cada PR mergeado da sequência.

## Próximo passo

F6e — persistência, com proposta comparada, SQL parametrizado, migrations e
transação com rollback provado, antes de qualquer exposição externa. O site
público da documentação só é atualizado depois deste fechamento, portando o
conteúdo novo para a versão verdadeira da Vercel, com anonimização, inglês
principal e opção PT-BR preservados.
