# F5.7a — Baseline de desempenho

Candidato de medição: ainda não representa um ganho de desempenho. Não altera sintaxe, runtime, limites, contratos ou permissões. Nenhum modelo real é acionado. A execução desta etapa pressupõe o aceite da F5.6.

## Reproduzir

```powershell
cargo run -p absoluta-core --example performance_profile --release --locked --offline --quiet
cargo run -p absoluta-core --example data_profile --release --locked --offline --quiet
```

A primeira prova usa dados sintéticos e funções, listas, loops, aritmética e saída já suportados. Mede lexer isolado, parser incluindo lexer (não somar ambos), lowering, resolução, checker, efeitos, execução de programa previamente verificado e compilação + execução. O host console usa memória, sem custo de processo ou terminal. A classificação usa respostas fixture e mede validação e materialização de tabela, **não** latência de inferência. Os codecs medem preparo do envelope sem I/O. Três aquecimentos, 31 amostras, mediana, P95, mínimo e máximo em nanossegundos, com verificação dos resultados e ordem onde aplicável. A segunda prova existente mede XLSX/filtragem/CSV com 7 amostras e oráculo próprio.

Não somar medianas de etapas; não comparar diretamente com benchmarks externos de processo completo; não extrapolar desempenho de IA a partir de fixture. Runner hospedado é informativo, não uma máquina de benchmark controlada.

## Próximo passo

Examinar resultados de Windows/Linux; identificar gargalos relevantes e preparar comparação pareada com baseline congelado. Não aceitar remoção de validações, mudança de semântica, redução de autoridade ou de garantias do journal como otimização. Qualquer resultado anterior de avaliação de modelos pertence ao protocolo específico testado, não a todos os modelos/configurações permitidos.
