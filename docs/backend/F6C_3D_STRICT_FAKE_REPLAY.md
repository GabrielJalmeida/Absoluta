# F6c.3d / E5a.2 — Replay estrito de efeitos fake

**29/12/2026. Base:** `71f131068e4b563ad5694ab10eebd2d0e2caf262`.
F6c.3c integrada no [PR #29](https://github.com/GabrielJalmeida/Absoluta/pull/29):
[CI](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52636484130)
e [distribuição](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52636484088)
verdes Windows/Linux, dez novos testes. Pós-merge F6c.3b integralmente verde.
Perfil A, dados sintéticos em memória, nenhuma autoridade real.

## Alterações e escopo

- Nova fixture `FakeOutputReplay`, vinculada por borrow ao **mesmo objeto**
  de root admitido; outro root, mesmo sobre o mesmo programa, não pode
  usá-la. Schema experimental v1, operação e escopo fixos pelo tipo
  (stdout simulado), sequência contígua a partir de 1. Validar versão,
  ordem, limite de 64 efeitos e soma de até 256 KiB de texto esperado,
  com checked_add; falha conhecida/incerta só pode ser a última posição.
- Comparação exata do texto UTF-8 renderizado (inclui newline) antes do
  dispatch. Fixture é emprestada, imutável, controlada e exclusivamente
  fictícia; sem copiar, persistir, logar ou serializar conteúdo. Escolha
  experimental: comparação de bytes exatos, sem hash novo/dependência;
  não alegar digest criptográfico, fingerprint persistente ou replay de
  dados reais. Não compara tipo de valor anterior à renderização, toda
  entrada da função, call site ou artefato em outra instância/processo.
- Port privado existente agora distingue fixture só de outcomes e replay:
  não há fallback entre modos ou para host real. Comparação de mismatch,
  ordem alterada ou efeito extra não inicia operação nem cria recibo.
  Retorno aparentemente bem-sucedido com efeitos esperados não consumidos
  é convertido em divergência. Efeito extra tem classificação de replay
  mesmo se também excede a quota, sempre sem dispatch.
- Verificar controle antes e depois de comparar, e depois de registrar
  recibo. Se controle/quota/erro de runtime interromper execução não
  declarar replay concluído. `FakeReplayReport` separa outcome/recibos/uso
  de status NotStarted, MatchedEffects, Diverged e Interrupted; mesmo se
  todos os efeitos foram consumidos, falha posterior de runtime/controle
  não é replay concluído. MatchedEffects representa **apenas o traço de
  efeitos**, não sucesso da invocação; FailedKnown/UnknownOutcome terminal
  compatível com fixture mantém o erro e os recibos.
- Entrypoint puro, CLI, autorizador, sintaxe, dependências e quotas
  lógicas existentes preservados. Os valores 64 e 256 KiB são tetos de
  ensaio, não política de produção. Esta é validação do port de stdout
  fake, não journal/replay durável, autenticado, multi-tenant ou genérico.
  E4 contenção/lag, efeitos tipados adicionais, persistência, escopo de
  tenant, fingerprints portáveis, reconciliação e idempotência permanecem
  operações futuras sujeitas a gates.

## Testes e validação

Dez novos testes: 1 unitário (cancelamento entre comparação e dispatch),
9 de integração: sucesso repetido, mismatch conteúdo/ordem/newline,
sequência truncada/excedente, root estrangeiro, schema e bounds,
terminal conhecido/incerto, quota/controle/limite de bytes, erro
aritmético depois de recibo, oito chamadas simultâneas sem cursor
compartilhado. Todos os casos fictícios.

```sh
cargo fmt --all -- --check
cargo test -p absoluta-core --test backend_fake_replay --locked
cargo test -p absoluta-core --test backend_fake_replay --features experimental-files --locked
cargo test --workspace --locked
cargo test --workspace --features absoluta-cli/experimental-files --locked
```

Rust/Cargo indisponíveis na sessão. Gate: CI integral em Windows/Linux
e distribuição; nenhuma validação local declarada. G3a ainda não
completo: protocolo E4, evidências de contenção e lag e testes de
interrupção não cooperativa; E3 compara executores limitados antes de
qualquer HTTP/DB. Nenhuma decisão definitiva de sintaxe, wire ou runtime.
