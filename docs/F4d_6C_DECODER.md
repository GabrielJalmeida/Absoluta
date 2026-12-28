# F4d.6c — Redução de trabalho por célula

## Entrada confirmada

F4d.6b aprovada nos testes isolados em Windows (110 ativos em debug e
release, zero falhas, Clippy aprovado, profiling manual 1/1).
As medianas tipadas em ms para 100, 1000, 10000 linhas foram 0,9996,
5,6736, 53,2560. O detalhamento e os resultados da inspeção constam em
[F4d.6b](F4d_6B_ALOCACOES_XML.md). No caso de 10 mil linhas,
worksheets ocupam 28,4907 ms (~53,5%); guard XML 19,9746 ms (~37,5%).
A operação pura Core (read/filter/save) caiu para 57,0907 ms.
Ainda não foi reexecutado o benchmark ponta a ponta.

## Candidata

- Reaproveitar um único String temporário por worksheet, transferido
  para PendingCell ao iniciar um valor e devolvido limpo ao fechar a
  célula validada. Preservar a distinção entre ausência de valor e valor
  explicitamente vazio, concatenação de texto/referências, limites e
  erro com coordenadas. A capacidade retida é limitada ao buffer de um
  campo de até 64 KiB (mais arredondamento do alocador), independente
  do número de células. Não reservar a partir de dimensões declaradas.
- Interpretar decimal usando fatias emprestadas de parte inteira e
  fracionária, sem concatenar os dígitos. A gramática, o limite de 128
  bytes, a faixa de expoente, os 15 dígitos significativos para Int,
  a conversão decimal exata, a representabilidade das formas inteiras
  como Float, finitude, subnormais e negação de underflow silencioso
  permanecem. Retirar zeros à esquerda de ambas as partes apenas quando
  a parte inteira não possui dígitos significativos; usar o mesmo
  deslocamento e rejeição de truncamento não nulo.
- O ValueRef numérico carrega tanto a entrada lexical quanto o Float
  já validado. Materialização Float não repete o parse; materialização
  Int ainda executa conversão decimal exata, não conversão de f64.
  Inspect conserva o texto bruto. Todas as células, inclusive fora da
  planilha selecionada, continuam sendo validadas.
- Verificar comprimento do caminho antes de comparar nomes completos,
  preservando equivalência exata para qualquer caminho.
- Nenhum novo tipo público, dependência, alteração de lockfile,
  ampliação de formato ou alteração de permissões. Duas passagens
  XML, validações físicas e limites mantidos.

## Testes e critérios

Três testes adicionais: comparação com o decoder decimal anterior
(test-only) em casos de borda e corpus combinatório, incluindo igualdade
bit a bit de floats; reaproveitamento de buffer com texto dividido por
entidade, vazio explícito, zero negativo, menor subnormal e inspeção;
rejeição de célula ausente, underflow e booleano vazio tanto em leitura
tipada quanto em planilha não selecionada. A suíte precedente permanece.
Esperado: 113 ativos + 1 profiling manual. O número observado prevalece.

Repetir fmt, Clippy e suíte isolada debug/release; repetir perfil PoC
e Core nas mesmas condições. Em seguida validar integração com Core e
CLI, matriz completa e smoke antes do benchmark final. Não presumir ganho
com base na mudança: comparar todas as medianas, extremos e contagens.
Se houver regressão relevante ou falha, revisar ou reverter a candidata.
F4d.6d avalia estruturas/filtragem com evidência; não otimizar por
suposição quando o custo medido for irrelevante. F4d.6e mede desempenho
ponta a ponta e encerra os gates quando comprovados.

Preparação sem compilador Rust disponível; revisão estática e
verificação do arquivo realizadas, validação de compilação e desempenho
pendente no Windows. Não encerrar RF11 nem iniciar F5 neste patch.

## Resultado Windows

Clippy e fmt aprovados, 113 ativos em debug e release, zero falhas,
1 ignorado na suíte (profiling manual 1/1 aprovado). Sete amostras
por operação/tamanho. Medianas em ms:

| Linhas | Decode tipado | Guard XML | Worksheets | Inspect | Core total |
|---:|---:|---:|---:|---:|---:|
| 100 | 0,9916 | 0,3378 | 0,2910 | 0,9940 | 1,0021 |
| 1000 | 5,6809 | 2,1726 | 2,7114 | 5,4942 | 5,8801 |
| 10000 | 53,0466 | 20,6068 | 27,4424 | 51,1617 | 55,5886 |

A 10 mil linhas: redução acumulada 30,33% do decoder tipado frente
a F4d.6a (76,1366 ms). Frente a F4d.6b o total do decoder diminuiu
somente 0,39%, e inspect aumentou 1,97%; ranges se sobrepõem no
decoder e a inspeção precisa ser repetida no benchmark final.
Worksheets caiu 3,68% (28,4907 → 27,4424 ms). Core read 53,7013,
filter 0,5427 e save 1,2828 ms. Core total 2,63% menor que F4d.6b
e 28,32% menor que F4d.6a (medianas, não somar fases).
Aprovação funcional local, decisão de manter a candidata para a rodada
seguinte pelo contrato preservado e redução de alocações. Nenhuma
alegação de vantagem end-to-end. Continuar com [F4d.6d](F4d_6D_GUARD.md).
