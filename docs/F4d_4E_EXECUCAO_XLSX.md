# F4d.4e — Leitura XLSX real experimental

27/12/2026 | Validação Windows aprovada; CI ainda não confirmada.
Não significa promoção do filesystem, XLSX ou RF11 para produção.

## Gate de entrada

F4d.4d.2 aprovada pelo autor no Windows: check, 11/11 Core padrão,
12/12 Core experimental, 5/5 CLI, depth_cli 3/3; demonstração virtual
com uma linha e duas operações confirmadas. Corrigido aviso
chunks_exact_to_as_chunks do Clippy conforme a alteração comprovada
pelo autor; ambos os Clippy passaram com -D warnings. Duas rodadas
da matriz: 938 ativos padrão / 981 experimentais em debug e release,
zero falhas, um ignorado por configuração e exit 0. Git/CI deste
checkpoint ainda a confirmar.

## Contrato e escopo

A mesma sintaxe de simulação funciona em execução experimental
autorizada, com planilha explicitamente nomeada e colunas tipadas:

```abs
read clientes from: "entrada/clientes.xlsx" sheet: "Clientes" columns:
    text id
    text nome
    int idade
    bool ativo

ativos = filter clientes where ativo == true
save ativos to: "saida/ativos.json"

show ativos
total = len(ativos)
show "Clientes ativos: {total}"
```

- Não há mudança de gramática, tipos, dependências ou lockfiles.
- O build padrão não ganha acesso a arquivos reais. O CLI
  experimental ainda exige source/journal vinculados e grants
  explícitos. `-r entrada -w saida` tem a semântica já aprovada.
- Apenas leitura de tabelas XLSX, com sheet literal exato e columns
  explícitas. Escrever tabelas só em CSV/JSON. Não há encoder XLSX,
  atualização de workbook, cálculo de fórmulas, inferência de datas,
  macros, acesso de rede nem resolução de links externos.
- Leitura sem columns permanece decodificação de texto UTF-8, não
  detecção automática de planilha. O save textual genérico também
  preserva seu contrato: não é um escritor de workbook XLSX.
- Todos os possíveis alvos de operação (inclusive branches não
  selecionados) são autorizados antes de console, leitura ou reserva
  de histórico. Caminhos dinâmicos não comprováveis, extensões
  incompatíveis, grants insuficientes e teto de policy negam a execução.
- O port autorizado recebe o buffer binário completo, não caminho
  absoluto, handle do OS ou acesso ambientado no Core. A simulação
  continua exclusivamente com bytes das fixtures, sem fallback real.

## Integração da infraestrutura

O decoder puro e a representação canônica de F4d.4d.1–2 não mudam.
O novo caminho chega à mesma sessão física de leitura, por
`ReadSession::read_xlsx`, que verifica o sufixo e chama a rotina
comum de leitura delimitada. Seleção de raiz, verificação da cadeia
de diretórios e folha, no-follow, nomes exatos, identidade de
handle, mesmo device, arquivo regular, link único, rechecagem antes
e depois da leitura, bytes observados inclusive falhas e limites
cumulativos são compartilhados com leitura textual.

A única diferença é devolver os bytes sem exigir UTF-8 do ZIP.
O Core valida o resultado do port e entrega a mesma cópia ao
decoder, que reserva orçamento antes de descompressão/XML,
verifica framing e integridade física do workbook, valida todas
as abas (inclusive não escolhidas) e só então monta a tabela.
Sem leitura secundária para o decoder, arquivos intermediários,
execução de Excel ou descompactação em disco.

O limite físico individual continua 1 MiB; o orçamento cumulativo
de leitura 8 MiB e máximo de 64 tentativas abrangem texto e XLSX
juntos, com sonda de EOF/overflow e limites de trabalho de
metadados. Limites de tabela e expansão continuam os da F4d.4d.1.
Esses são limites lógicos/físicos do contrato, não teto RSS/tempo
de relógio. O modelo de identidade não é snapshot atômico nem
sandbox de OS para filesystem hostil; continuam as restrições
experimentais de E05.

## Port confiável e journal

Mantém compatibilidade dos ports Rust existentes. A capacidade
interna `supports_xlsx()` é false por padrão e `read_xlsx()` nega
por padrão. O preflight textual legado permanece conservador.
O adaptador bound opta explicitamente por
`preflight_file_access_with_xlsx` antes de reservar run; o Core
repete preflight com a capacidade real do port antes de efeito.
Não surge uma nova permissão do script: a operação ainda é fs.read.

A leitura física continua entre begin e finish do journal
durável. Mudança observada de bind/store antes/depois descarta o
payload. A incerteza não leva a retry, fallback nem replay.
Leitura bem-sucedida e decode rejeitado: fs.read confirmed,
run sealed-stopped, nenhum fs.write.new. Falha física conhecida:
fs.read failed-known; resultado desconhecido permanece unknown.
Uma publicação válida de CSV/JSON usa o mesmo no-clobber e
evidência de metadados de E05; não sobrescreve a planilha de origem.

## Evidências exigidas

- 7 novos testes de port confiável (somente feature); 7 novos
  testes adapter_api; 2 testes físicos de orçamento/identidade.
- Preservar teste de port legado em xlsx_simulation.
- Smoke multiplataforma: grants independentes, conversão exata,
  fonte intacta, conflito no-clobber, decode rejeitado sem publicação,
  journal. Fixture workbook sintético writer_1 existente.
- Manter validação de xlsx_bridge, xlsx_simulation, xlsx_simulation_cli,
  depth_cli, clippy padrão/experimental, matriz completa, audit e
  execução real de smoke com feature. CI Windows/Linux ainda pendente
  para F4d.4d.0–4e.
- Não há compilador Rust instalado no ambiente de preparação do patch.
  Compilação, testes e smoke real de F4d.4e dependem dos resultados
  do autor e CI; o smoke Python foi checado sintaticamente.

## Validação

```powershell
cargo fmt --all;
cargo check --workspace --locked --offline;
cargo test -p absoluta-core --features experimental-files --test xlsx_file_port --locked --offline --quiet;
cargo test -p absoluta-cli --features experimental-files --test adapter_api --release --locked --offline --quiet;
cargo test -p absoluta-cli --features experimental-files --lib --locked --offline --quiet;
cargo test -p absoluta-cli --test xlsx_simulation_cli --test depth_cli --locked --offline --quiet;
cargo clippy --workspace --all-targets --locked --offline -- -D warnings;
cargo clippy --workspace --features absoluta-cli/experimental-files --all-targets --locked --offline -- -D warnings;
cargo build -p absoluta-cli --features experimental-files --release --locked --offline;
python scripts/ci/smoke_files.py;
```

Depois matriz completa e publicação no repositório privado com CI.
Próximo gate: [F4d.4f inspeção documental](F4d_4F_INSPECAO.md)
(palavra inspect aprovada pelo autor), seguido de
F4d.5 homologação/benchmarks e gates RF11. Nenhuma alteração de
prioridades backend/APIs, automação e IA.

## Resultado Windows — 27/12/2026

Conforme logs do autor: check/fmt, Clippy nos dois modos, build release
experimental e smoke físico (incluindo XLSX e não sobrescrita) aprovados.
7/7 xlsx_file_port, 51/51 adapter_api release, 80 aprovados/1 ignorado
na lib CLI experimental, 3/3 depth_cli e 5/5 xlsx_simulation_cli.

| Configuração | Aprovados | Falhas | Ignorados | Exit |
|---|---:|---:|---:|---:|
| Debug padrão | 947 | 0 | 1 | 0 |
| Release padrão | 947 | 0 | 1 | 0 |
| Debug experimental | 997 | 0 | 1 | 0 |
| Release experimental | 997 | 0 | 1 | 0 |

Aprovada localmente no recorte experimental; CI deste checkpoint ainda
não confirmada. Auditoria F4d.4e não repetida nos logs recebidos.
Próxima tarefa: F4d.4f.1. Não promover a feature.
