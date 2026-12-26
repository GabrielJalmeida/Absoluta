# E05 — Checkpoint Windows e matriz de homologação

26/12/2026 · baseline 4.0 · E05.7 validada no recorte Windows comprovado.
**Gate E05 permanece aberto. Não habilitar a rota experimental por padrão.**

## Evidência verificada

A partir dos logs locais enviados pelo autor, sem auditoria independente:

| Verificação | Resultado | Escopo |
|---|---|---|
| Release padrão offline | 751 aprovados, 0 falhas, 1 ignorado | Windows; suite completa |
| Release com `experimental-files` offline | 770 aprovados, 0 falhas, 1 ignorado | Windows; suite completa |
| `adapter_api` release com feature | 20/20 | Windows; duas execuções |
| Symlink ignorado por padrão | 1/1 aprovado separadamente | Windows; duas execuções release |
| Check, Clippy `-D warnings` com feature | Aprovados | Windows |
| Build release padrão e experimental | Aprovados | Windows |
| Execução manual | Três ambientes independentes aprovados | Diretórios temporários locais com dados fictícios |

O programa executado lia `entrada/dados.txt`, exibia o conteúdo e criava
`saida/resultado.txt`. Em cada ambiente, o operador confirmou o texto lido
no destino e o status `History: available`, `Runs: 1/16`,
`Run #1: sealed-completed`, `fs.read: confirmed`,
`fs.write.new: confirmed (metadata evidence)`. A duplicação da colagem
criou ambientes independentes, não repetição automática de um run.

Contar as duas suítes separadamente; não somá-las como testes únicos.
O symlink aprovado em execução separada não altera a contagem dentro
de cada suite. FS exato, versão completa da toolchain nesta execução,
debug integral e fmt/check/Clippy padrão da revisão ainda não constam
nos logs completos apresentados. O compilador Rust não está disponível
no ambiente de elaboração dos pacotes; resultados são da máquina do autor.

## 1. Complemento Windows

Executar no repositório local, sem instalar o binário experimental globalmente:

```powershell
cargo fmt --all -- --check;
cargo check --workspace --locked --offline;
cargo clippy --workspace --all-targets --locked --offline -- -D warnings;
cargo test --workspace --locked --offline --quiet;
cargo test --workspace --features absoluta-cli/experimental-files --locked --offline --quiet;
```

Registrar tipo de sistema de arquivos das unidades usadas pelo repositório
e pela pasta temporária, sem guardar caminhos privados ou identificadores
sensíveis. Exemplo para o cenário observado (unidades F e C):

```powershell
Get-Volume -DriveLetter C,F | Select-Object DriveLetter,FileSystem;
```

Se as unidades forem diferentes na próxima execução, adaptar as letras.
Sucesso nesta matriz não autoriza todos os sistemas de arquivos Windows.

## 2. Homologação Linux (pendente)

Recomendação para o primeiro alvo: Linux x86_64 GNU, em sistema de arquivos
local nativo, como ext4, em máquina, VM ou WSL2. No caso de WSL2, copiar/clonar
no FS Linux (por exemplo em `~/projects`), não em `/mnt/c` ou `/mnt/f`.
O resultado vale para a plataforma/FS efetivamente testados; não para todos
os Linux, WSL, NTFS, armazenamento remoto ou montagem de rede.

Usar a mesma revisão completa do projeto e o `Cargo.lock` versionado.
O repositório permanece privado; não inserir tokens em arquivos, URL ou logs.
Não usar snapshot incompleto do pacote de atualização como checkout Linux.

```bash
rustup show active-toolchain
rustc --version
cargo --version
uname -sm
findmnt -T . -no FSTYPE
findmnt -T /tmp -no FSTYPE
```

Observar a toolchain fixada no repositório. Se dependências ainda não estiverem
locais, preparar ambiente Linux com toolchain e `cargo fetch --locked` em uma
etapa de setup explicitamente online; não mudar Cargo.lock nem a versão de Rust
para fazer a homologação passar. Rodar as validações abaixo offline após esse
setup. Se não houver rede/setup possível, registrar bloqueio, não aprovação.

```bash
set -e
cargo fmt --all -- --check
cargo check --workspace --locked --offline
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo test --workspace --locked --offline --quiet
cargo test --workspace --release --locked --offline --quiet
cargo build --workspace --release --locked --offline
cargo check -p absoluta-cli --features experimental-files --locked --offline
cargo clippy -p absoluta-cli --features experimental-files --all-targets --locked --offline -- -D warnings
cargo test --workspace --features absoluta-cli/experimental-files --locked --offline --quiet
cargo test --workspace --features absoluta-cli/experimental-files --release --locked --offline --quiet
cargo build -p absoluta-cli --features experimental-files --release --locked --offline
```

A quantidade de testes Linux pode diferir do Windows por `cfg`; comprovar
resumos e resultados, incluindo o caso de symlinks que não é ignorado em Unix.
Não inferir total Linux sem execução. Se houver falhas, não pular as negativas.

### Reprodução manual Linux

Depois do build experimental, a partir da raiz do checkout, usar arquivo
sintético pequeno e uma âncora única em FS local controlado (confirmar FS de
`/tmp`; se não for adequado, escolher diretório apropriado). Não instalar o
binário globalmente. Sem remoção automática do ambiente de teste:

```bash
(
    set -eu
    abs="$(pwd -P)/target/release/absoluta"
    demo="$(mktemp -d /tmp/absoluta-e05-XXXXXXXX)"
    mkdir -p "$demo/projeto/entrada" "$demo/projeto/saida"
    printf '%s' 'Dados ficticios' > "$demo/projeto/entrada/dados.txt"
    cat > "$demo/projeto/programa.abs" <<'ABS'
read dados from: "entrada/dados.txt"
show dados
save dados to: "saida/resultado.txt"
ABS
    cd "$demo"
    "$abs" files init projeto/programa.abs
    "$abs" projeto/programa.abs -r entrada -w saida
    cmp projeto/entrada/dados.txt projeto/saida/resultado.txt
    "$abs" files status projeto/programa.abs
)
```

Esperado: conteúdo correto, read/write confirmados e run selado. Um erro de
capabilidade, identidade, persistência ou integridade exige investigação,
sem fallback permissivo, sem forçar reexecução.

## 3. Retenção operacional — estado atual e decisão futura

**Contrato implementado nesta versão experimental:** 16 runs por store,
sem rotação, exclusão, export, recuperação automática, ampliação de autoridade
ou replay. Histórico cheio, incerto, interrompido ou inválido bloqueia novas
admissões; status não altera estados. Não apagar/renomear/copiar o journal
para contornar o bloqueio. Preservar evidência em caso de falha. Novo ambiente
isolado de testes com novo projeto e dados fictícios é permitido, não é uma
forma de retomar o projeto anterior ou garantir consistência de seus efeitos.

**Proposta para decisão posterior do autor (não implementada):** retenção
operacional explícita, com arquivo histórico verificável e vinculado ao store,
separação de runs selados/recebidos/incertos, limites configuráveis dentro
de tetos, minimização de metadados sensíveis, confirmação do operador para
manutenção, e proibição de liberar histórico incerto sem resolução consciente.
Não escolher automaticamente apagar, compactar ou girar; desenhar e testar o
protocolo de arquivamento antes de disponibilizar a rota para uso continuado.
Nem a proposta nem uma configuração podem transformar metadados em prova
criptográfica de conteúdo ou autorizar reexecutar efeitos conhecidos/incertos.

## 4. Riscos e condições do gate

- Escopo: operador confiável, namespace local controlado, dados sintéticos.
  Não é sandbox de SO, isolamento de processos ou segurança contra adversário
  concorrente com acesso de escrita ao projeto/store/ancestrais.
- Autoridade: grants por operação, policy que apenas restringe, análise
  estática conservadora e verificação em runtime; não há grant implícito.
- Integridade: sem overwrite/delete/mkdir, sem retry ou fallback permissivo.
  A criação de um arquivo não é uma transação multi-arquivo, e efeito anterior
  pode persistir se execução posterior falhar. Metadados não são autenticação
  nem garantia de durabilidade após crash/queda de energia.
- Limites de FS: paths, reparse, links, concorrência e falha de journal têm
  testes; faltam resultados Linux e avaliação das condições de armazenamento.
  Não ampliar para volumes remotos, sincronizados, mutáveis por terceiros,
  FUSE ou formatos não homologados. Não declarar segurança universal.
- Gate de promoção: evidência complementar Windows e Linux/FS, análise de
  riscos residuais, decisão de retenção pelo autor e critérios de suporte
  explícitos. Não promover a feature, publicar ou liberar flags no executável
  padrão antes da homologação e autorização. F4c depende desse gate e da
  revisão comparativa de dados já aprovada no roadmap.

Este checkpoint modifica somente documentação; preserva código, lockfile,
sintaxe, feature experimental e padrão restritivo.
