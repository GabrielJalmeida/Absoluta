# F4b.4c — Contabilidade cumulativa de leitura (aprovada pelo autor no Windows)

**Atualização 26/12/2026:** Gabriel confirmou expressamente a
aprovação no Windows de toda a F4b.4, inclusive revisões cujos logs
detalhados não conseguiu compartilhar. As descrições de pendências
de validação Windows abaixo são históricas. Linux e homologação E05
continuam pendentes.

26/12/2026. F4b.4b verificada em debug no Windows: 572 ativos
(432 Core + 140 CLI), fmt/check/Clippy aprovados; alvo POC 19
ativos, symlinks aprovado separadamente. Log --nocapture registrou
dois bloqueios de mutação pelo Windows (erro 32); não atribuir
a cada caso o bloqueio em saída intercalada. Release cumulativo
F4b.4b e Linux ainda pendentes; último commit confirmado 6cdf580.

## Implementação e recorte

file_budget.rs é um modelo puro Core, sem I/O. O POC de sessão
fixada passa a possuir um orçamento exclusivo, não renovável.
Não há novo efeito/intent, flag, campo de policy, comando, acesso
a dados de script ou mudança no RuntimeLimits de produção.
Nenhuma dependência nova. Os valores abaixo são candidatos
somente para o experimento, não API pública da linguagem.

- Teto absoluto experimental: 1 MiB por payload, 8 MiB de bytes
  observados por sessão, 64 tentativas. Configuração só pode
  restringir; intersectar por mínimo, inclusive zero.
- Cada pedido cobra uma tentativa ANTES de verificar o alvo; inclui
  inválido, negado, ausente e falha posterior. Isso não concede
  permissão. Quando não há tentativa, não consultar o alvo.
- Sem bytes restantes, negar inclusive leitura vazia. Reservar
  uma unidade de capacidade cumulativa para verificação de EOF:
  se restarem N bytes, no máximo N-1 de payload; uma leitura que
  retorna zero não gasta esse byte. O limite por arquivo também
  prevalece. Ex.: com total 4, no máximo 3 de payload e capacidade
  para uma sonda final. Não ultrapassar o teto cumulativo para
  verificar EOF; não truncar silenciosamente.
- Contar cada quantidade retornada por Read imediatamente antes
  de materializar payload; a sonda excedente é cobrada e falha.
  Se falhar depois (UTF-8, identidade, reserva de memória, I/O),
  não devolver payload parcial e não reembolsar bytes já
  observados. Um erro de Read não reporta bytes; contagens
  anteriores continuam cobradas. Um adapter que viola o contrato
  de contagem termina a tentativa e zera o orçamento de bytes.
- Uma lease empresta o orçamento de forma exclusiva em Rust.
  Dropar a lease não restaura a tentativa ou bytes. Sem estado
  paralelo ou compartilhamento concorrente.
- Orçamento é bytes retornados ao adapter por Read, não tráfego
  físico de disco/OS, bytes de cache, memória total do processo,
  número de operações de metadata, timeout ou garantia de
  segurança. Somente contadores, sem log bruto ou novo mecanismo
  de auditoria/proveniência pública. Ainda mantém verificações
  experimentais de identidade da F4b.4b.

## Testes

8 Core: tetos e interseção por mínimo, tentativas consumidas,
zero byte, EOF com sonda, sonda excedente cobrada, limite por
arquivo e acumulado, abandono sem reembolso e contagem inválida.
4 CLI: arquivos reais sintéticos em sessão de quota cumulativa;
UTF-8 inválido e tamanho preliminar; pedidos negados/inválidos/
ausentes; sonda e falha após leitura parcial em reader de teste.
Casos existentes de mutação também conferem orçamento antes/depois
da leitura. POC original F4b.4a preservado; somas do novo gate
aplicam-se à sessão F4b.4b/4c experimental.

Previsão cumulativa: 584 ativos (440 Core + 144 CLI), 1 ignorado
no Windows; executar symlinks separadamente. Linux: 584 ativos,
sem ignorado específico de Windows. Novo código não compilado
no ambiente de entrega; confirmar logs locais antes do fechamento.

    cargo fmt --all
    cargo fmt --all -- --check
    cargo check --workspace --locked
    cargo test --workspace --locked
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test -p absoluta-cli --test file_read_poc --locked -- --nocapture
    cargo test -p absoluta-cli --test file_read_poc --locked -- --ignored --nocapture
    cargo test --workspace --release --locked --offline
    cargo build --workspace --release --locked --offline

No Linux o teste de symlinks já é ativo, último comando --ignored
é específico do Windows com privilégio de symlink disponível.

## Pendências

Não tornar o POC adapter real por passar testes. Permanecem
E05, recorte verificado de FS/autoridade de raiz, limites de
compartilhamento/alteração concorrente, validação Linux, budget de
metadata/handles, timeout e proveniência, dry-run fixture sem
fallback, diagnósticos e gate de escrita no-clobber. Aprovar
sintaxe e contrato com autor antes de disponibilizar read/save.
A futura integração deverá usar medição compartilhada com
RuntimeLimits e policy sem ressuscitar quota em chamadas repetidas;
não duplicar permissões nem inventar campos de config neste POC.

Referência do contrato Read:
https://doc.rust-lang.org/std/io/trait.Read.html
