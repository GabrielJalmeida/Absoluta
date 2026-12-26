# F4b.6e — Comando simulate

26/12/2026. Gabriel aprovou a interface principal abaixo. A base
F4b.6d foi verificada em release offline Windows: 679 ativos,
1 symlink ignorado, Core debug 508 no trecho de log; Clippy e build
release aprovados. F4b.6e verificada posteriormente (ver evidência final); gate E05 pendente.

## Interface ratificada

```powershell
absoluta programa.abs
absoluta check programa.abs
absoluta simulate programa.abs
absoluta simulate programa.abs --with simulacao.toml
```

O comando simulate substitui a apresentação principal de --dry-run.
O flag antigo permanece como alias de compatibilidade nas formas
run FILE e FILE.abs; não pode ser combinado com simulate. A API
Rust continua com nomes dry_run e fixtures. A interface humana usa
Simulation; JSON v1 preserva mode="dry-run" e os campos anteriores
por compatibilidade. Os novos campos são aditivos.

Sem --with não há carregamento automático de dados, mesmo que
um arquivo de simulação exista no diretório. Programas puros ou
com show podem completar. ask alcançado sem resposta resulta em
incomplete. Chamadas de arquivo sem grant virtual são negadas.
--with é singular, exige arquivo .toml e só é aceito em simulação.

## Descrição TOML candidata v1

```toml
simulation_version = 1
input = ["Gabriel", "22"]
directories = ["entrada", "saida"]
absent = ["saida/arquivo.txt"]

[files]
"entrada/arquivo.txt" = "Dados fictícios"

[grants]
read = ["entrada"]
write = ["saida"]
```

- input: respostas de console em ordem, strings sem delimitador
  LF/CRLF. Strings vazias são respostas explícitas.
- directories: listagem explícita de diretórios virtuais conhecidos.
- absent: listagem explícita de alvos virtuais comprovadamente
  ausentes. Omissão não significa ausência.
- files: caminho relativo virtual como chave e conteúdo UTF-8
  literal como valor. Não há campo para importar arquivos do SO.
- grants: concessões exclusivamente virtuais do operador que
  escolheu a descrição. read e write independentes; write
  significa WriteNew sem sobrescrita. Ausência de grant = negar.
  Fixture presente em files não é um grant. As chaves das tabelas
  ficam sob sua seção; use aspas nos caminhos.

Apenas simulation_version é obrigatória. Chaves desconhecidas,
tipos inválidos, duplicatas, versão incompatível, caminhos fora
do contrato e topologia contraditória falham sem executar.
O carregador restringe o TOML a 1 MiB, UTF-8 com BOM opcional,
arquivo regular escolhido explicitamente (metadados antes e
depois da abertura e leitura limitada), 128 entradas virtuais,
128 respostas de console e quotas padrão de linha/total. Core
valida caminhos normalizados, grants, pai, ausência/duplicatas,
limites e execução completa. O formato é deliberadamente estreito.
Não é parser de dados arbitrários nem adapter seguro para caminhos
controlados por scripts. Descrição e policy devem ser selecionadas
em local confiável; não há promessa de resistência a corrida do
SO ou de timeout nessa leitura de configuração.

--policy/-p continua somente como teto. Uma policy v1 não possui
seção de arquivos; logo sua seleção restringe o grant virtual
de arquivos a vazio, preservando limites e permissões de console.
É uma restrição conservadora até a homologação do contrato de
policy de filesystem. Sem policy explícita, os grants virtuais
da descrição são usados pela API in-memory. Nenhuma dessas
decisões se transfere à futura execução real.

## Relatório e segurança

Reutiliza o mesmo Core e a autorização de F4b.6d. Simulação
nunca chama o adapter real para ler/gravar dados do script,
não usa stdin real, não faz fallback a caminho do SO, não
cria arquivo de saída, não modifica a descrição TOML.
O único acesso de configuração adicional é a leitura explícita
do próprio TOML pelo CLI; fontes e políticas já são lidas
conforme seus contratos. A árvore virtual é descartada.

Human: estados complete/incomplete/failed, requisitos, transcript
escapado, contagens, registros virtuais por ID/operação/outcome.
JSON v1: campos adicionais file_records e missing_file_fixture.
Os registros não incluem caminho/payload; transcript pode conter
dados e deve ser tratado como saída simulada, não log seguro.
ABS-DRY-001/exit 6 para desconhecido alcançado; ausência comprovada
ou conflito ABS-RUN-008/exit 3; grant ausente ABS-CAP-001/exit 4.
Descrição inválida ABS-CLI-001/exit 1, em relatório JSON quando
solicitado; erro de uso mantém diagnóstico humano. Outros códigos
preservados. Nenhum efeito real é inferido de uma simulação bem
sucedida, nem há concessão automática de autoridade a run.

## Validação local

15 testes novos em dry_run_cli, total esperado de 694 ativos
(476 unitários Core + 32 integração Core + 186 CLI), 1 symlink
ignorado. Testam formas novas/alias, isolamento de arquivos
reais, ausência/desconhecido/no-clobber, console, policy,
redaction, configurações inválidas, limites e erros de uso.
Nenhuma dependência nova ou mudança no Core e Cargo.lock.
Não foi possível compilar neste ambiente de preparação.

```powershell
cargo fmt --all
cargo fmt --all -- --check
cargo check --workspace --locked --offline
cargo test --workspace --locked --offline
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo test --workspace --release --locked --offline
cargo build --workspace --release --locked --offline
cargo run --quiet -p absoluta-cli -- simulate examples/core/files_preview.abs --with examples/simulations/arquivos.toml
cargo run --quiet -p absoluta-cli -- simulate examples/core/ask.abs --with examples/simulations/console.toml
```

As duas demonstrações devem retornar Simulation: complete.
O primeiro relatório indica read e write.new confirmados apenas
virtualmente; o segundo exibe prompts e respostas simulados.
O gate E05 continua pendente: homologação técnica do recorte aprovado, validação física
Windows/Linux, journal/reconciliação real, limites e permissões
do adapter. --read/-r e --write/-w continuam rejeitados em todos
os modos; run real não recebe --with.

## Evidência posterior — 26/12/2026

694 ativos release offline Windows aprovados, 1 symlink ignorado;
Clippy/build release e os dois exemplos manuais retornaram Simulation: complete.
Os relatórios confirmam somente efeitos virtuais. F4b.6e verificada.
