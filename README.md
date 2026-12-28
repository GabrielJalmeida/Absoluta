# Absoluta |A|

Linguagem de programação autoral escrita em Rust, com sintaxe simples, tipagem estática forte e execução determinística. Projeto de linguagem de propósito geral com vocação backend, automação, dados e IA explícita; backend ainda planejado. Uma linguagem para expressar intenções com controle: código quando há certeza; IA explícita quando houver interpretação (etapa futura).

**Estado:** 0.1.0 de desenvolvimento · spec 0.1-draft · F4a/S2 tecnicamente concluída; 454 testes aprovados em debug e release offline no Windows x86_64 MSVC. Catálogo RF06 consolidado (09365ec). F4b.1 concluída tecnicamente: 485 testes release offline aprovados; Core debug 400/400, commit a801ef0. F4b.2a: política TOML de console e limites, 508 testes debug aprovados. F4b.2b: escopos lexicais, 523/523 testes release offline, Core debug 416/416, Clippy e build release aprovados; commit/push F4b.2 confirmados (6cdf580). F4b.3: dry-run estrito, 549/549 debug e casos manuais aprovados. F4b.4a: POC de leitura exclusivo de testes, 560 ativos debug/release offline Windows e 1 symlink aprovado em execução debug separada; release cumulativo e build aprovados. F4b.4b verificada em debug no Windows: 572 ativos e symlink aprovado separadamente. F4b.4c: orçamento cumulativo de leitura (584 ativos previstos e 1 ignorado no Windows; aprovação Windows confirmada pelo autor; logs detalhados indisponíveis). F4b.4d verificada: 590 ativos release offline Windows, 1 ignorado, Clippy/build release aprovados. F4b.5a verificada em release Windows: 600 ativos, 1 ignorado. F4b.5b verificada no Windows: 613 ativos release offline aprovados, 1 ignorado, fmt/check e Clippy aprovados após correção; E05 pendente. F4b.6a verificada em release Windows (630 ativos, 1 ignorado, Clippy/check JSON aprovados); F4b.6b verificada: 650 ativos release offline Windows, 1 ignorado; F4b.6c verificada: 664 ativos release offline Windows, 1 ignorado, Clippy/build/check exemplos aprovados. F4b.6d verificada: 679 ativos release offline Windows, 1 ignorado, Clippy/build release aprovados. F4b.6e verificada: simulate/--with, 694 ativos release offline Windows; E05.1 verificada, 705 ativos release offline Windows; E05.2 verificada, recuperação de journal em fixtures, 719 ativos release offline Windows; E05.3 verificada, vínculo entre fonte, raiz e store, 732 ativos release offline Windows; E05.4 verificada, 746 ativos release offline Windows; E05.5 validada no recorte local observado, adapter Rust não padrão, 683 ativos nos resumos visíveis (749 previstos), 3/3 API com feature e Clippy aprovado nos dois modos; E05.6 validada no recorte local observado, 683 ativos nos resumos visíveis (750 previstos), 10/10 no alvo com feature, Clippy/check/build experimentais aprovados; E05.7 validada no Windows no recorte comprovado: 751 ativos padrão e 770 com feature em release offline; teste de symlink separado aprovado; 20/20 no alvo adapter_api; três execuções manuais independentes completas. Gate E05 ainda pendente. Commit F4b.3/4a/4b/4c/4d/5a/5b/6a/6b/6c/6d/6e pendente. Não é um release estável nem um sandbox.

**Checkpoint atual:** S3 aceito no escopo experimental; F4c.5 versionada em 3ffbf24, CI #5 verde. F4d.1 aprovada (19/19 debug e release offline); F4d.2 aprovada na matriz Windows (888 padrão / 925 experimental, debug e release, zero falhas e um ignorado por configuração). F4d.3 aprovada localmente no Windows (907 padrão / 950 experimental, debug e release, zero falhas e um ignorado por configuração); commit/push c140d6d e CI #6 Success (6m29s) confirmados conforme log e captura do autor. O histórico abaixo não substitui os gates atuais de [STATE.md](docs/STATE.md).

## Primeiro programa

Salve como hello.abs:

```abs
show "Hello, World!"
```

No terminal, após instalar a CLI:

```powershell
absoluta hello.abs
```

## A linguagem hoje

```abs
ask nome = "Qual seu nome? "
ask int idade = "Qual sua idade? "

if idade >= 18:
    show "{nome} é maior de idade"
else:
    show "{nome} é menor de idade"

numeros = [10, 20, 30]
int vazia = []
numeros[0] = 15
show len(numeros)

for numero in numeros:
    show numero
```

Função simples; o checker infere uma assinatura estática a partir do corpo e dos usos:

```abs
fn multiplicar(a, b):
    return a * b

show multiplicar(6, 7)
```

Forma avançada: tipo explícito e expressão final como resultado:

```abs
fn media(float a, float b) -> float:
    (a + b) / 2.0

show media(3.0, 5.0)
```

Tipos: int, float, text e bool; listas homogêneas desses tipos. Não há coerções implícitas. `=` cria ou atualiza variável sem alterar seu tipo; blocos usam quatro espaços e dois-pontos. `ask` lê entrada escalar validada por meio do host; `show` imprime uma expressão. Float binário não garante precisão decimal exata.

## Desenvolvimento local

Na raiz do workspace com a toolchain Rust fixada no repositório:

```powershell
cargo install --path crates/absoluta-cli --locked --force
absoluta examples/core/first_program.abs
absoluta examples/core/ask.abs
```

Durante desenvolvimento, sem reinstalar:

```powershell
cargo run --quiet -p absoluta-cli -- examples/core/functions.abs
```

| Comando | Uso |
|---|---|
| absoluta FILE.abs | Executar diretamente |
| absoluta run FILE.abs | Executar explicitamente |
| absoluta check FILE.abs | Verificar sintaxe/nomes/tipos sem execução ou stdin |
| absoluta check FILE.abs --format json | Diagnósticos JSON v1 e requisitos de efeitos de console |
| absoluta FILE.abs --policy FILE.toml | Política restritiva de console/limites (F4b.2a; -p também aceito) |
| absoluta simulate FILE.abs | Simulação estrita sem efeitos reais do script (F4b.6e verificada; --dry-run permanece alias) |
| absoluta simulate FILE.abs --with FILE.toml | Descrição explícita de dados e grants exclusivamente virtuais (F4b.6e verificada) |
| absoluta run FILE.abs --format json | Diagnósticos JSON Lines em stderr |
| absoluta tokens FILE.abs | Inspecionar tokens |
| absoluta ast FILE.abs | Inspecionar AST |
| absoluta lowered FILE.abs | Inspecionar AST normalizada |
| absoluta source FILE.abs | Inspecionar leitura (desenvolvimento) |
| absoluta --help / --version | Referência local |

Exemplos adicionais em examples/core: conditionals.abs, logical.abs, lists.abs, list_display.abs, iteration.abs, interpolation.abs, indexing.abs, functions.abs, float.abs e ask.abs. Extensão de linguagem VS Code local em tooling/vscode (checkpoint F3; realce S2 ainda requer revisão); ícone do binário incorporado para Windows.

## Arquitetura

```text
.abs (fonte UTF-8)
  → Lexer / Tokens
  → Parser / AST
  → Lowering (normalização)
  → Resolver (nomes, slots, funções)
  → Inferência e Checker (tipos)
  → CheckedProgram
  → Interpretador / RuntimeHost
```

- crates/absoluta-core: análise e execução, sem I/O direto de console.
- crates/absoluta-cli: processo, arquivo fonte, diagnósticos, stdin/stdout.
- examples/core: programas de demonstração.
- docs: plano, decisões e evidências.
- tooling/vscode: suporte de editor local.

## Verificações

```powershell
cargo fmt --all -- --check
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --release --locked --offline
cargo build --workspace --release --locked --offline
```

Forma principal de arquivos aprovada pelo autor em 26/12/2026:

```absoluta
read dados from: "entrada/arquivo.txt"
save dados to: "saida/arquivo.txt"
```

read cria ou atualiza dados (Text); show exibe. Caminhos podem ser
variáveis de origem literal no simulador. A forma de expressão
read permanece alternativa técnica. Check público
(`absoluta check examples/core/files_preview.abs --format json`).
F4b.6d oferece dry-run com fixtures explícitas pela API Rust do Core.
F4b.6e verificada integra a simulação na CLI:

```powershell
absoluta simulate examples/core/files_preview.abs --with examples/simulations/arquivos.toml
absoluta simulate examples/core/ask.abs --with examples/simulations/console.toml
```

O TOML contém dados fictícios e concessões exclusivamente virtuais.
Na build padrão, execução real de read/save e flags -r/-w continuam negadas. E05.7 oferece rota estritamente experimental para teste local controlado, validada no recorte Windows/NTFS e Linux/ext4; homologação final pendente.
Ver [F4b6c_READ_BINDING.md](docs/F4b6c_READ_BINDING.md).

Checkpoint F4b.1: 485 testes release offline (400 Core + 85 CLI), 400 Core debug no trecho de log final, Clippy sem avisos e build release offline aprovados em F4b.1b. F4b.1a: 470 testes debug integrais. Commit/push F4b.1 confirmados (a801ef0); F4b.2a: 508 testes debug aprovados (401 Core + 107 CLI), check/fmt/Clippy e autorização manual confirmados. F4b.2b: 523/523 release offline (416 Core + 107 CLI), 416 Core debug no trecho recebido, Clippy e build release offline aprovados. Fmt/check finais, diff e push confirmados no commit 6cdf580. F4b.3: 549/549 testes debug (428 Core + 121 CLI), fmt/check/Clippy e execução manual aprovados. F4b.4a: 560 ativos debug/release offline aprovados no Windows; symlinks (ignorado no padrão) aprovado separadamente em debug; fmt/check/Clippy e build release offline aprovados. F4b.4b: 572 ativos debug Windows, fmt/check/Clippy e symlink separado aprovados; dois bloqueios de mutação por erro 32 observados; aprovação Windows confirmada pelo autor. F4b.4c: aprovação Windows confirmada pelo autor (584 ativos previstos, logs detalhados indisponíveis). F4b.4d: 590 ativos release offline Windows, 1 symlink ignorado, 29 ativos no alvo debug, Core 440 debug no trecho, Clippy/build release aprovados. F4b.5a: 600 ativos release offline Windows, 1 symlink ignorado, alvo 39 e Core 440 debug no trecho, Clippy/build release aprovados. F4b.5b: 613 ativos release offline Windows (448 Core + 165 CLI), 1 ignorado, Core 448 e alvo 44 debug no trecho anterior; build release aprovado antes da correção. Após correção de chunks_exact_to_as_chunks, fmt/check/Clippy e release offline aprovados novamente. F4b.6a: 630 ativos release offline Windows (448 Core unitários + 12 Core integração + 170 CLI), 1 ignorado, Clippy/check JSON aprovados. F4b.6b: 650 ativos release offline Windows (468 Core unitários + 12 Core integração + 170 CLI), Clippy/build release aprovados após correção, 1 ignorado. F4b.6c: 664 ativos release offline Windows (476 Core unitários + 17 Core integração + 171 CLI); Clippy/build e check dos exemplos aprovados. F4b.6d: 679 ativos release offline Windows (476 Core unitários + 32 Core integração + 171 CLI), 1 ignorado, Clippy/build release aprovados. F4b.6e: 15 novos testes CLI, 694 ativos release offline Windows aprovados; simulações manuais aprovadas. E05.1: 705 ativos release offline Windows, Clippy/build aprovados; E05.2: 719 ativos release offline Windows, 1 ignorado, Clippy/build aprovados. E05.3: 732 ativos release offline Windows, 1 ignorado, build aprovado; o log não contém Clippy/fmt/check/debug integral. E05.4: 746 ativos release offline Windows, 1 ignorado, build aprovado; fmt/check/debug integral e Clippy não aparecem no log. E05.5: 749 ativos esperados; 683 nos resumos visíveis release offline Windows (log truncado), 1 ignorado, 3/3 testes de API com feature. Clippy padrão e com feature aprovados após correção; check com feature e build release ambos modos aprovados antes da correção. E05.6: 750 ativos padrão esperados, 683 nos resumos visíveis release offline Windows (log truncado), 1 ignorado, 10/10 API/CLI com feature, check/Clippy/build experimentais e build release padrão aprovados. E05.7: 751 ativos padrão e 770 com feature em release offline; teste de symlink separado aprovado; 20/20 no alvo adapter_api; três execuções manuais independentes completas; check/Clippy/build experimentais e build padrão aprovados. Debug integral e matriz Linux/FS pendentes. Linux/CI, auditoria e corpus independente não comprovados.

E05.1 verificada adicionou um port Rust não padrão (feature experimental-files)
para integrar os POCs exclusivamente em testes. O journal é compartilhado
entre read e write-new no adapter de fixture. Não altera permissões da CLI;
a autorização de arquivos reais ainda depende do gate E05. E05.2 verificada adiciona envelope de run e bloqueio conservador de novas sessões em caso de histórico interrompido, incerto ou inválido; retenção limitada em fixtures, sem replay. E05.3 verificada deriva a raiz do arquivo .abs aberto e vincula journals às identidades observadas de projeto/store. E05.4 verificada registra evidência de objeto/parent/tamanho antes da publicação e permite inspeção read-only, sem mudança de estado, retry ou certeza de conteúdo. E05.5 consolida em src/file_adapter, biblioteca experimental não padrão, com interface Rust de âncora confiável, grants, teto, capacidades e limites. E05.6 acrescenta administração explícita (init/status) ao binário com feature. E05.7 integra grants -r/-w e policy restritiva a uma rota de execução exclusiva dessa build, com preflight antes da reserva do run. A CLI padrão continua bloqueada.

## Documentação e direção

- [Estado operacional](docs/STATE.md)
- [Plano mestre — baseline 4.0](docs/PROJETO_FINAL_ABSOLUTA.md)
- [Decisões F4a](docs/F4a_DECISOES.md)
- [Listas, controle e interpolação](docs/F4a_LISTAS.md)
- [Funções](docs/F4a_FUNCOES.md)
- [Float](docs/F4a_FLOAT.md)
- [Entrada ask](docs/F4a_ASK.md)
- [Catálogo de assinaturas e efeitos — RF06](docs/F4a_RF06.md)

- [F4b.1a — análise de efeitos](docs/F4b1_EFEITOS.md)
- [F4b.1b — autorização de console](docs/F4b1_AUTORIZACAO.md)

- [F4b.2a — política TOML](docs/F4b2_POLICY.md)
- [F4b.2b — escopos lexicais de arquivos](docs/F4b2_ESCOPO_ARQUIVOS.md)
- [F4b.3 — dry-run estrito](docs/F4b3_DRY_RUN.md)
- [F4b.4a — POC de leitura por handles](docs/F4b4_LEITURA_POC.md)
- [F4b.4b — Identidade de diretórios](docs/F4b4_IDENTIDADE.md)
- [F4b.4c — Limites cumulativos de leitura](docs/F4b4_LIMITES_LEITURA.md)
- [F4b.4d — Limites de trabalho do filesystem](docs/F4b4_TRABALHO_FS.md)
- [F4b.5a — Escrita nova sem sobrescrever (POC)](docs/F4b5_ESCRITA_POC.md)
- [F4b.5b — Journal experimental](docs/F4b5_JOURNAL.md)
- [E05.2 — Recuperação de journal](docs/F4b_E05_2_RECUPERACAO.md)
- [E05.3 — Vínculo entre fonte, raiz e journal](docs/F4b_E05_3_VINCULO.md)
- [E05.4 — Reconciliação e retenção](docs/F4b_E05_4_RECONCILIACAO.md)
- [E05.5 — Adapter Rust experimental](docs/F4b_E05_5_ADAPTER.md)
- [E05.6 — Administração experimental do journal](docs/F4b_E05_6_BOOTSTRAP.md)
- [E05.7 — Execução controlada experimental](docs/F4b_E05_7_EXECUCAO.md)
- [E05.8 — Arquivamento explícito (release Windows validada)](docs/F4b_E05_8_ARQUIVO.md)
- [CI — Integração contínua Windows/Linux e macOS opcional](docs/CI.md)
- [E05 — Matriz de homologação e retenção](docs/F4b_E05_HOMOLOGACAO.md)

Apenas para desenvolvimento, em uma build com a feature experimental-files,
a CLI aceita `absoluta files init projeto/programa.abs` e
`absoluta files status projeto/programa.abs`. Executar a partir de uma
âncora local dedicada e controlada, com a fonte numa subpasta.
Init cria run-journal; status não modifica o histórico. Na E05.8 experimental,
`absoluta files archive projeto/programa.abs` arquiva explicitamente um lote
cheio de runs selados conhecidos, preservando os registros originais;
limite de 272 runs totais por store e nenhum desbloqueio de run incerto. Nenhum desses
comandos executa o script ou concede leitura/escrita ao script.
Na E05.7 experimental, somente após init explícito, um run separado
pode selecionar a rota experimental com as flags aprovadas:
`absoluta projeto/programa.abs -r entrada -w saida`.
Usar somente fixture sintética em âncora dedicada; a feature
não é padrão, não é release e não é sandbox. Policy opcional [fs]
é restrição adicional, não concessão.
- [E05.1 — Port experimental](docs/F4b_E05_1_PORT.md)
- [E05 — Recorte e superfície inicial de arquivos](docs/F4b_E05.md)
- [F4b.6a — Superfície e efeitos estáticos de read/save](docs/F4b6a_SUPERFICIE.md)
- [F4b.6b — Execução em memória de read/save](docs/F4b6b_SIMULACAO.md)
- [F4b.6c — Read binding e caminhos em variáveis](docs/F4b6c_READ_BINDING.md)
- [F4b.6d — Dry-run de arquivos com fixtures explícitas](docs/F4b6d_DRY_RUN_ARQUIVOS.md)
- [F4b.6e — Comando simulate e descrição TOML (verificada)](docs/F4b6e_SIMULATE.md)
- [Diretriz geral de excelência e revisão estratégica (dados, IA, APIs, visualização)](docs/REVISAO_ESTRATEGICA.md)
- [Revisão estratégica de dados e visualização](docs/REVISAO_ESTRATEGICA_DADOS.md)
- [Roadmap de software backend — F6c–F6h (planejado)](docs/ROADMAP_BACKEND.md)

Próximo gate: CI #1 verde; avanço experimental restrito aprovado conforme [parecer E05](docs/F4b_E05_PARECER.md), [decisões F4c](docs/F4c_DECISOES.md) e [PoC CSV](docs/F4c_1_POC.md); PoC isolada validada no Windows (17/17 debug e release offline); [F4c.2a](docs/F4c_2a_SINTAXE.md) validada no Windows (789 ativos padrão e 815 release experimental, um ignorado por configuração); [F4c.2b](docs/F4c_2b_TIPOS.md) e [correção iterativa de pilha](docs/F4c_2b_PILHA.md) validadas no Windows (811 ativos padrão e 837 experimentais em debug/release offline, 1 ignorado por configuração, zero falhas); CI Windows/Linux aprovada no commit 74c5345; [F4c.3a](docs/F4c_3a_RUNTIME_PURO.md) validada localmente introduz runtime de tabela puro (829/855 ativos padrão/experimental); [F4c.3b](docs/F4c_3b_SIMULACAO_CSV.md) validada localmente integra o evaluator e simulação explícita de CSV (847/873 ativos padrão/experimental em debug/release, zero falhas, 1 ignorado por configuração); check, run sem a rota experimental autorizada e simulate sem --with ainda recusam tabelas válidas; execução com fixture virtual explícita comprovada localmente e CI #3 verde em bcb9e69; fechar critérios de suporte e riscos residuais antes de promoção; não promover a rota experimental à distribuição antes dos gates; superfície principal já aprovada. Depois filesystem seguro, revisão comparativa aprovada pelo autor e F4c (CSV fictício). A diretriz de excelência exige pesquisa, experimentos e ADR antes dos respectivos domínios de dados, IA, consumo e construção de APIs e visualização; não antecipa implementação. Os nomes --read/-r e --write/-w já foram aprovados e E05.7 os aceita apenas na build experimental. IA, browser, módulos, execução real de tabelas homologada, permissões de arquivos homologadas, servidor/API e persistência de aplicações ainda não são funcionalidades implementadas. A trilha backend aprovada integra o caminho principal antes da estabilização geral, mantendo a abertura pública elegível após F5 sob os gates. A publicação será deliberada pelo autor após os gates; licença pública ainda não definida.

E05.7: revisão d667788, Windows x86_64 MSVC (NTFS nas unidades do repositório e temporário) e Kali Linux x86_64 GNU (ext4, temporário de testes em ext4; /tmp do sistema em tmpfs); suites debug/release offline e builds padrão/experimental, fmt/check/Clippy aprovados. Windows: 751 ativos padrão e 770 com feature, um symlink ignorado e aprovado separadamente duas vezes; Linux: 751/770 ativos, nenhum ignorado. Três demonstrações Windows e uma Linux completas; cmp confirmou igualdade dos bytes no Linux. Resultados são locais, não auditoria independente.

E05.8 implementada, aprovada como decisão de desenho pelo autor em 26/12/2026: arquivamento explícito, apenas lotes de 16 runs selados conhecidos; originais preservados, IDs monotônicos por store, 16 lotes arquivados + até 16 ativos (272 no total). Sem rotação, remoção, recuperação ou replay automáticos. CI Windows/Linux verde no resumo; avanço experimental restrito aprovado pelo autor; promoção pendente; nenhuma promoção à build padrão.

27/12/2026: Windows local E05.8 — cargo fmt, cargo check padrão e Clippy padrão/experimental aprovados; release offline 757 ativos padrão e 783 com feature, zero falhas, 1 symlink ignorado por suite; adapter_api 27/27 (incluídos nos 783). Debug integral, fmt --check, symlink separado e builds release separados não constam do log local; CI #1 posteriormente verde nos dois jobs obrigatórios, sem logs individuais nesta revisão.

CI aprovada pelo autor em 27/12/2026: automatizar Windows/Linux no GitHub Actions para cada push em main e PR para main; macOS opcional sob execução manual. Workflow e smoke sintético versionados em 6763265. CI #1: Success (Ubuntu 24.04 e Windows 2025, macOS opcional não executado, 4m05s), conforme captura do autor; logs individuais e FS dos runners não acessíveis. Kali permanece para testes específicos de segurança/FS. Repositório privado e feature de arquivos continuam restritos. Ver [CI](docs/CI.md).

Autoria: Gabriel José de Almeida, com assistência de IA.

### F4c.3b — Simulação CSV (validada localmente)

```powershell
cargo run --quiet -p absoluta-cli -- simulate examples/data/csv_simulation.abs --with examples/simulations/clientes.toml
```

Exemplo fictício e virtual; nenhuma saída real. Ver [contrato e gates](docs/F4c_3b_SIMULACAO_CSV.md).

Validação Windows: matriz debug/release offline, 847 testes ativos padrão e 873 experimentais em cada modo, zero falhas e 1 ignorado por configuração; Clippy nos dois modos, check, regressão de pilha e demonstração aprovados. Commit bcb9e69 e CI #3 verdes (5m44s no resumo compartilhado). F4c.4 integra CSV real exclusivamente à rota experimental, aprovada no Windows e CI #4 verde no commit 0fc984c; a build padrão continua bloqueada. Ver [plano de integração real](docs/F4c_4_GATE.md) e [F4c.4](docs/F4c_4_EXECUCAO_CSV.md).

### F4c.4 — CSV real experimental (validação e CI aprovadas)

A execução real de tabelas exige a build experimental, setup explícito do journal, grants autorizados e projeto local controlado. Não é ativada em build padrão, por policy sozinha ou por fixtures de simulação.

```powershell
cargo build -p absoluta-cli --features experimental-files --release --locked --offline
python scripts/ci/smoke_files.py
```

O smoke usa apenas arquivos temporários sintéticos e verifica bytes, contagem, recusa de grants, no-clobber e journal. Não há novo comando, dependência, alteração de lockfile, schema de journal ou sintaxe nesta revisão. Validação Windows: matriz offline debug/release, 851 ativos padrão e 888 experimentais por modo, zero falhas, um ignorado por configuração. Smoke real, check, Clippy e build release experimental aprovados; inventário de dependências e cargo audit exit 0. Commit/push 0fc984c e CI #4 Success em 6m21s conforme captura do autor; revisão integral de licenças antes de publicação. Ver [F4c.4](docs/F4c_4_EXECUCAO_CSV.md). [F4c.5](docs/F4c_5_BENCHMARKS.md) medirá correção, desempenho e ergonomia sem afrouxar os limites. O [harness de comparação](docs/F4c_5_HARNESS.md) é independente do workspace Rust. O [parecer F4c.5](docs/F4c_5_PARECER.md) registra 126/126 amostras válidas, 16/16 probes Absoluta, 12/12 testes do harness no Windows, tempo e memória observados, com [evidências](docs/F4c_5_RESULTADOS_WINDOWS.json). Aceite manual S3 aprovado e CI #5 verde em 5m21s no commit 3ffbf24.


### F4d.1 — JSON tipado (prova de conceito histórica)

Direção aprovada: reutilizar read/columns/filter/save para JSON e CSV,
com XLSX read-only condicionado aos próximos gates e sheet explícito.
Ver [decisões F4d](docs/F4d_DECISOES.md) e [PoC JSON](docs/F4d_1_POC_JSON.md).
O workspace isolado tooling/json-poc teve 19/19 aprovados em debug e
release offline, Clippy aprovado e lockfile gerada conforme log Windows. Na F4d.1 isolada, ainda não usar essas extensões na CLI;
nenhuma mudança no Core, CLI, permissões ou lockfile de produção.


### F4d.2 — Leitura JSON tipada em simulação (Windows aprovado)

Ver [contrato e validação](docs/F4d_2_LEITURA_JSON.md).
Mesma tabela tipada do CSV; filter, show, len e save CSV virtual
reutilizados. Nenhuma execução real de tabela JSON e nenhuma escrita
JSON nessa etapa histórica. O binário padrão continua sem permissões de arquivo.

```powershell
cargo run --quiet -p absoluta-cli --locked --offline -- simulate examples/data/json_simulation.abs --with examples/simulations/clientes-json.toml
```

### F4d.3 — Conversão de tabelas CSV/JSON (Windows aprovado)

Mesma tabela, mesma sintaxe, formato selecionado pela extensão do destino.
Nenhuma função convert nem grant implícito.

```abs
read clientes from: "entrada/clientes.csv" columns:
    text id
    text nome
    int idade
    bool ativo
ativos = filter clientes where ativo == true
save ativos to: "saida/ativos.json"
```

O caminho inverso troca apenas as extensões. A escrita JSON compacta
preserva tipos e ordem de columns; orçamento, autorização e no-clobber
são compartilhados. Simulação com fixtures e execução real exclusivamente
no build experimental, ambas validadas no Windows. Matriz offline
completa aprovada (907/950 ativos padrão/experimental em debug/release).
CI #6 verde no commit c140d6d. XLSX ainda indisponível. Ver [contrato e gate](docs/F4d_3_CONVERSAO_JSON.md).

### F4d.4a — Pesquisa XLSX

[Pesquisa e contrato candidato](docs/F4d_4A_PESQUISA.md): 12 fixtures sintéticas, 48 observações, 4 testes Python aprovados; XLSX ainda indisponível. Contrato aprovado pelo autor. [F4d.4b](docs/F4d_4B_POC_XLSX.md): PoC isolada ZIP/XML aprovada: 39/39 debug/release, lockfile e Clippy Windows aprovados; audit exit 0 confirmado. [F4d.4c](docs/F4d_4C_DECODER_XLSX.md): decoder isolado aprovado no Windows (92/92 debug/release, Clippy, audit exit 0). [F4d.4d.0](docs/F4d_4D0_INTEGRIDADE_XLSX.md): integridade física aprovada no Windows (104/104 debug/release, audit exit 0, perfil e inventário recebidos). [F4d.4d.1](docs/F4d_4D1_CORE_XLSX.md): integração pura aprovada no Windows (921/964 ativos padrão/experimental em debug/release, zero falhas).

### F4d.4d.2 — Sintaxe e simulação XLSX (Windows aprovado)

Ver [contrato e exemplo](docs/F4d_4D2_SIMULACAO_XLSX.md).

Matriz Windows: 938/981 ativos padrão/experimental, debug/release, zero falhas e um ignorado por configuração; Clippy limpo após correção de as_chunks. [F4d.4e](docs/F4d_4E_EXECUCAO_XLSX.md) leitura real experimental aprovada no Windows: 947/997 ativos padrão/experimental, zero falhas, um ignorado. [Inspeção nativa de documentos](docs/F4d_4F_INSPECAO.md): inspect aprovado; núcleo puro F4d.4f.1 aprovado no Windows (960/1010); integração F4d.4f.2 aprovada no Windows (986/1036); F4d.4f.3 inspeção real experimental aprovada no Windows (994/1050 ativos padrão/experimental).

### F4d.4e — Leitura real XLSX experimental (validação Windows aprovada)

Ver [contrato e validação](docs/F4d_4E_EXECUCAO_XLSX.md) e [exemplo](examples/data/xlsx_to_json.abs).

A mesma sintaxe de simulação lê workbook com sheet e columns explícitas no adaptador experimental bound, com journal e grants. Salva tabelas somente em CSV/JSON, sem sobrescrita e sem modificar a planilha original. Build padrão continua bloqueado para I/O real.

### F4d.4f.1 — Núcleo de inspeção (Windows aprovado)

[Contrato e validação](docs/F4d_4F1_NUCLEO_INSPECAO.md): prévia limitada e descoberta de colunas/abas CSV, JSON e XLSX sem inferir schema. Matriz Windows: 960/1010 ativos padrão/experimental nos dois perfis, zero falhas, um ignorado e exit 0.

### F4d.4f.2 — Inspect em simulação (Windows aprovado)

[Contrato](docs/F4d_4F2_SINTAXE_SIMULACAO.md) e [exemplo](examples/data/document_inspection.abs). Document separado de Table, metadados por show columns/sheets, prévia por show. Matriz Windows 986/1036 ativos padrão/experimental, zero falhas.

### F4d.4f.3 — Inspect real experimental (Windows aprovado)

[Contrato](docs/F4d_4F3_EXECUCAO_INSPECT.md). Reutiliza o journal e a autorização de leitura do filesystem experimental; apenas -r para inspecionar. Build padrão e simulação sem acesso real. Nenhuma promoção automática.

### F4d.5a — Homologação e benchmarks

Matriz F4d.4f.3: 994 padrão e 1050 experimental em debug/release, zero falhas, um ignorado por configuração, exit 0. [Protocolo F4d.5a](docs/F4d_5A_BENCHMARKS.md) compara workloads tipados JSON/XLSX e mede inspect CSV/JSON/XLSX separadamente. Resultado completo recebido e conferido; CI ainda pendente. Sem promoção do filesystem experimental.

### F4d.6a — Profiling e engenharia de desempenho

[Baseline F4d.5](docs/F4d_5_PARECER.md) e [profiling F4d.6a](docs/F4d_6A_PROFILING.md): busca de liderança mensurável sem reduzir garantias, análise das fases internas do decoder XLSX e workload puro Core. Validação Windows aprovada (106 ativos + profiling manual). [F4d.6b redução de alocações XML](docs/F4d_6B_ALOCACOES_XML.md) aprovada no Windows (110 ativos, zero falhas; decode XLSX de 10.000 linhas 76,14 → 53,26 ms); [F4d.6c otimização do decoder](docs/F4d_6C_DECODER.md) aprovada localmente (113 ativos, decode 53,05 ms, inspeção com pequena regressão a reavaliar); [F4d.6d guard XML](docs/F4d_6D_GUARD.md) aprovada localmente (116 ativos, decode 48,15 ms, redução acumulada de 36,76%); [F4d.6e comparação pareada](docs/F4d_6E_COMPARATIVO.md) validada no Windows, meta competitiva ainda não atingida (10 mil linhas: 117,82 ms vs Calamine 99,50 ms); [F4d.6f perfil CLI](docs/F4d_6F_PERFIL_CLI.md) aprovado no Windows (42 amostras; gargalos no processamento XML e ports reais); [F4d.6g caminhos XML](docs/F4d_6G_CAMINHOS_XML.md) aprovada localmente (120 ativos PoC, comparação pura pareada: -6,15% a 10 mil linhas); [F4d.6h handles emprestados](docs/F4d_6H_HANDLES.md) funcionalmente aprovada, ganho misto (não consolidada); [F4d.6i atributos XML](docs/F4d_6I_ATRIBUTOS_XML.md) aprovada no recorte puro Windows (124 ativos PoC; -24,06% no workload de 10 mil linhas). Otimizações refinadas adiadas por decisão do autor para após a meta do produto. [Gate funcional final e decisões](docs/F4d_ACEITE.md) aprovado no Windows; CI pendente. [F5.0 — revisão inicial de IA explícita](docs/F5_0_REVISAO_IA.md) aprovada em direção pelo autor, sem provider real liberado.


### F5 — IA nativa (experimental)

A primeira operação nativa de IA faz classificação tipada de uma
coluna de texto, com resultado de schema previsível. Ver
[contrato e testes](docs/F5_1_CLASSIFY_TIPOS.md) e
[exemplo](examples/data/ai_classify_preview.abs). A direção foi
aprovada pelo autor; F5.1 passou nos testes direcionados Windows.
[F5.2 — engine offline](docs/F5_2_ENGINE_FAKE.md) aprovada nos testes direcionados Windows, com
fixture determinística, validação estrita de respostas, autorização
explícita no host e limites cumulativos. [F5.3 — replay e simulação](docs/F5_3_REPLAY_E07.md) validada no Windows (1043 padrão, 1099 experimental em debug/release, zero falhas): integração pela CLI exclusivamente com respostas sintéticas, grant independente e corpus E07 versionado. Ainda não há modelo real, gasto ou JSON de integração exigido no script.


[F5.4a — PoC local de IA](docs/F5_4A_POC_LOCAL.md) aprovada no E07 Windows: 24/24 DEV e 112/120 TEST corretos, 100% contrato válido, macro-F1 TEST 0,95692 e zero falhas técnicas. [F5.4b — PoC Gemini API](docs/F5_4B_GEMINI_API.md): 29 testes offline cumulativos aprovados no Windows após correção do ambiente de teste; smoke remoto 4/4 completo, segunda tentativa interrompida por timeout (1/4 observado). Sem gate de qualidade remoto completo. [F5.4 — parecer e decisão multiprovedor](docs/F5_4_ACEITE.md) e [F5.5 — arquitetura de integração](docs/F5_5_MULTIPROVEDOR.md): modelos selecionáveis, protocolo independente do script, sem envio remoto implícito. A F5.5 já integra os provedores local/Ollama, Gemini, OpenAI e custom OpenAI-compatible à rota experimental, com autorização explícita `--ai` por execução e seleção `set ai`. O gate sintético F5.6 passou no Windows/Linux ([evidência e limites](docs/F5_6_VALIDACAO.md)); não confundir a avaliação anterior dos modelos com uma validação de qualidade universal. Confira [o parecer F5](docs/F5_ACEITE.md) e o [aperfeiçoamento de desempenho](docs/F5_7B_CANDIDATOS.md). O backend/API continua planejado, não disponível como servidor.

Uso experimental, com o binário construído com `experimental-files` e projeto/journal inicializado:

```powershell
absoluta list ai
absoluta set ai local
absoluta show ai
absoluta projeto/programa.abs -r entrada -w saida --ai local
```

Ollama deve estar instalado e o modelo disponível. Para Gemini/OpenAI, selecionar o perfil e fornecer a chave na variável de ambiente correspondente apenas durante a execução; para custom, usar a URL base OpenAI-compatible e a referência de variável aprovada. Não gravar chaves no código, no Git ou no comando. Consulte o [aceite F5](docs/F5_ACEITE.md) para o recorte experimental e as limitações de qualidade e segurança.
