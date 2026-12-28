# F4d.4d.1 — XLSX no Core puro, sem efeitos de script

27/12/2026 | Integração pura aprovada no Windows. Não equivale a disponibilizar XLSX pela linguagem.

## Entrada

F4d.4d.0 aprovada pelo log Windows fornecido pelo autor: 104/104 em
debug e release, sem falhas/ignorados (repetido); check, fmt e Clippy
com warnings tratados como erro aprovados; cargo audit do lockfile
isolado exit 0 (37 dependências informadas, base de 1695 advisories
carregada); inventário Cargo recebido. O perfil de duas execuções
release consta em [integridade física](F4d_4D0_INTEGRIDADE_XLSX.md).
Não é comparação de performance entre bibliotecas nem prova de
segurança/RSS; Linux e CI da integração continuam pendentes.

## Decisões e fronteira

- Reutilizar o único decoder auditado da PoC como dependência local
  do Core (alias Cargo `absoluta-xlsx`). O pacote permanece em
  `tooling/xlsx-poc`, com seu manifesto/workspace independente e lock
  próprio; o workspace principal exclui essa raiz como membro.
  Evita manter duas cópias de ZIP/XML durante a integração. Antes
  de publicação, revisar a localização/nome e a estratégia de
  distribuição (o pacote ainda é publish=false).
- O bridge `table::read_xlsx(bytes, sheet, schema)` aplica o codec já
  testado, passa tipos escalares explícitos, move células de texto
  para a estrutura colunar canônica e verifica largura, identidade
  estrutural, limites e ordem/quantidade antes de retornar. Não faz
  conversão para CSV para reler, nem cria uma segunda tabela da
  linguagem. Floats continuam finitos/normalizados.
- `RowOrigin::Worksheet { row }` identifica a linha original
  (1-based; header=1), inclusive depois de filter. `RowOrigin::Text`
  conserva posição CSV/JSON. `origin()` permanece compatível para
  texto e devolve None para XLSX, nunca inventando byte offset.
  `worksheet_row()` e `row_origin()` permitem consulta explícita.
  `DataError` ganha o campo opcional worksheet_row: ajuste da API
  Rust de construção de erro, sem alterar sintaxe Absoluta.
- A mesma Table suporta len/show/filter e encoder CSV/JSON, com o
  mesmo controle de fórmula textual no CSV: texto que começa por
  "=" não é fórmula XLSX, mas não pode ser exportado a CSV quando
  houver risco de interpretar fórmula. JSON conserva literal.
  Não se adiciona writer XLSX nem edição de workbook.
- `TableRuntime::decode_xlsx` é API pura para chamador Rust. O valor
  produzido pertence à sessão e usa os orçamentos compartilhados.
  Nenhum caminho/host/capability pode ser passado ao codec.
  A análise, lexer, parser, efeitos, portas de arquivos e CLI
  permanecem sem rota XLSX de script, inclusive experimental.
  A sintaxe aprovada sheet: ingressa em F4d.4d.2.

## Recursos

A operação e bytes de input são debitados antes do framing;
uma verificação de envelope limitada fornece apenas o tamanho
declarado para reservar custo de trabalho e materialização antes
de iniciar DEFLATE/XML. O decoder verifica novamente envelope,
consumo real integral, CRC, limites de expansão individual/agregada,
XML, células, strings e todas as abas. Declarações do ZIP não
constituem prova de expansão real.

O limite individual continua 1 MiB comprimido, 2 MiB por parte,
8 MiB expandido, 128 partes, 32 abas, 10 mil linhas de dados,
128 colunas, 131072 células e 64 KiB por campo; 1 MiB de texto
copiado protege inclusive referências repetidas de shared strings.
Os caps já existentes de XML permanecem.

A reserva lógica conservadora leva em conta XML retido e scratch,
metadados das células/strings, tabela intermediária e canônica,
inclusive 1 MiB integral de texto mesmo para arquivo pequeno. A
cobrança usa o mesmo teto cumulativo de TableRuntime (8 MiB input,
64 MiB materialização, 128 MiB work, 1024 operações e 1 MiB output).
Os recursos já debitados não são estornados em erro; não se garante
que todos os arquivos que passam o codec isolado caibam em uma
sessão com orçamento já consumido. São unidades lógicas de
controle, não medição de heap real, memória do processo ou limite
de CPU em milissegundos. Revisar custo real em F4d.5.

## Testes propostos nesta entrega

14 regressões no teste xlsx_bridge: identidade e tipos canônicos,
nome exato da aba, normalização numérica, tabela sem linhas e
literais NA/NULL, proveniência em filtros, equivalência de encoders
e origem textual, fórmula literal e proteção CSV, diagnóstico
tipado, fórmula em aba não selecionada e framing inválido,
operações compartilhadas e sessão, reserva exata e um a menos,
limites cumulativos entre formatos, falha sem reembolso e fixture
de 10 mil linhas no runtime. Usa corpus já homologado no Windows
e uma fixture nova com texto "=1+2", escrita com XlsxWriter 3.3.5,
verificada independentemente com openpyxl (tipo string, CRC ZIP e
geração determinística). Não altera os arquivos de corpus anteriores.

A camada de portabilidade/segurança não foi reescrita. A PoC original
deve continuar com os 104 testes. As novas APIs e regressões Rust
não foram compiladas no ambiente de entrega, que não dispõe de Rust;
não presumir aprovação. A validação do patch deve incluir os testes
de profundidade para resguardar os limites de pilha existentes.

## Validação

A raiz principal já contém serde, csv e os demais codecs. O lockfile
isolado não muda. Atualizar o lockfile principal pelo Cargo no
Windows (não substituí-lo manualmente). O cache da PoC contém as
dependências diretas já fixadas; a resolução transitiva no workspace
pode diferir, portanto revisar diff, árvore, licenças e audit do
lockfile principal, mesmo se a PoC isolada passou. Não aceitar mudança
de versões desnecessária sem análise.

```powershell
cargo check --workspace --offline;
git diff -- Cargo.lock;
cargo fmt --all;
cargo fmt --manifest-path tooling/xlsx-poc/Cargo.toml;
cargo test -p absoluta-core --test xlsx_bridge --locked --offline --quiet;
cargo test -p absoluta-core --test xlsx_bridge --release --locked --offline --quiet;
cargo test --manifest-path tooling/xlsx-poc/Cargo.toml --locked --offline --quiet;
cargo test -p absoluta-cli --test depth_cli --locked --offline --quiet;
cargo clippy --workspace --all-targets --locked --offline -- -D warnings;
cargo clippy --workspace --features absoluta-cli/experimental-files --all-targets --locked --offline -- -D warnings;
cargo audit; $LASTEXITCODE;
```

Após o gate focal, executar matriz completa padrão/experimental em
debug/release e comparar regressões; continuar com F4d.4d.2 (sintaxe
sheet: e simulação binária explícita), F4d.4e (execução experimental
autorizada e journal), F4d.4f (inspeção nativa de documentos), F4d.5 (benchmark/conformance/licenças/CI e
aceite RF11) e só depois F5. Sem promover a execução real antes
dos gates. Roadmap backend/API/IA não foi alterado.

## Validação recebida

Windows: 14/14 bridge em debug e release, 104/104 PoC, depth_cli 3/3, Clippy padrão/experimental, audit exit 0. Matriz 921/964 ativos padrão/experimental (debug e release), zero falhas, um ignorado por configuração, exit 0. Lockfile revisado com adições da integração. Próximo: [F4d.4d.2](F4d_4D2_SIMULACAO_XLSX.md).
