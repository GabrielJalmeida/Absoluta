# F6f.5 — revisão final do protótipo de segurança web

Data: 01/01/2027. Base revisada: `f78ea1f45694310d9299b9dbd3e71a7ad8d2da6e` (main). O autor autorizou a continuação da etapa de revisão final do recorte local fictício. Este documento é candidato até o merge do PR F6f.5 nas condições abaixo. A fase experimental não equivale ao gate de segurança de produção.

## Evidência acumulada

| Fatia | Evidência aceita |
|---|---|
| F6f.0 — mapa de confiança e regressão | [#97](https://github.com/GabrielJalmeida/Absoluta/pull/97), merge `7e5bd10`, 21/21; metadados de cliente não viram identidade/escopo; rejeição estrutural e snapshots independentes. |
| F6f.1 — identidade e decisão | [#98](https://github.com/GabrielJalmeida/Absoluta/pull/98), merge `e47be89`, 21/21; identidade fictícia afirmada pelo host, matriz fechada e recusa antes do callback. |
| F6f.2–4 — autorização, persistência e contenção | [#99](https://github.com/GabrielJalmeida/Absoluta/pull/99), head `f3a19fd500c6f4dc71f5e19773ca8dec01d108b8`, merge `f78ea1f`, árvore idêntica `fe7b0dd3dc3e98027f0afd471c7d8e8e7882b1b9`. [CI root 15/15](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53204652741), [distribuição 3/3](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53204652792), [PG probe 3/3](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53204652778). Dez novos testes dirigidos; PG real Linux debug/release, Windows build/falhas sintéticas. macOS opcional não executado. |

## Fronteiras efetivamente revisadas

O operador e as crates Rust host-only permanecem confiáveis. Os bytes do cliente são dados não confiáveis. Nenhum cliente recebe código arbitrário em .abs, callback de execução, configuração de worker ou credencial. O único recurso autorizado neste ensaio é o catálogo por partição, não um produto individual.

```text
HOST confiável (afirmação A/B/C + bindings e grants)
                 |
bytes não confiáveis -> Scoped{Memory,Persistent}Gateway
                 | -- matriz exata (principal, catálogo, rota POST)
                 | -- deny by default antes do decode ou spawn
                 + -> owner A ou B fixo -> manifesto checked -> execução pura
                       | memória: snapshot independente
                       | PG: port/config/scope fixos -> worker loopback
                       + -> parâmetros SQL associados ao scope

HTTP legado loopback -> gateway legado (sem autenticação)
NÃO existe ligação do listener HTTP ao gateway protegido.
```

Revisão estática de `local_security/scoped.rs`, `domain.rs`, `postgres_probe.rs`, `http.rs`, port PG, conexão do worker, bootstrap e queries de snapshot. A mesma manifestação checked é utilizada para autorização e boot. Ausência, regra desconhecida, método diferente, rota inválida, conflito e escopo incorreto não ganham authority. Mesmo quando autorizado, o gateway verifica método, mídia, limites, schema, cancelamento e deadline. PG valida argumentos antes de abrir worker de leitura ou transação. A, B são owners independentes; nenhuma seleção de scope/config/worker por request, fallback ou retry. A incerteza de commit permanece distinta de falha de domínio e latched no owner. A revisão não é prova formal ou pentest.

## Threat model atualizado

| Ameaça / ativo | Controle local e prova | Risco residual e condição de avanço |
|---|---|---|
| Spoofing: identidade de rede | `FixturePrincipal::from_host` apenas afirma identidade; nenhum header/body/ID a autentica. | **Bloqueia produção:** autenticação confiável real, sessão/protocolo e propagação autorizada até o gateway. Qualquer processo local com acesso ao listener legado pode invocá-lo. |
| Tampering/BOLA: trocar rota, operação ou escopo | Matriz fechada por identidade, catálogo e rota manifesto; JSON fechado; deny antes do decode; C pode listar A sem mutar; mesmo ID em A/B não implica mesmo objeto. | **Bloqueia produção:** ownership por objeto e ação, negações sistemáticas para cada recurso real e teste HTTP autenticado. Catálogo inteiro é uma fronteira experimental, não ACL por linha. |
| Isolamento de dados PG | Scopes fixos por owner; query parametrizada inclui scope no filtro, join, DELETE e INSERT; locks e seed/restauração de A/B em fixture real. | **Bloqueia produção:** papel de aplicação compartilhado, acesso SQL direto não isolado por RLS. Estudar papéis/RLS, pools e falhas de contexto antes de aceitar multi-tenant real. |
| Efeitos e egress | Export checked verifica efeitos transitivos; despacho de domínio sem grants de I/O/IA/rede; nenhum parâmetro de capability; worker PG usa IPv4 loopback fixo com NoTls. | **Bloqueia produção:** não há sandbox geral de processo nem egress deny de SO; operações reais exigem política de capabilities, contenção e rede revisadas. |
| Segredo e divulgação | Config fixture gráfica ASCII de 1–128 bytes; ambiente explícito via env_clear, sem args de segredo, stderr nulo; bootstrap usa papéis não-superuser; respostas locais redigidas e no-store. | **Bloqueia produção:** segredo sintético no ambiente pode ser lido por host privilegiado; sem vault, rotação, TLS, autenticação do peer remoto ou prova de ausência geral de vazamento. |
| HTTP e confusão de transporte | Loopback IPv4, Host literal, Origin/Upgrade rejeitados, framing e limites existentes; no-store/nosniff/no-referrer na fronteira da aplicação. | **Bloqueia produção:** Hyper pode rejeitar antes da fronteira; sem TLS, proxy confiável, sessão, política CORS/CSRF para browser ou listener autenticado. Headers não são autenticação. |
| DoS, corrida, falha e observabilidade | Deadlines, token, schema, admissão e limite de execução já existentes; port supervisionado; falha de commit tem latch, sem retry automático. | F6g: medir concorrência, filas, quotas confiáveis, falhas, memória/CPU, restart e shutdown; não confundir ensaio com SLA. |
| Cadeia de dependências | Lock root e lock PG isolado, audits automatizados; revisão abaixo. | Manter locks e revisões explícitos; versões yanked, cobertura de ferramentas auxiliares e assinatura de artefatos são pendências pré-produção. |

## Auditoria de dependências: evidência e pendências

Examinei logs do head exato de #99, não somente o badge: [audit root](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53204652741/job/164759522284) e [audit PG](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53204652778/job/164759512850). Ambos executaram cargo-audit 0.23.0, carregaram 1729 advisories e concluíram com sucesso: root (136 dependências) e PG (86). Root também executou inventário de licenças. Não houve advisory impeditivo reportado nesses jobs. Não é uma afirmação de que não existam vulnerabilidades.

**Achado:** nos dois logs, cargo fetch avisou sobre versões yanked de `serde`, `serde_core`, `serde_derive` 1.0.229 e `pin-project-lite` 0.2.17. Yank não demonstra, por si só, uma vulnerabilidade; a razão não foi determinada. Preservar os locks reproduzíveis no ensaio, registrar a pendência e exigir atualização/revalidação direcionada antes de homologação de produção. Não suprimir avisos, ignorar advisories, atualizar dependências indiscriminadamente ou mudar o gate. Não alegar auditoria exaustiva dos locks auxiliares independentes CSV, JSON e XLSX. O head F6f.5 deverá passar novamente pelos audits root e PG.

## Regressões adicionadas

- `every_identity_and_route_combination_is_explicit_and_fail_closed`: 4 identidades (ausência incluída) × 4 rotas, JSON inválido diferencia autorização explícita de recusa; GET mesmo cancelado/expirado é negado; política vazia nega todas combinações; snapshots seguem vazios.
- `ambiguous_or_invalid_manifest_is_rejected_before_owner_creation`: zero ou excesso de rotas, duplicação, health reservada e query livre recusados na construção da política.
- `preflight_scoped_allowed_invalid_inputs_do_not_start_either_worker`: principal A/B autorizado com mídia errada, tamanho excessivo, campo scope injetado, argumento inesperado e cancelamento recebe erro tipado; os contadores de ambos owners permanecem default. Worker ausente, sem rede, sem fallback. Filtro `http::persistent::tests::preflight_` já está no CI PG Linux/Windows.

Os dois primeiros rodam no alvo existente local-http debug/release Linux/Windows. O terceiro roda no preflight PG debug/release Linux/Windows; a regressão PG real de #99 continua no CI Linux. Não há novas sintaxes, runtime de produto, dependências, locks, mudanças de workflow ou deploy. A toolchain local não está disponível nesta sessão; nenhuma execução local é alegada.

## Regra de saída da F6f experimental

Somente aceitar a fase quando o PR F6f.5 estiver mergeado na main, com **21/21 jobs obrigatórios** (15 CI root, 3 distribuição, 3 PG; macOS preview opcional), incluindo os novos testes e os dois audits, no head exato e com equivalência de árvore depois do merge. Falhas de segurança ou regressão bloqueiam. Registrar warnings residuais e evidência no PR. As quatro versões yanked são uma pendência de manutenção explícita, não permissão de uso real.

O aceite é exclusivamente do protótipo host-only, com fixtures fictícias isoladas. O gate completo de segurança web/produção permanece aberto. Autenticação real, RLS/ACL, egress deny robusto, segredos reais, TLS e HTTP autenticado dependem de futuras decisões do autor e provas próprias. Nenhum contrato público/sintaxe adicional foi aprovado. Próximo recorte, após o merge: F6g — operação e performance, com baseline, limites e testes de falhas e carga locais. F6h permanece a aplicação de referência. Nenhum release ou Vercel publicados por esta revisão.
