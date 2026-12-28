# F4d.6b — Redução de alocações no guard e walker XLSX

Decisão: preservar todas as validações, inclusive as duas passagens XML.
A primeira candidata de otimização é a representação dos eventos, não
a retirada de verificações. A meta quantitativa continua F4d.6e.

## Baseline confirmado (Windows)

F4d.6a: fmt, Clippy isolado -D warnings, release PoC: 106 ativos
aprovados, 0 falhas, 1 teste manual ignorado na suíte normal e
aprovado quando executado explicitamente. Exemplo Core release
também passou. Sete amostras por tamanho/operação, oráculos íntegros.

| Linhas | Decode tipado total (ms) | Guard XML (ms) | Worksheets (ms) | Inspect (ms) | Core read/filter/save (ms) |
|---:|---:|---:|---:|---:|---:|
| 100 | 1,1857 | 0,4966 | 0,4137 | 1,2305 | 1,2023 |
| 1000 | 7,9631 | 3,4533 | 3,7756 | 7,5909 | 8,1193 |
| 10000 | 76,1366 | 32,6549 | 38,4310 | 73,3162 | 77,5489 |

10.000: guard XML + worksheets correspondem a cerca de 93,4% do
tempo do decoder, usando medianas individuais. A reserva do envelope
foi 0,0048 ms; descompressão e integridade física 1,2857 ms.
No Core read 75,6499 ms, filter 0,6031 ms, save 1,2551 ms.
Não atribuir a diferença em relação a Calamine a um único custo.
A referência ponta a ponta F4d.5 consta em [parecer](F4d_5_PARECER.md).

## Hipótese e implementação candidata

Ambas as passagens parseiam cada elemento XML e anteriormente criavam
BTreeMap<String, String>, alocando nó, chave e valor; também
alocavam String dos nomes de elementos em suas pilhas.
O número de alocações não foi medido; é hipótese concreta baseada
na estrutura do código. Não alegar ganho antes de medir.

1. Atributos pequenos: até quatro pares no armazenamento inline;
   nomes e valores XML sem entidades podem emprestar slices do
   evento, com Cow para conservar a versão decodificada quando
   necessário. Fallback para BTreeMap com chaves emprestadas para
   elementos maiores, evitando busca linear em todos os 64 atributos.
   Todos os atributos ainda passam pelo iterador de quick-xml,
   validação de tamanho, escape, caracteres XML e duplicidade.
   Limites 64 atributos, chave 256 bytes e valor 64 KiB permanecem.
   Não normalizar valores de forma diferente; mesmas regras e
   rejeição de referências inválidas. Ordem das chaves na estrutura
   interna não é semântica XML para os validadores atuais.
2. Pilha do guard: armazenar somente a informação efetivamente usada
   (se o pai local se chama sheets). Preservar profundidade, root
   único, relações, end-name check do reader, rejeições e contagem
   de eventos; sem alocar nome para cada start.
3. Walker: reaproveitar buffers de String por profundidade, expondo
   ao visitante somente o prefixo ativo. Preservar exatamente os
   caminhos, ordem Enter/Text/Exit, elementos vazios, root namespace,
   normalização XML, contagem de eventos e profundidade.
   Buffer de nomes permanece bounded pelo guard já executado.
4. Ajustes internos ao consumo dos atributos em decoder e recursos.
   Nenhuma alteração nos tipos públicos, lockfiles, regras de
   autorização, materialização, limites ou dados físicos.

API empregada: quick-xml 0.43, QName::into_inner e Attribute com
Cow de str (https://docs.rs/quick-xml/0.43.0/quick_xml/name/struct.QName.html).
Sem unsafe, dependência adicional ou fallback permissivo.

## Gate

Quatro testes adicionais: equivalência com implementação anterior de
atributos de 0 a 65 entradas (incluindo spill), equivalência em
Unicode, entidades, duplicatas, limites de chave/valor e caracteres
inválidos; confirmação de valores emprestados no caminho comum e
verificação das sequências de eventos/caminhos no walker.
O oráculo anterior BTreeMap permanece apenas em testes.
A suíte anterior permanece íntegra; esperado 110 ativos na suíte
isolada, além de um profiling manual ignorado (número observado prevalece).

Reexecutar Clippy isolado, testes debug/release da PoC, os testes de
bridge, inspeção e integração experimental, e F4d.6a profiling.
Não aceitar o patch com falhas; comparar mediana, mínimos/máximos e
contagens. Após nova medição decidir se a redução é útil ou se deve
ser descartada. F4d.6c poderá otimizar scanner/materialização ou
representação de eventos com evidência e sem retirar contrato.
Consolidar a matriz completa e CI antes da etapa seguinte.
Ambiente de preparação sem Rust; código revisado estaticamente,
não compilado aqui. A otimização não constitui ganho comprovado.

## Próximo

F4d.6c, depois de obter o perfil atualizado. Não encerrar RF11
nem iniciar F5 antes do gate.

## Resultado aprovado no Windows — F4d.6b

Clippy isolado com -D warnings aprovado. Debug e release: 110 ativos
aprovados, zero falhas, um profiling ignorado na suíte automática e
aprovado explicitamente (1/1). Exemplo Core executado em release.
Sete amostras por tamanho/operação. Medianas em ms:

| Linhas | Decode tipado anterior | F4d.6b | Guard XML | Worksheets | Inspect | Core total |
|---:|---:|---:|---:|---:|---:|---:|
| 100 | 1,1857 | 0,9996 | 0,3344 | 0,3037 | 0,9945 | 0,9872 |
| 1000 | 7,9631 | 5,6736 | 2,1002 | 2,8024 | 5,3733 | 6,3796 |
| 10000 | 76,1366 | 53,2560 | 19,9746 | 28,4907 | 50,1716 | 57,0907 |

A 10 mil linhas, redução de 30,05% no decode tipado (1,43x);
guard XML de 32,6549 para 19,9746 ms e worksheets de 38,4310 para
28,4907 ms. Core total caiu de 77,5489 para 57,0907 ms.
Contagens por fase preservadas; schema, envelope, ZIP, físico,
guard, graph, recursos e worksheets seguem no perfil original.
O teste manual confirmou os oráculos. Ganho interno medido, não
equivalente a uma comparação end-to-end. F4d.6c segue como candidata
em [otimização do decoder](F4d_6C_DECODER.md).
