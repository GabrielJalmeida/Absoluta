# F6f.2–4 — autorização vinculada, escopo e contenção experimental

01/01/2027. Base aceita: F6f.1 [#98](https://github.com/GabrielJalmeida/Absoluta/pull/98), main `e47be897e51b40ab6d09aa573bea3ee582a1085c`.
F6f.0 e F6f.1 tiveram 21/21 jobs obrigatórios cada, com árvore exata.
O autor solicitou desenvolver as próximas três fatias em uma rodada.
Mantém-se o perfil local fictício previamente aprovado: não autenticar
pessoas por cabeçalhos, não expor listener nem selecionar protocolo de
credenciais, contrato público, sintaxe ou política definitiva de produto.
Este relatório é candidato até CI estrito do head exato.

## F6f.2 — vincular a decisão à operação e ao recurso

`local_security::scoped` (somente feature existente `local-http`)
monta uma matriz imutável de no máximo três identidades, duas
partições e dezesseis rotas da mesma manifestação checked que
inicializa os gateways. O host configura no máximo um vínculo
de escopo por identidade e até 48 regras exatas
(identidade, catálogo, caminho manifesto, Allow/Deny). Não há
wildcard, promoção, herança, autorização implícita ou parâmetro
de identidade/escopo/grant no contrato de requisição. Vínculo
duplicado, regra duplicada/conflitante, escopo divergente, rota
desconhecida, excesso e manifesto stateless/duplicado não são
admitidos. As regras são de ensaio, não um RBAC de ERP.

A operação é derivada da rota checked (somente POST stateful; a
função e o tipo de operação são escolhidos pelo gateway, não por
rótulo livre do cliente). O recurso é **o catálogo completo daquele
escopo**; as transições operam sobre snapshots completos. Não
se afirma ACL por linha/produto nem autonomia de usuário sobre
operações fora desse catálogo. A identidade ausente, não vinculada,
chave desconhecida, método não permitido, rota sem regra ou
Deny explícito retornam a mesma negação redigida antes da
decodificação e execução. O gateway protegido possui seus
owners; nenhum callback arbitrário ou acesso mutável a um
gateway subjacente escapa. O host continua confiável e pode
usar deliberadamente os fixtures legados não autenticados.
Nenhuma rota de health é concedida por essa porta.

## F6f.3 — vínculo à persistência

Dois `DomainGateway` independentes em memória e, sob a feature
existente adicional `local-postgres-probe`, dois
`PostgresProbeGateway` construídos pela porta protegida com
`FixtureScope::A/B` fixos. A identidade autorizada seleciona
internamente o owner, sem parâmetro de partição, credencial,
runtime, SQL ou worker por invocação. Não há fallback em memória
ou retry; o deadline, token, typed errors, latch da incerteza de
commit e cleanup do owner existente continuam ativos. A parada
tenta recolher ambos mesmo se o primeiro ainda estiver ocupado.

Provar dois usuários/partições com o mesmo ID de produto e valores
diferentes; recusa sem spawn por contadores dos dois owners,
exclusão no escopo incorreto antes de criar nele (domain fail
por ausência), leitura/escrita sem alteração do outro catálogo,
uma identidade de leitura compartilhando o catálogo A mas sem
permissão de mutação. A execução PG real usa somente fixture
descartável, seed existente, limpa o novo ID em ambos os
escopos e confere a volta ao seed. A identidade C não recebe
capacidade de escolher A/B; o vínculo foi fornecido pelo host.
O papel PG existente é o mesmo papel de ensaio, com consultas
escopadas e locks; **não é RLS nem isolamento contra credenciais
SQL ou host comprometido**. A autorização da fronteira protege
somente o novo gateway host-only, não o listener legado ou SQL.
Nenhuma nova schema/migração, driver, política de produção,
permissão administrativa ou operação de reserva/evento via cliente.

## F6f.4 — capabilities, segredos e HTTP

- A autorização não acrescenta authority: as funções nominais
  continuam admitidas pelo projeto checked e análise transitiva de
  efeitos, sem grants de arquivos, rede, IA ou console. A porta
  aceita apenas os manifestos stateful e executa o gateway checked
  existente, não um executor alternativo. JSON estrito rejeita
  `capabilities`, `credential` e `scope` como campos extras;
  a configuração de regras não torna export com efeito elegível.
- Configuração do worker PG permanece host-only e limitada; o
  segredo sintético não é fornecido pelo Request, não aparece
  nos argumentos do processo ou em erros de aplicação. O teste
  verifica o conjunto explícito de variáveis do comando
  (incluindo a exceção SystemRoot no Windows) e recusa segredo
  inválido/maior que o limite; o código existente usa
  `env_clear` antes de passar a configuração mínima e suprime
  stderr. O teste não prova sigilo do ambiente contra processos
  privilegiados, ausência geral de leaks ou gestão real de
  segredos/rotação; não há nova credencial real e nenhuma senha
  de produto, OAuth/OIDC, JWT, cookie ou formato de token é definido.
- No middleware HTTP local existente acrescentar
  `X-Content-Type-Options: nosniff` e
  `Referrer-Policy: no-referrer` em todas as respostas que chegam
  à fronteira, preservando `Cache-Control: no-store`, Connection
  close, JSON redigido, loopback, Host literal, bloqueio de Origin
  e Upgrade e tetos. Hyper pode rejeitar antes do middleware.
  Os protótipos protegidos não têm listener, não interpretam
  headers de credenciais, nem garantem TLS, CORS ou autenticação
  da rede. Não alterar contrato/códigos/payloads do fixture legado.

## Evidência e gate

Dez novos testes dirigidos:
- 6 no gateway scoped em memória: identidade/regra ausente,
  vínculo a método e rota checked, escopos e ID igual, policy
  inválida, no-effects e JSON estrito, cancelamento/deadline/stop;
- 2 na ponte PG (um preflight sintético, um real Linux): recusa
  sem spawn/fallback, principal/escopo e separação persistente
  com IDs iguais, retorno ao seed e limpeza de owners;
- 1 no socket HTTP (sucesso e quatro recusas) com os três
  cabeçalhos, também assertions acrescentadas aos testes
  HTTP persistente existentes;
- 1 em postgres-port (limites do segredo e envelope do worker).

Usar os filtros existentes de CI: local-http em debug/release
Linux/Windows, preflight PG em ambas, fixture PG real no Linux
(evidência sintética Windows), postgres-port lib debug/release.
Gate 15/15 CI root (preview macOS opcional), distribuição 3/3,
probe separado PG 3/3 no head exato. Não relaxar, ignorar ou
substituir gates. Toolchain local indisponível nesta sessão;
execuções em CI são a prova. Relatório final do PR registra SHA,
links, resultado e merge com árvore exata. Próxima F6f.5:
auditar threat model, dependências e lacunas, definir gate final
experimental com autor. Nenhuma exposição externa.

Referências metodológicas, não certificação:
[OWASP Authorization](https://cheatsheetseries.owasp.org/cheatsheets/Authorization_Cheat_Sheet.html),
[Multi-Tenant Security](https://cheatsheetseries.owasp.org/cheatsheets/Multi_Tenant_Security_Cheat_Sheet.html),
[REST Security](https://cheatsheetseries.owasp.org/cheatsheets/REST_Security_Cheat_Sheet.html).

## Revisão preliminar (sem homologação)

O primeiro head `1e139720` apresentou divergências rustfmt (CI e
probe). Aplicado o diff exato emitido pelo formatador, sem alterar
workflow. No head `74302b66` o
[probe Linux real](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53204080865)
passou, com teste scoped real, preflight e limite/ambiente do segredo
confirmados duas vezes (debug/release). A suite local-http Linux
passou em ambas configurações. O Windows revelou uma falha na
mutação da fixture de teste com CRLF (não no runtime); normalizar
somente a fixture de teste antes de inserir o efeito e exigir
CI completo novamente. Gate final continua obrigatório no head
corrigido.
