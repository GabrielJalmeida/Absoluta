# F4c — Revisão comparativa e proposta original de ADR
27/12/2026 | base 6763265 | autoria Gabriel José de Almeida, assistência de IA

**Registro histórico da proposta.** A decisão do autor de 27/12/2026 está em [F4c_DECISOES.md](F4c_DECISOES.md), que prevalece: columns indentado sem chaves, where, separator opcional com vírgula padrão, quatro tipos escalares, show e filtros imutáveis; E05 experimental restrito aprovado. A implementação inicial é uma PoC em [F4c_1_POC.md](F4c_1_POC.md), ainda não compilada. As alternativas abaixo preservam o histórico da análise.

## 1. Parecer sobre o avanço

E05.8 e CI #1 aprovadas no resumo do GitHub (Ubuntu 24.04 e Windows 2025).
A recomendação é encerrar F4b **somente para desenvolvimento controlado
experimental de F4c**, sem promover a rota de arquivos, sem ampliar grants e
sem publicar. A decisão explícita do autor e a matriz de suporte para
promoção continuam distintas. Ver F4b_E05_PARECER.md.

## 2. Referências: aprender com o que funciona

| Referência | O que aproveitar | O que evitar no contrato padrão S3 |
|---|---|---|
| pandas | APIs de alto nível, operações de tabela, leitura parametrizável, interoperabilidade | inferência automática e NA implícito; depender de conhecer todos os parâmetros para preservar tipos; não adotar índice implícito como chave |
| Polars | expressões, processamento colunar, otimização lazy, pushdown de filtros/projeções | inferência amostral e descarte/truncamento permissivo opcionais; não filtrar antes de validar todo o input quando o contrato exige erro em qualquer linha |
| DuckDB | SQL analítico, execução vetorizada, integração de arquivos, análise local | auto-detecção de formato e tipo como default da Absoluta; rotas próprias ao FS que contornem a autoridade; engine SQL prematura |
| Arrow | contrato de memória colunar, tipos explícitos, lotes, interoperabilidade, futuro Parquet | assumir que conversão tipada valida todas as regras do dialeto, ou que null implícito atende o contrato; não expor Arrow como tipo público da linguagem |
| Rust csv/csv-core | biblioteca especializada no dialeto e posição, parsing e writing, menor escopo | parsing permissivo em casos de aspas e limites; verificar com PoC antes de depender dele; não confundir flexible(false) com validação de gramática completa |

Fontes primárias consultadas em 27/12/2026 (documentação das versões
online, não necessariamente iguais às versões locais do experimento):
- https://pandas.pydata.org/docs/reference/api/pandas.read_csv.html
- https://docs.pola.rs/api/python/stable/reference/api/polars.scan_csv.html
- https://duckdb.org/docs/preview/data/csv/auto_detection
- https://arrow.apache.org/docs/python/csv.html
- https://docs.rs/csv/latest/csv/struct.Reader.html
- https://docs.rs/csv/latest/csv/struct.Error.html
- https://community.owasp.org/attacks/CSV_Injection

## 3. Experimento local, reproduzível

Executado no ambiente Linux x86_64 de elaboração (não no PC do autor,
nem em seu CI), Python 3.12.16, AMD EPYC 9V45, 9 CPUs lógicas visíveis.
pandas 2.2.3, PyArrow 25.0.1, csv da stdlib. Sem Polars/DuckDB instalados,
portanto comparação destes é documental, não de desempenho.
Script: tooling/benchmarks/data_reference.py. Saída bruta:
F4c_REFERENCIAS_RESULTADOS.json.

Dados inteiramente sintéticos, cabeçalho id,nome,ativo,centavos:
zeros iniciais, Unicode, texto vazio, NA literal, aspas/virgula, newline
em campo e valores inteiros negativos. Três processos novos por tamanho
e engine, flags de threads limitadas; importação inicial separada.
Mediana de read + filter + write, com primeira chamada de cada API
(inicialização preguiçosa pode entrar em filter). RSS pico do processo
inclui Python, imports e buffers. OS/cache não isolados, sem medição
warm steady-state, projeção, agregação ou concorrência ainda. Medições
ilustrativas, não classificação geral; sem Rust/Absoluta no benchmark.
Validação por SHA-256 dos registros CSV decodificados, ordem inclusive;
não igualdade dos bytes, pois escaping/quoting dos writers pode variar.
A stdlib converte campos do fixture, sem pretender ser decoder S3.
Nenhuma engine é submetida a validação completa S3 nessa cronometragem.

| Linhas | Bytes | stdlib ms / MiB | pandas ms / MiB | Arrow ms / MiB |
|---:|---:|---:|---:|---:|
| 100 | 2.568 | 0,287 / 14,5 | 3,734 / 76,6 | 39,293 / 57,9 |
| 10.000 | 270.188 | 7,330 / 16,5 | 11,536 / 79,7 | 42,469 / 69,7 |
| 100.000 | 2.802.138 | 69,482 / 35,6 | 78,487 / 94,2 | 57,824 / 75,7 |

O último tamanho extrapola os limites propostos/atuais da Absoluta:
serve apenas como referência externa para uma futura revisão. Todos
os pipelines retornaram exatamente os registros selecionados (66,
6.666 e 66.666, respectivamente). Importação mediana pandas de
212–236 ms, Arrow 47–62 ms; o custo inicial de Arrow inclui também
inicialização na primeira operação de filtro. Não alegar que o
modelo pequeno é mais rápido em geral; o resultado muda com o perfil.

### Experimento negativo com defaults (não cronometado)
- pandas e Arrow: 00042 vira 42, NA e campo vazio viram ausência no caso
  inferido. Com tipos e opções explícitas os pipelines de dados válidos
  preservaram os valores.
- Cabeçalho duplicado: pandas renomeou id para id.1 na segunda coluna;
  Arrow manteve os dois nomes. A Absoluta deve rejeitar.
- Linha com campo ausente: pandas preencheu ausência, Arrow rejeitou.
- Aspas não fechadas: pandas rejeitou, Arrow aceitou neste caso.
- Coluna numérica contaminada por texto: ambos aceitaram como texto/object.
- Python csv.reader(strict=True) preserva strings e rejeita o exemplo
  de aspas abertas, mas não rejeita por si só duplicatas ou largura
  de linha errada. Não define o contrato de tipos.

Não são bugs universais dos produtos: seus defaults e objetivos
diferem. As opções avançadas podem corrigir vários desses casos.
Ao fechar F4c, ampliar corpus, incluir Polars/DuckDB, medir cold e warm,
pico de memória, projeção/filtro e grouped workload de referência
quando possível, verificar equivalência semântica e custos de licença.
Sem vender superioridade universal.

## 4. Decisão arquitetural recomendada (pendente)

Não embutir pandas/Python, Polars ou DuckDB inteiros no runtime S3.
Definir o comportamento público independente do motor:
Table<S>, schema ordenado e imutável, nomes únicos, tipo estático,
validação total antes de entregar a tabela. Internamente usar
armazenamento colunar tipado simples (avaliar PoC versus linhas
tipadas), com IDs estáveis de origem. Não impor layout aos usuários.
Dados primitivos homogêneos por coluna. Text não perde zeros ou
espaços; não há null universal. Preferir buffers compartilhados
imutáveis para views/filtros se o orçamento contabilizar retenção
e materialização; se difícil, cópia bounded contabilizada. Não
expor engine, ponteiros Rust ou detalhes de representação.
Operações puras no Core recebem bytes previamente autorizados e
devolvem dados/bytes limitados; o adapter E05 continua único
responsável pelo I/O, sem path aberto pelo parser de CSV. Efeitos
estáticos read/save ficam preservados, inclusive no simulate.

Biblioteca candidata csv/csv-core (Rust) em PoC real, versão e licença
a verificar e fixar no lockfile após prova; não introduzida nesta
revisão. Parser da biblioteca + validação de dialeto estrito se
necessária (testar escapes, aspas fechadas, bytes e largura), writer
da biblioteca, nenhum split(',') ou concatenação manual. Medir
alocação e tempo, antes de escolher entre parse bounded em memória
e processamento incremental. Futuro backend vetorizado, Arrow,
Polars ou SQL poderá existir sem alterar o significado do programa.

### Contrato funcional inicial proposto
- Arquivo único, UTF-8/BOM, LF/CRLF, vírgula, campos citados e aspas
  duplicadas, campos multilinha. Cabeçalho exatamente igual à ordem
  do schema, inclusive nomes e quantidade; rejeitar duplicatas,
  campo extra/ausente, aspas malformadas, linha vazia ambígua e
  bytes não UTF-8. Não adivinhar tipo, delim/locale ou pular registros.
- Tipos iniciais text/int/bool; Float com regra finita e parser
  explícito em incremento separado; moeda em centavos Int, não Float.
  Text vazio válido; int/bool vazio inválido. Bool true/false
  canônico; int i64 checked, sem coerção implícita. Sem nested/list
  cells ou valor ausente até ADR posterior.
- Máximo proposto 1 MiB por entrada e por saída, 10.000 registros
  de dados, 128 colunas e 64 KiB por campo (contabilizar bytes,
  limitar antes de expandir alocação); teto interno total de células
  e bytes residentes/cumulativos a definir e testar na PoC. Limite
  mais restritivo do host/runtime prevalece: não elevar os atuais
  1 MiB de Text ou 8 MiB cumulativos, passos, grants, ou journal.
  Um CSV com 10.000×128 células não autoriza alocação irrestrita.
- Check valida schema, colunas, assinatura, tipos e efeitos sem I/O.
  Run recebe os bytes via host autorizado. Erro contém código
  estável, coluna e record/linha física/posição, sem reproduzir
  dados sensíveis. Um erro na última linha bloqueia a tabela inteira.
- filter: igualdade exata de valor do mesmo tipo; coluna literal
  existente, mesma tabela tipada (nova view/valor) e ordem estável.
  len: quantidade de linhas checked Int. Não antecipar SQL, joins,
  indexação das células, sort, group, predicates genéricos ou null.
- save: serialização limitada, schema e ordem preservados antes
  de acionar o writer de arquivos E05. CSV seguro para planilha
  por default: rejeitar Text/header suspeito de fórmula, inclusive
  prefixo de whitespace/controle dissimulando = + - @; números
  tipados negativos legítimos. Quoting sozinho não garante proteção;
  sem transformação silenciosa. Sem overwrite ou rollback implícito.
  A operação nova só começa após validar a tabela e serialização.
  Efeitos anteriores de outro statement não são desfeitos.
- read anterior sem schema continua devolvendo Text, mesmo .csv;
  schema explícito seleciona CSV no MVP, exigir extensão .csv
  para detectar erro de intenção. Save Table para .csv; Text igual
  ao contrato anterior. Sem leitura/dados reais na CLI padrão.
  Fixture fake deve executar o mesmo decoder/transforms/encoder,
  não fingir sucesso ou valor; journal e limites sobrevivem.

## 5. Sintaxe a deliberar com o autor

A proposta mantém read/from e save/to já aprovados; não reintroduz
"dados = read entrada". Tipo à esquerda, como int numeros = [] e
parâmetros int a; chaves delimitam o schema literal, não bloco.
Sem string, usa text.

**A — opções nomeadas (recomendada para o MVP)**

```abs
read clientes from: "entrada/clientes.csv" schema: {
    text id,
    bool ativo,
    text nome
}

ativos = filter clientes column: "ativo" equals: true
show len(ativos)
save ativos to: "saida/ativos.csv"
```

Alternativa convencional do filtro:
```abs
ativos = filter(clientes, column: "ativo", equals: true)
```

Ambas seriam a mesma operação em lowering e checker; parser usa
opções nomeadas genéricas. Não há formato adicional implícito.
Confirmar a gramática de literal multilinha e ordem das opções;
nenhuma linha é código executável hoje. Schema não é dicionário
nem valor dinâmico, é descrição estática de uma tabela.

**B — filtro declarativo curto**
```abs
ativos = filter clientes where ativo == true
```

Natural, mas introduz uma gramática de predicado, resolução contextual
de nomes das colunas e riscos de ambiguidades com variáveis. Pode ser
açúcar futuro de uma IR de predicados; nesta fase, igualdade isolada
limitada e named args preservam o parser sem exceções por verbo.
Se o autor escolher B, primeiro ADR de escopo e diferenças; não
implementar gramática genérica sem aprovação.

Perguntas para ADR: aprovar A (ou B), schema com tipos à esquerda e
contrato estrito? Autorizar o avanço F4c sob E05 experimental restrito?
Sem aprovação não modificar a sintaxe ou dependências de produção.

## 6. Próxima implementação, se aprovado

1. F4c.1: PoC de decoder/writer e tipos internos/schema/table;
   medir malformed/limits e provar round-trip válido; decidir
   dependência/representação, versionar licença e Cargo.lock.
2. F4c.2: lexer/parser/lowering/resolver/checker de schema e tabela;
   typed effects e regressão S1/S2. Sem I/O real novo.
3. F4c.3: parse/validate, filter/len, writer bounded e simulate fake;
   testes positivos/negativos, orçamento, sem dados privados.
4. F4c.4: unir ao adapter experimental existente, teste real
   no-clobber, negação, erros e archive; CI Windows/Linux e smoke.
5. F4c.5: benchmark equivalente com Absoluta, ampliar referências,
   documentar limites, experiência inicial, aprovação S3.
   
F4d, F5, publicação, visualização, IA e APIs seguem roadmap existente.
Nada neste pacote libera arquivos por padrão, muda Rust ou concede autoridade.
