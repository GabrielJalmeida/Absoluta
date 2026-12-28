# F4d — Fechamento funcional e decisão de desempenho

Data: 28/12/2026. Autor: Gabriel José de Almeida.
Estado: **gate funcional cumulativo aprovado no Windows**, commit F4d.4–6 e3a6021 publicado na main; CI cumulativa ainda não confirmada.

## Escopo

CSV e JSON tipados, conversão CSV/JSON, leitura XLSX restrita e
inspeção de documentos CSV/JSON/XLSX. A inspeção descobre a estrutura
sem inferir tipos executáveis. Execução de arquivos reais continua
experimental, autorizada e com journal. XLSX não é escrita ou planilha
de propósito geral; não há promoção de feature por este checkpoint.

Evidência anterior: F4d.3 commit c140d6d, CI #6 verde; F4d.4f.3,
994/1050 ativos padrão/experimental em Debug e Release Windows,
smoke real aprovado; audit exit 0, 75 dependências no lockfile.
F4d.6e validou matriz completa e comparação pareada no Windows.
F4d.6i trouxe ganho puro de 24,06% a 10 mil linhas sobre F4d.6g,
124 ativos PoC em Debug/Release e perfil manual aprovado.
O relatório original fica em F4d_6I_RESULTADOS_WINDOWS.json.
F4d.6h não é consolidada, devido ao ganho misto; rollback efetuado
na F4d.6i. Não houve nova dependência nessa etapa de desempenho.

## Decisão de prioridade do autor

O objetivo de excelência permanece, mas novos refinamentos são
adiados para após a meta do produto (ERP funcional e homologado).
Não alterar semântica, autorização, integridade, limites, journal,
no-clobber ou tratamento de dados não confiáveis para ganhar tempo.
A meta competitiva ainda não demonstrada não bloqueia a F5.
RF11 mantém seu gate funcional no subconjunto experimental.

Backlog de aperfeiçoamento:
- medir F4d.6i ponta a ponta com o mesmo corpus e Calamine;
- estudar leitura XML em passagem única com identidade dos bytes,
  limites de memória, prioridade de diagnósticos e testes diferenciais;
- investigar custo de admissão e ports/journal sem reduzir garantias;
- medir com corpora mais variados, tamanhos dentro do contrato e
  igualdade semântica; acompanhar memória e latência, não só média.

A comparação pura e a comparação de CLI são workloads distintos.
Não afirmar liderança sobre Calamine a partir da última medição pura.
Uma nova medição pareada é útil para registrar a versão final, mas
não exige vitória sobre concorrentes nem reinicia ciclo de refinamento.
Se houver evidência de regressão funcional, corrigi-la antes de avançar.

## Gate cumulativo aprovado

Reutilizar o validador já testado em F4d.6e, sem criar outra matriz.
Na raiz do projeto (PowerShell), depois de aplicar o pacote:

    $validation = Join-Path "$HOME\Downloads" ("absoluta-f4d-final-" + [guid]::NewGuid().ToString("N"));
    python -B tooling/benchmarks/validate_f4d6.py --logs $validation;

O validador executa fmt/check/Clippy padrão e experimental, PoC,
quatro configurações de teste, PoC Debug/Release, testes Python
dos harnesses de dados, build experimental e smoke de arquivos reais.
Logs completos ficam fora do repositório. Encaminhar summary.json
e, se houver falha, o log correspondente. Não somar os testes das
quatro configurações como quantidade de testes distintos.

Opcional, para fechar a evidência de desempenho ponta a ponta (sem
novo ciclo de otimização): com o ambiente Python de benchmarks da
F4d.5, usar data_compare.py --output <novo arquivo JSON>. O harness
exige as mesmas versões das referências e não modifica o projeto.

Resultado recebido diretamente do autor, com summary.json completo
(`complete: true` e 16 etapas com exit 0):

| Configuração | Aprovados | Falhas | Ignorados |
|---|---:|---:|---:|
| Workspace Debug | 994 | 0 | 1 |
| Workspace Release | 994 | 0 | 1 |
| Experimental Debug | 1050 | 0 | 1 |
| Experimental Release | 1050 | 0 | 1 |
| PoC XLSX Debug | 124 | 0 | 1 |
| PoC XLSX Release | 124 | 0 | 1 |

Fmt, check, Clippy (três recortes), Python, build e smoke: exit 0.
O teste de perfil manual já foi executado antes; não contar as
quatro configurações como testes distintos. Relato de validação
local, não auditoria independente ou CI multiplataforma.
RF11 aceito no subconjunto funcional experimental no Windows.

Próxima ação: revisar diffs e lockfiles, consolidar
código/documentos/evidências relevantes, push e CI Windows/Linux.
Conferir resultado antes de declarar aceite multiplataforma.
Repositório continua privado. Auditoria anterior não equivale a
prova de ausência de vulnerabilidades; atualizar quando houver
mudança de dependências e antes da publicação.

## Próximo marco

O autor aprovou a proposta de IA nativa explícita e a direção de
classificação em 28/12/2026. F5/S4: primeiro classify@1; ver
[F5.0 — revisão inicial](F5_0_REVISAO_IA.md). Avançar por entregas
funcionais (parser/tipos, contrato fake/replay, modelo real avaliado),
sem gastar outro ciclo em micro-otimizações de XLSX.

## Registro do versionamento

Commit e3a6021 (feat: finalize experimental document support and F4d validation)
publicado no origin/main; git status sem alterações antes de aplicar F5.1.
A execução do CI para este commit ainda não foi confirmada no log recebido.
