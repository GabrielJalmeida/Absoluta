# F4d.4f.1 — Núcleo puro de inspeção documental

Implementação aprovada no Windows, baseada em F4d.4e validada.
Nenhuma sintaxe nova no parser/CLI, nenhum acesso físico, nenhuma nova
dependência ou alteração de Cargo.lock.

## API Rust

- `table::inspect_csv(bytes, separator)`: utiliza a mesma validação
  estrita de CSV; largura descoberta pelo cabeçalho, limites de origem,
  registros e campos preservados. Cada campo é Raw, inclusive 0001.
- `table::inspect_json(bytes)`: guarda de profundidade existente e
  visitor Serde com RawValue; detecta chaves duplicadas antes de
  coletá-las, mantém grafia numérica original, distingue null/booleano/
  texto/número sem conversão para tipo Absoluta. A primeira linha define
  ordem de apresentação; as demais têm de possuir exatamente as mesmas
  chaves. [] é aceito sem colunas; objeto vazio, aninhamento, chaves
  ausentes/novas e controles proibidos são rejeitados.
- `table::inspect_xlsx(bytes, Option<&str>)`: estende o scanner do
  decoder existente, inclusive validação de todas as abas, integridade
  ZIP/XML, estilos numéricos suportados, referências compartilhadas e
  orçamento lógico de texto da aba selecionada. None lista abas sem
  selecionar; Some exige nome exato. Mantém o perfil denso e restrito
  de F4d.4e (não é um leitor genérico de XLSX).
- `TablePreview`: colunas com nomes completos e categorias observadas
  em todos os registros, quantidade total, primeiras 10 linhas, textos
  de amostra limitados a 80 bytes sem quebrar UTF-8, indicador de corte.
  Cabeçalho sem dados tem categorias vazias; JSON [] também não tem
  cabeçalho. Debug do resultado não imprime nomes nem valores.
- `WorkbookPreview`: lista de abas e prévia somente se selecionada.
  Ordem lexicográfica estável conforme o mapa existente do decoder.

Os limites de 10/80 são parâmetros iniciais de engenharia, não uma
sintaxe configurável nem substituição dos limites de arquivo/linha/célula.
A prévia somente é devolvida após validação completa; não é um Table,
não possui casts e não serve como schema implícito. Formatação de saída
e orçamento cumulativo entre chamadas são gates da futura integração.
Os campos de dados retêm tab/CR/LF permitidos pelo contrato existente:
não imprimir diretamente sem escapar na camada de apresentação.

## Referências comparativas

- pandas: [ExcelFile.sheet_names](https://pandas.pydata.org/docs/dev/reference/api/pandas.ExcelFile.sheet_names.html)
  resolve a descoberta de abas desconhecidas antes de ler a tabela.
  `read_excel` normalmente seleciona a primeira aba por padrão;
  Absoluta separa explicitamente descoberta de seleção.
  [Manual de I/O](https://pandas.pydata.org/docs/user_guide/io.html).
- Polars: [scan_csv](https://docs.pola.rs/api/python/stable/reference/api/polars.scan_csv.html)
  permite controlar ou desligar inferência de tipos. Absoluta adota
  ausência de inferência no caminho exploratório e separa observações
  de tipos executáveis. A validação completa mesmo com prévia limitada
  é uma escolha de integridade e tem custo potencial de desempenho.

Não há benchmark de inspeção nem afirmação de superioridade geral.
Comparar latência/memória, correção e esforço de uso em F4d.5.

## Validação requerida

13 testes de integração `document_inspection` incluindo CSV de largura
descoberta, BOM/UTF-8, controles em sufixos, tipos nativos JSON, chaves
duplicadas, dados inválidos após a amostra, duas abas, seleção explícita,
fórmulas em aba não selecionada, ZIP com sufixo, e Debug sem payload.

```powershell
cargo fmt --manifest-path tooling/xlsx-poc/Cargo.toml;
cargo fmt --all;
cargo check --workspace --locked --offline;
cargo test -p absoluta-core --test document_inspection --locked --offline --quiet;
cargo test -p absoluta-core --test document_inspection --release --locked --offline --quiet;
cargo test --manifest-path tooling/xlsx-poc/Cargo.toml --locked --offline --quiet;
cargo clippy --workspace --all-targets --locked --offline -- -D warnings;
cargo clippy --workspace --features absoluta-cli/experimental-files --all-targets --locked --offline -- -D warnings;
```

Depois matriz completa. Ambiente de preparação sem Rust; revisão
estática e comparação das fixtures não substituem Cargo nem CI.
## Resultado Windows — 27/12/2026

13/13 document_inspection em debug e release; 104/104 da PoC XLSX em
debug; check/fmt e Clippy PoC, padrão e experimental aprovados.

| Configuração | Aprovados | Falhas | Ignorados | Exit |
|---|---:|---:|---:|---:|
| Debug padrão | 960 | 0 | 1 | 0 |
| Release padrão | 960 | 0 | 1 | 0 |
| Debug experimental | 1010 | 0 | 1 | 0 |
| Release experimental | 1010 | 0 | 1 | 0 |

Marco de mil testes ativos na configuração experimental. Testes
contados por configuração, não somados como testes distintos.
CI do checkpoint ainda não confirmada. Próxima etapa:
[F4d.4f.2 sintaxe e simulação](F4d_4F2_SINTAXE_SIMULACAO.md).
