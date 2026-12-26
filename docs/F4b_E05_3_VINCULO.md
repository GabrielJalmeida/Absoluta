# E05.3 — Vínculo de fonte, raiz e journal

26/12/2026. Release offline Windows validada. Gate técnico E05 permanece fechado.

## Regra de raiz

O diretório que contém o arquivo `.abs` selecionado é a raiz do
programa, não o diretório corrente do terminal, nem a pasta do
interpretador. Os caminhos de read/save e os grants partem dessa raiz.
Nesta prova, a seleção da fonte é feita exclusivamente abaixo de uma
âncora confiável de fixture temporária, com caminho relativo estrito.
O arquivo precisa ser regular, de extensão `.abs`, sem alias detectado,
no mesmo dispositivo e com um único link. A leitura respeita o limite
existente de 1 MiB. A fonte é analisada a partir dos bytes lidos do
handle, sem reabrir seu caminho para obter outro conteúdo.
Abertura real de caminhos arbitrários pela CLI ainda não implementada.

## Journal vinculado

- `file_project.rs`: marcador puro versionado `ABS-FS-PROJECT-POC-1`,
  seguido de três pares dispositivo/identificador de objeto u64 LE.
  Âncora, raiz da fonte e store devem ser distintos no mesmo dispositivo;
  identificador de objeto zero é inválido.
- O host de teste inicializa explicitamente o store `run-journal`
  fora da pasta do script, com `binding.bin` criado exclusivamente.
  A abertura não recria marker/store ausente ou incompatível.
- Cada novo run vinculado começa com o mesmo marcador, seguido do
  envelope POC-2 de E05.2, mantendo os frames e o selo terminal.
  Um run de outra raiz/store não pode ser aceito apenas por ter o mesmo ID.
  Formatos experimentais, sem migração automática de stores anteriores.
- Reabertura verifica histórico contíguo, marcador, limite de 16 runs,
  nofollow, arquivos regulares, metadados observados e identidade.
  Selo ausente, registro Unknown ou incompatibilidade continuam bloqueando
  novas admissões; sem replay ou correção automática.
- Durante a execução, os adapters de leitura/escrita partem dos handles
  da mesma pasta da fonte, respeitando grants e o teto de policy. Fonte,
  cadeia de diretórios, marker e journal ativo são verificados antes e
  depois dos efeitos. Falha de revalidação retorna Unknown, não sela
  o run como concluído e não tenta desfazer uma escrita publicada.
- Erro de análise sintática/semântica da fonte precede a reserva do run.
  Preflight do Core continua impedindo saída/efeitos se faltar autoridade.
  Nenhum caminho absoluto ou conteúdo do script é persistido no marcador.

## Validação registrada

E05.2: 719 ativos release offline Windows, 0 falhas, 1 symlink ignorado,
Clippy e build release aprovados. Trecho debug file_surface 17/17.
E05.3 adiciona 4 testes unitários Core e 9 testes CLI de fixtures:
732 ativos aprovados release offline Windows (493 Core unitários, 32 integração Core, 207 CLI),
zero falhas, 1 symlink ignorado; build release aprovado. Fmt/check/debug integral, Clippy e symlink separado não aparecem no log recebido. Cobertura de marker, troca de raiz/store, run copiado,
marker ausente/inválido, fonte inválida/alias/grande, mutação da fonte,
preflight e policy, diretório correto e fonte inválida sem reserva de run.

Evidência: log local de release compartilhado pelo autor; validação Linux e execução separada do symlink desta revisão seguem pendentes.

## Limites e próxima tarefa

As identidades nativas são observações, não provas criptográficas,
capacidades, identificadores eternos ou proteção contra adulteração
intencional. Pode haver reutilização de IDs, mudança entre verificações,
reescrita de conteúdo mantendo metadados e limitações específicas do FS.
A âncora é confiável durante a prova; não há defesa completa contra
manipulação concorrente arbitrária do namespace, mounts ou processo host.
O journal não registra um hash da fonte, aceita outro script da mesma raiz
e não detecta toda remoção de histórico. Sync de arquivo não garante
persistência das entradas de diretório após queda de energia e não existe
rollback, exactly-once, sandbox ou proteção contra alteração do binário.

A próxima candidata E05.4 implementa reconciliação read-only e evidência de publicação; ver [F4b_E05_4_RECONCILIACAO.md](F4b_E05_4_RECONCILIACAO.md). Adapter controlado, retenção operacional, bootstrap CLI, matriz Windows/Linux/FS e ameaça real ainda pendentes.
Não habilitar `-r`, `-w`, `--read` ou `--write` para scripts até aprovação
do gate. Sem alteração de sintaxe, dependências, Cargo.lock ou simulate.
