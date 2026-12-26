# F4a — RF06: catálogo central de assinaturas e efeitos

Data da revisão: 25/12/2026.
Base de referência: checkpoint local/remoto 90336cc, com 444 testes debug
e release aprovados nos logs do autor. A base de trabalho desta revisão foi
reconstruída dos pacotes anteriores; não foi comparada diretamente ao GitHub privado.

Estado: implementação tecnicamente validada no Windows do autor, com 454 testes
aprovados em debug e release offline; commit/push de encerramento pendentes.

## Contratos

| Operação | Argumentos | Resultado | Efeitos diretos |
|---|---|---|---|
| show | 1 valor imprimível (Int, Float, Text, Bool ou lista homogênea) | Unit | ConsoleWrite |
| len | 1 lista homogênea de escalares | Int | Nenhum |
| ask | Instrução existente de binding; prompt opcional Text | Atualiza/cria slot escalar | ConsoleRead; ConsoleWrite quando há prompt |

Não há sintaxe nova. As listas vazias continuam precisando de contexto de
tipo concreto; len não passa a aceitar Text. A sintaxe de ask e seus limites
permanecem intactos. Um efeito vazio significa ausência de efeito de host
direto, não ausência de consumo de memória/CPU ou possibilidade de erro.

## Implementação

- intent.rs: BuiltinSpec reúne nome, parâmetros, retorno e efeitos.
  ArgumentTypes descreve o domínio aceito de cada parâmetro. BUILTINS e
  Builtin::lookup fazem a resolução por catálogo, sem regras por verbo.
- types.rs: Type::ALL enumera os nove tipos concretos atuais de S2.
- infer.rs: converte os domínios declarados no catálogo em restrições;
  usa a aridade e o tipo de retorno do mesmo descritor.
- checker.rs: valida a aridade e cada argumento contra o descritor,
  preservando as categorias de diagnóstico existentes. A descrição de erro
  de show é consolidada em uma única mensagem.
- interpreter.rs: valida defensivamente a assinatura tipada contra o
  descritor antes do dispatch; o dispatch continua responsável pela
  implementação e pelos limites existentes. O nome não é interpretado
  dinamicamente e não há carregamento de código externo.
- ask_effects: metadados de efeito direto para ask com/sem prompt. Não
  incluem efeitos das expressões usadas como prompts. Ask não é builtin
  invocável via catálogo.

## Simulação de extensibilidade

A entrada rf06_probe(Int, Bool) -> Int é definida somente em cfg(test) no
Core e possui implementação local simulada. Ela retorna o inteiro quando
o booleano é verdadeiro; caso contrário, retorna zero. Não tem efeitos
de console diretos. O lexer, o parser, o lowering e o resolver não ganham
regras específicas. Os testes exercitam resolução, inferência sem
call sites, checker, aridade distinta das entradas existentes, execução,
rejeição antes da saída e ausência da entrada na compilação de produção.

A simulação não é uma decisão de superfície, nem uma função nova da
linguagem distribuída. Não executar rf06_probe pelo CLI instalado.

## Gate

A revisão adiciona 10 funções de teste à base reconstruída de 444.
Total confirmado: 454 testes em debug e 454 em release offline, zero falhas
(373 Core + 81 CLI).

Comandos executados pelo autor e aprovados pelos logs:

    cargo fmt --all
    cargo fmt --all -- --check
    cargo check --workspace --locked
    cargo test --workspace --locked
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test --workspace --release --locked --offline
    cargo build --workspace --release --locked --offline

git diff --check não apontou erros; apenas avisos LF/CRLF. Conferir o diff
staged para incluir arquivos novos. Evidências reconciliadas em STATE.md e
no plano mestre. Esta validação é a do autor, não uma execução independente.
Debug offline, Linux/CI, fuzz e auditoria continuam sem evidência nesta revisão.

## Limites de escopo

RF06 centraliza contratos e efeitos diretos, não autorização. Ainda não
há análise transitiva de efeitos das funções do usuário, análise de
requisitos de programa, permissões, política de capacidades, dry-run ou
adapters de arquivo/rede. Essas responsabilidades pertencem a F4b/F4c.
Não há mudanças nas sintaxes aceitas pelo autor nem novas dependências.
