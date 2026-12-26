# F4b.6c — Leitura como binding e caminhos de origem literal

26/12/2026 — contrato principal aprovado por Gabriel. Implementação
verificada em release offline Windows: 664 ativos, 1 symlink ignorado; Clippy/build release e checks dos exemplos aprovados; Core debug 493 no trecho. F4b.6b verificada no Windows: 650 ativos release offline,
um symlink ignorado, Clippy e build release aprovados após correção
da inicialização de Analysis no teste antigo. O trecho debug
confirma 480 testes Core. Nenhum I/O de script está liberado.

## Sintaxe ratificada

```absoluta
read dados from: "entrada/arquivo.txt"
show dados
save dados to: "saida/arquivo.txt"
```

read cria a variável Text, ou atualiza o mesmo slot Text existente; uma
atribuição a outro tipo é erro. O caminho é resolvido e lido antes de
armazenar o resultado. Falha de leitura interrompe a execução sem
escrever o slot ou executar statements posteriores; efeitos anteriores
confirmados não são revertidos. Não existe exibição ou releitura
implícita. O conteúdo é um snapshot Text em memória, reutilizável.

```absoluta
read dados from: "entrada/arquivo.txt"
show dados
show dados
read dados from: "entrada/arquivo.txt"
```

Duas leituras explícitas, não quatro. As duas instruções show usam
o primeiro snapshot. Nenhuma variável especial ou buffer global.

Caminhos podem estar em variáveis:

```absoluta
origem = "entrada/arquivo.txt"
destino = "saida/arquivo.txt"
read dados from: origem
save dados to: destino
```

O parser reaproveita NamedCommand e reconhece a forma read/from
somente como statement. Exige identificador simples e exatamente um
from:. AST Read conserva nome, label e expressão/spans; lowering
converte para Binding com Call read, preservando resolução sequencial,
escopos, inferência e verificação de tipos existentes. from não é
keyword reservada; read continua builtin protegido. Não se cria
outro evaluator. A forma anterior de expressão retorna Text como
compatibilidade técnica (por exemplo, read("a.txt") numa expressão);
não é a forma principal documentada. Nenhum modo implícito de show.

## Proveniência inicial na simulação privada

- Literal Text diretamente no argumento, ou variável Text cujas
  atribuições em **todo o frame** sejam exclusivamente literais.
  Até 16 valores textuais distintos por slot; todos os candidatos
  são verificados contra grant e teto da operação antes de executar.
  Um ramo potencial com alvo não autorizado bloqueia a execução
  antes de qualquer efeito. Reatribuições por literais são aceitas
  dentro desse teto. O cache preflight compartilha a validação de
  cada conjunto por frame, slot e operação.
- Qualquer atribuição de ask, read, expressão calculada, cópia de
  variável ou chamada torna o slot inelegível a caminho nesta fatia,
  inclusive quando outro ramo atribui literal. Parâmetros e variáveis
  de iteração também são inelegíveis. Não há análise geral de taint
  nem sanitizador aprovado; restrição conservadora temporária. Dados
  externos continuam permitidos como payload de save.
- A prova privada vincula cada chamada potencial a operação, span
  e valores possíveis. Escopos de slots de funções diferentes são
  separados. O gateway checa o valor efetivo contra essa prova
  antes de revalidar RelativePath, grants independentes e ceiling.
  Não concede autoridade por uma string nem confia no relatório
  JSON. Quotas, journal e falha conhecida de F4b.6b mantidos.
- No checkpoint F4b.6c a experiência era exclusivamente cfg(test): CLI pública,
  run, dry-run e flags não obtêm FileTargetPlan nem simulador.
  Check analisa sintaxe, tipos e efeitos sem acessar caminhos e
  continua emitindo target_kind dynamic/unresolved-file-path,
  inclusive para literais. Não há sandbox real nem autorização E05.

## Validação

14 testes novos: 8 unitários Core em file_sim, 5 Core integração em
file_surface e 1 CLI em policy_cli. Testam binding, slots, tipos,
reread, falha, nomes/labels, variáveis, limites de escolhas,
ramos potenciais, frames, proveniência importada e prova de
destino. Total aprovado em release: 664 ativos (476 Core unitários + 17 Core
integração + 171 CLI), 1 ignorado no Windows. Validação local por logs do autor. Sem alterações de dependências,
lockfile ou adapters do filesystem.

```powershell
cargo fmt --all
cargo fmt --all -- --check
cargo check --workspace --locked --offline
cargo test --workspace --locked --offline
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo test --workspace --release --locked --offline
cargo build --workspace --release --locked --offline
cargo run --quiet -p absoluta-cli -- check examples/core/files_preview.abs --format json
cargo run --quiet -p absoluta-cli -- check examples/core/files_variables_preview.abs --format json
```

Os dois check devem informar fs.read e fs.write.new, sem I/O.
Após validar, continuar dry-run de arquivos, contrato de erros,
journal/recuperação e homologação de recorte/identidade E05 no
Windows e Linux. Somente então integrar I/O real ou flags.

F4b.6d candidata: [dry-run com fixtures explícitas](F4b6d_DRY_RUN_ARQUIVOS.md) pela API Rust; execução real continua negada.
