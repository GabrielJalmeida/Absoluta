# F6g.5 — revisão final de operação e performance local

Data: 02/01/2027. Base aceita #106, main `fac8527e9af4e942f6f0c9872852a4d7cc29fcd6`, árvore `29b7a2ca45cfc921f1bcb8dc038b8a2718b25d0f`. Este documento é candidato: encerramento da fase experimental somente após aceite e merge do PR desta fatia. Não significa ERP pronto, release estável, segurança/deploy de produção ou alteração de arquitetura.

## Evidência acumulada e interpretação

| Fatia | Merge e evidência aceita |
|---|---|
| [F6g.0](F6G_0_OPERATION_BASELINE.md) | [#101](https://github.com/GabrielJalmeida/Absoluta/pull/101), `79d8e0a`, 21/21. 176 observações release (88/host), operações seriais e pressão controlada local; startup/shutdown/restart. |
| [F6g.1](F6G_1_HOST_OBSERVABILITY.md) | [#102](https://github.com/GabrielJalmeida/Absoluta/pull/102), `64c92f8`, 21/21. Métricas coerentes opt-in só no host, redigidas, por instância, sem endpoint. |
| [F6g.2a](F6G_2A_LOAD_FAILURE_PROFILE.md) | [#103](https://github.com/GabrielJalmeida/Absoluta/pull/103), `5afa700`, 21/21. 250 observações release (125/host); recusa 503, timeout de corpo 504 antes de dispatch, recuperação e integridade. |
| [F6g.2b](F6G_2B_POSTGRES_PROFILE.md) | [#104](https://github.com/GabrielJalmeida/Absoluta/pull/104), `de2f6ee`, 21/21. 45 observações PG 18.7 Linux real descartável; commit incerto, owner bloqueado, observador independente confirma e limpa, escopo B intacto. |
| [F6g.3](F6G_3_DOMAIN_EXECUTOR_COMPARISON.md) | [#105](https://github.com/GabrielJalmeida/Absoluta/pull/105), `e8719e0`, 21/21 + E3 2/2; 24.000 sucessos e 480 cancelamentos; artefatos brutos e recálculo auditados. A permanece provisório. |
| [F6g.4](F6G_4_LOCAL_OPERATOR.md) | [#106](https://github.com/GabrielJalmeida/Absoluta/pull/106), `fac8527`, 21/21 + preview 4/4; 2 candidatos ZIP, 828 hashes de membros, 4 processos, 18 verificações HTTP, saídas zero e TCP recusado. |

Categorias de medições diferentes: não somar para inventar tamanho de amostra de um único benchmark. Não inferir SLO, capacidade física de produção ou superioridade de plataforma/linguagem.

- **Memória local:** 12 ondas por host com uma invocação admitida, duas health e duas busy, abaixo do teto de oito conexões lógicas. O snapshot de pressão contabilizou 65 entradas, 40 respostas 2xx, 24 × 503, 1 × 504, zero em voo/drops; não prova limite físico de heap ou rede. Listagem com/sem coleta tem diferença pequena; não prova custo zero.
- **PG real:** p50/p95 listar 10,410/30,430 ms; health 10,379/20,415; atualizar 30,604/40,634; criar concorrente 40,738/60,865. Perda de resposta do commit: [500,503,503,200,200], sem replay; não confundir commit incerto com rollback. Não comparar diretamente com memória (workload e caminho distintos). PG real Linux, Windows apenas build/falhas sintéticas.
- **Modelo de execução:** C ganho de vazão mista pareada no domínio +5,606% Linux/+7,432% Windows, abaixo do limiar 25%; p95 misto também cresceu. Nenhum modelo atende gate aprovado. A síncrono provisório permanece. Não há promoção, pooling, quota nova ou alteração de scheduler.
- **Shutdown:** em F6g.2a e F6g.4, o teste separa o encerramento do supervisor/processo e a recusa TCP posterior. F6g.4 Windows 2,824–3,111 ms para processo, 2.005,601–2.021,674 ms para probe; Linux processo 0,407–0,529 ms, probe 0,049–0,056 ms. A demora de ~2 s pertenceu ao probe pós-stop observado, não ao shutdown. Não afirmar mecanismo do SO.
- **Distribuição:** dois ZIPs x86_64 para revisão local, distintos de CLI padrão/experimental, não publicados como release. Build provenance, notices, hashes, startup, health, CRUD, Enter, EOF e catálogo volátil após restart; o suporte real observado é runner Windows Server 2025/Ubuntu 24.04, não certificação Windows 10, outras distribuições ou macOS.

## Fronteiras revisadas e pendências pré-produção

| Componente | Prova neste recorte | Pendência, não aprovada por este gate |
|---|---|---|
| HTTP experimental legado | IPv4 loopback efêmero, limites de framing/tempo, worker supervisionado e catálogo fictício; pacote isolado. | Não autentica; qualquer processo local com acesso pode invocar. Sem listener protegido, TLS, proxy confiável, CSRF/CORS de produção. |
| Gateway checked host-only F6f | Identidade afirmada por host confiável e grants fixos, deny-by-default antes de decode/worker; F6f.5 revisada. | Sem autenticação real, ACL por objeto/RLS, autorização de usuário de rede; não ligar listener legado por conveniência. |
| Persistência PG F6e | Config/scope fixos, transações reais em fixture descartável, commit incerto bloqueia owner; sem retry automático. | Sem pool/HA, backup/restore real, migração operacional de dados reais, TLS/segredos e papéis/RLS para multi-tenant. |
| Execução e limites | Budget de evaluator, limites lógicos, admissão/cancelamento e contenção testados; E3 A/B/C simulado. | Não é quota física geral nem sandbox; falta isolamento/egress robustos, política de efeitos e capacidade sob carga aberta/hostil. |
| Observabilidade | Contadores locais coerentes com categorias fixas e sem payload/identidade. | Sem telemetria de produção, alertas/SLO, métricas de sistema/PG; status 503 não distingue todas as causas, drop não prova rollback. |
| Distribuição e cadeia de dependências | Locks, audit, inventário e notices; pacotes candidatos com hashes. | Hashes não autenticam autoria; revisão jurídica, assinatura, lock auxiliar e manutenção de yanked pendentes. |

[AUDIT F6g.4 root](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53252169550/job/164911797977) e [PG](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53252169586/job/164911734455): cargo-audit 0.23.0, 1729 advisories carregados, 136/86 deps respectivamente, ambos sucesso sem advisory impeditivo reportado. Repetidos warnings de yanked `serde`, `serde_core`, `serde_derive` 1.0.229 e `pin-project-lite` 0.2.17. Yank não prova vulnerabilidade; motivo não determinado. Não alterar locks ou suprimir warning sem investigação direcionada; antes de produção atualizar e revalidar as versões adequadamente. Cobertura de locks independentes auxiliares não exaustiva. Ver também [F6f.5](F6F_5_FINAL_GATE_REVIEW.md).

## Regressões finais, sem mudar runtime

1. O harness de operador preserva os dois ciclos sequenciais já homologados (7+2 HTTP) e acrescenta dois processos reais simultâneos do mesmo binário extraído. Dois listeners loopback distintos, cada catálogo começa vazio, ambos criam o mesmo ID fictício com valores distintos; verificar snapshots inteiros. Parar o primeiro por Enter, exit 0 e recusa TCP; segundo continua saudável e conserva seu catálogo. Parar segundo por EOF, exit 0 e recusa. Sem replay ou efeitos externos. 10 observações HTTP adicionais (4+6), 19 no total e 4 ciclos por host. O novo campo `peer_isolation` no marcador F6G_LOCAL_PACKAGE retém somente flags, status, nomes de rota fixos e tempos separados; sem endereços, payloads ou dados reais. Não inferir isolamento de tenants/segurança a partir de processos locais distintos.
2. Verificador de distribuição rejeita o binário `domain_http[.exe]`, runbook separado `OPERACAO.md` e prefixo de pacote `absoluta-loopback-fixture-` (inclusive nested e case alias) antes de extrair ZIP CLI padrão/experimental. Verifica novamente os membros do tar Linux e a instalação real Windows; pacote separado continua permitido só no harness dedicado. O teste negativo cobre 16 combinações (2 modos × 2 plataformas × 4 nomes). Não é scanner genérico de malware nem mudança de produto.
3. 17 testes Python locais aprovados (8 do candidato, 9 da distribuição); harness refatorado exercitado com o binário Linux verificado do #106, em cwd vazio: 19 verificações HTTP, quatro saídas zero/recusas e peer preservado. Não é o CI do novo head; Windows e os pacotes gerados neste PR ainda requerem validação real.

## Regra de saída experimental e transição

Exigir **21/21 checks obrigatórios** (15 root, 3 distribuição, 3 PG), preview adicional 4/4 e optional macOS separado; E3 aceito #105 permanece válido porque não há mudança de núcleo/fixture/scheduler. Revalidar audits root/PG, marcadores release de carga/baseline/PG já presentes, pacotes ambos os SO e novo campo peer_isolation, comparação de SHA, CRC, membros, checkout e equivalência da árvore de merge no head exato. Registrar resultado real no PR; não integrar se uma regressão falhar. F6g.5 não libera nenhum listener para tráfego não confiável, não seleciona novo executor e não homologa deploy.

**F6h.0 proposta de entrada (a deliberar, não implementação):** recorte de ERP fictício controlado, primeiro fluxo ponta a ponta de catálogo/estoque/reserva usando módulos .abs checked e as portas host-only existentes. Mapear requisitos, regras, persistência, autorização, casos de erro e evidência, antes de escolher frontend/API público/identidade real/ambiente de implantação. O operador confiável dita fonte, identidades fictícias e escopos; clientes enviam dados, não código. A meta futura de ERP web publicado continua; exposição externa só após gates próprios. Nenhuma nova sintaxe, formato HTTP público, autenticação, serviço ou decisão de arquitetura sem aceite do mantenedor. Nenhuma publicação em Vercel nesta fase.
