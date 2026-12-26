# E05.2 — Recuperação conservadora e retenção de journal

26/12/2026. Validação release offline Windows confirmada; gate técnico E05 pendente.
E05.1 comprovada pelo log de release offline Windows: 705 ativos
(483 Core unitários, 32 integração Core, 190 CLI), 0 falhas, 1
symlink ignorado. Clippy e build release aprovados. O trecho de
debug confirma file_surface (17/17); não contém debug integral,
fmt/check nem symlink separado. Não inferir essas evidências.

## O que muda

O modelo puro file_journal continua compatível com seu formato POC-1
e com o dry-run, que não faz I/O. O novo módulo file_run.rs acrescenta
um envelope versionado de execução: ABS-FS-RUN-POC-2, ID local u32
não zero, frames existentes de 6 bytes e selo terminal de 6 bytes.
O selo contém a contagem de registros e Completed ou Stopped.
São formatos experimentais Rust/fixture, não API .abs pública.

| Estado recuperado | Decisão |
|---|---|
| Sealed(Completed) | Execução relatou sucesso e todos os efeitos registrados são Confirmed. Pode admitir outra execução independente. |
| Sealed(Stopped) | Execução encerrou com erro conhecido e os efeitos registrados são conclusivos. Pode admitir outra execução independente; não repetir a anterior. |
| Interrupted | Selo ausente; mesmo com todos os efeitos Confirmed, interromper novas admissões. |
| Uncertain | Um efeito Unknown foi registrado; interromper novas admissões. |
| Inválido/truncado | Não inferir ausência nem reparar automaticamente. Interromper novas admissões. |

Um Begin pendente sem Finish é Interrupted; não retomar. A API
de recuperação expõe somente inspeção, sem alteração de registros.
Conservar erro ABS-RUN-009 para resultado incerto ou falha de
registro terminal, sem novas mensagens de SO ou payloads.

## Conexão com as fixtures

- Inicialização explícita pelo host de um diretório dedicado de
  journal, fora da pasta do programa sintético. A reabertura não
  recria um diretório que desapareceu. Sem caminhos externos de
  script, expansão de grants ou novas permissões.
- Nos novos testes, antes de executar, examinar histórico por
  handles e nomes exatos, nofollow, leitura limitada, mesma
  identidade e um único link por journal. Rejeitar lacunas,
  entradas não reconhecidas, IDs incompatíveis, arquivos não
  regulares e histórico interrompido/incerto.
- Retenção experimental de até 16 runs por store, cada um com
  no máximo 128 efeitos e um selo terminal. Sem exclusão,
  sobrescrita, rotação automática ou reutilização de IDs. Atingir
  o limite bloqueia nova admissão, não apaga histórico.
- Criar exclusivamente o próximo run, escrever e sincronizar
  cabeçalho; cada operação read/write-new mantém begin/finish
  e sync_all. Selo somente após retorno do interpretador.
  Se a escrita do selo falhar, o resultado global é Unknown
  ainda que os efeitos anteriores estejam confirmados.
- Reabrir uma nova sessão nas fixtures equivale ao teste de
  recuperação lógica após fechar handles. Não é execução de
  outro processo, simulação de queda elétrica ou restart real
  da CLI. Nenhum replay, completar Finish, inventar ou
  modificar selo de run antigo. A criação exclusiva resolve a
  colisão de duas admissões para o mesmo número, sem fallback.

## Validação registrada

6 testes novos no Core, 8 no alvo file_read_poc. Aprovados 719
ativos no workspace Windows (489 Core unitários, 32 integração
Core, 198 CLI) e 1 symlink ignorado; 0 falhas, Clippy/build release offline aprovados.
Trecho debug file_surface 17/17; fmt/check/debug integral e symlink separado não comprovados neste log. Cobertura: vínculo ID,
selo ausente/truncado/incompatível, limite, estados conhecidos,
nova execução após selo, falha de finish/seal, Unknown, run
aberto, lacunas, alias, corrupção, retenção, imutabilidade
terminal e ausência de payload no journal.
Evidência: log local compartilhado pelo autor, não auditoria independente.

## Limitações e gate seguinte

Este modelo pressupõe store local controlado por operador.
sync_all de arquivo não prova durabilidade da entrada de
diretório nem ordenação persistente entre publication e journal.
Perda de diretório, remoção do último run, substituição do store
por outro vazio ou adulteração estruturalmente válida podem
escapar da detecção de lacunas/contagem. Não há checksum,
autenticação, identidade de projeto persistente, recuperação
de energia provada, transação, sandbox ou garantia exactly-once.
Não se apaga o destino para tentar rollback. O journal minimiza
dados e não contém o destino; ainda falta ferramenta de
reconciliação com evidência do recurso, sem expor payloads.
A política de retenção/reconciliação final precisará de uma
decisão própria; 16 runs é só o teto desta prova.

A etapa seguinte E05.3 candidata introduz bootstrap em fixtures e vínculo de projeto/store: ver [F4b_E05_3_VINCULO.md](F4b_E05_3_VINCULO.md). Ainda faltam reconciliação, avaliação de ameaça e matriz Windows/Linux. Só então decidir o adapter real do
recorte controlado e sua policy/CLI. E05 continua pendente.
Nenhuma mudança na sintaxe da linguagem, flags -r/-w ou
--read/--write, dependências ou Cargo.lock. Não liberar CSV
(F4c) antes do gate de filesystem e revisão estratégica.
