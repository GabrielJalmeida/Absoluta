# F4b.6a — Superfície inicial e requisitos estáticos de read/save

26/12/2026 — verificada em release offline Windows. Base F4b.5b: 613 ativos release offline
Windows (448 Core + 165 CLI), 1 ignorado, zero falhas, fmt/check
e Clippy aprovados após correção. Autor aprovou a F4b.4 no Windows.
Nesta entrega, nenhum I/O de arquivos de script foi liberado.

## Decisão do autor

Gabriel escolheu a opção A como principal:

```absoluta
conteudo = read "entrada/arquivo.txt"
save conteudo to: "saida/arquivo.txt"
```

A forma regular equivalente permanece alternativa, sem alteração
do significado:

```absoluta
conteudo = read("entrada/arquivo.txt")
save(conteudo, "saida/arquivo.txt")
```

A implementação preserva o catálogo genérico e a alternativa
regular já discutida, em vez de reservar uma keyword por verbo.
Não confundir aprovação sintática com aprovação de acesso real.

## Frontend candidato

1. Lexer preserva read, save e to como Identifier; Colon já existe.
2. Parser reconhece sufixos de command genéricos:
   `ident expressão (ident : expressão)+`, com separação por
   espaço entre argumentos e labels, sem cruzar NL fora de
   agrupamentos; máximo 16 opções de superfície, teto de
   profundidade existente. NamedCommand conserva primeiro
   argumento, valores, labels e spans. Não se cria regra de
   parser específica para save.
3. Lowering conserva opções que precisam de verificação semântica.
   Resolver exige que opções correspondam exatamente ao catálogo
   (ordem e quantidade). Só save tem opção to nesta fatia.
   Outros labels, duplicatas, chamadas nomeadas de usuário ou
   opções em builtin sem suporte são erros. Nome não definido
   é erro. Os argumentos resolvidos preservam ordem de avaliação
   e convergem para o mesmo Call da forma regular.
4. Catálogo: read(Text) -> Text, save(Text, Text) -> Unit;
   fs.read e fs.write.new. Nenhuma coerção, sem retorno utilizável
   de save. Inferência e checker compartilham assinaturas já
   existentes do catálogo. read e save passam a ser nomes de
   builtin protegidos; to continua identificador utilizável.
5. Análise registra um requisito representativo por efeito
   (máximo quatro no total: dois console e dois arquivo).
   O JSON registra os novos efeitos com target
   unresolved-file-path e target_kind dynamic, de modo
   conservador inclusive para literais. Não analisa caminhos
   conhecidos individualmente, existência ou identidade; não
   imprime conteúdo nem destino no relatório de requisitos.
   Check não equivale a autorização. AST/lowered de desenvolvimento
   ainda podem exibir código-fonte e seus literais; não são logs redigidos.
6. CapabilitySet continua representando somente console;
   solicitar FileRead/FileWriteNew por with não amplia autoridade,
   allows retorna false. Preflight nega todos os efeitos reais
   de arquivo (incluindo ramos potenciais) antes de qualquer
   saída/entrada do programa. Interpreter também nega se
   alcançado; nenhum método de arquivo no RuntimeHost. Dry-run
   com arquivo reporta failed/ABS-CAP-001, não incomplete:
   capacidade ainda indisponível, não apenas fixture ausente.
   Flags -r/-w e --read/--write continuam rejeitadas.

## Validação

12 novos testes de integração do Core (alvo file_surface) e 5
novos testes CLI em policy_cli. Total verificado em release offline: 630 ativos
(448 Core unitários existentes + 12 Core integração + 170 CLI),
1 ignorado por padrão no Windows. Entrega não compilada aqui;
log posterior confirmou 630 ativos, zero falhas, Clippy e
check JSON. Trecho debug confirmou os 460 testes Core; não
contém fmt/check/build release finais. Sem alteração de dependência, lockfile ou POCs.

Validar fmt, check, debug, Clippy, release offline e build.
Exemplo somente para análise:

```powershell
cargo run --quiet -p absoluta-cli -- check examples/core/files_preview.abs --format json
cargo run --quiet -p absoluta-cli -- examples/core/files_preview.abs
```

Primeiro comando esperado: OK, requisitos fs.read e fs.write.new.
Segundo: ABS-CAP-001, exit 4, nenhum I/O de script. Não instalar
como funcionalidade de arquivos pronta.

## Próximo

Port de efeitos e FakeHost com validação concreta lexical,
proveniência mínima (entrada externa não vira autoridade),
quotas e redaction. Validar uma representação de alvos conhecidos
e dinâmicos adequada a grants concretos. Depois resolver journal,
reconciliação, identidade e FS, com recorte E05 e evidência
Windows/Linux; só então integrar adapter real e flags.
Nenhuma garantia de sandbox ou durabilidade advém da gramática.

Continuação candidata: [F4b6b_SIMULACAO.md](F4b6b_SIMULACAO.md).

A forma de leitura principal deste checkpoint foi posteriormente
substituída por read dados from: caminho, decisão aprovada pelo autor;
ver [F4b6c_READ_BINDING.md](F4b6c_READ_BINDING.md). As expressões
read permanecem como alternativa de composição técnica.
