# F4c.5 — Comparação reprodutível do primeiro workflow de dados

27/12/2026 | Protocolo executado; benchmark completo Windows aprovado.
Entrada: F4c.4 validada localmente (851/888 ativos padrão/experimental
por modo), commit 0fc984c e CI #4 Success em 6m21s, conforme log e captura do autor.
Ver [execução e limitações da F4c.5a](F4c_5_HARNESS.md). Este documento define critérios; ver [parecer final](F4c_5_PARECER.md), [resultados v2](F4c_5_RESULTADOS_WINDOWS.json) e [primeiro relatório parcial histórico](F4c_5A_RESULTADO_PARCIAL.md).

## Pergunta de engenharia

Para ler um CSV tipado, filtrar linhas e gravar um novo CSV, a Absoluta
preserva dados, reduz código incidental e oferece diagnósticos úteis?
Quanto custam a análise, o runtime e as barreiras reais de I/O?
Comparar sem confundir rapidez, correção, segurança e conveniência.

## Corpus e equivalência

Reutilizar a geração determinística de tooling/benchmarks/data_reference.py
(id Text, nome Text, ativo Bool, centavos Int; Unicode, zeros à esquerda,
texto vazio e literal NA, aspas, vírgula e quebras de linha citadas).
Usar os mesmos bytes de entrada para todas as implementações e filtrar
ativo == true, mantendo ordem e tipos. Versões de 100, 1.000 e 10.000
registros se couberem nos limites efetivos; medir bytes e células antes.
Registrar seed, versão do gerador e SHA-256 da entrada.

O recorte atual limita entrada e saída CSV a 1 MiB, 10.000 linhas,
128 colunas, 131.072 células e campos de 64 KiB. Manter também os
demais limites cumulativos existentes. Se uma amostra não couber,
registrar a recusa e o diagnóstico em vez de mudar a quota ou tratá-la
como duração de processamento. Testar os limites e 10.001 linhas
separadamente do benchmark.

Validar o cabeçalho, quantidade, tipos, IDs, ordem e conteúdo da saída.
Calcular hash SHA-256 de representação canônica comum de registros
tipados fora da medição, e conferir contra referência independente.
Diferenças de quoting/newline do CSV podem ser semanticamente equivalentes
se a leitura estrita confirmar os mesmos valores. Para a Absoluta, também
verificar bytes previstos, ausência de sobrescrita e journal selado.

## Referências

- Python stdlib csv: baseline tipado/estrito com conversões explícitas.
- pandas: schema explícito e ausência de inferência automática de NA.
- Polars, DuckDB e PyArrow: referências adicionais quando disponíveis,
  com configuração explícita e versão registrada; se ausentes, indicar
  não medido, sem substituição silenciosa.
- Absoluta: build release experimental do commit validado, usando
  read/columns, filter/where e save/to; sem show no percurso cronometrado.

A referência histórica em F4c_REFERENCIAS_RESULTADOS.json é contexto,
não resultado comparável: outro ambiente, versões e escalas. Executar
comparações na mesma máquina e em condições documentadas. Dependências
de benchmark isoladas do workspace de produção; não introduzir engine
nova no Core para obter uma pontuação melhor.

## Metodologia

1. Registrar commit, OS, arquitetura, CPU/RAM, versão do Rust/Cargo,
   Python e bibliotecas, perfil release, comandos, sistema de arquivos
   temporário, limites aplicáveis e tamanho dos dados.
2. Medir end-to-end por processo: lançamento, análise/configuração,
   leitura, filtro, escrita e finalização. Cada repetição usa novo
   diretório temporário controlado, mesmo corpus e destino inexistente.
   Na Absoluta, executar files init antes da medição, sem auto-replay;
   verificar journal e artefato depois. Para ferramentas que não
   implementam grants/journal equivalentes, registrar explicitamente
   a diferença de garantias e de trabalho incluído. Configuração/setup
   pode ser medido separadamente.
3. Se possível medir também decode/filter/encode em processo já aberto,
   sem I/O, a partir dos mesmos bytes. Não comparar esse tempo
   diretamente a um processo CLI completo.
4. Fazer duas repetições de aquecimento e pelo menos sete medidas
   válidas por caso, com ordem intercalada determinística. Não eliminar
   outliers sem registrar motivo. Reportar mediana, mínimo, máximo,
   número de amostras e tempos individuais; p95 se a amostra justificar.
   Não assumir cache frio. Registrar falhas e exclusões.
5. Memória: medir pico RSS somente com instrumentação confiável e
   comparável na plataforma; caso contrário, null/não medido. Os
   orçamentos lógicos do runtime não equivalem a memória física.
6. Só aceitar a amostra de desempenho quando as verificações de
   conteúdo, código de saída e artefatos forem aprovadas. A F4c.5a
   usa soma do RSS da árvore de processos em execução separada (schema
   v2), nunca como pico exato nem parte da duração cronometrada. Páginas
   compartilhadas podem ser contadas mais de uma vez; picos curtos podem
   escapar. A medição v1 da raiz não é comparável à v2.

## Correção, segurança operacional e experiência

Fora da cronometragem, executar casos de esquema/cabeçalho errados, UTF-8
inválido, CSV malformado, texto vazio, IDs com zeros, fórmula insegura,
destino existente e volume acima do limite. Para cada ferramenta,
registrar sucesso, erro, dados alterados/truncados, estado do destino
e comportamento explícito de permissões/diagnósticos. Não imputar
garantias inexistentes a uma biblioteca nem executar fórmulas.

Comparar quantidade de linhas de código de um exemplo legível
(declaração de schema, filtro e escrita incluídos), etapa de setup,
clareza do diagnóstico e tratamento de erros. Registrar exemplos e
observações, não reduzir ergonomia a uma contagem de caracteres.

## Entregáveis e saída

- Harness reprodutível em tooling/benchmarks, fixtures sintéticas,
  resultados brutos JSON, resumo de correção e tabela de medições.
- Separar observações, limitações, gargalos e propostas de melhoria.
  Não declarar superioridade geral com base em um workflow pequeno.
- Definir mudanças de arquitetura/semântica/dependências por evidência
  e ADR/RFC aprovado pelo autor; sem redução de proteção para competir.
- Repetir testes e CI após mudanças de código. Confirmar os critérios
  S3 do plano mestre antes de passar a F4d. F4c.5 não promove o adapter,
  não autoriza formatos novos nem publica o repositório.

O mesmo método orientará futuras revisões de IA, visualização,
consumo e construção de APIs, conforme a diretriz estratégica
do autor. Comparações concretas dessas áreas serão feitas nos
respectivos gates.
