# E05 — Parecer técnico para avanço restrito
27/12/2026 | commit 6763265 | recorte experimental aprovado pelo autor

## Evidência
- Push main 6763265, working tree limpo no log do autor.
- GitHub Actions Absoluta CI #1: Success, 4m05s, Ubuntu 24.04 e
  Windows 2025 aprovados; macOS opcional não executado.
  https://github.com/GabrielJalmeida/Absoluta/actions/runs/52050570715
- Evidência: captura fornecida pelo autor. O acesso aos jobs pela
  API retornou 404; não foi possível examinar logs individuais,
  somatórios por runner ou tipos de filesystem dos runners.
- Workflow versionado realiza validações debug/release offline,
  Clippy/check/fmt, builds, teste explícito de symlink Windows e
  smoke sintético de read/save/archive. O resumo comprova sucesso
  dos jobs obrigatórios, não constitui transcrição de cada teste.
- E05.7 local: Windows x86_64 MSVC NTFS e Kali Linux x86_64 GNU
  ext4, ambos com 751 testes ativos padrão e 770 experimentais;
  Windows 1 symlink ignorado em suite e aprovado separadamente.
- E05.8 local Windows: release padrão 757 ativos, experimental
  783 ativos, zero falhas e 1 symlink ignorado em cada suite;
  adapter_api 27/27 (já incluídos). Não somar suites sobrepostas.

## Decisão aprovada (não altera status da feature)
A base E05 é suficiente para **desenvolvimento interno de F4c**:
Core puro, fixtures e integração real somente na build experimental,
operador confiável, diretórios sintéticos/controlados, sem escritor
hostil, nas combinações efetivamente ensaiadas. Autor aprovou explicitamente o encerramento da etapa nesse recorte em 27/12/2026.

Sem promoção à build padrão nem distribuição, sem alegação de
sandbox. Escopo fechado ao FS validado, -r/-w independentes, policy
restritiva, nenhum overwrite/delete/mkdir, nenhuma recuperação/replay
automáticos. Sem garantia de transação multi-arquivo, durabilidade
após crash ou resistência universal a TOCTOU. Arquivamento explícito
16 runs ativos + 16 lotes de 16, originais preservados, sem rotação.
Store corrompido/incerto continua bloqueado.

Antes de promover, obter logs dos runners e validar os FS/sistemas
explicitamente suportados, reavaliar riscos de concorrência, falhas
parciais e auditoria, evidências negativas/limites e decisão do autor.
macOS não homologado. Gate de publicação F5 permanece separado.
Próximo passo: F4c.1, PoC de CSV; ver F4c_DECISOES.md e F4c_1_POC.md.
