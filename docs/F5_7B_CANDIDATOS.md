# F5.7b — Candidato de aperfeiçoamento do interpretador e dos codecs

Baseline Linux do commit `2ef9f92`, CI #46 (runner AMD EPYC 7763, dois CPUs virtuais, Rust fixado): 1.000 elementos, mediana de execução verificada 414.416 ns; compilação e execução 664.264 ns; checker 111.940 ns, parser inclusive lexer 94.187 ns. O runtime é uma parcela relevante deste workload, não necessariamente de todos os programas. Codec OpenAI: 6.041 ns; Gemini: 14.667 ns; local: 9.768 ns para a mesma mensagem sintética. XLSX puro 10 mil linhas: 41.279.576 ns para leitura, filtro e save. Não são medidas na máquina do autor.

## Hipóteses de alteração (ainda não aceitas)

1. Reutilizar no máximo um buffer de frame vazio, com capacidade máxima de 128 slots por interpretador. As cobranças de passos, validações, profundidade, avaliação ordenada de argumentos, isolamento, restauração do caller e liberação de todos os valores permanecem. Frames grandes não são retidos. Testar chamadas aninhadas, repetidas e retorno de Text, junto à matriz existente.
2. Construir schema JSON somente nos protocolos que o enviam (Ollama/Gemini). OpenAI/custom continuam produzindo o mesmo envelope JSON mode com categorias na mensagem do sistema, mas não constroem um Value descartado. Não alterar modelo, prompt, campos, autorização, limites ou interpretação da resposta.

## Validação

Job Windows/Linux separado compila baseline e candidato na mesma máquina, roda os executáveis alternadamente (AB, BA, AB, BA), exige todas as 21 medições válidas e os oráculos dos programas e da classificação. Reporta mediana das reduções pareadas e faixa dos blocos; percentil 95 por amostra do respectivo executable, não uma promessa de latência de produção. A matriz funcional completa e audit continuam obrigatórias.

Não consolidar um ganho apenas por uma medição isolada. Não afirmar ganho de inferência por uma redução no codec. Candidatos podem ser descartados, separados ou revisados caso não justifiquem o custo.

## Primeira comparação pareada (CI #48, commit 4602368)

| Operação | Linux: redução mediana | Windows: redução mediana |
|---|---:|---:|
| Execução verificada, 100 elementos | 1,63% | 6,39% |
| Execução verificada, 1.000 elementos | -0,79% | 5,16% |
| Compilação + execução, 1.000 elementos | 0,01% | 3,06% |
| Codec OpenAI | 39,01% | 37,21% |
| Codec local | -14,28% | 0,00% |

Os dois jobs pareados concluíram com todos os oráculos. A matriz funcional desta revisão ficou bloqueada por uma linha em branco de formatação, e não é aceite. Outras operações tiveram variação ampla entre blocos, inclusive aquelas cujo código não mudou. O ganho da reutilização de frames não é suficientemente relevante em ambos os sistemas; **descartado**: o interpretador retorna ao código do baseline. A forma final do codec foi reduzida a uma closure preguiçosa, mantendo a mesma construção do schema para os protocolos que precisam dela. Reavaliar sozinha, em nova comparação pareada e matriz completa. Não afirmar melhora do runtime, do decoder XLSX ou da latência dos modelos.
