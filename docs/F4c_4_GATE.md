# F4c.4 — Gate de integração CSV ao filesystem experimental

27/12/2026 | plano técnico; implementação validada localmente e na CI #4 (0fc984c) em [F4c.4](F4c_4_EXECUCAO_CSV.md).
Predecessor: F4c.3b, aprovada no Windows, commit bcb9e69 e CI #3 Success (5m44s).

## Contrato de integração

O motor de tabelas já funciona com o host virtual. Evitar um segundo
motor para dados reais ou I/O direto pelo Core. A implementação deverá
reutilizar o mesmo checker/evaluator, TableRuntime e codec limitado, e
apenas ligar o caminho de arquivo ao port experimental da E05.

Pontos de integração revisados no snapshot de preparação:
- CLI src/files_run.rs: seleção de fonte, política externa como teto,
  ControlledProject e run; sem descoberta automática de grants.
- CLI src/file_adapter/write.rs: SourceRoot::checked verifica o snapshot
  vinculado; execute_bound_source faz verificação, análise, preflight,
  então reserva port/journal; sela run conhecido ou mantém incerteza.
- Core src/checker.rs: análise executável de tabela hoje exposta somente
  pela rota de simulação; exigir seleção explícita do caminho adequado.
- Core src/file_port.rs: preflight_file_access/run_program_with_file_port
  hoje recusam programa com tabela. Na integração, restringir o
  desbloqueio exclusivamente a essa rota experimental autorizada;
  run_program_with_capabilities continua sem acesso real a arquivos.
- Core src/interpreter.rs: reutilizar análise conservadora de efeitos,
  prova de extensão .csv por site para todos os candidatos possíveis,
  read/parse, filter, preview, len e encode bounded.
  Manter gates estáticos antes de efeitos; nunca fazer parse de novo
  snapshot diferente do autorizado.

## Invariantes

1. Build padrão sem CSV real, sem liberação de -r/-w. Nenhuma mudança de
   sintaxe, nenhuma alteração de permissões implícitas ou setup automático.
   A simulação com fixtures continua sem ler/gravar arquivos do script.
2. A rota experimental requer journal inicializado explicitamente, fonte
   vinculada, grants de leitura e escrita independentes e teto da policy;
   falhas de autorização/preflight antes de console e reserva de run.
3. A leitura usa a identidade e limites do adapter existente; recusar
   objetos inseguros conforme E05, caminhos fora do escopo e formatos
   inválidos. Não confiar na extensão como prova de validade do conteúdo.
4. O codec valida todo o CSV antes de disponibilizar a tabela. Não criar
   destino por parse/validação inválida. A serialização é limitada e
   completa antes de chamar WriteNew; fórmula Text insegura falha sem
   publicação. No-clobber preserva destinos existentes.
5. O journal registra operações de host, não garante a correção do
   CSV. Um read confirmado pode ser seguido de erro de dados e run
   stopped sem write. Uma escrita confirmada não será desfeita por
   um erro posterior. Não prometer transação de programa completo,
   atomicidade de múltiplos arquivos ou recuperação automática.
6. Limites cumulativos de tabela, Text, output, steps, filesystem,
   tentativas e metadata continuam cumulativos e independentes.
   Nenhum aumento de quota para simplesmente fazer o teste passar.
7. Preservar os diagnósticos, ausência de payload no journal, e
   distinção entre falha conhecida, resultado desconhecido e erro
   de dados. Sem reexecução automática em estado incerto.

## Casos de aceite (validação local e CI aprovadas)

- CSV sintético no disco: preservar IDs Text com zeros, filtro estável,
  bytes esperados no novo arquivo, preview e len corretos, journal selado
  com read/WriteNew confirmados. Testar Windows e Linux.
- CSV com separador explícito, BOM, CRLF e Unicode; save vírgula conforme
  contrato atual. Header sem registros também é válido.
- Sem autorização, teto mais restrito, extensão inválida, destino
  reservado e alvo dinâmico não comprovável: negar antes de efeitos.
- CSV inválido no último registro, cabeçalho/tipo errado, UTF-8 inválido,
  limites de entrada/trabalho/saída, fórmula insegura: sem novo destino.
- Destino existente permanece byte a byte; hardlink/symlink, alias e
  mudança de identidade cobertos pelos gates E05; não afrouxar testes.
- Simulação e execução padrão mantêm barreiras; nenhuma leitura de
  dados reais em check/simulate. Regressão de Text read/save, funções,
  stack, journal cheio, arquivamento e diagnósticos.

## Sequência de entrega

A. Commit e CI da F4c.3a–3b concluídos (847/873 ativos no Windows, bcb9e69, CI #3 verde).
B. Conferir Cargo.lock, dependência csv 1.4.0 e transitivas, licença,
   avisos de segurança e obrigações de redistribuição das dependências
   da rota experimental; sem afirmar auditoria concluída. Não mudar
   versão/dependência sem justificar e repetir gates.
C. Implementar ligação do port experimental, testes e smoke sintético
   real na matriz Windows/Linux; medir e revisar falhas e estados.
D. Aprovar F4c.4 só com evidência da execução real, testes negativos e CI.
   O gate F4c.5 comparará desempenho/correção/ergonomia em casos
   equivalentes; nenhum claim de superioridade antes dos resultados.

Este documento preserva o gate de aceitação. Em 27/12/2026, a matriz Windows, smoke real e auditoria pontual foram aprovados conforme [registro F4c.4](F4c_4_EXECUCAO_CSV.md); commit/push 0fc984c e CI #4 verde em 6m21s confirmados conforme log e captura do autor. O inventário de licenças foi obtido; revisão integral e obrigações de redistribuição permanecem gate anterior à publicação. Iniciada a preparação de [F4c.5](F4c_5_BENCHMARKS.md). A implementação ativa apenas a rota experimental e não promove a build padrão nem autoriza publicação pública.

Atualização do checkpoint 27/12/2026: [F4c.5](F4c_5_PARECER.md) benchmark comparativo completo aprovado; nenhuma mudança de autoridade ou promoção da rota experimental. Aceite manual S3 e CI do novo checkpoint pendentes.
