# F6c.6 — Gate final do servidor HTTP experimental / entrada F6d.0

30/12/2026. Base `0050cd96dd03cb0ba701e872c6efda0d7d719805`, PR #49.
Pré-merge CI 52824646666 (15/15), distribuição 52824646750 (3/3),
preflight 52823980316 (236/236 execuções de testes, 40 dos sete novos).
[Pós-merge CI 52826718076](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52826718076)
15/15 e [distribuição 52826718183](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52826718183)
3/3 verdes. macOS preview opcional pulado. Autor solicitou completar a F6c
em uma rodada e começar F6d; manter autorização prévia de merges técnicos
após CI verde, dados fictícios, Perfil A, nenhuma sintaxe nova sem aceite.

## Recorte de fechamento (H.1 / H.5)

O gate de F6c exige **servidor de fixture local** /health e handler .abs,
manifesto tipado, entrada estrita, métodos/status, cancelamento/budgets,
saturação, lifecycle e negativos. Não exige produto público nem I/O real.
G0, G1a, G2 escalar e G3a simulado foram provados em sua sequência.
G1 completo (tipos compostos) e G2 composto são pré-requisitos da F6d.1;
não declarar este último completo. O aceite G3 abaixo é explicitamente
limitado a **Perfil A, fixture escalar pura e loopback**, suficiente para
o protótipo e iniciar caracterização F6d.0, não autoriza I/O longo,
tráfego externo ou produção. G3 ampliado continua bloqueado. Se a nova
evidência falhar, não fechar F6c; reparar e repetir o gate.

| Critério | Evidência rastreável | Limite residual |
|---|---|---|
| Baseline/checker/owned, identidade do handle, sem topo | PR #23–26, F6C_1_SCALAR_CONTRACT, F6C_2_PURE_INVOCATION, F6C_2B_ROOT_EFFECTS | Escalar, fixture confiável; sem loader geral/exports |
| G3a/E4/E5a controle, orçamentos lógicos, efeitos fake, replay | PR #27–39; [revisão](F6C_3_GATE_REVIEW.md), evidência E4.1–E4.4d | Cooperativo; supervisor de filho direto é ensaio separado, não sandbox HTTP |
| E3, seleção A | PR #40–43; [resultados](F6C_4_E3_RESULTS.md), 60 processos/12.000 sucessos, 240 cancels, 10.765 RSS válidos | A síncrono provisório; B/C não promovidos; 1 worker HTTP, não pool benchmark |
| Gateway/allowlist/manifesto checked | PR #44/#47, F6C_5A_LOCAL_GATEWAY, F6C_5D_VERIFIED_MANIFEST | Tabela Rust interna, fixture fixa; não manifesto externo, public exports ou schema |
| Loopback, transporte, fronteiras e erro | PR #45/#48, F6C_5B_LOCAL_HTTP, F6C_5E_HTTP_PROTOCOL | IPv4:0, 8 sockets, 64 KiB, 2s request, 5s conexão, 1 invocação; backlog/kernel/parser não quota física |
| Framing, input, resposta, negativos, recusa de autoridade | PR #45/#48, 3 handlers checked, JSON escalar, sem efeitos, no-store/close, erro fixo; cap e deadlines | Hyper processa wire antes de Axum; não promete ver headers brutos, auth/TLS/CORS ou RFC 9457 |
| Lifecycle normal, abandono, boot e cleanup | PR #46/#49; F6C_5C_HTTP_LIFECYCLE, F6C_5F_SUPERVISED_LIFECYCLE | Tokio ativo e await necessário para observar cleanup; não preempção/runtime teardown |
| Saturação/recuperação real e contabilização final das reservas | Código e testes desta fatia; preflight e CI obrigatórios | Carga sintética finita, sem SLO, benchmark comparativo ou isolamento entre tenants reais |

## Implementação final

- Ao concluir o serve supervisionado, fechar gate, join do worker e
  verificar que **todos os 8 permits de socket e o único permit de
  invocação** podem ser simultaneamente adquiridos sob uma única janela
  monotônica de observação de 5 s (CONNECTION_TIME já existente,
  começa após join). Se timeout/semáforo fechado, retornar erro fixo;
  não anunciar cleanup bem-sucedido se faltar reserva. RAII devolve
  reservas de verificação ao retornar ou falhar. Esta janela adicional
  é exclusivamente de contabilidade pós-drain, não novo tempo de
  requisição, quota de execução, garantia de hard shutdown ou bound de
  join de um worker não cooperativo. Não obter nova autoridade.
- Três novos unitários: falha fechada se socket ou invocation permit
  retido, falha fechada em pool fechado, erro com receptor ready ausente.
- Dois novos TCP reais: 8 ondas de carga com 1 body admitido e 6
  tentativas concorrentes (health/Busy), mais recuperação/echo; 72
  respostas finais por execução (24 health, 32 Busy, 8 multiply,
  8 echo), resultados exatos sem retries de admissão; dois fixtures
  simultâneos e reinício independente, sem compartilhar permit.
  O protocolo usa Expect:100-continue antes das tentativas, não sleep
  arbitrário; oito sockets aceitos já verificados no unitário anterior.
  Não alegar que todas as conexões se sobrepõem fisicamente.
- Preservar testes anteriores de overload, disconnect (8 ciclos),
  headers parciais, resposta após erro, fixed/chunked, parser, timeout,
  abort e boot. Nenhuma dependência, Cargo.lock, grant, sintaxe, feature,
  quota de serviço ou contrato wire novo.

## Decisão de fechamento e transição

**Condição de aceite:** preflight completo Windows/Linux, código
formatado e exato, CI integral + distribuição verdes no head e merge.
Somente após satisfeitas estas condições a F6c está concluída em seu
recorte de servidor local e G3/E7a aceitos nesse recorte. O merge é o
registro de aceite técnico; não declarar gates de produção concluídos.
Se pós-merge falhar, reabrir e corrigir antes da próxima implementação.

| Gate/pendência | Próxima responsabilidade |
|---|---|
| G1/G2 composto, tipos nominais/Option/Result/listas compostas e export annotations | F6d.1/E1b+E2; propor sintaxe ao autor; preservar solver/CLI e test corpus |
| B06/B09/G5a-b, manifesto público, módulos, versionamento, schema, OpenAPI/TS cliente, DX | F6d.1–2, não congelar wire escalar local |
| B04/G3 ampliado/E5/E6, efeito real/uncertain, driver sync, timeout, transaction e replay | F6e.1–2 somente após revisão de I/O/cancel e aprovação de autoridade específica |
| G4, auth, BOLA/RLS, tenancy, egress/secrets | F6f, bloqueio de exposição externa |
| G3/G6 operação/isolamento agregado, startup/árvore, I/O longo, runtime teardown, quotas físicas, load/fault/SLO | F6g/E3/E4/E8a, antes de uso real; revisit A vs B/C com dados equivalentes |
| G7 produto e F7 estabilidade | F6h/F7, aceite do autor |

[Entrada F6d.0](F6D_0_TYPE_BASELINE.md) documenta e caracteriza o estado
atual com testes da gramática existente, sem alterar o Core em execução
ou liberar novos tipos no wire. A primeira implementação E1b deve
seguir estes limites e não inventar sintaxe ou semântica pública.

## Evidência de pré-verificação

[Preflight 52830208865](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52830208865)
em branch de ensaio separada. Linux 106/106 execuções (46 testes server
em debug + release, 10 execuções dos dois TCP de fechamento em cinco
repetições, quatro execuções da caracterização F6d); 5 marcadores de
8 ondas com 72 respostas finais cada = 360 respostas registradas,
mais confirmação dos testes nas suites completas. Windows Clippy,
debug e cinco repetições verdes; release/F6d ainda em validação no
momento da preparação. Não integrar workflow temporário.
Diff rustfmt do job Linux 163537726017 aplicado com contagem/contexto
verificados e hashes LF locais idênticos:
- http.rs `b0cd2c3b943b1a7ba1ff64afcce3dcf373d775c5949cd1449f6d2c79db30cbfe`
- local_http.rs `a4f7252723562ef2ddcafda102aa8b8c00984a9f43e46dc6b1dd56b51fe27d5c`
- f6d_type_baseline.rs `4c010d4830bf35faf1f726570dd4de3df4c128f5b5ccd4c1ce138b85e69d2f03`
Aguardar ambos os jobs e CI integral + distribuição no head final.
