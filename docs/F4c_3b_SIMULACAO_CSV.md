# F4c.3b — Integração de tabelas ao interpretador e à simulação

27/12/2026 | validada localmente sobre 74c5345 e F4c.3a; commit bcb9e69; CI #3 Success (5m44s).
Evidência F4c.3a: fmt/check/Clippy padrão/experimental aprovados;
table_runtime 18/18, table_conformance 17/17, depth_cli 3/3;
debug/release offline 829/829 ativos padrão e 855/855 experimentais
(cada configuração 1 ignorado, zero falhas, exit 0). F4c.3a–3b versionadas em bcb9e69, CI #3 verde conforme captura do autor; a validação Windows de F4c.3b está registrada abaixo.

## Superfície verificada na demonstração Windows

```abs
read clientes from: "entrada/clientes.csv" columns:
    text id
    text nome
    int idade
    bool ativo

ativos = filter clientes where ativo == true
show ativos
total = len(ativos)
show "Clientes ativos: {total}"
save ativos to: "saida/ativos.csv"
```

```powershell
cargo run --quiet -p absoluta-cli -- simulate examples/data/csv_simulation.abs --with examples/simulations/clientes.toml
```

Somente a descrição TOML explicitamente selecionada é lida pelo CLI.
A entrada e saída do script são virtuais; não criar/gravar arquivos reais
em entrada ou saída. O read é estrito, o filtro executa igualdade com
literal escalar, o preview é limitado e len conta registros sem o header.
O save serializa realmente em memória e aplica no-clobber, limites de
escrita e rejeição de fórmulas Text. Separador de read opcional; save
usa vírgula neste recorte, sem inferir o separador da entrada.

## Representações e barreiras

- CheckedAnalysis continua distinto de CheckedProgram; o doctest anterior
  impede que o preview seja passado diretamente à execução/análise de efeitos.
- check_program_for_simulation retém o registry de schemas checked, produz
  CheckedProgram somente depois de toda a análise; o CLI só seleciona essa
  rota para simulate com --with explícito. check, run, execução direta e
  simulate sem --with continuam recusando tabelas com ABS-SEM-001.
- Mesmo se um chamador Rust usar o novo checker e tentar execução normal,
  run_program_with_capabilities, preflight_file_access e
  run_program_with_file_port recusam tabelas antes de qualquer efeito ou
  sessão de journal, inclusive com experimental-files.
- Value::Table contém Box de RuntimeTable (SchemaId local + TableValue
  opaco). Não aumentar o tamanho de todos os valores para conter tabela.
  Igualdade Rust do backing usa identidade Arc; não é igualdade da linguagem.
  Compartilhamento de slots usa a sessão TableRuntime, que cobra handle e
  garante identidade da sessão. Filtro usa o índice de coluna já checked;
  schema/ordem/proveniência mantidos. Não libera tabela como parâmetro,
  retorno, interpolação, lista, índice ou comparação geral.
- A análise de efeitos percorre path de read Table, registra fs.read e
  usa o mesmo catálogo e prova por site. Filter visita somente seu literal.
  Save Table usa o catálogo existente. Preflight verifica todos os candidatos
  literais de cada caminho, inclusive braços não escolhidos, grants separados,
  ceiling e extensão exata .csv; cache distingue tipo de operação e exigência
  de extensão, impedindo que uma leitura Text anterior seja usada como prova
  de extensão CSV. Gateway permanece responsável pelos caminhos concretos.
- Os limites de F4c.3a se somam aos limites de console, Text, AST, lista,
  input e filesystem. O texto temporário de read/encode usa o orçamento
  cumulativo Text existente; preview cobra simultaneamente o orçamento
  de tabela e o saldo real de saída simulada, sem duplicar LF. O decoder
  e writer recebem teto reduzido antes da construção quando aplicável.
  A métrica lógica de trabalho de tabela não é medição de CPU/RSS, nem
  cada unidade equivale a um passo AST. Não há novos parâmetros de policy
  para ampliá-la. Cada sessão é recriada a cada execução.
- DataError mantém espécie, linha/registro/offset e coluna quando disponíveis,
  sem payload/caminho nos novos diagnósticos. Limite vira ABS-RUN-003;
  erro conhecido de dados vira ABS-RUN-008; inconsistência interna vira
  ABS-INT-001. O read virtual de bytes pode aparecer confirmed mesmo
  se a análise CSV subsequente falhar: nesse caso não há write posterior.
  CSV inválido, fórmula e limite não geram efeito de save.
- Sem alteração no host real, formato de journal, lockfile, dependências,
  gramática ou política de autoridade. Nenhuma autorização nova em build
  padrão ou experimental. O gate de dependências/licenças e promoção
  de I/O real permanece pendente, sem publicação.

## Testes

14 testes Core isolados sem feature, 15 com feature, e 3 testes CLI
(mais um teste de recusa do port e seu preflight na configuração Core
com feature). Exercitam pipeline
com releitura Text da saída virtual para testar bytes efetivamente
serializados, preview/alias/zero, separador, efeitos potenciais,
negação antes de console, cache de extensão, proveniência de caminho,
CSV inválido, fixture desconhecida, fórmula, no-clobber, saldo de saída
e bloqueio de execução real. O teste CLI cria arquivo real sintético
incompatível com os dados virtuais e verifica que o script não o lê nem
grava saída real. Nenhum dado privado. Testes anteriores preservados:
table_runtime, table_conformance, table_types, table_preview, depth_cli,
file_dry_run e adapter_api.

## Evidência local de aprovação

Logs do autor em 27/12/2026:
- cargo fmt --all, cargo check --workspace --locked --offline,
  Clippy padrão/experimental com -D warnings aprovados;
- table_simulation Core isolado: 14/14 e 15/15 respectivamente;
  table_simulation_cli: 3/3, depth_cli: 3/3;
- execução manual: Simulation: complete; No real script effects executed;
  colunas id/nome/idade/ativo, IDs 0001 e 0003 preservados,
  Gabriel (22) e Ana (26), dois ativos, leitura e escrita virtuais
  confirmadas, dois efeitos de console.

| Configuração | Aprovados | Falhas | Ignorados | Exit |
|---|---:|---:|---:|---:|
| Debug padrão | 847 | 0 | 1 | 0 |
| Release padrão | 847 | 0 | 1 | 0 |
| Debug experimental | 873 | 0 | 1 | 0 |
| Release experimental | 873 | 0 | 1 | 0 |

Duas execuções da matriz completa tiveram os mesmos resultados.
A previsão de 846 ativos padrão foi superada por um teste; o total
observado prevalece. Os testes Core isolados não são a mesma
configuração do workspace (CLI declara dev-dependency com feature
experimental-files no Core). Nenhum teste ignorado foi promovido
a aprovado. Não é auditoria independente ou homologação de I/O real.
Fmt --check e builds release separados não foram apresentados no log local. CI #3 verde para o commit bcb9e69 conforme captura do autor (5m44s); sem acesso aos logs individuais.

## Próximo

Commit e CI deste checkpoint comprovados.
A [F4c.4 candidata](F4c_4_EXECUCAO_CSV.md) integra o adapter experimental e seus gates de autorização, journal, no-clobber, orçamento e erros. As barreiras descritas acima são históricas da F4c.3b, não uma descrição da F4c.4.
Ver [gate F4c.4](F4c_4_GATE.md).
F4c.5 benchmarks comparáveis e homologação.
Nenhuma mudança de sintaxe aprovada ou decisão de publicação antecipada.
