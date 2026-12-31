# F6d.1 — Contratos de domínio, wrappers locais e módulos vinculados

Checkpoint após PR #54 integrado à main `146d11b` (CI 52873184507,
E3 52873184511, distribuição 52873184547, preflight 52872496844).
O autor aprovou explicitamente a construção local de optional/result,
os nomes de inspeção e a superfície de módulos em 30/12/2026.

## O que a linguagem executa neste recorte

```abs
optional text telefone = none
optional text contato = "123"
if has(contato):
    show value(contato)

result int text resposta = ok(10)
result int text falha = fail("Sem estoque")
if is_ok(resposta):
    show value(resposta)
if not is_ok(falha):
    show error(falha)
```

O payload tem tipo escalar exato (int, float, text, bool). A declaração
é imutável neste recorte e é avaliada uma vez. Apenas o lado ativo
existe; flags e payloads são slots privados, sem valores fictícios.
`value` ausente ou no lado de erro, ou `error` no lado de sucesso,
produz diagnóstico controlado (ABS-RUN-005 neste preview).
Ausência/falha esperada não é exceção nem retorno implícito.
A análise atravessa efeitos dos inicializadores; os acessos não
ampliam prova de caminho literal nem capabilities existentes.

## Projeto local vinculado

`app.abs`:

```abs
use estoque

pub fn consultar(int id) -> int:
    estoque.consultar(id)
```

`estoque.abs`:

```abs
pub fn consultar(int id) -> int:
    calcular(id)

fn calcular(int id) -> int:
    id + 2
```

No Core, `ModuleProject::load` recebe fontes previamente fornecidas
pelo host confiável. `load_with` solicita somente arquivos alcançáveis
com nome de identificador + `.abs`, mediante callback confiável,
que deve limitar a leitura e provar contenção no diretório autorizado.
Não se entrega filesystem ambiente a código .abs. O CLI normal de
arquivo único não carrega projetos implicitamente. O adapter nativo
de diretório/CLI e sua revisão de segurança permanecem a fazer.

O resolvedor registra FunctionIds e ModelIds únicos no projeto, com
mapa lexical por módulo, e resolve chamadas qualificadas a funções
públicas de dependências diretas. Helpers privados permanecem locais.
Modelos locais de nomes iguais em módulos distintos não são o mesmo
esquema. Imports não executam código; somente declarações no topo dos
módulos, ausência de ciclos, nomes únicos sem colisão de caixa e
FileIds distintos. Limites: 64 módulos, 32 imports e 32 entradas
allowlisted por módulo, nomes de até 64 bytes e 4 MiB de fontes no
projeto. O host precisa ainda permitir expressamente cada entrada;
`pub fn` não concede efeitos. Reutiliza o avaliador de funções
escalares/listas e sua análise transitiva, invocação fresca e ledger.

## Contrato nominal interno (Rust-only)

`backend_domain` reúne valores de model, listas homogêneas de models,
optional e result em um contrato de parâmetros e retorno separado
da HTTP. Distingue identidade real do esquema de coincidência
estrutural ou índice local; listas vazias mantêm tipo. Cada argumento
e retorno é revalidado com orçamento agregado de listas e texto,
incluindo campos internos, e checkpoints de cancelamento. Os dois
tipos declarados de result são conferidos, mesmo quando um lado
está inativo. Não é um entrypoint; não é uma ABI/wire estável.

## Status e próximo passo

- **Model em parâmetros/retornos inteiros:** contrato interno nominal
  implementado; execução .abs de valores nominais de primeira classe
  não concluída (o PR #54 ainda especializa instâncias em slots locais).
- **list Produto:** contrato interno e validação de homogeneidade
  implementados; anotação/literal, indexação, iteração e passagem de
  listas de models no runtime .abs não concluídos.
- **optional/result:** sintaxe local escalar executável; composição
  com models/listas e valores inteiros em assinaturas/retornos pendentes.
- **use/pub fn:** interface de projeto do Core e chamada qualificada
  executável; adapter local de disco/CLI, manifesto e publicação pendentes.

Nenhum protocolo HTTP composto, banco, grants, IO automático ou exposição
de rede foi habilitado. F6d.1, G1/G2 composto e G5a permanecem abertos.
Próximo: migrar as instâncias de model a valores nominais de primeira
classe e integrar o solver, coleções e wrappers à mesma álgebra de tipos.

## Validação

Preflight inicial 52875583110 validou os contratos internos e módulo
isolado. 52876263850 aprovou os testes dirigidos do vínculo entre módulos,
mas detectou teste histórico que rejeitava `pub fn` antes da homologação;
o teste passou a verificar que `pub fn` aninhada permanece proibida.
52876785202 detectou referência incorreta ao span de inferência; corrigida.
Preflight final 52876978116: 24 testes novos dirigidos verdes nos dois SOs;
Linux fmt, Clippy, workspace, Core experimental e release verdes (2292
execuções aprovadas, 2 ignoradas). Windows em conclusão na preparação.
Merge condicionado a ambos os SOs e checks oficiais verdes.

O autor posteriormente confirmou `fail` em vez de `err`; o parser rejeita
`err(...)` como construtor de result. Os checks do PR foram reiniciados.
