# B01 — Descritores de tipos e valores de fronteira

**Status: PoC E1a autorizada para avaliação em ambiente local simulado;
contrato experimental, não homologado como ABI/linguagem.** Data: 29/12/2026.
Base: e4712bbe. Nenhuma sintaxe ou dependência nova. Ver
[relatório E1a](../../backend/F6C_1_SCALAR_CONTRACT.md). E1b e quaisquer
sintaxes/semânticas públicas novas exigem autorização do responsável.

## Problema

Type e CheckedFunction já contêm tipos verificados, mas sua representação
interna não é um contrato externo. O solver Domain(u16) resolve assinatura
monomórfica finita; ampliar bits não viabiliza composição arbitrária.

## Proposta inicial

E1a: obter descriptor somente dos tipos existentes e assinatura verificada.
Começar com Int, Float finito, Text, Bool e retorno Unit; rejeitar listas,
Table e Document no subconjunto de invocação escalar inicial. Validação deve
usar tipo exato e limites de valor, sem coerção. Dados devem ser owned.
Não serializar FunctionId, Type ou IDs Rust como wire estável. Manter a
distinção entre assinatura inferida no checker e exigência de anotação
explícita para exportação futura; hoje metadados não bastam para essa prova.

Alternativas: usar Type diretamente (acoplamento à representação interna);
estender bitmask (não resolve compostos ilimitados); novo solver (risco
desnecessário no E1a). Reutilizar Type no mapeamento e preservar o solver.
E1b poderá propor TypeId local e descriptors canônicos, nominal records,
sums, Option/Result e coleção composta, cada um sujeito a aprovação de
sintaxe/semântica, comparação e testes de compatibilidade.

## Gate

Teste exaustivo de mapeamento Type, roundtrip de valores escalares, rejeição
de tipo/aridade, limites e valores fora da fronteira. Sem regressão do
corpus ou CLI, lockfile preservado. Sem metadata de transporte, HTTP ou DB.
Não estabilizar o descriptor antes de evidência E1/E2.
