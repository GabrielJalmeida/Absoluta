# B02 — Bundle verificado e invocação

**Status: E2a integrada (PR #25); E2b PoC por raiz em validação;
não homologado como API pública.** Data: 29/12/2026.
Ver [relatório E2a](../../backend/F6C_2_PURE_INVOCATION.md) e
[relatório E2b](../../backend/F6C_2B_ROOT_EFFECTS.md).
A restrição temporária de artefato inteiro é substituída na engine por
preflight por raiz allowlistada. O host continua deny-all e a restrição
de tabela/documento/IA permanece global; sem novas decisões de sintaxe
ou concessão de efeitos.
Base: a16acfc7. Sem nova sintaxe, efeito, rede ou dependência.

## Problema

O executor atual retorna Unit para um programa de topo e preflight de
efeitos percorre o topo. Uma função sem chamada de topo pode pedir efeito
invisível à análise existente; expô-la via HTTP seria um erro de autoridade.

## Proposta inicial

- Receber somente CheckedProgram, não CheckedAnalysis, fonte, AST ou nome
  arbitrário de cliente. Bundle/allowlist é estático e confiável.
- Handle opaco vinculado ao bundle e assinatura. Validar antes de iniciar
  execução; aridade/tipo exatos e orçamento de entrada.
- E2a: nenhuma operação de efeito; bloquear toda função com efeito
  potencial, inclusive transitivo; se a análise por raiz ainda não estiver
  disponível, usar restrição conservadora de todo o artefato (ou não expor
  invoke). Não reaproveitar preflight exclusivamente do topo.
- Instanciar frame, budgets e estado por chamada. Separar avaliação de
  argumentos no caller do frame com valores owned, preservando cobrança,
  ordem de avaliação, restore e retorno do caminho CLI. Não executar topo.
- E2b: análise conservadora de cada raiz allowlistada, incluindo chamadas
  indiretas, argumentos e ramos potenciais. O host privado inerte e deny-all
  de E2a permanece ativo; nenhuma porta real ou grant. Topo não executado,
  declarações independentes não admissionam efeitos à raiz. Uma raiz
  efetiva rejeita toda a construção da allowlist.
- Loader (posterior) rejeita statements executáveis de topo. Teste de
  engine demonstra que topo não roda; não confundir com admissão de serviço.

Alternativas: spawn CLI por request (reprocessamento e interface textual);
compile per request (mistura confiança/tempo/source); gerar source/AST
artificial (risco de contrato/bypass); reescrever evaluator (sem
evidência). Preferir refatoração pequena compartilhando evaluator atual.

## Gate

Assertion Send+Sync no artefato real; fixture sem topo, valor de retorno
tipado, rejeição de handle/tipo/aridade, declaração unused com efeito,
efeito indireto/ramo conservador, nenhuma saída/acesso host, nova execução
após falha e isolamento em threads. Limites e falhas preservados; sem
garantia de sandbox ou throughput. E3/E4 decidirão modelo de concorrência
e controle real antes de rede. Não estabilizar a API por estes PoCs.
