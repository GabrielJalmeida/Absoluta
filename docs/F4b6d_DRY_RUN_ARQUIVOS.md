# F4b.6d — Dry-run de arquivos em memória

26/12/2026 — verificada em release offline Windows: 679 ativos, 1 symlink ignorado, Clippy e build release aprovados; Core debug 508 no trecho de log.
F4b.6c verificada: 664 ativos release offline Windows, 1 symlink
ignorado; Core debug 493 no trecho; Clippy, build release e check dos
exemplos aprovados. Gate E05 ainda pendente.

## Contrato

A sintaxe já aprovada não muda:

```absoluta
read dados from: "entrada/arquivo.txt"
show dados
save dados to: "saida/arquivo.txt"
```

A API Rust do Core `dry_run_program_with_files` aceita programa
checado, respostas de console, RuntimeLimits, CapabilitySet de
console e FileDryRunConfig. O chamador confiável fornece dados
virtuais e grants por operação, com teto opcional. Cada chamada usa
um snapshot novo; não existe carregamento implícito de fixture por
caminho nem acesso a filesystem real.

Os tipos FileFixture e FileFixtureEntry representam estados conhecidos:

| Estado da fixture | Leitura | Escrita nova |
|---|---|---|
| File(bytes) | Text UTF-8 ou falha conhecida | Conflito, sem overwrite |
| Directory | Falha conhecida | Conflito |
| Absent | Falha conhecida | Criação virtual se pai conhecido e autorizado |
| Não fornecida | Incomplete | Incomplete |

Um ancestral explicitamente ausente ou que seja arquivo impede
acesso a descendentes. Toda entrada fornecida precisa de diretório
pai explícito (raiz virtual implícita). Ordem das fixtures não
importa. Pai desconhecido não é criado por save. Caminhos
normalizados por RelativePath; duplicatas normalizadas, caminhos
inválidos e topologia contraditória encerram antes da execução.

O máximo inicial de fixtures é 128, com 1 MiB por arquivo e
8 MiB agregados de conteúdo inicial. As quotas de leitura,
escrita, execução e saída são independentes e permanecem limitadas.
Os valores são candidatos, não promessa de recursos ou prazo
máximo de execução em qualquer ambiente.

## Autoridade e relatório

- Fixture não é grant. Preflight conservador verifica todos os
  alvos potenciais por site, inclusive ramos não selecionados.
  Read e WriteNew independentes; ceiling não amplia grants.
- Proveniência literal e limite de 16 escolhas da F4b.6c
  preservados. Dados importados podem ser payload, não caminho.
- O gateway verifica valor concreto, operação, site e escopo antes
  da operação virtual. Erro de autorização impede efeitos.
- FileDryRunReport inclui DryRunReport, file_records e
  missing_file_fixture. Estado desconhecido alcançado causa
  ABS-DRY-001 e incomplete; ausência conhecida causa
  ABS-RUN-008 e failed. Falta de resposta de console continua
  distinguível pelo campo missing_input.
- Registros em memória têm IDs locais, operação e outcome.
  Confirmed se refere apenas à simulação, não prova de I/O.
  Unknown por falta de fixture não é uma escrita de resultado
  incerto no disco. Não há retry, efeito posterior ou persistência.
- Nenhum caminho ou payload entra nos registros; o transcript
  pode conter dados simulados e deve ser rotulado e apresentado
  com escape adequado. Sem promessa de sigilo geral de Text.

## Limites e validação

A API era apenas do Core Rust neste checkpoint, sem nova sintaxe,
dependências ou alterações na CLI. A execução comum, o dry-run
de console da CLI e as flags -r/-w continuam negando filesystem.
O modelo não representa links/reparse points, corrida, identidade
física, permissões do SO, durabilidade ou reconciliação real.
A API não é um sandbox nem uma autorização para executar
posteriormente. Não liberar adapter real antes da homologação E05.

15 testes novos de integração Core exercitam a biblioteca fora de
cfg(test): 679 ativos aprovados em release offline (476 Core unitários, 32 integração
Core e 171 CLI), 1 symlink ignorado por padrão no Windows.
Cargo foi executado pelo autor; confirmação baseada nos logs locais.

```powershell
cargo fmt --all
cargo fmt --all -- --check
cargo check --workspace --locked --offline
cargo test --workspace --locked --offline
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo test --workspace --release --locked --offline
cargo build --workspace --release --locked --offline
```

Próximo: [F4b.6e — simulate](F4b6e_SIMULATE.md), interface da CLI aprovada e candidata; depois homologar o recorte de E05. Reconciliação do journal real,
identidade Windows/Linux e adapter com no-clobber continuam gates.
