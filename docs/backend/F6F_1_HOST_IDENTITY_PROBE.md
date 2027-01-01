# F6f.1 — Identidade fictícia do host e decisão de acesso fechada

01/01/2027. Proposta de protótipo local aprovada pelo autor:
identidade fictícia fornecida pelo host confiável, não pelo JSON ou
headers do cliente; identidade separada de permissões; negar por
padrão sem decisão explícita. Sem JWT, OAuth/OIDC, senha, cookie,
API key ou contrato HTTP público. Depende de [F6f.0](F6F_0_SECURITY_BASELINE.md)
(PR #97, head `9ea8e3c370a17a9dad6cbd36a8d09579cbacb81e`); não mergear antes do predecessor e
21/21 jobs obrigatórios no head exato desta fatia.

## Protótipo Rust local, opt-in

- `absoluta-server::local_security` está disponível somente com a
  feature experimental existente `local-http`. O projeto não publica
  esta crate; o módulo não é uma API pública da linguagem nem protocolo.
- `FixtureIdentity` possui três valores fictícios A/B/C, coerentes
  com o ensaio F6c. Identidade assertada pelo host em Rust cria
  `FixturePrincipal`, com campo privado. Não há parser de credenciais,
  autenticação de pessoa, propagação de identidade ou header confiável.
  Identidade ausente é representada por `None`.
- `FixturePolicy` é uma tabela imutável 3 × 2, até seis regras
  explícitas de identidade e rótulo de operação (Read/Mutation).
  Rejeita duplicação/conflito e excesso; não há wildcard, default
  allow, privilégio herdado ou regra inventada. Os rótulos não
  definem permissões do ERP. As regras são fornecidas pelo host de
  ensaio; nenhum usuário recebe grants padrão.
- `decide` devolve Allow só para a combinação explicitamente
  permitida. Identidade ausente, slot vazio ou Deny explícito devolvem
  Deny. `run_if_allowed` retorna `AccessDenied` redigido sem chamar
  o callback se negado. Não há binding entre esse callback e um
  recurso/rota: o host é confiável e escolhe o rótulo.
- Não foi ligado ao listener, worker, Postgres ou capabilities.
  O fixture legado continua conscientemente não autenticado.
  Proibir exposição externa; não tomar este ensaio por solução de
  autenticação, RLS, autorização de objeto ou sandbox.

## Gate de prova (CI pendente)

Cinco testes do módulo (identidade ausente/política vazia; matriz
exata e Deny; duplicata/conflito em ambas as ordens e limite;
tabela completa sem permitir anônimo; callback não acionado em
recusa e uma vez em aceite). Um teste de integração no
`domain_stateful` usa o gateway checked real em memória e dado
fictício: sem identidade e B não publicam criação, A com regra
explícita publica. Inspeção direta pelo host confirma snapshot
intacto nas recusas. O teste não publica rota ou isola usuários.
Os seis testes novos rodam com `local-http` em debug/release nas
duas plataformas pelo CI já existente. Nenhum manifesto, lock,
dependência, workflow ou sintaxe alterado.

Exigir CI root 15/15, distribuição 3/3, PG probe 3/3 no SHA
exato e revisão do diff. Toolchain indisponível nesta sessão:
não confundir implementação com execução dos testes. Se houver
falha, corrigir e revalidar sem relaxar gates.

## Próxima decisão

F6f.2 deve vincular as decisões a operações e recursos reais,
com rejeição antes de executar ou alterar estado. O modelo exato
de autorização de recurso, ownership, escopo e mapeamento de
operação/rota ainda não foi selecionado. Submeter ao autor
antes de ligar ao gateway de forma permanente; não assumir
que o rótulo livre do protótipo protege um recurso.
