# F4b / E05.1 — Port experimental de arquivos e journal integrado

26/12/2026. Verificada em release Windows; não homologação E05. Baseline 4.0,
spec 0.1-draft, versão 0.1.0. F4b.6e verificada no Windows: 694
testes ativos em release offline, um symlink ignorado, Clippy/build
release e demonstrações de simulate aprovados.

## Contrato aprovado pelo autor

Forma principal futura:

```absoluta
read dados from: "entrada/dados.txt"
save dados to: "saida/copia.txt"
show dados
```

```powershell
absoluta programa.abs -r entrada -w saida
```

As flags ainda não funcionam. Read e WriteNew independentes; raízes
relativas à pasta da fonte .abs; policy só restringe; sem overwrite,
delete, criação automática de diretórios, rede ou ampliação de
privilégios. O recorte inicial é workspace local controlado, não
sandbox contra processos hostis. A decisão de superfície e recorte
não certifica implementação ou plataforma.

## Implementação desta entrega

- Uma única prova de alvos potenciais por site, compartilhada entre
  simulador e port experimental. Mesmo catálogo, proveniência e
  revalidação lexical por operação. Caminhos importados, computados
  ou oriundos de ask continuam negados; texto lido é dado.
- FileAccess privado no AuthorizedHost; RuntimeHost continua console.
  FilePortConfig e ExperimentalFilePort acessíveis somente sob a
  feature Rust não padrão experimental-files. Dev-dependency da
  CLI ativa a feature nos testes; main não fornece rota a esse port.
  Sem novas crates, sem alteração do Cargo.lock, sem unsafe novo.
- A API experimental recebe um adapter Rust confiável, grants e
  eventual teto. Não recebe um caminho absoluto da linguagem.
  O adapter recebe RelativePath já normalizado, mas é responsável
  pela contenção física, pin de raízes, limites e registro durável.
  A API não torna confiável um adapter arbitrário.
- Core mantém journal em memória para admissões e resultados;
  64 tentativas por operação, até 1 MiB por arquivo e 8 MiB
  cumulativos por tipo. O limite de leitura também respeita o
  orçamento do evaluator, com reserva para sonda EOF. Adapter
  deve contabilizar bytes efetivamente observados, inclusive falhas.
  Limites de metadata e handles dos POCs continuam independentes;
  esses valores são tetos experimentais, não garantias de timeout.
- Erros tipados Denied, FailedKnown, Limit, Unknown sem mensagens
  brutas do SO ou conteúdo de arquivo. Unknown: ABS-RUN-009,
  exit 6 reservado (mesmo número de incomplete, código distinto);
  execução para e não há retry. FailedKnown na leitura significa
  que não foi entregue um Text válido, não que nenhuma leitura física
  ocorreu. Confirmed significa sucesso reportado pelo adapter, não
  garantia de persistência contra crash.
- POCs exclusivos de testes agora conectados ao interpreter
  através deste port: leitura e escrita compartilham um journal
  de fixture com begin/finish e sync_all, sem caminhos/payloads.
  Falha de finish impede retorno de Text e continuação do script.
  Journal do Core e journal de fixture são registros separados;
  a falha de persistência pode deixar um pendente no segundo
  enquanto o primeiro registra Unknown. Nenhum replay automático.

## Validação comprovada

7 testes Core com feature e 4 CLI no alvo file_read_poc: 705 ativos
aprovados em release offline Windows no workspace com a dev-dependency (483 Core unitários,
32 integração Core, 190 CLI), 1 symlink ignorado no Windows.
Testes cobrem grants, teto, proveniência, console, normalização,
erros tipados, payload excessivo, tentativas, fluxo real sintético,
conflito, falha de registro antes de devolver leitura e
interrupção após escrita incerta.

Log posterior: 705 ativos release offline com zero falhas, Clippy e build release aprovados, 1 symlink ignorado. Trecho debug file_surface 17/17; fmt/check/debug integral e symlink separado não aparecem no log recebido.

```powershell
cargo fmt --all
cargo fmt --all -- --check
cargo check --workspace --locked --offline
cargo test --workspace --locked --offline
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo test --workspace --release --locked --offline
cargo build --workspace --release --locked --offline
cargo test -p absoluta-core --features experimental-files --locked --offline file_port::tests
cargo test -p absoluta-cli --test file_read_poc --locked --offline -- --ignored --nocapture
```

Symlink separado pode depender de privilégio/configuração local;
registrar impedimento, sem elevar automaticamente. Manter todos
os testes anteriores, inclusive CLI negativa e simulate isolado.

## Ainda não liberado

Sem adapter de produção, seleção de flags ou policy real de
arquivos. O fixture cria raízes e journal sob controle de teste;
não implementa bootstrap seguro da raiz da fonte real. Restam
matriz Windows/Linux e filesystem local, identidade ReFS,
races de revalidação, limites de execução/bloqueio, journal
persistente com identidade de run, retenção e reconciliação de
Unknown/pendente após reinício. Não prometer exactly-once, atomicidade
transacional, sandbox ou segurança contra mutação hostil. Antes
de liberar CLI executar gate E05 e homologar limitações; depois
encerrar F4b e revisar dados antes de CSV/F4c.

Continuidade: [E05.2 — recuperação de journal](F4b_E05_2_RECUPERACAO.md), candidata.
