# F4b.2b — Escopo lexical de arquivos

Data: 26/12/2026. Base confirmada: a801ef0. F4b.2a passou em
508/508 testes debug, fmt/check, Clippy e verificação manual das políticas.
Entrega verificada: 15 testes adicionais, 523/523 release offline,
416/416 Core debug no trecho enviado, Clippy e build release offline
aprovados. Commit/push do checkpoint ainda pendentes.

## Contrato do modelo (não é autorização de I/O)

`file_scope.rs` oferece tipos puros, independentes de SO:
`RelativePath`, `FileOperation`, `FileGrants`, `FileTarget`,
`FileScope` e `ScopeDecision`. Não importa std::fs, não consulta
metadados, não abre arquivos, não cria diretórios e não expõe
operações em .abs. Nenhuma sintaxe ou permissão existente muda.

Conforme a baseline, os futuros alvos do script e os grants DIR
serão relativos à pasta da fonte, não ao cwd incidental. Caminhos
da própria fonte e da política continuam sujeitos à CLI existente.
A vinculação da raiz a handles do SO pertence ao adapter.

## Nomes relativos

- / e barra invertida são separadores; somente / na representação
  interna. Sem resolução de pontos, case folding ou normalização Unicode.
- Rejeitar vazio, componentes vazios, . e .., caminho absoluto, drive
  relativo/absoluto, UNC, dispositivos, ':' (inclusive ADS), glob,
  aspas, caracteres inválidos no Windows, controles e controles bidi.
- Rejeitar componentes com espaço inicial ou espaço/ponto final,
  nomes reservados de dispositivos (inclusive com extensões) e '~'
  como medida conservadora contra aliases de nomes curtos.
- Aceitar UTF-8 e espaços internos. Limites iniciais: 4096 bytes por
  caminho, 255 bytes por componente, 64 componentes e 64 grants
  únicos. Limites internos conservadores, não limites garantidos do SO.
- Comparação lexical exata por componente, incluindo caixa e Unicode:
  entrada/dados.csv está dentro de entrada; entrada2/dados.csv,
  Entrada/dados.csv e o próprio nome entrada não estão.
- Diretório raiz genérico '.' não é concedido nesta versão do modelo.
  Duplicar um grant idêntico não aumenta autoridade.

## Interseção e alvos

| Operação | Grant explícito | Teto opcional | Resultado |
|---|---|---|---|
| Read | entrada | nenhum | escopo sob entrada |
| Read | entrada | entrada/2026 | escopo sob entrada/2026 |
| WriteNew | saida | somente Read | negado |
| Read | nenhum | entrada | negado |
| Read | entrada | vazio | negado |

Read e WriteNew são independentes. WriteNew significa intenção de criar
um novo arquivo: o modelo não comprova que ele ainda não existe.
Um teto ausente não adiciona grant; um teto vazio nega todos.

Known: caminho já validado lexicalmente; WithinScope ou Denied.
Dynamic: valor ainda desconhecido; NeedsConcreteTarget apenas quando
existe interseção de diretórios para a mesma operação. Não equivale a
um wildcard nem a autorização. O alvo deverá ser validado novamente
quando for concreto. O preflight não determina existência, tipo real,
proveniência ou identidade do arquivo.

## Bloqueios obrigatórios antes de I/O

A comparação textual não garante contenção no filesystem real. Links,
junctions, reparse points, hardlinks, aliases e renomeações concorrentes
podem mudar a identidade de um alvo; checar e abrir por path em momentos
distintos apresenta risco TOCTOU. O futuro adapter deve usar handles
restritos e validação de identidade/objeto, sem fallback permissivo.
Escrita deve assegurar criação exclusiva sem sobrescrever.
Testar nos SOs suportados e em raízes controladas; se não for demonstrada
segurança suficiente, manter recurso desabilitado. Não é sandbox de SO.

`--read/-r` e `--write/-w` seguem rejeitados; a seção [fs] e seus
grants continuam proposta, não aceitos na política TOML atual. Não
existem read/write de script nem report de efeitos de arquivos neste
checkpoint. O modelo lexical será consumido nos próximos gates; nenhuma
decisão WithinScope pode sozinha autorizar acesso real.

Referências técnicas: documentação de nomes do Windows
(https://learn.microsoft.com/windows/win32/fileio/naming-a-file) e
documentação Rust std::fs (https://doc.rust-lang.org/stable/std/fs/).

## Próximo gate

Confirmar fmt --check/check finais, revisar diff, commitar e enviar F4b.2
ao remoto privado. Testes release offline, Clippy e build release
offline já aprovados conforme registro de validação. Em seguida F4b.3 — dry-run
com host simulado, fixtures e resultados honestos. O adapter real de
filesystem permanece bloqueado até seus próprios gates.
