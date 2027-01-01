# F6e.2a.2b — transação isolada de reserva e cancelamento

Data: 01/01/2027. **Draft após PR #90 mergeado**. Schema aprovado em `2265e97` (21/21 gates, 340/340 dirigidos); o ancestral da branch `ea84a404ff877ebd74a043caebe56470f1bf8ff6` tem árvore idêntica ao merge em main. Nenhuma aprovação de CI ou merge desta fatia ainda.

## Escopo
Uma porta Rust-only mantém o agregado fictício `(escopo A/B, produto 1)` com total físico e ledger ordenado até 32 holds, dentro do PostgreSQL descartável. O operador confiável usa a transação; o cliente não fornece snapshot, SQL ou identidade de escopo. Sem acesso em .abs, listener, protocolo, novo contrato, sintaxe, dependência, usuário real ou mudança de policy de estoque. Sem integração com catálogo CRUD; os dois probes permanecem separados.

1. Conexão/role já isoladas. READ COMMITTED, timeouts atuais, synchronous_commit=on local, verificação de schema/privilégios/advisory lock compartilhado. Lock do registro stock antes do primeiro snapshot de negócio. Leitura de campos fixos por scope e produto; LIMIT 33 para detectar excesso, validação completa de ordem contígua, IDs únicos inclusive cancelados, positividade e saldo por subtração sem overflow.
2. Candidato derivado pelo host confiável precisa preservar escopo, produto, total, prefixo/ordem e identidade histórica. Somente apêndice de uma reserva ativa ou alteração de uma única reserva de ativa para cancelada. Sem exclusão, reaproveitamento de ID, reativação, no-op, alteração de quantidade ou várias transições. Validar saldo e capacidade antes da primeira DML. As falhas de domínio não viram sucesso persistente.
3. SQL fechado e parametrizado: INSERT de um registro ou UPDATE só do campo active com predicado ativo e filtro scope/produto/id. Exigir uma linha afetada e reread integral exato sob o mesmo lock. O staged snapshot não é confirmação; só COMMIT explícito confirmado pelo driver autoriza resultado confirmado.
4. Rollback explícito quando falha ou aborta; distinguir rollback confirmado, rollback não confirmado, não executado e commit desconhecido. Descartar sessão quando indicado; sem retry e sem reparo automático. O drop é best-effort, não evidência. O worker supervisionado/IPC/deadline de ponta a ponta virão depois.

Limites: grant do role não impõe saldo agregado nem separação por principal, então somente escritores cooperantes usam a porta. A prova inclui corrupção proposital por SQL confiável para verificar rejeição fail-closed, não proteção contra role comprometido. Não há prova de crash/failover nem idempotência durável.

## Testes planejados (sem resultado antecipado)
5 unitários em debug/release Linux/Windows (20): limites aritméticos, ledger bounds/invariantes, transições permitidas, excesso/múltipla mudança e resultado incerto. 5 reais Linux debug/release (10): reserva/cancelamento e nova conexão, rollback de ambos invisível a outro leitor, disputa entre duas sessões e B independente, cancelamento único, rejeição de candidato/corrupção sem reparo. Contenção determinística verifica timeout explícito e, após o commit do vencedor, **nova tentativa explícita** observa saldo real e rejeita excesso; não é retry automático nem prova de dois donos HTTP executando .abs. Total dirigido previsto 370 (340 + 30). A captura rustfmt está limitada ao draft; congelar somente saída verificada e restaurar strict antes de merge. Não usar o schema externo ou produção.

Próxima fatia após gates: mapear o agregado persistido e integrar a chamada checked .abs à transação via IPC fechado e supervisor; provar corrida de duas instâncias independentes, sem oversell/cancelamento duplicado no fluxo inteiro. Idempotência durável continua F6e.2b; reconciliação F6e.2c.

## Evidência preliminar
Head draft `94d5a2569d9bfed214a7691277cd3027096b593e`, probe [53168673540](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53168673540): Linux 236/236 dirigidos (20 novos, 5 unitários e 5 reais em debug/release). Os casos de duas conexões demonstraram lock busy, nova tentativa explícita observando saldo após commit, B independente, rollback invisível, retenção após cancelamento, e rejeição de corrupção sem reparo. Auditoria lock aprovada. Rustfmt foi recuperado do runner com SHA-256 verificado, revisado e congelado somente nos dois arquivos modificados; lib idêntico. Strict restaurado. Todos os gates no head estrito permanecem obrigatórios.

Windows preliminar concluído: 134/134 dirigidos (10 novos unitários), total 370/370 dirigidos e probe 3/3 no draft. A validação estrita em novo SHA é obrigatória, inclusive CI geral e distribuição; não há evidência de invocação checked .abs no fluxo persistente ainda.

## Gate estrito e merge
Head `bd97c8c92680d6bafd9bd9d20acde52188aa479f`: [CI 53169327821](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53169327821) 15/15; [probe 53169327945](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53169327945) 3/3, 370/370 dirigidos (236 Linux, 134 Windows), rustfmt estrito; [distribuição 53169327823](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53169327823) 3/3. PR #91 mergeado `345bbfdc38e57439efff725608f64685a7159844`. Sem homologação checked persistente ainda.
