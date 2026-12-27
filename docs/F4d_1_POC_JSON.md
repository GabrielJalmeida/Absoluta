# F4d.1 — Pesquisa E06 e prova de conceito JSON

27/12/2026 | Base: 3ffbf24. Validação Windows aprovada pelo autor: lockfile gerada offline,
fmt executado, Clippy -D warnings e 19/19 testes debug e release offline.

## Evidências e decisão técnica

- [RFC 8259](https://www.rfc-editor.org/rfc/rfc8259.html):
  JSON tem uma gramática numérica comum e recomenda nomes únicos
  nos objetos; consumidores podem tratar duplicatas de formas
  diferentes. A ordem de membros não é parte do contrato semântico.
- [serde_json RawValue](https://docs.rs/serde_json/latest/serde_json/value/struct.RawValue.html):
  representa um valor JSON bruto sem convertê-lo previamente;
  permite preservar a forma numérica até a validação por tipo.
- [serde DeserializeSeed](https://docs.rs/serde/latest/serde/de/trait.DeserializeSeed.html):
  permite passar schema e contexto da linha para deserialização.
  Visitor de sequência/mapa permite recusar chaves repetidas antes
  da materialização num mapa, em vez de examinar apenas o valor final.
- [serde_json to_writer](https://docs.rs/serde_json/latest/serde_json/fn.to_writer.html):
  permite encodar num Write limitado; nenhum bytes parcial é
  entregue ao chamador quando o limite é excedido.
- [pandas read_json](https://pandas.pydata.org/docs/reference/api/pandas.read_json.html):
  separa orientações, tipos e conversão de datas; para comparação
  futura, fixar records, schema e opções, com equivalência prévia.
- [Python json](https://docs.python.org/3/library/json.html):
  referência de uso comum. Experimento local com Python stdlib:
  json.loads de {"id":"first","id":"last"} retornou somente
  {'id':'last'}, e json.loads de [NaN, Infinity] aceitou ambos.
  São comportamentos padrão, não limitações incontornáveis da
  biblioteca: hooks permitem política própria. Justificam testar
  e tornar estrita a camada de contrato.
- [calamine Reader](https://docs.rs/calamine/latest/calamine/trait.Reader.html):
  candidata a leitura XLSX em Rust; expõe range e fórmulas. Isso
  não prova limites reais de descompressão, proteção de recursos
  ou correspondência segura entre valores e fórmulas.
  [pandas read_excel](https://pandas.pydata.org/docs/reference/api/pandas.read_excel.html)
  usa primeira aba por padrão; Absoluta exige nome explícito.
  Não selecionar/promover automaticamente parser XLSX.

A PoC usa serde 1.0.230 e serde_json 1.0.157 (versões já identificadas no
inventário F4c.4), feature raw_value somente no workspace isolado.
A escolha aproveita gramática JSON mantida por biblioteca, sem
implementar um parser completo nem presumir que serde_json::Value
sozinho seja suficiente. Sem dependência nova de produção.

## Contrato testado

- Bytes UTF-8; um BOM inicial tolerado; rejeitar JSON malformado,
  valores extras após o documento e qualquer profundidade estrutural
  acima de dois (array, objeto). Pré-varredura lexical só limita
  profundidade; o parser da biblioteca valida a gramática.
- Limites já definidos pelo Core: 1 MiB de entrada e de saída,
  10.000 linhas, 128 colunas, 131.072 células, 64 KiB por campo
  decodificado (token numérico também limitado), 128 bytes por nome.
  Schema validado pelo Core. Limites por operação, não os orçamentos
  cumulativos do runtime; serão ligados na F4d.2/3.
- Int: apenas token inteiro da gramática JSON dentro de i64.
  Float: token decimal/exponencial finito binary64, arredondado
  segundo esse modelo; rejeitar overflow e underflow de não zero
  para zero. Token sem marcador decimal/exponencial só é aceito
  para Float com valor inteiro i64 exatamente representável em
  binary64. Não confundir isso com coerção entre variáveis da
  linguagem. Zero normalizado pelo FiniteFloat canônico.
- Text: sem conversão de numbers/bool para texto; mesmo conjunto
  de controles proibidos do CSV. Texto parecido com fórmula é
  literal em JSON; ao exportar CSV é obrigatório aplicar o guard
  já existente, sem mudar silenciosamente conteúdo.
- Bool: true/false JSON, não strings ou números.
- Duplicatas detectadas após decodificar a chave; nome de campo
  desconhecido ou ausente causa falha do documento completo.
  Diagnósticos sem payload de erro da dependência: categoria,
  registro lógico e coluna do schema quando conhecidos, posição
  do parser quando disponível. A coluna de byte exclui BOM
  descartado; não é promessa de ponto exato do token.
- Saída JSON compacta, UTF-8, ordem de schema e registros preservada,
  sem depender de ordenação de mapa. CappedWriter retorna bytes
  somente na conclusão; erro não expõe saída parcial.

A PoC tem buffer ParsedRows privado para provar o decode; reutiliza
Schema, Cell, FiniteFloat e limites Core. O encoder também aceita
Table por referência: teste CSV -> filter_eq do Core -> JSON sem
reimplementar filtros. JSON -> Table e CSV ainda são tarefas de
integração, não simular conversão por serializar intermediário CSV.
Antes da integração, harmonizar política de precisão dos formatos
sem relaxar tipos nem alterar CSV sem decisão.

## Casos e validação

19 testes em tests/conformance.rs: tipos, ordem, vazio, chaves
duplicadas, ausentes, excedentes, profundidade, sintaxe, UTF-8/BOM,
controles, limites e extremos numéricos, quotas de entrada/linha/célula,
saída limitada, CSV filtrado, fórmula e expansão CSV -> JSON.
A fixture do limite de células foi dimensionada localmente
(934.003 bytes com uma linha excedente, abaixo de 1 MiB).
19/19 testes aprovados em debug (0,41 s) e release (0,04 s), zero falhas, conforme logs do autor.

Na raiz do projeto (PowerShell):

```powershell
cargo generate-lockfile --manifest-path tooling/json-poc/Cargo.toml --offline;
cargo fmt --manifest-path tooling/json-poc/Cargo.toml;
cargo clippy --manifest-path tooling/json-poc/Cargo.toml --all-targets --locked --offline -- -D warnings;
cargo test --manifest-path tooling/json-poc/Cargo.toml --locked --offline --quiet;
cargo test --manifest-path tooling/json-poc/Cargo.toml --release --locked --offline --quiet;
cargo fmt --manifest-path tooling/json-poc/Cargo.toml -- --check;
```

Se o cache offline não resolver o lock, gerar/fetch apenas desse
manifesto conectado e repetir validação offline. Não editar o
Cargo.lock raiz; conferir git diff. A lockfile da PoC deve ser
versionada após geração. A CI principal cobre a integração JSON no workspace principal, não esta PoC isolada. A ampliação da CI para PoCs isoladas fica condicionada à revisão de lockfiles e à homologação F4d.5.

## Gate F4d.1

Validar todos os testes em debug/release, Clippy e fmt. Falhas
são bloqueadoras. Revisar os diagnósticos, quotas e roundtrip
antes de mover o codec para o Core. XLSX ainda exige prova de
limites reais para entradas ZIP, expansão efetiva e agregada,
dimensões, worksheet ausente, fórmulas/caches, macros, recursos
externos, encoding, tipos e datas; usar apenas fixtures pequenas
e controladas. Comparar tempo/memória/conformidade no F4d.5,
não afirmar desempenho ou segurança geral sem medições.

## Resultado do gate

F4d.1 aprovada no Windows em 27/12/2026 (19/19 em ambos os modos).
Lockfile isolada existente no ambiente do autor; manter e versionar.
F4d.2 e F4d.3 aprovadas localmente no Windows; ver [leitura JSON](F4d_2_LEITURA_JSON.md) e [conversão JSON](F4d_3_CONVERSAO_JSON.md). Como a PoC depende do Core por path, conferir/reconciliar sua lockfile após a integração e repetir os testes isolados antes do commit. A mesma revisão se aplica à PoC CSV. Nenhuma lockfile é fornecida no ZIP documental.
