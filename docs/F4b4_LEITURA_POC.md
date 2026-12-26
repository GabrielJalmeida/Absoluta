# F4b.4a — POC de leitura por handles

Data: 26/12/2026. Base versionada: 6cdf580 (F4b.2, 523 release
offline). F4b.3: 549/549 debug, fmt/check/Clippy e testes manuais
aprovados. F4b.4a verificada no Windows: release cumulativo offline de 560 testes ativos e build aprovados. Commit pendente.

## Recorte deliberado: teste, não produto

A leitura real de script continua DESABILITADA. O experimento está
somente no arquivo de integração de testes da CLI, file_read_poc.rs.
Nenhum módulo de produção é importado dele. F4b.4b acrescenta experimentos no mesmo alvo de testes em [F4b4_IDENTIDADE.md](F4b4_IDENTIDADE.md). As flags --read/-r e
--write/-w continuam negadas, e [fs] não é aceito na política TOML.
Não há builtin read nem sintaxe nova. Decisão de superfície e
contrato de texto/importação ficam para o autor antes da integração.

O objetivo agora é obter evidência sobre bibliotecas de handles e
limites em Windows/Linux, usando exclusivamente fixtures sintéticas
em diretório temporário controlado. Não usar este código em diretório
hostil, com dados reais ou como sandbox. Não se afirma que todas as
restrições do gate E05 já estão satisfeitas.

## Dependências experimentais, só dev-dependencies da CLI

- cap-std = 4.0.3: Dir aberto, operações relativas e File aberto.
- cap-fs-ext = 4.0.3: open_dir_nofollow, follow(No), nonblock Unix.
- winapi-util = 0.1.11 (somente Windows): consultas de tipo de handle,
  volume, índice e número de links via wrappers seguros da Win32.
- Versões diretas fixadas para avaliar o POC. Não se declara auditoria
  de dependências ou cadeia transitiva; revisar o Cargo.lock gerado.
  Core permanece sem dependências externas e nenhum I/O é adicionado
  ao executável de produção neste subgate.

## Experimento

1. O host de teste cria e abre uma raiz confiável (fixture) uma vez.
   Não usar open_ambient_dir para alvos de script.
2. RelativePath valida o nome; FileScope decide a interseção Read
   antes de consultar o alvo real. WriteNew não autoriza leitura.
3. Para cada componente, procurar uma entrada com o nome exato
   (até 4096 entradas examinadas por diretório; sem nomes no retorno
   de erros). Isso rejeita aliases case-insensitive e nomes curtos
   não coincidentes nas fixtures controladas.
4. Checar tipo preliminar sem seguir links e abrir cada diretório
   com open_dir_nofollow. Nunca passar vários componentes ao
   follow(No), que controla apenas o último componente.
5. Abrir arquivo com OpenOptions de leitura e follow(No), nonblock
   em Unix. Inspecionar metadata no handle aberto, não reabrir por
   caminho ambiente. Exigir tipo regular, volume igual à raiz e
   número de hardlinks exatamente um; em Windows rejeitar atributo
   de reparse point e tipo não disco. Índice zero é negado.
6. Tamanho preliminar não substitui leitura limitada. Máximo inicial
   1 MiB por POC (ou limite menor), ler até esse valor mais um byte
   para detectar overflow sem truncamento silencioso. Comparar
   metadata do handle antes e depois (inclui tamanho/mtime).
7. UTF-8 estrito. BOM, CRLF e espaços são preservados no resultado
   do POC; nenhuma decisão de exposição/terminal foi tomada.
   Sem retorno parcial, erros de categorias fixas sem payload bruto.

## Ameaças não encerradas

A autoridade real depende do handle, não do prefixo textual. Porém
esta prova de conceito não resolve substituições/renomeações
concorrentes por completo, mudanças no mesmo tamanho/mtime, hardlink
criado/removido entre verificações, bind mounts no mesmo dispositivo,
reparse points de terceiros, bloqueio de I/O, FS remoto ou garantias
de índices de 128 bits em ReFS. Nenhuma verificação por nome pode
ser tomada como identidade estável. A abertura de objeto especial
sob corrida pode ter efeitos mesmo antes do primeiro read.

O gate de produção precisa de threat model documentado, fixação
dos diretórios concedidos por handles, política de raiz/FS confiável
e testes de corrida/identidade por OS, quotas cumulativas, diagnósticos,
proveniência e dry-run sem fallback real. Se não houver garantia
adequada para o recorte, manter recursos bloqueados. Não usar
canonicalize + open como substituto, nem aceitar fallback permissivo.

## Testes e critérios

Windows: 10 testes comuns + 1 teste de junction ativo; 1 teste
de symlinks (arquivo e diretório, interno/externo) fica explicitamente
ignorado no padrão por exigir Modo de Desenvolvedor ou privilégio
de criação de symlink. Rodar separado; se não puder criar as
fixtures, registrar pendência, nunca considerar aprovado.
Junction é criado via PowerShell com comando fixo e paths de fixtures
em variáveis de ambiente; removido antes do cleanup. Não faz parte
do runtime. Hardlinks somente a alvos sintéticos do próprio teste;
ausência de suporte no FS falha no teste, não é silêncio permissivo.

Linux: 10 testes comuns + 1 symlink ativo; junction específico do
Windows ausente. Unix nonblock não é garantia universal de timeout.
Total confirmado no Windows: 560 ativos (428 Core + 132 CLI)
em debug e release offline, 1 symlink ignorado no padrão e aprovado
em execução debug separada. fmt/check/Clippy/build release aprovados.
Linux ainda não validado. F4b.4b aumenta a previsão para 572 ativos.

Comando histórico de aquisição inicial (já executado no Windows; preservar o Cargo.lock local):
    cargo test --workspace --no-run
Depois:
    cargo fmt --all
    cargo fmt --all -- --check
    cargo check --workspace --locked
    cargo test --workspace --locked
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test --workspace --release --locked --offline
    cargo build --workspace --release --locked --offline

Windows com privilégio apropriado:
    cargo test -p absoluta-cli --test file_read_poc --locked -- --ignored --nocapture

Verificar Cargo.lock e diff; repetir no Linux. Avançar F4b.4b com
raízes efetivas e identidade, e estudar casos concorrentes/reparse
ainda não cobertos; só após o gate integrar e aprovar sintaxe. Nenhuma afirmação
de segurança de produção baseada apenas em aprovação de testes.

## Referências oficiais de API

- https://docs.rs/cap-std/4.0.3/cap_std/fs/struct.Dir.html
- https://docs.rs/cap-fs-ext/latest/cap_fs_ext/trait.DirExt.html
- https://docs.rs/cap-fs-ext/latest/cap_fs_ext/enum.FollowSymlinks.html
- https://docs.rs/winapi-util/latest/winapi_util/file/fn.information.html
- https://learn.microsoft.com/windows/win32/api/fileapi/ns-fileapi-by_handle_file_information
- https://learn.microsoft.com/windows/win32/fileio/reparse-point-operations
