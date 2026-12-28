# F4d.6d — Guard XML: trabalho necessário, sem retenção redundante

## Decisão baseada nas medições

F4d.6c passou 113 testes ativos em debug e release, Clippy e profiling
manual no Windows. A 10 mil linhas, decode tipado 53,0466 ms:
worksheets 27,4424 e guard 20,6068 ms. O Core registrou read 53,7013,
filter 0,5427 e save 1,2828 ms. Mediana total Core 55,5886 ms.
A inspeção ficou 1,97% mais lenta que F4d.6b; repetir o benchmark.
Não alterar as estruturas públicas ou filtragem por hipótese: juntas
as duas etapas após read representam cerca de 3% do Core. Ainda que
a filtragem fosse instantânea, a melhoria do Core seria de cerca de
1%. Direcionar a candidata F4d.6d ao guard e a um ajuste no walker.

## Implementação candidata

1. Centralizar leitura e validação dos atributos. Manter quick-xml
   em modo XML com checagem de atributos duplicados explicitamente
   habilitada (with_checks(true)), limite de 64 atributos, limites
   de chave e valor, rejeição de < literal, decode de entidades e
   validação de caracteres XML. No guard dos filhos não-metadados,
   consumir todos os atributos sem construir o mapa: o único dado
   requerido é se existe uma chave proibida (xml:base ou prefixada
   TargetMode). A unicidade continua testada pelo iterador XML;
   o caminho com mapa mantém também a checagem de inserção.
   Não retornar antecipadamente ao encontrar a chave proibida;
   os erros de atributos permanecem prioritários sobre fórmulas e
   chaves proibidas. Preservar o erro Formula antes de UnsupportedXml.
   Raízes, manifest, relacionamentos e workbook continuam com mapa
   e regras anteriores, incluindo namespace, grafo e profundidade.
   A passagem interpretativa continua construindo os atributos.
   Referência da API do iterador:
   https://docs.rs/quick-xml/latest/quick_xml/events/attributes/struct.Attributes.html
   (documentação acessível da série 0.42; o workspace permanece
   fixado em 0.43.0 e a validação real ocorre no build do projeto).

2. Classificar a parte uma única vez em Manifest, Relationships,
   Workbook ou Other, mantendo a mesma classificação por nome e
   extensão. Nenhuma mudança na política de texto ou relações.

3. Validar caracteres do XML completo em bytes após a validação UTF-8
   existente. Uma string Rust já exclui surrogates, codificação inválida
   e valores acima de U+10FFFF. O conjunto excluído pelo predicado XML
   anterior, dentro dos escalares válidos, é precisamente os controles
   ASCII 0..8, 11, 12, 14..31 e U+FFFE/U+FFFF. Validar esses conjuntos
   explicitamente. Não alterar predicado para valores de atributos,
   entidades e outros checks do scanner. Não rejeitar caracteres
   antes permitidos (por exemplo DEL e U+10FFFF no guard).

4. No walker, se o nome já armazenado na profundidade ativa for
   idêntico ao novo nome, não reescrever a String. Para qualquer outro
   nome, atualizar exatamente como antes. A sequência de eventos,
   validação de namespace e path permanecem.

Nada de unsafe, novas dependências, alteração de lockfiles, tipos
públicos, efeitos, autorizações ou limites. A validação física e as duas
passagens XML permanecem. A segurança não depende da escolha de planilha.

## Gate

Três testes novos: equivalência exaustiva em cada escalar Unicode
válido e strings mistas; flags, duplicidade, limites e erros no guard
sem mapa equivalentes ao oráculo anterior; preservação de precedência,
contagem de eventos, profundidade, fórmula e fechamento. Os testes
anteriores de atributos passam a comparar também a variante sem mapa.
Esperados 116 ativos e um profiling ignorado (número observado prevalece).
Repetir suíte isolada debug/release, Clippy, profiling e exemplo Core.
Depois rodar regressões de integração, matriz completa e smoke.
Comparar todas as medianas, inclusive inspeção; não promover candidata
com regressão material ou teste falho. Se não houver ganho, avaliar
reversão da candidata. Próxima etapa F4d.6e é o benchmark end-to-end
com o harness já validado, mesma máquina, mesmas dependências, dados,
oráculos, amostras e política de memória, não os números internos.
A meta comparativa não é declarada atingida até o benchmark.
Não fechar RF11 nem promover experimental sem gates.

Preparação sem compilador Rust disponível: revisão estática e
verificação do ZIP realizadas, compilação, testes Rust e desempenho
pendentes no ambiente do autor.

## Resultado Windows — 28/12/2026

Clippy isolado aprovado; 116 ativos em debug e release, zero falhas,
um profiling ignorado na suíte, aprovado quando executado manualmente.
Sete amostras por tamanho e operação; medianas em ms.

| Linhas | Decode tipado | Guard XML | Worksheets | Inspect | Core total |
|---:|---:|---:|---:|---:|---:|
| 100 | 0,9253 | 0,2593 | 0,2965 | 0,9394 | 0,8520 |
| 1000 | 5,2064 | 1,6462 | 2,7786 | 4,9812 | 5,2784 |
| 10000 | 48,1485 | 15,6591 | 27,9051 | 45,6543 | 49,0268 |

A 10 mil linhas, contra F4d.6a: decode 36,76% menor, guard
52,05% menor, inspect 37,73% menor, Core total 36,78% menor.
Contra F4d.6c: decode 9,23% menor, inspect 10,76% menor e
Core total 11,80% menor. Guard, recursos e demais fases
continuam nas contagens originais; não houve alteração de contrato.
O máximo tipado 59,3122 ms indica variação; não confundir
mediana com garantia de latência. Conservar a candidata.
Integração cumulativa e comparação real permanecem pendentes.
Ver [F4d.6e](F4d_6E_COMPARATIVO.md).
