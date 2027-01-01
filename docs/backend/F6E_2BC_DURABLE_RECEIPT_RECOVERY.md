# F6e.2b/c — fundação de recibo durável e restauração experimental

Data: 01/01/2027. Draft empilhado sobre #93 (preliminar `882ea50`), dependente de #92. Não homologado. O PR prévio deve ser mergeado, a base atualizada e toda a suíte repetida em head estrito.

## Implementação Rust/PG (sem novo contrato)
- Nova migração operador-only 0001 em namespace separado abs_probe_idem, digest fixo, marker/fingerprint de catálogo, advisory lock cooperante, grants SELECT/INSERT de recibos (sem edição ou exclusão pela role app), nenhuma adoção/reparo automático. Mesmo banco e mesma transação do agregado estoque.
- Escopo fixo do host, chave inteira positiva e identidade canônica injetiva de 17 bytes (tag de comando, ID e quantidade, cancelamento com quantidade zero). Não é hash, não é formato HTTP, não é sintaxe .abs, não é chave pública. Limite experimental 64 recibos por escopo, sem evicção automática; erro controlado quando cheio. Decisão interna de teste, não política de produção.
- Estado terminal armazenado em bytes fechados versionados: snapshot original completo (até 828 bytes) ou um de seis motivos de rejeição. Validação de tamanho, tags, escopo, EOF e estrutura; sem valores arbitrários ou coerções. Mesmo key/payload retorna recibo original mesmo após o estoque mudar; payload diferente conflita. Lookup sob lock do stock, antes de execução de domínio; ordinal contínuo e capacidade auditados. 
- Sucesso: transição validada exatamente pelo comando (append/cancel), DML, releitura física, insert do recibo, reread e commit único; rejeição enviada pelo avaliador confiável, sem alterar estoque, também tem recibo. Rollback reverte ambos, commit incerto não é interpretado como rollback. 
- Reconciliação Rust-only por nova conexão/lookup serializado sob o lock cooperante, com rollback confirmado e sem DML; ausência ou conflito nunca autorizam replay automático nem limpeza de um latch. Isso não prova que o resultado não foi perdido por restauração antiga. O papel raw SQL continua confiável; não é isolation de principal nem exactly-once universal.

## Validação preparada (ainda não executada neste draft)
- 2 unitários da codificação em debug/release Linux/Windows; 3 testes reais isolados em debug/release: replay/conflict/cancel e B independente; rollback simultâneo e leitura do recibo de falha; comando divergente, cota e grants.
- Seed em processo separado, restart do mesmo container e confirmação de novo postmaster/loopback; observação em debug/release; pg_dump consistente dos três schemas, pg_restore em **segundo container descartável** com as mesmas roles restritas, sem sobrescrever original nem exportar backup. Observação pelo driver no restaurado, comparação com original. Sem dados reais. Limpeza pelo operador apenas.
- Pipeline draft captura formato, conserva Clippy/testes e auditoria; não integrar sem congelar e restaurar formato estrito. Se falhar, corrigir o teste/código e rodar tudo novamente.
- Ainda falta ligar a chave/recibo ao protocolo supervisionado e à avaliação checked (sem expor chave a cliente), confirmar perda de ACK pós-commit com latch, reconciliação explícita sem repetição de DML e executar a matriz final F6e.2d. Não declarar G4b/G4c ou encerramento da F6e com a fundação isolada.

## Retomada
Pré-requisito #92 exato verde -> merge -> #93 prova preliminar, correção/formato estrito, merge -> rebase/port das alterações isoladas deste draft sobre árvore validada e revisão de invariantes. Provar host/worker com journal real, restart/restore e perda de ACK do novo protocolo; só então fechar 2b/2c/2d. Nenhuma decisão de linguagem, modo produção, conexão externa ou API nova foi homologada.

## Evidência preliminar
Head `91df8a0`, probe 3/3, 444/444 dirigidos (280 Linux, 164 Windows): 20 execuções adicionais, incluindo restart e restauração em segundo container descartável e verificações pelo driver. CI geral preliminar 13/15, distribuição 3/3; formato estrito restaurado, apenas alterações próprias transplantadas sobre head estrito do #93. Sem merge antes do #93 homologado e CI 21/21 próprio. Integração checked está no #95.
