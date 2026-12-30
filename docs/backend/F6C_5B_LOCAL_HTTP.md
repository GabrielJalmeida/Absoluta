# F6c.5b / E7a — Primeiro transporte HTTP loopback (experimental)

30/12/2026. Base F6c.5a integrada em `5a1c9bbd`, PR #44.
CI 52764336037 (15/15), distribuição 52764335957 (3/3),
preview 52764335830 (4/4), E3 52764335886 (2/2);
pós-merge CI 52765768959 e distribuição 52765768969 verdes.

## B05/B06: decisões desta fatia

- Crate `absoluta-server` feature **local-http**, desativada por padrão.
  Axum 0.8.9 (http1, tokio), Tower 0.5.3 (ServiceBuilder),
  Tokio 1.55.1 (runtime, rede, time, sync, IO, macros), http-body-util
  0.1.3 (classificar limite do body). Defaults desligados.
  Hyper (transitivo) processa HTTP; não construir parser próprio.
  Fonte: [Axum](https://docs.rs/crate/axum/0.8.9),
  [Tower](https://docs.rs/crate/tower/0.5.3),
  [Tokio](https://docs.rs/crate/tokio/1.55.1),
  [Listener](https://docs.rs/axum/latest/axum/serve/trait.Listener.html),
  [to_bytes](https://docs.rs/axum/latest/axum/body/fn.to_bytes.html).
- Lock gerado por Cargo em branch de ensaio separada, sem workflow de
  desbloqueio na main. [Probe](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52767976486)
  e [inventário com feature habilitada](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52768158482)
  produziram SHA-256 idêntico:
  `146716430f054db9fd49a23e6b066532ed88c8236c1f134902a9bad0e0c01853`.
  22 pacotes novos; nenhum pacote/versão removido. MSRV declarado mais
  alto dos novos/reutilizados examinados: 1.85, abaixo do Rust fixado
  1.100.1. Licenças MIT, Apache-2.0, e matchit MIT AND BSD-3-Clause;
  não inferir licença distributiva do backend sem revisão de avisos
  e SBOM antes de uma release. CLI padrão não passa a depender do
  servidor. Auditoria de vulnerabilidades via CI existente, sem
  promessa de ausência de falhas futuras.
- Um único worker dedicado `std::thread` mantém a propriedade sobre
  programa checked, allowlist e gateway síncrono. Não bloquear event
  loop nem promover o pool A/B/C de benchmark. Sem host autorizado,
  dados reais, novos builtins, syntax ou código enviado por clientes.
- Bind obrigatório 127.0.0.1:0: endereço e porta efêmera escolhida
  internamente; não expor parâmetro de bind. Até 8 sockets aceitos,
  com permit preso à vida do IO e deadline absoluto de 5 s, incluindo
  headers incompletos. O backlog/kernel e buffers de protocolo não
  representam quota física total de memória.
- Um permit de invocação reservado **antes** de materializar body,
  até 64 KiB; zero fila adicional de trabalho admitido. Código Busy
  retorna 503; /health tem caminho separado e não depende do worker
  estar ocioso. `to_bytes` com limite, checagem Content-Length
  antecipada, tipo de conteúdo único e literal, sem descompressão.
  Deadline de 2 s desde início do handler, compartilhado com
  decode/invoke/encode. CancelOnDrop indica controle cooperativo;
  permit permanece preso ao job até o evaluator e body serem
  liberados. Não alegar preempção, deadline de header HTTP igual ao
  de request, detecção garantida de disconnect, latência homologada,
  isolamento de tenant ou limite de CPU/heap nativo.
- Tower compõe middleware de fronteira: Host literal 127.0.0.1:porta,
  recusa Origin, Upgrade e target absoluto, responses no-store e
  Connection: close. Loopback não autentica; não expor público.
- Rotas temporárias GET /health, POST /multiply, /echo, /fail
  derivadas da mesma tabela Rust da fixture `fixtures/local_http.abs`.
  Top-level deliberadamente falho nunca executa, raiz hidden não
  exposta. JSON escalar posicional experimental; 200, 400, 404, 405,
  413, 415, 422, 500, 503, 504 mapeados de forma redigida.
  Nada de wire estável, OpenAPI, arquivo manifesto novo ou RFC 9457
  definitivo. Erros de framing do Hyper são do transporte, não
  equiparados a erros do gateway.
- Shutdown fecha admissão sob lock curto, interrompe aceitação
  via graceful shutdown, aguarda conexões, fecha sender e recolhe
  worker. Componente experimental apenas: o caller deve sinalizar e
  aguardar a future; não abortá-la como mecanismo de cleanup.
  Nenhum efeito real; não fechar G3/E7a integral sem testes de stress
  e revisão de contenção/lifecycle/contrato.

## Demonstração local (PowerShell)

```powershell
cargo run -p absoluta-server --features local-http --example local_http --locked
```

O programa imprime a URL local com porta real; em outro terminal,
substitua 12345 pela porta impressa:

```powershell
$base = 'http://127.0.0.1:12345'
Invoke-RestMethod "$base/health"
Invoke-RestMethod "$base/multiply" -Method Post -ContentType 'application/json' -Body '[6,7]'
```

Esperado: health com status ok e multiplicação 42. Pressione Enter
no terminal do servidor para iniciar encerramento. Não usar em
produção, localhost por DNS, internet ou dados reais.

## Gate de verificação

Dois testes unitários de sockets e cinco testes de integração
HTTP/1 por TCP real: health/rotas/checked/topo, JSON e body declarado
e chunked, redaction/recuperação, Host/Origin/Upgrade/header
duplicado, saturação com body parcial e timeout, shutdown com
conexão incompleta. CI padrão mantém lock e adiciona Clippy
e testes debug/release explícitos da feature, Windows e Linux.
Aprovado apenas após resultados reais; sem Rust local.
