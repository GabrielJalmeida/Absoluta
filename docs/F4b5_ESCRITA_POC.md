# F4b.5a — Escrita de arquivo novo sem sobrescrever (verificada em release Windows)

26/12/2026. F4b.4d verificada no Windows: release offline completo
590 ativos (440 Core + 150 CLI), zero falhas, um symlink ignorado.
O log debug compartilhado começa no final do Core e confirma 440/440;
o alvo file_read_poc em debug: 29 ativos, um ignorado. Clippy e build
release aprovados. Dois bloqueios de mutação por erro 32 no log
intercalado. Não atribuir a testes individuais. O teste de symlink
desta revisão não aparece executado separadamente. Linux pendente.
F4b.3–4d ainda sem commit/push confirmado por logs.

Validação F4b.5a: 600 ativos release offline (440 Core + 160 CLI),
zero falhas, 1 symlink ignorado; Core 440 debug no trecho, alvo
39 ativos debug, Clippy e build release aprovados. Dois bloqueios
erro 32 no log intercalado. Fmt/check e debug integral desta revisão
não aparecem no trecho recebido. Symlink separado e Linux pendentes.

## Objetivo e recorte

POC separado em tests/support/file_write_noclobber.rs, carregado
somente pelo alvo de integração file_read_poc. Reutiliza função
de fixação de raízes/identidades extraída do POC de leitura,
parametrizada por operação, sem converter Read em WriteNew.
Nenhuma biblioteca, sintaxe, política, flag ou código de produção
mudou. Cargo.lock local preservado. Usar apenas fixtures sintéticas
em diretórios controlados; nunca em FS hostil ou dados reais.

## Contrato experimental

1. Debitar tentativa, validar nome portátil RelativePath, recusar
   componentes reservados do POC (prefixo .absoluta-poc-stage-, sem
   distinção de maiúsculas ASCII) e selecionar raiz WriteNew efetiva
   mais específica, sem fallback. Read não autoriza escrita; teto de
   policy pode restringir. Fixar/revalidar ancestrais por handles.
2. Limitar 1 MiB de texto UTF-8 por operação, 8 MiB de payload admitido
   e 64 tentativas por sessão. Payload completo admitido é reservado
   antes de I/O e não reembolsado; não se mede tráfego real. Mesmos
   tetos de trabalho metadata e componentes fixados da F4b.4d.
3. Criar nome de estágio interno único por tentativa, no mesmo
   diretório do destino, via create_new e nofollow, nunca truncar ou
   reutilizar temporário existente. Não criar diretórios automaticamente.
4. Escrever todos os bytes de entrada, flush e sync_all do arquivo,
   verificar tipo, identidade, tamanho e links; fechar handle antes
   da publicação para respeitar compartilhamento Windows. Após fechar,
   revalidar nome/identidade/tamanho do estágio e cadeia de diretórios.
   O snapshot de metadata de referência é o objeto após o fechamento.
5. Publicar com Dir::hard_link do estágio ao destino, uma operação que
   deve falhar se o destino já existir no FS suportado. Não usar
   check-exists seguido de rename, overwrite, delete do destino,
   fallback permissivo ou retry automático. Erro AlreadyExists
   representa conflito; outros erros na tentativa de link são
   classificados conservadoramente como Unknown. Revalidar destino:
   identidade, tamanho e mtime, dois links esperados neste momento.
6. Limpar apenas o estágio identificado, com orçamento separado
   e fixo de MAX_SCAN_ENTRIES + 8 unidades por tentativa de cleanup.
   Não remover nome final. Se identidade mudou, link count inesperado,
   cleanup falhou ou publicação não pôde ser verificada: Unknown.
   Após limpeza, verificar destino novamente (um link, identidade
   e metadata esperadas) antes de sucesso. A falha de criação do
   estágio, exceto colisão AlreadyExists, também resulta em Unknown.
7. Unknown bloqueia novas operações da sessão. Não tratar como
   sucesso, rollback nem falha seguramente sem efeitos. O operador
   fará reconciliação em mecanismo futuro. F4b.5a não possui journal;
   F4b.5b explora esse mecanismo em fixtures, ver F4b5_JOURNAL.md.

## Limites importantes

O link evita substituição do destino no caso suportado, mas o
mecanismo de origem é por nome relativo, não um link por handle
com garantia frente a concorrência hostil. O estágio pode ficar
visível antes do destino; não se garante confidencialidade perante
outros processos com acesso ao diretório. O POC pressupõe ambiente
confiável; não sincroniza diretório pai nem prova durabilidade
após queda de energia, atomicidade multi-arquivo, segurança da
origem contra TOCTOU, controle de ACL ou FS remoto. A operação
cleanup também é feita por nome após observar identidade, não é
atômica contra substituição. Não extrapolar para todos os FS.
Se limpeza ou identificação falhar, pode restar estágio; Unknown
e bloqueio são deliberados. Não ativar flags de filesystem.

Um failpoint antes da publicação exercita a limpeza após estágio
completo; não simula erro real de write_all/sync_all no dispositivo.
Um failpoint após publicação exercita o resultado incerto, não
uma falha real de energia. Casos com paralelismo hostil, journal,
proveniência, crash recovery e matriz de FS continuam pendentes.
Revisar alternativas (create_new direto, rename com noreplace
específico de OS, hardlink, mecanismos de isolamento) antes de
homologar o adapter. Não escolher hardlink como requisito definitivo
apenas por passar o POC.

## Testes novos (10 no alvo file_read_poc)

- UTF-8/CRLF e vazio com limpeza; scopes, read-only e teto estreito;
  caminhos inválidos, reservados, parent ausente; destino existente;
  colisão no último momento; falha antes; falha após commit com
  sessão bloqueada; quotas de bytes/tentativas; hardlink existente
  não alterado; substituição do estágio detectada e nome de
  substituição não apagado.
- Validação cumulativa: 600 ativos (440 Core + 160 CLI); Windows:
  alvo 39 ativos + 1 symlink ignorado. Linux: junction Windows
  ausente, symlink ativo, mesma previsão 600, ainda sem validação Linux.
- Executar fmt, fmt --check, check --locked, test --locked, Clippy,
  alvo com --nocapture e release/test/build offline. Repetir
  symlinks em sessão com privilégio Windows disponível, sem
  elevação automática, e validar Linux.

## Próximo gate

F4b.5a validada em release Windows. Avançar para o journal candidato
(F4b.5b) e delimitar
contrato E05 (autoridade de raiz, FS local verificável, contenção,
alterações concorrentes, journal/dry-run, diagnósticos, provenance).
Antes de integrar read/save em produção, homologar recorte e
sintaxe com Gabriel. F4c só após os gates relevantes.

Referências de API consultadas:
- https://docs.rs/cap-std/4.0.3/cap_std/fs/struct.Dir.html
- https://docs.rs/cap-std/4.0.3/cap_std/fs/struct.OpenOptions.html
- https://doc.rust-lang.org/std/fs/fn.hard_link.html
- https://learn.microsoft.com/windows/win32/api/winbase/nf-winbase-createhardlinkw
