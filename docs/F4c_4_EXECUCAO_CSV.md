# F4c.4 — CSV real por adapter experimental

27/12/2026 | validação local aprovada sobre bcb9e69; commit/push 0fc984c e CI #4 verde.
F4c.3a–3b aprovadas no Windows (847 padrão/873 experimental por
configuração debug/release, zero falhas, 1 ignorado), versionadas e enviadas
ao remoto. CI #3 Success em 5m44s na captura compartilhada; workflow tem
Windows/Linux obrigatórios. Logs dos jobs não foram inspecionados.

## Integração

- Core: novo checker `check_program_for_file_execution` sob feature
  experimental-files. Campo privado no CheckedProgram sinaliza seleção
  explícita de rota, **não concessão de autoridade**. O checker de
  simulação não produz esse sinal; permanece bloqueado no port real.
- run_program_with_capabilities continua recusando tabelas antes de
  efeitos, mesmo quando o programa veio do checker experimental. CheckedAnalysis
  continua não executável. CLI check e simulate sem --with continuam
  recusando programas de tabela neste recorte.
- preflight_file_access e run_program_with_file_port exigem seleção
  explícita para tabelas e recomputam a prova de efeitos e de todos os
  alvos possíveis, incluindo extensão .csv; preflight do adapter ocorre
  antes da reserva do run. As barreiras não são condicionadas meramente
  ao fato de o Core ter a feature ligada por dev-dependency.
- BoundProject só usa o novo checker com a fonte já vinculada; CLI
  real exige build experimental, grants -r/-w e journal criado por
  files init; policy externa continua teto, não fonte de autoridade.
- Mesmo evaluator, TableRuntime e codec limitado da F4c.3b. Read do
  port entrega UTF-8 completo limitado; parse/validação ocorre no Core.
  Save serializa completamente em memória antes de chamar WriteNew.
  Sem I/O no Core, novo filesystem, alteração de quotas, extensão
  implícita, novo formato de journal ou novo comando.
- E05 continua responsável por fixação de identidade, objetos aceitos,
  escopos, no-clobber, verificação do journal e limites físicos. Não é
  sandbox geral; não elimina riscos residuais e não fornece transação
  de múltiplos efeitos. A confirmação de leitura indica bytes lidos,
  não validação do CSV; erro conhecido após leitura sela stopped sem
  escrita. Resultado desconhecido não é reexecutado automaticamente.
- CSV estrito, extensão exata .csv, esquema declarado, filtro de igualdade
  escalar, len, show limitado, save com vírgula padrão, sem sobrescrita.
  Nenhuma mudança em gramática, assinaturas S2 ou política de permissões.

## Dependências e gate de distribuição

Revisão do manifesto: não adicionar bibliotecas nem mudar versão ou
lockfile. csv =1.4.0 no Core; cap-std =4.0.3, cap-fs-ext =4.0.3 e
winapi-util =0.1.11 na rota experimental existente. A documentação
upstream fixa a licença declarada de csv 1.4.0 como MIT ou Unlicense
e lista csv-core, itoa, ryu, serde_core como dependências diretas
(https://docs.rs/crate/csv/1.4.0). A PoC anterior registrou csv-core
0.1.13 e demais versões em seu lockfile isolado; STATE também registra
incorporação de csv 1.4.0, csv-core 0.1.13 e ryu 1.0.23 ao lockfile
raiz durante F4c.2a. O inventário do checkout real foi obtido pelo autor após cargo fetch --locked:
```powershell
$metadata = cargo metadata --locked --offline --all-features --format-version 1 | ConvertFrom-Json
$metadata.packages | Sort-Object name, version | Select-Object name, version, license | Format-Table -AutoSize
cargo audit
$LASTEXITCODE
```

Versões csv 1.4.0, csv-core 0.1.13 e ryu 1.0.23 e dependências do
adapter existentes confirmadas no inventário. A auditoria Cargo examinou
50 dependências com 1.695 advisories carregados, sem alertas registrados
e exit 0 no log. A evidência é pontual, fornecida pelo autor, e não é
auditoria independente nem prova de ausência de vulnerabilidades.
Nenhuma dependência nova é necessária nesta integração; conferir
`git diff -- Cargo.lock` antes de versionar. Licenças declaradas
inventariadas, algumas abreviadas na tabela; os dois crates próprios
ainda não declararam licença. Não concluir compatibilidade/redistribuição
integral sem revisar textos completos, notices e licença do projeto antes
do gate público. Não atualizar versões automaticamente. A rota segue
experimental para dados sintéticos em projeto controlado.

## Novos testes e smoke

- 4 Core (`table_file_port`, feature experimental-files): checker não
  concede grants; port verifica grants/teto e execução console-only
  não aceita tabelas; filtro e bytes exatos, erro de dados/fórmula sem
  write, write Unknown sem continuação.
- 11 CLI (`adapter_api`, feature experimental-files): CSV com BOM,
  Unicode, CRLF, ponto e vírgula, filtro e exportação byte a byte;
  header-only e resultado vazio; setup explícito/grants; teto de policy;
  alvos dinâmicos/reservados/extensão errada; CSV inválido e UTF-8;
  fórmula, no-clobber, hardlink, limites de entrada e linhas, archive
  de runs de CSV read sem replay.
- Teste existente de simulação expandido: recusa grants reais com
  simulate e na build padrão. Regressão que rejeita simulação no port
  real permanece intacta. Testes E05 preservados.
- scripts/ci/smoke_files.py ampliado para operação CSV real em fixture
  sintética, negação sem reserva de run, comparação de bytes, journal
  e conflito sem sobrescrita. Workflow já executa esse smoke em ambas
  plataformas, nenhuma alteração de workflow necessária.

## Resultado observado

Evidência: logs do autor em 27/12/2026, Windows, sobre bcb9e69.
Fmt executado, check offline, Clippy com -D warnings nos dois modos,
build release experimental e smoke real sintético aprovados.
Testes isolados: table_file_port 4/4 experimental, adapter_api 38/38
experimental release, table_simulation_cli 3/3, depth_cli 3/3.

| Configuração offline | Aprovados | Falhas | Ignorados | Exit |
|---|---:|---:|---:|---:|
| Debug padrão | 851 | 0 | 1 | 0 |
| Release padrão | 851 | 0 | 1 | 0 |
| Debug experimental | 888 | 0 | 1 | 0 |
| Release experimental | 888 | 0 | 1 | 0 |

3.478 aprovações agregadas nas quatro configurações, não testes distintos.
Os totais confirmam a previsão. O teste ignorado não consta como executado
separadamente neste checkpoint. Fmt --check e build release padrão separados
não constam do log local; permanecem no gate CI.

Smoke aprovado: read/write autorizados e bytes exatos, CSV tipado real,
negação de grants, no-clobber, journal selado; archive explícito, recusa
de histórico cheio e IDs monotônicos. Sem promoção para build padrão.

Após cargo fetch --locked, cargo metadata --locked --offline --all-features
concluiu e exibiu inventário de dependências (incluindo csv 1.4.0,
csv-core 0.1.13 e ryu 1.0.23). Cargo audit: base com 1.695 advisories,
50 dependências examinadas, exit 0, sem alerta no log. Trata-se de
evidência pontual do checkout do autor, não garantia de segurança.
Licenças declaradas inventariadas; alguns valores foram truncados na
tabela PowerShell e os crates próprios ainda não declaram licença.
Revisão integral de licenças, notices e obrigações de redistribuição
permanece gate de publicação. Não alterar Cargo.lock neste checkpoint.

Commit/push 0fc984c, Cargo.lock inalterado e working tree limpo comprovados. CI #4 Success em 6m21s conforme captura do autor; workflow tem Windows/Linux obrigatórios, sem inspeção individual dos logs. Aprovação restrita à integração experimental.
A próxima revisão segue o [protocolo F4c.5](F4c_5_BENCHMARKS.md).

Atualização do checkpoint 27/12/2026: [F4c.5](F4c_5_PARECER.md) benchmark comparativo completo aprovado; nenhuma mudança de autoridade ou promoção da rota experimental. Aceite manual S3 e CI do novo checkpoint pendentes.
