# F4b.4b — Identidade de diretórios e mudanças de caminho

**Atualização 26/12/2026:** Gabriel confirmou expressamente a
aprovação no Windows de toda a F4b.4, inclusive revisões cujos logs
detalhados não conseguiu compartilhar. As descrições de pendências
de validação Windows abaixo são históricas. Linux e homologação E05
continuam pendentes.

26/12/2026. F4b.4a verificada no Windows: 560 testes ativos em
debug/release offline; um caso de symlinks ignorado na execução
padrão e aprovado separadamente em debug; fmt/check/Clippy e
build release offline aprovados nos logs do autor. Linux pendente.
Último commit confirmado: 6cdf580. F4b.4b foi verificada em debug no Windows (572 ativos, symlink separado, fmt/check/Clippy). Release e Linux pendentes. F4b.4c acrescenta orçamento experimental: [F4b4_LIMITES_LEITURA.md](F4b4_LIMITES_LEITURA.md).

## Escopo

O código Core continua sem acesso a arquivos. A nova operação
pura FileScope::effective_directories calcula as raízes lexicais
efetivas de uma operação. O experimento de I/O fica exclusivamente
em tests/support/file_read_identity.rs, importado por
tests/file_read_poc.rs. Não há read/save na linguagem, grants reais,
mudança de flags, política TOML filesystem ou novo formato público.
Sem dependências adicionais nem substituição de Cargo.lock.

O trabalho de F4b.4a permanece no mesmo arquivo de testes e é
executado junto com F4b.4b. Não há promessa de sandbox.

## Modelo experimental de autoridade

- A interseção de dois conjuntos de diretórios é a união das
  interseções par a par. Para cada par sobreposto, a raiz mais
  restritiva é a mais interna; disjuntos não concedem nada.
  Read e WriteNew são avaliados separadamente.
- A ausência de teto não cria permissões: usa somente grants
  existentes. Teto vazio nega tudo. Nomes resultantes ordenados,
  únicos; inclusões aninhadas preservadas. Sem acesso ao FS.
  No máximo 128 nomes distintos (dois conjuntos de 64).
- A sessão de teste recebe um handle de raiz de projeto confiável.
  Abre cada diretório efetivo e seus ancestrais, um componente
  por vez, rejeitando aliases, links e outros objetos não aceitos.
  Mantém os handles vivos e registra dispositivo/identidade.
  Uma raiz efetiva inválida impede criar a sessão inteira.
  As raízes são fixadas antes de aceitar alvos da sessão.
- O alvo é validado lexicalmente. Para raízes efetivas sobrepostas,
  escolhe-se a mais específica e não se tenta uma raiz mais ampla
  se a selecionada falhar. Não há fallback por caminho absoluto.
- Antes de abrir o alvo, reabrir a cadeia por nomes relativos à
  raiz confiável, comparando identidade com os handles retidos.
  Depois, descer da raiz efetiva retida até o arquivo, mantendo
  também handles de subdiretórios. Abrir apenas para leitura.
- Antes de ler bytes e antes de retornar o texto, verificar de
  novo as cadeias e a identidade/metadata da folha. A reabertura
  da folha é só evidência por metadata; nenhum conteúdo desse
  segundo handle é lido. O arquivo original continua aberto.
  A leitura é limitada e UTF-8 estrita como em F4b.4a.
  Divergência ou falha: nenhum texto retornado, sem fallback.

Raiz de projeto, aquisição inicial, filesystem suportado e
política futura ainda não foram definidos para uso real. Este POC
não é uma especificação final de autorização. Um objeto movido
para fora do escopo não deve ser silenciosamente aceito por uma
regra lexical mais ampla. A retenção dos handles dá identidade
persistente enquanto abertos; revalidar uma sequência de nomes
não a torna atômica.

## Testes

Quatro testes Core: interseção com raiz mais específica,
distinção teto ausente/vazio/operações, ordenação e deduplicação,
equivalência com FileScope::contains em matriz lexical.

Oito novos testes CLI: recorte efetivo, nenhuma autoridade Read,
falha ao fixar raiz inexistente ou arquivo, identidade de outra
pasta (caso determinístico inclusive se o SO proibir rename),
substituição de grant sem fallback, alteração de subdiretório na
fronteira anterior à leitura, substituição de folha após leitura
sem retorno do payload, hardlink e limite UTF-8. Os casos
antigos de symlink/junction agora exercitam também a sessão
fixada (incluindo rejeição de grant cujo root é link).

Todos os dados são sintéticos, em diretório temporário controlado.
As substituições são determinísticas via callbacks privados de
teste, não uma tentativa probabilística de acertar uma corrida.
Onde Windows permitir rename, a substituição deve ser rejeitada.
Se Windows impedir mover o objeto (erro explícito 5, 32 ou 33),
o teste verifica que a origem continua presente e destino ausente;
registra o bloqueio do SO, verifica a leitura original e não
alega que a detecção de substituição foi exercitada naquele caso.
Erro inesperado falha o teste. Executar com --nocapture para
distinguir os dois resultados. Em Unix os renames devem funcionar.

Total cumulativo confirmado: 572 ativos debug Windows (432 Core + 140 CLI),
1 ignorado na execução padrão e aprovado separadamente. --nocapture registrou
dois bloqueios de mutação pelo Windows (erro 32); não atribuir a casos
específicos pela saída intercalada. fmt/check/Clippy aprovados. Linux
e release pendentes. A candidata F4b.4c aumenta a previsão para 584 ativos.

    cargo fmt --all
    cargo fmt --all -- --check
    cargo check --workspace --locked
    cargo test --workspace --locked
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test -p absoluta-cli --test file_read_poc --locked -- --nocapture
    cargo test -p absoluta-cli --test file_read_poc --locked -- --ignored --nocapture

O último comando só é necessário no Windows com permissão de
symlink disponível; se indisponível, registrar pendência.
Não executar elevado como solução padrão. Release cumulativo
offline após aprovação; Linux requer toolchain/deps disponíveis.

## O que ainda bloqueia a leitura de produção

Estas verificações detectam alterações observadas nas fronteiras.
Não garantem atomicidade e não resolvem contra um escritor hostil
concorrente: rename entre verificações, troca seguida de restauração,
mudança de conteúdo com tamanho/mtime iguais, hardlink transitório,
montagem/bind mount de mesmo dispositivo e efeitos no momento de
abrir objetos especiais. O POC também não prova contenção fora
da raiz de projeto originalmente aberta, timeout ou segurança de
FS remoto ou drivers/reparse de terceiros.

Windows: o par volume/índice clássico não tem garantia de
unicidade em ReFS (precisa de FileIdInfo de 128 bits ou recusa
explícita do FS). Compartilhamento de handles e bloqueio de
renomeação precisam ser caracterizados, não assumidos.
Linux: openat2 permite restringir a resolução pelo kernel, mas
não torna mutações de conteúdo ou hardlinks atômicos; avaliar
RESOLVE_BENEATH, RESOLVE_NO_SYMLINKS, RESOLVE_NO_XDEV, kernel mínimo
e a inexistência de fallback permissivo. Não introduzir syscall
ou unsafe no Core só para forçar compatibilidade. Não confundir
um mecanismo Windows com garantia idêntica em todo Unix.

Próximo gate: avaliar suporte efetivo a FS local confiável e
autoridade de raiz, risco residual e, se necessário, escolher
mecanismo específico de OS. Formular contrato explícito para
projeto/raízes e dados (o nome do arquivo pode ser não confiável;
o ambiente host precisa de hipóteses claras e verificáveis).
Sem prometer contenção de escritor hostil onde não demonstrada.
Revisar quotas cumulativas e diagnóstico/proveniência; fake/dry-run
sem fallback. Validar no Windows e Linux. Aprovar sintaxe de
leitura/escrita com o autor antes de expor recursos. Manter flags
bloqueadas enquanto gate não passar. Escrita no-clobber possui
gate separado; não é exercitada por este POC.

Referências de API consultadas:
- https://docs.rs/cap-fs-ext/latest/cap_fs_ext/trait.DirExt.html
- https://learn.microsoft.com/windows/win32/api/fileapi/ns-fileapi-by_handle_file_information
- https://learn.microsoft.com/windows/win32/api/winbase/ns-winbase-file_id_info
- https://man7.org/linux/man-pages/man2/openat2.2.html
