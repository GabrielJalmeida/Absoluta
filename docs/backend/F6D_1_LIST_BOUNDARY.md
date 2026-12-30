# F6d.1a — Fronteira de listas homogêneas existentes (E1b.1 / E2)

Escopo autorizado em 30/12/2026: avançar contratos e execução internos;
apresentar [proposta de domínio](F6D_1_DOMAIN_DESIGN_PROPOSAL.md) antes de
qualquer nova sintaxe/semântica. Este PR não encerra F6d.1 inteira.
G1/G2 composto e G5a continuam abertos.

## Entrega técnica

- `backend_compound::CompoundContract`: descriptor detached versão interna
  1, extraído da função checked pertencente ao programa, com Scalar/List
  de Int/Float/Text/Bool, retorno Value/Unit; rejeita Table/Document e Unit
  como parâmetro. Não prova exportação, ausência de efeito ou ABI pública.
  Descriptor separado preserva ScalarContract e a fronteira HTTP escalar.
- `CompoundBundle`: allowlist de referências checked, recusa duplicata,
  referência estrangeira e efeito transitivo; handle vinculado ao bundle.
  Valida aridade, tipos, itens homogêneos inclusive lista vazia tipada,
  bytes UTF-8 por valor e total, itens por lista e cumulativos, antes
  de converter valores e executar. Erros redigidos sem valores/diagnósticos.
- Entrada privada do interpretador para lista; host sem capabilities, sem
  topo, slots próprios, ledger novo. As entradas materializadas consomem
  budget de itens, passos e textos; cópias e operações continuam
  consumindo as quotas existentes. Caminhos escalar e saída simulada
  continuam sem admitir lista como argumento. Controle cooperativo
  compartilhado por decode/invoke/encode via deadline monotônico.
- `backend_codec::compound`: codec de teste JSON posicional com um nível
  de listas, scanner e regras numéricas escalares reutilizados,
  sem DOM geral, sem coerção, sem objetos e sem arrays aninhados.
  Limites existentes de fixture: corpo 64 KiB, resposta 256 KiB,
  64 parâmetros, lowerable; quotas RuntimeLimits de itens/textos
  também aplicadas antes de reter cada item. Escritor limitado e resposta
  integral ou erro. O caller confiável ainda precisa limitar aquisição
  e materialização anterior à fronteira. Não é limite físico de heap.
- Exemplo real da gramática atual: total de quantidades de estoque
  fictício (4+9+2=15), sem estado compartilhado e sem I/O. Nenhuma rota
  de domínio, CRUD persistente ou compartilhado, record, Option ou Result.
  Não há alteração do lexer/parser/checker/Type::ALL ou dependências.

## Testes e gate

Novo `backend_compound` cobre roundtrip das quatro famílias de listas,
lista vazia, regra de estoque fictício sem topo, validação de todos os
argumentos antes do evaluator, limites cumulativos e cópias cobradas,
UTF-8 compartilhado, JSON estrito (overflow/coerção/nesting/trailing),
limites do codec, retorno inconsistente, cancel/deadline e handle
estrangeiro, allowlist com efeito transitivo/duplicata/não admitido.
Preflight Linux/Windows, quatro configurações (debug/release padrão e
experimental), Clippy e regressão scalar, seguido de CI integral
e distribuição. Não aceitar se qualquer gate falhar.

## Decisão futura

Proposta, não homologação: records nominais, anotações List<T>,
Option/Result, módulos/imports e visibilidade, representação JSON e
CRUD em memória com autoridade explícita de estado.
A próxima ação depende da decisão granular do autor.
