# F6c.5a / E7a — Fronteira de despacho local experimental

30/12/2026. Base: main `6b62d948` (PR #43), E3 [verificado](F6C_4_E3_RESULTS.md).
A é baseline síncrono provisório; B/C permanecem fixtures. G2 escalar puro
e G3a/E3 simulado são evidências anteriores, não aceite de produção.

## Fatia implementada

- Novo crate privado de publicação `absoluta-server`, dependente apenas do
  Core existente. Não expor API HTTP pelo Core, nem incluir biblioteca de
  transporte nesta fatia.
- Manifesto temporário tipado no Rust: caminho literal POST + referência
  da declaração checked fornecida pelo operador. Boot atômico, 1–16
  rotas, até 64 bytes de caminho ASCII literal; sem parâmetros, aliases
  de raiz, normalização, query, wildcard, percent encoding ou caminho
  duplicado. GET /health reservado. Nenhum arquivo/formato de manifesto
  definitivo, sintaxe .abs, mecanismo de exportação ou protocolo estável.
- Admissão via PureBundle, com contratos escalares, análise transitiva
  de efeitos, rejeição de raízes estrangeiras e acesso só por binding.
  Não executar código de topo. Reutilizar codec escalar estrito com
  tetos já existentes (64 KiB request, 256 KiB response, 64 argumentos)
  ou menores escolhidos no boot. Corpo emprestado já materializado;
  em HTTP real é obrigatório impor limite antes de ler/materializar.
- Despacho síncrono serial por borrow exclusivo: sem filas, threads,
  fake I/O ou autoridade de host; runtime novo e RuntimeLimits default
  por invocação. Mesmo deadline monotônico em decode/invoke/encode,
  token único por demanda, checkpoint antes de publicar valor.
  Não é incorporação do pool E3 nem prova de carga ou cancelamento
  de transporte.
- Resultado interno tipado Healthy/Value ou erro redigido. Não
  serializar diagnóstico/entrada/identidade de raiz nos erros;
  resultado de sucesso pode conter dados derivados do input. Não
  congelar status HTTP, RFC 9457 ou wire format nesta fatia.
- Ciclo Ready -> Draining -> Stopped, irreversível, recusa de novas
  chamadas e health deixa de indicar prontidão. O borrow exclusivo
  garante transições entre chamadas, não drain concorrente de sockets.

## Verificação

Sete testes de integração: rota checked/health/topo ignorado, boot
atômico com raízes e paths inválidos, limites no boot, dispatch
negativo, codec estrito/erro/redação/recuperação, teto de body/response,
e controle + lifecycle. Dados inteiramente fictícios. Comandos:

```powershell
cargo test -p absoluta-server --locked
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

O executor de edição não dispõe de Rust/Cargo; validação real depende
do CI Windows/Linux com lockfile e distribuição. Não declarar sucesso
antes da matriz verde.

## Gate e próxima fatia

B05/B06: manter a direção de adapter Axum/Tower + Tokio do plano,
sem parser HTTP próprio. Nesta fatia **nenhuma porta é aberta**, nem
mesmo loopback, portanto não se reivindica E7a completo/G3 aprovado.
Próximo: revisão B05/B06 e dependências/lock/licenças, listener
exclusivamente loopback (porta efêmera em teste), limites pré-body,
controle de admissão e workers síncronos limitados separados do
event loop; fake host sem autoridade real; drain com trabalho em
curso, erros HTTP e testes negativos. Se a evidência for insuficiente,
restringir o perfil ou manter a porta fechada. Não admitir código
hostil, dados reais, internet, DB, autenticação fictícia tratada como
real, deploy, grant externo ou release.
