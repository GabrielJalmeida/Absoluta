# F6c.2 / E2a — Invocação escalar pura em memória

**Data:** 29/12/2026. **Base:** `d2bf81075f6b19dc1c6b36f5a075e85b47e24f49`.
PoC local, experimental, com chamadas exclusivamente simuladas por nós.
Sem servidor, dados reais, código de cliente, sintaxe, efeitos novos,
dependências, CLI, formato de rede ou ABI homologada.

## Evidência de entrada

F6c.1/E1a integrada no PR #24: CI 52596839077 e distribuição 52596839142
verdes; main `d2bf810`. Windows 1104 padrão/1168 experimental, Linux
1105/1169, debug e release, zero falhas, teste de symlink Windows
separadamente verde. CI pós-merge 52598219687 e distribuição 52598219683
também aprovadas. A próxima fatia E2a implementa o recorte técnico local
do ADR B02; autorização explícita do autor para continuar, dados 100%
fictícios e relatório por checkpoint. Não homologa novas sintaxes.

## Implementação

- `backend_invoke::PureBundle` toma emprestado um `CheckedProgram`
  imutável e recebe uma allowlist explícita de referências a declarações
  verificadas. Contratos escalares de E1a são construídos somente a
  partir de membros do programa. Declarações estrangeiras, preview,
  duplicadas e assinaturas incompatíveis são rejeitadas.
- `PureEntrypoint` é referência opaca com os campos privados: bundle,
  função e contrato, vinculados pelos lifetimes Rust. Uma chamada a outro
  bundle rejeita o handle antes de avaliar argumentos, inclusive outro
  bundle que reutiliza o mesmo programa. Não existe seleção por string,
  ID recebido de cliente ou serialização de handle.
- Admissão conservadora do **artefato inteiro**: reaproveita traversal
  exaustivo de efeitos, incluindo todas as declarações, top-level,
  chamadas indiretas, ramos e curto-circuito. Qualquer efeito potencial
  de console, arquivo ou IA impede a admissão. O próprio programa
  também precisa passar `require_non_table_execution` (simulação de
  tabela/documento/IA não é autorização). A análise legada de topo
  permanece inalterada; E2b avaliará raízes específicas.
- O interpretador separa preparação do frame, inserção de argumento
  possuído e execução do corpo; a CLI mantém a ordem de avaliação,
  cobrança de slots antes dos argumentos, tipos, restore, diagnósticos
  e limites. A nova rota usa o mesmo evaluator, retorna o valor possuído
  e não aloca slots ou executa statements de topo. Chamadas internas
  puras continuam possíveis sem expor os helpers como entrypoints.
- Cada invocação cria slots, RuntimeLimits, contador de passos, orçamento
  de texto/lista e estado próprios; o input materializado é cobrado do
  mesmo orçamento acumulado que as cópias/avaliação. O frame e a raiz
  da chamada também são cobrados. Resultados validados pelo contrato.
- Deny-all por construção: host interno inerte, sem adapter injetável,
  nenhuma capability, sessão de arquivo ou IA. A negação no gateway
  permanece ativa mesmo se uma operação escapasse da análise estática.
- `InvokeError` devolve somente códigos do runtime e metadados do
  contrato/proveniência/efeito (nunca mensagens de diagnóstico, valores
  recebidos ou mensagens do host). Sem especificar status HTTP.

A escolha de analisar o programa inteiro é temporária e restritiva
por projeto: uma função pura não pode ser admitida ao lado de uma
declaração efetiva que nunca será executada nesta chamada. Uma função
com assinatura escalar pode usar listas puras internamente e continua
sujeita aos orçamentos existentes. Tipos compostos na fronteira seguem
fora de E1a/E2a. Nenhuma função é considerada pública por ter handle.

A engine demonstra que topo puro não executa (até um topo que falharia);
o loader real ainda precisa rejeitar statements executáveis de topo.
Este recorte não é sandbox de código não confiável: limites lógicos não
garantem memória física, tempo de parede, deadlines, preempção,
capacidade de serviço ou isolamento de OS. O chamador controla entrada
antes de materialização; concorrência aqui significa independência do
estado em testes Rust, não scheduler nem autorização de serviço.
Os limites usados são os existentes, não novos defaults.

## Testes

18 novos testes (17 integração + 1 defesa interna):
- quatro tipos escalares, retorno Unit, topo não executado;
- ERP de estoque fictício: cálculo aninhado com locais frescos e helper
  não exposto; contratos sem coerção, aridade e tipo antes do runtime;
- handles de bundles distintos (mesmo programa), allowlist vazia,
  duplicatas, origem estrangeira/preview e resultado composto rejeitado;
- efeitos de console, arquivo e IA/tabela: unused, indireto, condicional,
  curto-circuito, topo; defesa adicional no evaluator sem preflight;
- orçamento cumulativo de input e cópias, frame/passo/chamada e listas;
- falhas aritméticas e recuperação; Send+Sync e chamadas em threads
  compartilhando o bundle real, inclusive uma falha concorrente.

CI integral Windows/Linux: fmt, check, Clippy, testes debug/release
padrão/experimental, audit, distribuição, baseline e smokes existentes.
Rust/Cargo indisponível no executor deste chat; resultado compilado
deve ser obtido pela CI do PR, não afirmado como teste local.
O relatório de resultados fica no PR/commit e checkpoint seguinte.

## Próxima ação

Com CI integral verde, E2a pode ser integrado. E2b / análise por raiz
de entrypoint e testes de efeitos/host antes de qualquer ampliação de
autoridade. Sem autorizar novos efeitos, HTTP, DB ou novas sintaxes;
eventuais decisões públicas e sintaxe requerem consentimento do autor.
