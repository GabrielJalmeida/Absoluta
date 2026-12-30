# F6d.1 — Proposta de tipos de domínio, módulos e contratos (não aprovada)

**Estado:** proposta ao autor. Nenhum exemplo abaixo que introduza construções
novas é código executável da Absoluta atual. Em 30/12/2026 o autor autorizou
contratos e execução internos, mas recusou alterar sintaxe antes de analisar
esta proposta. Não modificar parser, checker, inferência, tipos de superfície,
visibilidade ou autoridade com base somente neste documento.

## 1. Restrições já homologadas

- F4a: indentação de quatro espaços; anotação prefixada (int a, não a: int);
  nomes básicos int, float, text, bool; funções simples inferidas com return
  e funções avançadas anotadas com expressão final.
- Listas atuais são homogêneas, ordenadas, copiadas por valor, sem aliasing.
  `int numeros = []` permanece válido. Não substituir por nova notação.
- Funções são monomórficas, sem captura de globais; ambiguidade é erro.
  Visibilidade interna por padrão e pub explícito foram planejados em F4a.
- Sem coerção implícita, sem novos efeitos implícitos, sem código recebido
  do cliente. O operador confiável publica código; cliente fornece somente
  dados. Nenhuma importação concede acesso filesystem, rede ou banco.
- Manter a fronteira HTTP escalar F6c até gate próprio; Table/Document
  são tipos locais da sessão, não valores gerais de API.

## 2. Representação e sintaxe propostas para discussão

### A. Records nominais

```abs
record Produto:
    int id
    text nome
    int quantidade

fn saldo(Produto produto) -> int:
    produto.quantidade
```

Propor construção nomeada como `Produto(id: 1, nome: "Caderno", quantidade: 20)`.
Os dois-pontos acima separam nomes de argumentos, não anotação de tipo.
O formato de construção deve ser homologado à parte considerando a sintaxe
atual de NamedArgument. Alternativa: construção posicional mais curta,
mas frágil quando campos de mesmo tipo trocam de ordem; recomendação nomeada.

Rules propostas: schema nominal (dois records com iguais campos mas nomes
distintos não são intercambiáveis); nomes de campos únicos, obrigatórios
salvo Option explícito; rejeitar duplicados, ausentes, extras e tipos
incompatíveis. Sem herança, reflexão, métodos, recursão de tipos ou aliasing
na primeira versão. Leitura por ponto, sem mutação de campo na primeira fatia;
reconstrução de um novo valor evita semântica de referência ainda não aprovada.
Identidade estável por módulo e nome; não expor identificadores numéricos
internos do checker no contrato serializado.

### B. Assinaturas de listas

```abs
fn total(List<int> valores) -> int:
    soma = 0
    for valor in valores:
        soma = soma + valor
    soma
```

A escolha de `List<int>` é proposta, compatível conceitualmente com o
descritor interno, não sintaxe existente. Alternativas: `list<int>` (mesmo
estilo lowercase dos escalares), `int[]` (mais curta, menos extensível).
Recomendação: uma família de construtores explícitos de tipo
List/Option/Result, usando os nomes escalares existentes dentro dela.
Preservar integralmente `int numeros = []`; não reinterpretar as declarações
atuais. O primeiro gate após listas escalares pode admitir List<Produto>,
sem listas aninhadas ou listas de sum types até avaliação específica.
Limites per-value, cumulativos, profundidade, texto e passos compartilhados;
sem materializar estruturas que excedam o orçamento.

### C. Ausência de valor e erro de domínio

`Option<T>` representa presença ou ausência; não confundir ausência com
zero, string vazia ou erro. `Result<T, E>` representa um valor ou erro
esperado de domínio, não substitui erros do runtime, cancelamento e
falha de autorização. Propor construtores `some(valor)`, `none`,
`ok(valor)`, `err(erro)`. none/err requerem contexto inequívoco;
não inferir tipo padrão nem lançar exceção implicitamente.

```abs
record ErroEstoque:
    text codigo
    text mensagem

fn reservar(int disponivel, int pedido) -> Result<int, ErroEstoque>:
    # Exemplo conceitual; regra de estoque inteiramente fictícia.
    ...
```

A ergonomia precisa de análise exaustiva. Proposta para futura decisão:
`match resultado:` com braços `ok(saldo):` e `err(erro):`
e também some/none. Alternativa: funções explícitas de inspeção e
desempacotamento, mas sem permitir extrair variante errada silenciosamente.
Recomendação: match exaustivo em etapa própria; não introduzir operador
de propagação automática ? nesta fase. Definir retorno implícito explícito
de forma compatível com as duas formas de função F4a; não adotar
`return` em funções avançadas por acidente. Sem exceções ou null universal.

### D. Módulos locais

```abs
# estoque.abs
pub fn saldo(int total, int reservado) -> int:
    total - reservado

# app.abs
use estoque
x = estoque.saldo(20, 2)
```

Propor `use estoque` para importar um módulo local com nome estável,
resolvido por manifesto de projeto confiável e acesso somente ao diretório
de fontes permitido. Não permitir path arbitrário, absoluto, ..,
links que escapem da raiz ou resolução pela rede. Importação qualificada,
sem wildcard, sem import dinâmico; rejeitar ciclos e colisões de nomes;
análise determinística de dependências antes de executar. Sem execução
implícita de código de topo do módulo importado. Funções internas por
padrão e pub explícito, como já decidido no F4a. Discutir pub record,
diretórios aninhados e alias como decisões separadas; pub não significa
exposição HTTP nem autorização de efeitos.

## 3. Impacto no compilador e migração segura

O universo atual Type::ALL tem somente 9 candidatos. Não enumerar todos
os records e combinações de construtores em uma bitmask crescente.
Proposta: introduzir uma arena/internação de tipos com IDs verificáveis
e descritores imutáveis, identidade nominal por módulo, solver de
unificação com verificação de ocorrência e limites de profundidade;
preservar a inferência atual para escalares/listas até testes de
equivalência. Comparar implementação incremental para assinaturas
compostas explicitamente anotadas versus migrar o solver inteiro.
Recomenda-se começar com assinaturas explícitas compostas, evitando
mudar o caminho escalar sem benchmark e testes de regressão.
Estender AST/lexer/parser somente após consentimento; depois resolver,
checker, lowering/IR, Value, evaluator, efeitos, tooling e diagnósticos
com spans; revisar custo de cópia e contabilização dos campos/elementos.

## 4. Contratos, JSON e CRUD

- O código .abs define regras de negócio, não o formato de rede por
  acidente. Gerar schema a partir de descritores checked. Propor lista JSON
  como array e record como object; rejeitar chaves duplicadas, ausentes,
  desconhecidas, tipos errados, overflow, float não finito e aninhamento
  excessivo. Preservar int/float sem coerção na fronteira; não decidir
  política de compatibilidade de campos novos sem homologação.
- Para Option, recomendar JSON null para ausência somente onde o contrato
  admite Option, distinguindo campo ausente de null conforme decisão.
  Para Result, recomendar resultado tipado e mapeamento explícito a
  resposta de domínio; não expor diagnóstico interno, spans ou dados
  sensíveis. Não homologar status HTTP nesta etapa.
- Propor manifesto Rust/arquivo declarativo de teste que liga método,
  path e função exportada verificada no boot. Comparar alternativa
  futura de declaração em .abs no F6d.2. Não adicionar decorators agora.
- CRUD fictício inicialmente em memória: produtos {id, nome, quantidade},
  consultar por id, cadastrar, atualizar quantidade, excluir. Propor
  storage separado e injeção explícita pelo operador, com limites de
  itens e isolamento entre instâncias, erros duplicado/não encontrado,
  transições determinísticas. Código de regra de negócio puro pode
  validar mudanças; estado entre requisições é uma nova capacidade,
  não uma variável global nem efeito autorizado implicitamente.
  Nenhum dado real, rede externa, credencial ou persistência.
- Testar esquema/contrato em ambos sentidos, campo ausente/extra/duplicado,
  nominalidade, empty list, ausência, variantes erradas, excesso de
  recursos, cancelamento, pureza transitiva, imports inválidos, ciclo,
  privacidade, isolamento, regressões scalar, Windows/Linux debug/release.
  Não confundir aprovação do codec interno de listas com gate HTTP.

## 5. Decisões a solicitar ao autor

1. Record: palavra record, campos prefixados, construção nomeada,
   acesso por ponto, imutabilidade inicial e nominalidade.
2. Tipos: List<T> vs list<T> vs T[]; Option/Result, nomes e
   casos, regras de exaustividade e forma de inspecionar resultado.
3. Imports: use, qualificação, pub explícito para funções e records,
   manifesto de projeto, sem ciclos e sem execução de topo.
4. Contrato preview: sem coerções, objeto estrito, convenções Option/Result,
   estratégia de vínculo manifesto/rota; não promover API pública.
5. CRUD: modelo inicial em memória, autoridade restrita e limites,
   política explícita de estado entre chamadas.

A autorização deve ser granular. Esta proposta não é uma ADR aprovada,
nem uma promessa de que todos os exemplos já compilam. Após o aceite,
decompor mudanças em PRs técnicos e validar cada checkpoint. G1/G2
compostos e G5a permanecem abertos até a execução integrada do domínio.
