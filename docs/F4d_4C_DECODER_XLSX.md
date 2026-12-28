# F4d.4c — Decodificação tipada XLSX (PoC isolada)

27/12/2026 | Validado localmente no Windows (92/92 em debug e release); não integrado à linguagem.

## Entrada comprovada
F4d.4b: Cargo.lock isolada gerada no Windows (36 crates resolvidas; cargo audit informou 37, incluindo a PoC); fetch, fmt, Clippy com -D warnings, 39/39 testes debug e 39/39 release offline aprovados conforme log do autor. Cargo audit terminou a etapa de scanning sem diagnóstico de vulnerabilidade visível, mas o código de saída e o inventário de licenças ainda não foram informados. Confirmar antes de promover a dependência. CI Linux desta PoC ainda não comprova aprovação. As duas versões diretas permanecem idênticas, sem alteração de Cargo.toml ou Cargo.lock nesta entrega.

## Contrato e limites
- `read_table(bytes, sheet, columns)` recebe bytes em memória e esquema explícito. Nome exato/case sensitive; resolver por relacionamento validado do workbook, nunca pela ordem nem nome do arquivo dentro do ZIP. Validar IDs numéricos de aba e conflitos de nome. Guard e decoder compartilham os mesmos bytes XML retidos (no máximo 8 MiB de expansão); não descompactar uma segunda vez. A função inspect() antiga continua descartando partes sem reter conteúdo.
- A saída intermediária `DecodedTable` contém a lista de colunas, valores tipados, contagem e acesso imutável. Proveniência por número original de linha da aba, sem inventar linhas/offsets de arquivo. É módulo privado da PoC (API Rust para os seus testes); não criar outro tipo de Table na linguagem. A integração precisa converter ao Table canônico do Core sem nova inferência nem serialização intermediária. Nenhuma mudança no workspace principal.
- Perfil estrito: validar todas as abas, inclusive as não selecionadas. Todas devem ter dimensão explícita, retângulos densos iniciados em A1, linhas/células contíguas e ordenadas, sem duplicidade, dimensão igual à área real. A primeira linha da aba selecionada precisa ser texto e conter exatamente os nomes do esquema na ordem declarada. Cabeçalho sem dados é permitido. Célula ausente, ambígua, linha curta, valores de erro, célula de data e fórmula são recusados. Nas demais abas não se aplica o esquema da selecionada, mas suas células/estrutura precisam respeitar o recorte.
- Text: inlineStr simples com texto explicitamente presente, inclusive vazio, ou índice válido em sharedStrings com texto simples. Espaços, zeros à esquerda, NA e NULL preservados; decodificar entidades XML básicas e referências numéricas; normalizar CR literal segundo XML 1.0 (referência de caractere CR preservada). Mesmo controle Unicode proibido do Core. Rich text, escape especial SpreadsheetML _xHHHH_ e variantes não implementadas são rejeitados, não interpretados implicitamente.
- Bool: somente célula booleana nativa com 0 ou 1.
- Int: somente célula numérica com valor decimal exatamente integral e |n| <= 999999999999999; calcular pelo token decimal, inclusive notação científica integral, sem converter float arredondado para inteiro.
- Float: somente número finito, sem subfluxo não nulo para zero; zero canônico, tokens inteiros sem fração/exponente devem ser representáveis exatamente como no JSON atual (i64), demais tokens usam arredondamento binário64. Não prometer precisão monetária.
- Estilos: verificar índices e formatos pai/filho. Somente General (numFmtId 0) comprovado sem quotePrefix para células numéricas. Formatos de data/hora/moeda/percentual e estilos numéricos personalizados ficam recusados; não usar formatação para adivinhar tipos. Célula textual mantém tipo real. Colunas estilizadas, estilos de linha, rich text, células mescladas e componentes fora do perfil ficam excluídos; isso pode recusar planilhas legítimas. O recorte é decisão conservadora da PoC, não decisão permanente de compatibilidade.
- O walker interpreta as partes de semântica (worksheet, styles e sharedStrings) usando o namespace SpreadsheetML exato, elementos sem prefixo e sem redefinir o namespace raiz. A validação de metadata do guard resolve o grafo previamente. Não é um validador universal de OPC/SpreadsheetML. Não promover o recorte sem corpus independente, prova de integridade/consumo do ZIP e avaliação de recursos.
- Limites: 10.000 linhas de dados (+ cabeçalho), 128 colunas, 64 KiB por texto decodificado, 131.072 células físicas agregadas no pacote (inclui cabeçalhos, limite conservador), 4.096 estilos/custom formats (por coleção), 1 MiB de texto copiado para o resultado (inclusive referências repetidas a shared strings). Dimensões/contagens jamais usadas para pré-alocar grade; limites cobrados nas células reais. Compartilhamento de textos não gera cópias para abas não selecionadas. Segundo passe XML limitado a 1 milhão de eventos, além do primeiro passe do guard. Não se mediu ainda pico real de memória/CPU.

## Evidência desta entrega
45 novas planilhas sintéticas geradas por zipfile a partir da planilha controlada anterior. Regeneradas duas vezes com SHA-256 idêntico; todos os ZIPs e seus CRCs, e o XML sintático das partes, foram conferidos independentemente em Python/ElementTree. Bases positivas e negativas quanto à semântica foram incluídas. Nenhum arquivo de usuário. Fixtures dentro de 128 KiB de entrada e 512 KiB de expansão individual; sem cargas perigosas.

53 testes Rust novos (4 unitários, 49 integração), 92 previstos no total com os 39 da PoC anterior. Casos de strings compartilhadas e contagem, cabeçalho, dados ausentes, estilos, coordenadas, fórmulas em aba não selecionada, transformação decimal, orçamento de texto, UTF-8 e escapes, etc. **Comprovação posterior pelo autor:** 10 unitários, 33 testes de conformance e 49 de decoder, total 92/92 em cada configuração debug/release offline; fmt, Clippy -D warnings e cargo audit exit 0 (scanner informou 37 crates). Inventário completo e CI Linux permanecem pendentes.

## Aplicação e verificação
Na raiz do projeto, manter a lockfile isolada já gerada:

```powershell
cargo fmt --manifest-path tooling/xlsx-poc/Cargo.toml;
cargo clippy --manifest-path tooling/xlsx-poc/Cargo.toml --all-targets --locked --offline -- -D warnings;
cargo test --manifest-path tooling/xlsx-poc/Cargo.toml --locked --offline --quiet;
cargo test --manifest-path tooling/xlsx-poc/Cargo.toml --release --locked --offline --quiet;
cargo fmt --manifest-path tooling/xlsx-poc/Cargo.toml -- --check;
cargo audit --file tooling/xlsx-poc/Cargo.lock; $LASTEXITCODE;
```

Inventário: `$metadata = cargo metadata --manifest-path tooling/xlsx-poc/Cargo.toml --locked --offline --format-version 1 | ConvertFrom-Json; $metadata.packages | Sort-Object name,version | Select-Object name,version,license | Format-Table -AutoSize;`

Testes e audit local observados aprovados. Antes da promoção, [F4d.4d.0](F4d_4D0_INTEGRIDADE_XLSX.md) reforça a integridade do stream e acrescenta corpus independente e medição de recursos; inventário e validação desse checkpoint ainda necessários. F4d.4d integrará análise estática, porta binária bounded e simulação sem efeitos reais; F4d.4e continuará condicionada a grants/journal, verificação Windows/Linux. A CI #6 anterior ainda é o último checkpoint versionado comprovado. XLSX ainda não pode ser executado por um script Absoluta.
