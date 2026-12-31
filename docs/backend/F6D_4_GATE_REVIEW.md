# F6d.4 — Revisão de gates e bloqueio de fechamento

Data: 31/12/2026  
Base revisada: `main` em `c05655a22d9a3b5d01ab29678f1378b86c17aa6c`  
Veredito: **F6d não fechada nesta revisão.**

O CRUD local em memória está provado. Isso não basta para declarar a fase
fechada sem apagar critérios que os próprios documentos atribuíram à F6d:
o contrato público candidato de G5a ainda não existe, a integração de
módulos com filesystem/CLI continua ausente e parte da composição de tipos
permanece fora da família finita homologada. Fechar agora transformaria uma
fixture RPC local experimental em contrato de API por omissão.

## Fontes do critério

- `docs/ROADMAP_BACKEND.md`: F6d entrega rotas, parâmetros, JSON, contratos
  tipados, validação, tratamento de erros, documentação de contrato e testes
  de API; o gate pede CRUD fictício inicialmente em memória e contratos
  testados, inclusive entradas inválidas e compatibilidade.
- `docs/backend/F6C_6_GATE_REVIEW.md`: G1 completo e G2 composto são
  pré-requisitos da F6d.1; B06/B09/G5a-b, manifesto público, módulos,
  versionamento, schema, OpenAPI/cliente TS e DX foram atribuídos à
  F6d.1–2, sem congelar o wire escalar local.
- `docs/adr/backend/B06-api-contract.md`: G5 e wire público não estão
  homologados; F6d/E1/E7 deve comparar manifesto com attributes/DSL por
  evidência de DX, definir binding de campos, regras de erro e contratos
  canônicos, gerar OpenAPI candidato 3.1.x e cliente testado. Versão final e
  sintaxe exigem aceite do autor.
- `docs/backend/F6D_1_SURFACE_DECISIONS.md`: construção em expressão, cópia
  por atribuição, reatribuição, composição adicional de optional/result,
  integração filesystem/CLI de módulos, contratos públicos e bindings HTTP
  foram registrados como pendentes; entregas posteriores cobriram apenas
  parte dessa lista.
- Decisão do autor em 31/12/2026: RPC local antes de REST; REST/OpenAPI/
  Problem Details como decisão separada antes de API pública. Qualquer
  sintaxe, método, operador, forma de bloco ou vocabulário novo exige
  aprovação prévia.

## Matriz

| Critério | Evidência atual | Estado | Risco de fechar agora | Correção mínima sem sintaxe nova |
|---|---|---|---|---|
| G1: model, lista nominal, optional/result nominais em assinaturas, bindings e execução | Testes de models, listas, wrappers, dispatch e transições; família finita `Produto`, `list Produto`, `optional Produto`, `optional list Produto`, `result Produto text` e `result list Produto text` executa e preserva identidade nominal | **Parcial**: provado no recorte homologado, não como composição geral | Declarar G1 completo esconderia ausência de model/optional/result aninhados em campos, wrapper aninhado, erro nominal e propagação automática | Registrar o recorte finito como fronteira explícita ou abrir fatia própria para cada composição, com aprovação do autor quando houver superfície nova |
| F6d.1: construção, cópia e reatribuição de valores nominais | Construção indentada, binding imutável a partir de retorno, parâmetros/retornos inteiros, `add`, escrita por índice e `remove` homologados | **Parcial** | Usuários esperariam construção em expressão, cópia por atribuição comum e reatribuição geral que não foram homologadas | Manter pendências nomeadas; não inventar forma nova nesta revisão |
| F6d.1: módulos `use`, `pub fn`, privacidade, ciclos e identidade entre módulos | `ModuleProject` no Core, chamadas qualificadas, allowlist do host e testes de projeto local | **Parcial** | A linguagem parece ter projeto executável pelo CLI, mas o adapter nativo de diretório/CLI e sua revisão de segurança não existem | Implementar adapter de diretório contido e superfície de CLI aprovada, com testes de symlink, escape da raiz, limites, ciclos e privacidade nos dois sistemas |
| G2 composto: contrato checked, dispatch nominal, codec JSON estrito e fixture HTTP | Manifesto Rust conferido no boot; JSON sem coerção, campo ausente/extra/duplicado, variante inválida e aridade errada rejeitados; optional como `null`; result como variante exclusiva | **Provado no recorte finito** | Baixo, desde que não seja vendido como wire público estável | Preservar testes e declarar a fronteira experimental |
| CRUD fictício em memória | Criar, listar, atualizar e excluir Produto; duplicado/inexistente/inválidos retornam `fail`; capacidade de 1.000; snapshot só publica em `ok` codificado dentro do deadline | **Provado** | Baixo | Nenhuma correção necessária nesta revisão |
| Estado, concorrência e isolamento | Gateway exclusivo em worker único, um permit de voo, `busy` para excedentes, isolamento entre instâncias, cancelamento/deadline/limite sem publicação parcial | **Provado para fixture local** | Não prova concorrência de servidor de produção nem persistência | Tratar produção em F6e/F6g, sem rebaixar o resultado local |
| Rotas, parâmetros, validação e erros da F6d | Rotas RPC `POST` com argumentos posicionais; `Content-Type` conferido; status e erros de transporte redigidos; falha de domínio é HTTP 200 com `{"fail":"..."}` | **Parcial** | Não há binding de path/query/header, códigos de domínio estáveis, Problem Details nem regra pública de compatibilidade; mensagens `text` virariam contrato por acidente | Decidir contrato candidato antes de publicar schema/cliente |
| Documentação de contrato e compatibilidade | `F6D_2_DOMAIN_HTTP_FIXTURE.md` e `F6D_3B_MEMORY_CRUD.md` documentam a fixture; testes cobrem entradas inválidas e manifesto incompatível | **Parcial** | Documentação interna não é schema consumível nem política de versionamento/compatibilidade | Gerar schema/OpenAPI candidato e testes de compatibilidade depois da decisão de contrato |
| G5a: manifesto público, schema, versionamento, OpenAPI, cliente TS e comparação DX | Existe manifesto Rust interno confiável; não existe manifesto público, schema publicado, versão de contrato, OpenAPI, cliente TS testado nem comparação manifesto versus attributes/DSL | **Ausente** | Fechar apagaria o critério central que impedia congelar o wire local | Executar a fatia de contrato escolhida pelo autor; attributes/DSL exigiria aprovação de sintaxe se sair do papel |
| Segurança da fronteira atual | Loopback IPv4 efêmero, sem listener externo, autenticação, persistência, grants novos ou código do cliente | **Provado para fixture** | Não autoriza exposição externa | Manter bloqueio até F6f/F6g |

## Evidência executada nesta revisão

Com Rust 1.100.1, sobre a base acima:

- Core direcionado: 115 testes aprovados nas suítes de listas explícitas,
  models, instâncias, assinaturas, listas nominais, wrappers locais/nominais,
  projeto de módulos, contratos de domínio, ponte checked, dispatch nominal,
  codec de domínio e transições de lista.
- Servidor com `local-http`: 2 testes de gateway de domínio, 5 de HTTP de
  domínio com TCP real e 6 de estado/CRUD aprovados.
- Nenhuma alteração de código foi necessária para reproduzir esses gates.
  A lacuna restante é de contrato e integração, não uma regressão escondida
  do CRUD.

## Decisão de contrato que falta

Os documentos não permitem tratar a fixture RPC atual como contrato público
estável. Também não exigem REST imediatamente: o autor já aprovou RPC local
antes de REST e decisão separada antes de API pública. O bloqueio é escolher
como cumprir G5a sem fingir que essa decisão já foi tomada.

### Opção A — contrato candidato sobre o RPC atual, recomendada

Manter o manifesto externo/Rust como fonte, comparar por escrito manifesto,
attributes e DSL, e gerar OpenAPI 3.1 candidato apenas para as rotas RPC
locais, com schema de Produto, tuplas posicionais, variantes `ok`/`fail`,
erros de transporte, versão candidata explicitamente instável e cliente TS
testado contra a fixture. REST e Problem Details continuam decisão separada
antes de API pública.

Vantagem: cumpre a evidência pedida por B06 sem sintaxe nova e sem reescrever
o CRUD. Custo: OpenAPI descreve um RPC posicional incomum; precisa ser
rotulado candidato para não virar promessa pública.

### Opção B — REST agora

Desenhar recursos, path/query/header binding, status por operação, códigos de
erro estáveis e Problem Details; migrar o CRUD; gerar OpenAPI e cliente TS.
Attributes ou DSL na linguagem só entram se o autor aprovar a sintaxe.

Vantagem: contrato mais próximo de API pública. Custo: mistura fechamento da
F6d com decisões de produto e compatibilidade que o autor tinha separado.

### Opção C — redefinir G5a e fechar a F6d local

O autor registra explicitamente que manifesto público, schema/OpenAPI,
cliente, versionamento e adapter filesystem/CLI saem do gate da F6d e passam
a bloquear API pública/F6e/F7 conforme o caso. A F6d fecha apenas como prova
local de APIs tipadas e CRUD em memória.

Vantagem: caminho mais curto até persistência. Custo: altera o critério
original; sem essa decisão explícita, seria fechamento no papel.

## Próximo passo exato

O autor escolhe A, B ou C. Na recomendação A, a próxima fatia é F6d.4:
comparação DX, OpenAPI candidato, cliente TS testado e testes de
compatibilidade, sem sintaxe nova; depois nova revisão de G5a/F6d.1 antes de
declarar fechamento. O site público da documentação não deve ser atualizado
como se a F6d estivesse fechada antes disso.


## Adendo — decisão do autor

Em 31/12/2026 o autor escolheu o caminho A, seguindo o plano
mestre/roadmap/B06. A implementação do contrato candidato está em
[F6D_4_CANDIDATE_CONTRACT.md](F6D_4_CANDIDATE_CONTRACT.md). Este documento
permanece como a revisão que bloqueou o fechamento prematuro; o adendo não
declara a F6d fechada.
