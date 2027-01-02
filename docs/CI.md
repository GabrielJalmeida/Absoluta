# CI — integração contínua da Absoluta

27/12/2026 · infraestrutura preparada; primeira execução no GitHub pendente.

## Gatilhos e matriz

O autor aprovou substituir a repetição manual rotineira Windows/Kali por
GitHub Actions. O repositório permanece privado. O arquivo
`.github/workflows/ci.yml` dispara em push para main, pull request para main
e execução manual (workflow_dispatch). Não há agenda periódica.

| Modo | Runner | Validação |
|---|---|---|
| Automático | ubuntu-24.04 (x64) | fmt, check, Clippy, testes debug/release padrão e experimental, builds e smoke real |
| Automático | windows-2025 (x64) | mesma matriz, incluindo symlink explícito |
| Manual, opcional | macos-15 (ARM64) | fmt, check, Clippy, testes e build padrão; compatibilidade preliminar |

O macOS é ativado pelo input macos_preview no botão Run workflow; a mesma
execução também roda Windows/Linux. Não representa homologação do adapter
experimental para macOS. O resultado de cada job fica independente; fail-fast
desligado para obter evidência das duas plataformas mesmo quando uma falha.
Execuções superadas na mesma referência podem ser canceladas; cancelamento
não é aprovação. Cada job tem teto de 25 minutos, não uma estimativa de uso.

## Contrato de qualidade

- Toolchain do rust-toolchain.toml; versions/active-toolchain no log.
- Preparação online: checkout de commit exato, instalação da toolchain e
  componentes quando necessário, cargo fetch --locked.
- Após essa preparação, check/Clippy/test/build em modo --locked --offline.
  Formatação não precisa de dependências do registry.
- Clippy com -D warnings; nenhuma falha é convertida em sucesso.
- Teste de symlink Windows ignorado no conjunto comum, rodado explicitamente
  como etapa separada. Se a VM não tiver privilégio, registrar falha ambiental;
  não alterar permissões de segurança do runner nem marcar o teste aprovado.
- Registrar SO, arquitetura e FS de checkout/temporário nos dois runners.
- O smoke test Python usa somente a biblioteca padrão e fixtures inéditas
  no temp do runner. Executa o binário experimental recém-compilado, valida
  read/save, bytes de saída, status e arquivamento 16 -> 17, preservando
  os registros originais. Não usa o executável global nem dados reais.
  Fixture de falha fica disponível durante a vida do runner; não é backup
  nem garantia de preservação após o descarte da VM.
- Permissão do token somente contents: read; checkout oficial fixado no
  commit de v7.0.1, sem persistir credenciais. Sem secrets adicionais, cache
  externo, publicação de binário, alteração de repositório ou deploy.
- O modo experimental não é promovido ao binário padrão.

O CI não é auditoria de segurança nem certificação de todos os SO/FS.
GitHub Ubuntu e Windows Server não são a máquina Kali/ext4 e Windows/NTFS
local do autor; verificar os FS efetivamente relatados. Evidência de
E05.7 nesses sistemas locais permanece válida para aquela revisão.
Repetir validação manual específica somente em mudanças sensíveis,
falhas ambientais ou quando o gate exigir uma plataforma/FS ainda
não comprovado. E05.8 ainda exige revisão de riscos residuais.

## Ativação e custo

1. Conferir em GitHub > Settings > Actions > General se Actions está
   habilitado e a permissão para a action oficial é admitida.
2. Conferir o orçamento da conta em Settings > Billing and licensing >
   Budgets and alerts. Configurar um orçamento de GitHub Actions com
   bloqueio de consumo pago (budget zero, se disponível) e alertas de
   franquia. O YAML não configura despesas nem garante custo zero.
3. Commitar os arquivos e fazer push para main. Abrir Actions > Absoluta CI
   e verificar o commit exato e os dois jobs. Se necessário, acionar Run
   workflow em main. Se o push de workflow for recusado por credencial,
   reenviar com uma credencial autorizada para editar workflows; não
   colar tokens em chat ou versioná-los.
4. Não habilitar macOS por rotina enquanto privado; só acionar a prévia
   manual em marco específico. Nunca ativar runner pago ou ampliar
   orçamento sem decisão do autor.
5. Se job falhar, examinar a etapa e log. Não tratar ausência de
   execução, cancelamento ou falha ambiental como aprovação.

O GitHub hospeda minutos incluídos conforme plano em repositórios
privados; não assumir uma franquia exata sem conferir a conta. O orçamento
depende das configurações do proprietário. O primeiro ciclo de um
orçamento novo exige cuidado com uso anterior. Nenhuma configuração
financeira foi alterada pelo pacote.

## Referências oficiais consultadas em 27/12/2026

- https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax
- https://docs.github.com/en/actions/reference/runners/github-hosted-runners
- https://github.com/actions/checkout/commit/3d3c42e5aac5ba805825da76410c181273ba90b1
- https://docs.github.com/en/actions/concepts/billing-and-usage
- https://docs.github.com/en/billing/concepts/budgets-and-alerts

## Evidências

27/12/2026: no Windows local, E05.8 compilou, fmt e Clippy nos dois
modos aprovados; release offline padrão 757 ativos, experimental
783 ativos, 27/27 adapter_api dentro da experimental; zero falhas,
1 symlink ignorado por suite. Debug integral, symlink explícito, builds
release separados não constam dos logs locais E05.8. Não contar
as suítes padrão/feature como testes únicos somados. Na CI #1, o
resumo comprova jobs obrigatórios verdes, não logs individuais. A validação do YAML e sintaxe Python no ambiente de elaboração
não substitui a execução real do workflow e do Rust no GitHub.

## Primeira execução confirmada

Commit 6763265, push main, [Absoluta CI #1](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52050570715) Success, duração total 4m05s, Ubuntu 24.04 e Windows 2025 verdes, macOS opcional não executado. Evidência: captura do autor. Consulta dos jobs pela API retornou 404; logs individuais, números exatos e FS dos runners não comprovados. O workflow está aprovado, não há alegação de segurança universal.

## Baseline HTTP operacional F6g.0

Após a suite local-http release, a validação Linux/Windows executa `cargo test -p absoluta-server --features local-http --release --locked --offline --test domain_http f6g_loopback_operation_baseline -- --exact --nocapture` e registra `F6G_LOCAL_HTTP_BASELINE` nos logs. São 88 observações sintéticas por execução, verificando JSON, busy, health e shutdown/restart, sem SLO ou limiar de performance. Veja [metodologia](backend/F6G_0_OPERATION_BASELINE.md).
