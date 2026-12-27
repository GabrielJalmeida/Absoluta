# E05 — Matriz de homologação e retenção

27/12/2026 · baseline 4.0 · E05.7 validada no recorte Windows/Linux;
E05.8 release Windows validada; CI #1 verde; E05 encerrada no recorte experimental.
**Gate E05 encerrado no recorte experimental controlado. Não habilitar a rota por padrão nem distribuir.**

## Evidência E05.7 — d667788

Resultados locais compartilhados pelo autor, não auditoria independente.

| Verificação | Windows x86_64 MSVC | Kali Linux x86_64 GNU |
|---|---|---|
| Sistema de arquivos | NTFS (repositório e temporário) | ext4 (repositório e temporário dos testes; /tmp do sistema tmpfs) |
| Toolchain fixada | Rust/Cargo 1.100.1 | Rust/Cargo 1.100.1 |
| Debug e release offline padrão | 751 ativos aprovados | 751 ativos aprovados |
| Debug e release offline experimental | 770 ativos aprovados | 770 ativos aprovados |
| Falhas | 0 | 0 |
| Symlink | 1 ignorado por suite; teste separado aprovado duas vezes | Nenhum ignorado |
| Fmt, check, Clippy -D warnings | Aprovados nos modos aplicáveis | Aprovados nos modos aplicáveis |
| Builds release | Ambos aprovados | Ambos aprovados |
| Execução manual sintética | 3 ambientes independentes | 1 ambiente; cmp comprovou os bytes iguais |

O alvo adapter_api foi aprovado 20/20 em release Windows, integrado à
suite com feature. Os testes padrão e experimentais sobrepõem-se;
não somar como testes únicos. A demonstração manual leu dados fictícios,
exibiu o texto e criou uma saída; status disponível, 1/16 runs,
sealed-completed, fs.read confirmado e fs.write.new confirmado com
evidência de metadata. Não prova durabilidade ou inviolabilidade.

## Decisão E05.8

Autor aprovou arquivamento explícito de lotes selados conhecidos,
sem eliminar os originais nem reutilizar IDs. Implementação candidata:
16 runs ativos, até 16 lotes arquivados, teto de 272 runs por store.
A manutenção não libera espaço físico nem concede acesso de script;
ver [contrato](F4b_E05_8_ARQUIVO.md). CI #1 posteriormente verde; parecer restrito disponível, sem aprovar promoção.

27/12/2026: Windows local E05.8 — cargo fmt, cargo check padrão e Clippy padrão/experimental aprovados; release offline 757 ativos padrão e 783 com feature, zero falhas, 1 symlink ignorado por suite; adapter_api 27/27 (incluídos nos 783). Debug integral, fmt --check, symlink separado e builds release separados não constam do log local; CI #1 posteriormente verde nos dois jobs obrigatórios, sem logs individuais nesta revisão.

## Matriz de regressão E05.8

CI aprovada pelo autor em 27/12/2026: automatizar Windows/Linux no GitHub Actions para cada push em main e PR para main; macOS opcional sob execução manual. Workflow e smoke sintético versionados em 6763265. CI #1: Success (Ubuntu 24.04 e Windows 2025, macOS opcional não executado, 4m05s), conforme captura do autor; logs individuais e FS dos runners não acessíveis. Kali permanece para testes específicos de segurança/FS. Repositório privado e feature de arquivos continuam restritos.

Não mudar toolchain nem Cargo.lock. O workflow registra sistema, FS e versão,
prepara dependências online e valida offline. O smoke substitui a
demonstração sintética rotineira; se o FS da VM for diferente, não usar
como prova de homologação do FS local. Ver [CI.md](CI.md).

Comandos em ambas as plataformas, um por vez, parar se qualquer
comando falhar (no Linux, usar set -e em subshell de validação).

```text
cargo fmt --all -- --check
cargo check --workspace --locked --offline
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo test --workspace --locked --offline --quiet
cargo test --workspace --release --locked --offline --quiet
cargo build --workspace --release --locked --offline
cargo check -p absoluta-cli --features experimental-files --locked --offline
cargo clippy -p absoluta-cli --features experimental-files --all-targets --locked --offline -- -D warnings
cargo test --workspace --features absoluta-cli/experimental-files --locked --offline --quiet
cargo test --workspace --features absoluta-cli/experimental-files --release --locked --offline --quiet
cargo test -p absoluta-cli --features experimental-files --test adapter_api --release --locked --offline
cargo build -p absoluta-cli --features experimental-files --release --locked --offline
```

Windows release local: 757 ativos padrão e 783 feature, adapter_api
27/27. CI #1 verde no resumo dos dois jobs; logs individuais (totais,
FS e etapas específicas) ainda não obtidos. O smoke executa read/save e archive
no binário novo, valida bytes e preservação de journal nos runners.
Não instalar binário experimental global nem pular testes negativos.
Anotar erros e não promover até correção e validação.

## Riscos e critérios para o gate

- Operador confiável, namespace controlado, FS local efetivamente
  testado; não é sandbox de SO, isolamento entre processos ou proteção
  contra adversário com acesso ao projeto/store/ancestrais.
- Grants por operação e policy apenas restritiva, preflight conservador
  e revalidação no host; sem grant implícito. Não inclui novos efeitos.
- Sem overwrite, delete ou mkdir de script; erro posterior pode deixar
  efeito anterior persistente. Sem retry, fallback permissivo, transação
  multi-arquivo nem garantia de crash-consistency.
- Retenção limitada; status read-only; arquivo parcial/inconsistência
  detectada bloqueia. Sem editar/apagar o store para retomar. Não é
  armazenamento ilimitado, autenticação ou backup recuperável.
- Windows/NTFS e Linux/ext4 observados não implicam outros FS, versões
  de SO, rede, FUSE, armazenamento sincronizado, macOS ou WSL em NTFS.
- Antes de promoção: validar candidata, revisão de riscos residuais
  e critérios de suporte explícitos, decisão do autor. Não anunciar
  segurança universal. Abertura pública permanece sujeita ao gate F5.
  F4c pura/experimental autorizada pelo autor após revisão comparativa e E05 restrito; promoção continua separada.

## Parecer atual

Ver [F4b_E05_PARECER.md](F4b_E05_PARECER.md): recomendar encerramento apenas no recorte experimental para desenvolvimento F4c, aprovado pelo autor em 27/12/2026. Promoção e distribuição permanecem bloqueadas.
