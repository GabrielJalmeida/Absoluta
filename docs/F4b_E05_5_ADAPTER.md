# E05.5 — Adapter experimental do host, fora dos arquivos de teste

26/12/2026. Checkpoint local validado no recorte observado; gate E05 fechado.
E05.4 comprovada: 746 ativos release offline Windows, 0 falhas,
1 symlink ignorado, build release aprovado. Não foram enviados os
trechos completos de fmt/check, debug integral e Clippy desta revisão.

## Organização

O código já exercitado de handle/identidade, pinagem e quotas de
leitura, escrita no-clobber, journal vinculado POC-3, recuperação
e inspeção fica agora em crates/absoluta-cli/src/file_adapter:
mod.rs, identity.rs e write.rs. O crate CLI ganha alvo de
biblioteca no mesmo package, sem terceiro membro de workspace.

A feature de Cargo `experimental-files` é explícita e não padrão.
Aciona a feature homônima do Core e as mesmas dependências
cap-std 4.0.3, cap-fs-ext 4.0.3 e winapi-util 0.1.11 que já eram
usadas nos testes. As dependências normais são opcionais e
condicionadas a plataforma; dev-dependencies permanecem para
testes padrão. Não acrescenta pacote externo ou versão nova.
Manter o Cargo.lock local já validado, não substituir por lock antigo.

O binário main.rs não importa a biblioteca experimental nem
passa a aceitar flags de arquivo. Não há novo comando, mudança
de sintaxe, policy automática ou rota de execução de script real
no executável. O adapter fica disponível apenas como API Rust
experimental para chamador host confiável, Windows/Unix; isso
não equivale a homologar todos os sistemas de arquivos.

## Interface confiável

- ControlledProject::initialize_at(&Dir, fonte_relativa):
  setup explícito, rejeita store existente, não restaura histórico.
- ControlledProject::open_at(&Dir, fonte_relativa): usa a âncora
  já aberta pelo chamador e sua identidade; mantém fonte/raiz/store
  abertos e revalidados. Nunca deriva autoridade de Text do script.
- ControlledProject::run(ExecutionConfig, host): grants de
  arquivo, teto opcional, CapabilitySet de console e RuntimeLimits
  fornecidos explicitamente pelo host. Não há grant de console
  implícito ou fallback em caso de negação. Preserva checker,
  preflight do Core, port experimental e protocolo do journal.
- review / review_candidate: inspeção existente somente leitura,
  com grant Read e teto explícitos para metadados do candidato.
  Não repara histórico nem desbloqueia run incerto.

O adapter não abre path ambiente arbitrário para obter autoridade:
o Rust host fornece Dir de confiança. A responsabilidade de
selecionar, validar e autorizar âncora, armazenamento, política,
console e limites antes da execução é do host. O perfil pressupõe
operador e diretórios locais controlados, não ataques concorrentes
hostis ao namespace. Mesmo com feature, não distribuir como sandbox.

Erros externos continuam tipados e sem texto arbitrário de SO.
A API não armazena caminho absoluto do store no objeto de execução
normal. As rotinas legadas de POC e injeções de falha só existem em
builds de teste; callbacks privados de fronteira recebem no-op
nos métodos normais. O protocolo vinculado existente não muda.
A reserva do journal pode ocorrer antes do preflight de efeitos
do script; é I/O de manutenção do host autorizado, não efeito
concedido a um script. Erro de análise não reserva run.

## Testes e evidências locais

O alvo file_read_poc importa src/file_adapter diretamente e
preserva todos os 73 testes anteriores (72 ativos Windows, 1
symlink ignorado). Fixtures e testes históricos ficam em
tests/support; três novos testes de interface verificam setup,
âncora, permissões de console e RuntimeLimits explícitos.
O alvo adapter_api importa a biblioteca real somente quando a
feature está ligada e tem três testes: execução de dados sintéticos,
teto de política e bloqueio da CLI mesmo com a feature.

- Padrão Windows: 749 ativos esperados (500 Core unitários,
  32 integração Core, 217 CLI), 1 symlink ignorado.
- Alvo adapter_api com feature: 3 testes esperados.
- Rodar check e Clippy com e sem a feature; testar e construir
  release com feature para confirmar o build normal sem hooks de teste.
- Conferir cargo tree com/sem feature, Cargo.lock e CLI sem flags.
- Windows: build release padrão e com feature aprovados; check com
  feature aprovado; 3/3 testes adapter_api release offline aprovados.
  Recorte release padrão recebido: 683 ativos nos resumos visíveis,
  0 falhas, 1 symlink ignorado (75 ativos no alvo file_read_poc;
  500 Core unitários + 32 integração Core). Total previsto 749,
  início do log truncado; não afirmar contagem integral comprovada.
- Clippy padrão e com feature aprovados com -D warnings após
  correção de chunks_exact_to_as_chunks em file_reconcile.rs.
  Release dos testes observados passou após a correção; não
  foi reapresentado o build release integral dessa última revisão.
- Validação Linux/FS, fmt/check/debug integrais e symlink separado
  desta revisão permanecem sem evidência completa. Toolchain Rust
  indisponível no ambiente de elaboração.
- Não desconsiderar avisos/erros ou usar fallback que afrouxe a autoridade.

## Próximo gate

E05.6 é a próxima candidata: bootstrap e inspeção administrativa pela CLI,
sem executar scripts. Depois, policy restritiva de arquivos, integração
controlada de execução, retenção operacional, matriz Windows/Linux/FS,
análise de ameaça e homologação E05.
Não liberar -r/-w/--read/--write até completar o gate correspondente.
Permanecem os limites E05.3/4: identidade observada não é
autenticação, hash, prova de integridade nem garantia de durabilidade
ou publicação exactly-once. Sem replay, sobrescrita, deleção,
rotação automática ou acesso externo por script na CLI.
