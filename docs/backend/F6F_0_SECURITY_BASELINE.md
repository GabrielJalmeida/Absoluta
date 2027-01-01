# F6f.0 — Inventário de confiança e regressão da fronteira local

01/01/2027. Base `7f3aec007694156e06258b1a878749e48742745e`.
F6e concluída no recorte experimental aprovado: [#94](https://github.com/GabrielJalmeida/Absoluta/pull/94), [#95](https://github.com/GabrielJalmeida/Absoluta/pull/95) e [#96](https://github.com/GabrielJalmeida/Absoluta/pull/96) mergeados, cada um com CI 15/15, distribuição 3/3 e probe 3/3 no head exato; #96 também preview 4/4. Ver [gate F6e](F6E_2D_FINAL_GATE_REVIEW.md). Os novos testes são candidatos até o CI estrito desta fatia; nenhuma homologação de autenticação se infere deste documento.

## Recorte e ameaça

Ativos: código checked publicado pelo operador, execução e budgets,
snapshots de Estoque, dados e recibos persistidos, grants de efeitos,
credenciais futuras e disponibilidade. Tudo continua fictício/local.
O operador e o host de ensaio são confiáveis; os bytes de uma requisição
são entrada não confiável. Um processo capaz de acessar o socket local
não é necessariamente o operador ou um usuário autenticado.

```text
cliente local (não confiável)
    -> socket loopback / HTTP + limites + rotas fechadas
    -> Job (método, caminho manifesto, body, token/deadline)
    -> worker host-only -> gateway checked -> .abs
    -> snapshot da instância ou ponte PG no escopo fixado pelo host
```

A fronteira de segurança da linguagem (grants, capabilities, preflight,
limites de execução) não substitui autenticação e autorização de dados.
Uma capability de execução não comprova a identidade de quem chama.

| Ameaça | Controle factual existente | Lacuna / gate futuro |
|---|---|---|
| Cliente local se apresenta como outro usuário | Nenhuma identidade interpretada pelo fixture HTTP; Host/Origin/Upgrade e loopback restringem transporte | Autenticar principal por fonte confiável; host/headers/loopback não identificam pessoa |
| Manipulação de ID, operação, tenant, grants | Rotas exatas, JSON nominal fechado, manifesto checked, escopo fixado pelo host da instância | Autorizar cada ação e objeto com principal validado; IDs fornecidos são dados, não autorização |
| Leitura/escrita entre tenants | Snapshots de instâncias independentes; A/B persistentes fixados pelo host; [admissão a/b/c simulada](F6C_3M_TENANT_ADMISSION.md) | Não demonstram isolamento de usuários na mesma instância; revisar predicados, escopo no worker, roles/RLS e acesso direto |
| Vazamento/reflexão | Erros HTTP enumerados/redigidos, no-store, sem retorno de detalhe interno pelo gateway | Testar falhas de identidade e autorização, logs/redaction, segredo e dados de resposta, sem prometer ausência geral |
| Abuso de recursos/efeitos | Budgets, deadline, cancelamento, reserva de admissão, processo supervisionado experimental; nenhuma execução de código do cliente | Associar admissão a identidade confiável sem ampliar grants; limites de autenticação e abuso; egress/segredos |
| Confusão de fronteira HTTP e transporte | Listener IPv4 loopback, Host literal, URI e framing restritos, rejeição Origin/Upgrade; Hyper pode rejeitar/normalizar antes do app | Sem TLS, sessão autenticada, política de browser/CORS, proxy confiável ou autorização de exposição |
| Dependências e cadeia de fornecimento | Locks separados, CI/audit root e PG, scanner de publicação | Reavaliar advisories e justificar cada dependência nova; testes não certificam segurança |

## Prova de regressão nesta fatia

Dois testes em `crates/absoluta-server/tests/domain_http.rs`, sob
`local-http`, em sockets loopback reais com snapshots fictícios:

- `legacy_fixture_metadata_is_not_identity_or_instance_selection`:
  headers sintéticos de Authorization, Cookie, identidade, tenant, papel,
  capabilities e proxy não selecionam outro escopo. Operação válida
  segue o mesmo comportamento com ou sem tais headers; uma segunda
  instância permanece vazia. Headers ignorados **não são rejeição de
  credencial nem autenticação**. Prova de separação de duas instâncias,
  não de isolamento de tenants dentro da mesma instância.
- `legacy_fixture_rejects_scope_and_root_injection_without_state_change`:
  6 casos com query, rota e JSON não autorizados pelo manifesto/schema.
  Respostas exatas 404/400 redigidas, no-store, sem refletir marcadores;
  listagem depois de cada caso prova estado intacto. Isso mede validação
  estrutural, não autorização por principal ou por recurso.

Os testes caracterizam somente o fixture legado, não uma exigência
para um modo autenticado futuro. Nenhum código de runtime, feature,
sintaxe, formato, status público, policy, lock ou dependência mudou.
CI root já executa o alvo local-http em debug/release Linux/Windows;
exigir os 15 jobs obrigatórios, 3 de distribuição, 3 de probe no
head exato; qualquer falha bloqueia merge. Não alegar execução local
onde não existe toolchain.

## Sequência proposta para homologação (não é decisão implementada)

1. F6f.0 — mapa de confiança e regressão da base (esta fatia).
2. F6f.1 — identidade confiável do host e ponto de decisão fechado.
   Ensaio local com identidades fictícias, sem formato de credencial
   pública. Principal não extraído diretamente de ID/header/body.
   Autenticação (quem chama) separada de autorização (o que pode fazer).
3. F6f.2 — autorização explícita por operação, recurso e escopo,
   negar ausência/desconhecido/ambíguo; conferir decisão junto da
   operação com teste negativo e nenhum efeito em recusa.
4. F6f.3 — vínculo do escopo autorizado a worker, snapshots e
   persistência, não a parâmetro livre do cliente. Provas multiusuário,
   BOLA e de escrita/leitura cruzada; avaliar roles/RLS e escape fail-closed.
5. F6f.4 — integração de capabilities/egress, fronteira de credenciais,
   segredo, redaction, HTTP e limites; escolher mecanismos só após
   evidência e aceite. Nenhum dado real.
6. F6f.5 — threat model revisado, testes negativos, revisão de
   dependências e gate estrito. Sem deploy público automático; F6g é
   operação/performance e contrato público continua decisão separada.

A divisão é proposta de engenharia revisável. Aprovação do autor é
necessária para as decisões de identidade, autorização, escopo,
mecanismos e contrato. Não selecionar JWT, cookies, senhas, OAuth/OIDC,
RLS, API keys ou esquema de tokens/headers nesta fatia.

Referências metodológicas (não certificação):
[OWASP Authorization Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Authorization_Cheat_Sheet.html)
e [OWASP API1:2023 BOLA](https://owasp.org/API-Security/editions/2023/en/0xa1-broken-object-level-authorization/).
