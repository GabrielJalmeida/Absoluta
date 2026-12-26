# E05.4 — Reconciliação somente leitura e retenção

26/12/2026. Release offline Windows validada; gate E05 continua fechado.

E05.3 comprovada: 732 ativos release offline Windows (493 Core
unitários + 32 integração Core + 207 CLI), zero falhas, 1 symlink
ignorado, build release aprovado. O log inicia dentro dos testes de
release, não comprova fmt/check/debug integral, Clippy ou symlink separado.

## Evidência antes da publicação

Um journal de Begin/Finish não identifica o recurso. Para o novo
envelope de run vinculado POC-3, registrar uma evidência adicional
após preparar e sincronizar o arquivo de staging, antes do hard_link
no-clobber: ID do efeito, dispositivo, identificador nativo do
diretório pai, identificador nativo do objeto e tamanho em bytes.
Dados minimizados: sem caminho, nome de arquivo, payload, hash de
conteúdo, credencial ou mensagem do SO. O tamanho pode ser um dado
sensível; limitar o acesso ao store ao operador confiável.

O frame de 38 bytes contém ID u32 LE, tag 254 e zero reservado,
seguido de quatro u64 LE. Cada WriteNew pode ter no máximo um frame,
imediatamente após seu Begin e antes de Finish; leitura não tem
essa evidência. Confirmed para WriteNew exige evidência. O parser
reusa a validação v2 para os eventos e selo; rejeita truncamento,
outro ID/versão, duplicidade, ordem inválida e limites excedidos.
Mantém 128 registros por run. O máximo de bytes passa de
MAX_RUN_JOURNAL_BYTES para MAX_RECONCILE_RUN_BYTES (+ 128 * 38),
além do marcador de projeto de E05.3.

A evidência é sincronizada antes de tentar publicar. Se a gravação
falhar, não publicar, tentar somente limpeza da stage identificada
e retornar Unknown. Uma evidência gravada sem publicação continua
possível (conflito, interrupção). A ausência de evidência não prova
ausência de efeito ou resíduo. Não modificar journal antigo. POC-2
não vinculado continua com os testes legados; POC-2 vinculado não
é aceito automaticamente como POC-3. Não migrar, apagar ou reiniciar
histórico para recuperar compatibilidade. As fixtures são temporárias.

## Inspeção e retenção

A inspeção é uma função Rust usada só em fixtures controladas, para
o operador após o encerramento de sessões ativas. Não é comando CLI
nem builtin, e não faz reserva de run novo ou altera registros.

| Estado do histórico | Interpretação |
|---|---|
| Available | Histórico aceito, todos os runs selados, espaço restante. A admissão independente ainda precisa revalidar grants e store. |
| NeedsReview | Último run interrompido ou incerto. Bloqueia nova admissão. |
| Full | 16 runs selados retidos. Bloqueia nova admissão por limite. |
| Erro | Marker/versão inválida, lacuna, alias, corrupção, histórico posterior a run bloqueado ou leitura inconclusiva. Não emitir uma conclusão positiva. |

O operador pode selecionar explicitamente um run, um efeito e uma
pasta/caminho candidato relativo à fonte. A inspeção exige grant Read
independente e respeita seu teto; nem WriteNew nem a existência de
evidência concedem autorização de leitura. Reusa nofollow, regular,
link único, cadeia por handles, dispositivo e limites de metadados.
O conteúdo não é lido. A verificação do candidato retorna somente:

- MetadataMatch: identidade, pai, dispositivo e tamanho coincidem
  com a evidência, não prova destino original, causalidade, conteúdo,
  conclusão ou que a publicação ainda é durável.
- MetadataDiffers: a observação não coincide; não prova que não houve
  publicação anteriormente.
- NoEvidence: não há evidência atribuída ao efeito; não abrir candidato.
- Erro: observação não disponível/negada/insegura; não converter em
  ausência de arquivo ou conclusão sobre o efeito histórico.

O status de admissão continua independente do resultado dessa
comparação. Não completar Finish/seal, desbloquear, repetir, desfazer,
remover staging abandonada, sobrescrever, reusar IDs ou rodar nova
sessão quando o histórico estiver bloqueado. Não há operação de purge,
export seguro ou retenção definitiva ainda; falta uma decisão de
operação para administrar stores cheios ou incertos preservando evidências.

## Validação e limites

7 testes unitários Core e 7 novos no alvo file_read_poc: 746 ativos
aprovados release offline Windows (500 Core unitários + 32 integração Core + 214 CLI), zero falhas e 1 symlink
ignorado; build release aprovado. Clippy, fmt/check, debug integral e symlink separado não constam no trecho recebido. Testes abrangem formato, ordem, truncamento, limites,
interrupção antes da evidência, publicação incerta, comparação com
objeto substituído, conflito, política, falha de gravação de evidência,
histórico cheio e ausência de reparo automático.

Evidência: log local do autor. Repetir em Linux e symlink separado quando ambiente permitir.

O perfil continua local/controlado, com identidade nativa observada
e possibilidade de reuso de IDs, relink, mudança de dados do mesmo
tamanho, corridas e adulteração do store. Não é snapshot atômico,
checksum, autenticação, sandbox, transação, rollback, exactly-once
ou prova de persistência após queda elétrica. O marcador de projeto
não vincula o conteúdo da fonte. A retenção limitada não detecta
toda exclusão maliciosa de histórico. No futuro, definir retenção
operacional/export e autorização do operador sem permitir replay.

Próxima candidata E05.5: [adapter Rust experimental](F4b_E05_5_ADAPTER.md). Bootstrap/policy/autoridade da CLI ainda pendentes; manter as flags -r/-w e --read/--write bloqueadas. Matriz Windows/Linux/FS e
análise das ameaças pendentes. Nenhuma alteração de sintaxe, dependência,
Cargo.lock ou simulate. Pesquisa comparativa de dados antes de F4c.
