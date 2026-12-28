# F4d.6f — Perfil do caminho real da CLI

## Objetivo

F4d.6e evidenciou ganho de 19,23% na conversão real de 10 mil
linhas, porém não atingiu a meta indicativa contra Calamine.
Não aprovar RF11, remover guard XML, enfraquecer identidade de arquivos,
reduzir limites, saltar a validação de abas não selecionadas ou
eliminar registros/sincronizações do journal por suposição.

O caminho real mede algo além do decoder. A próxima otimização
depende de saber quanto custa cada etapa. Instrumentar antes de refatorar.

## Instrumentação isolada

`tooling/benchmarks/profile_data_cli.py` usa cópia temporária dos mesmos
inputs de build e fixture do comparativo F4d.6e. Insere timers
monotônicos apenas na cópia de `file_adapter/write.rs`; não modifica
os arquivos Rust do checkout, não usa build normal, não altera o
modelo de segurança e não substitui qualquer chamada sync_all.
A inserção recusa âncora ausente/ambígua. Flags release, experimental,
locked/offline, target independente. Log de fases é emitido em stderr
somente ao final da execução instrumentada. Os timers não escrevem
payload, caminho de entrada, conteúdo de documento ou detalhes do journal.

Mede, por execução:

- tempo externo (inclui processo e instrumentação);
- open + diagnostic snapshot;
- run total, check, preflight, admissão (inclui reservas),
  evaluate, read, write e seal;
- sync_all de reserva, journal e dados staged (chamadas e duração);
- evaluate sem os dois ports (inclui codec/interpretador/console);
- run residual após suas fases de primeiro nível.

As medições são aninhadas: jamais somar sync com read/write/run
como se fossem custos independentes. O tempo de evaluate sem ports
não é exatamente o tempo do decoder (o perfil puro F4d.6a–d é outro
experimento). Tempo externo também inclui o custo de emitir traces,
logo esse binário não serve de referência competitiva.

Três tamanhos, duas operações (inspect e conversão XLSX), sete
amostras válidas por bloco e um aquecimento válido; 42 execuções
medidas. Projeto, entrada e journal novos a cada execução, sem tocar
nos arquivos do usuário. Mesmos oráculos de F4d.5/F4d.6e: preview
exato, bytes da saída e da entrada, ordem/tipos, status sealed-completed,
ausência de escrita em inspect. Instrumentação confirma o número
esperado de syncs do journal (3/6 para inspect/conversão), uma reserva
e, na conversão, uma sincronização de staging. Desvio ou erro
interrompe e deixa relatório incompleto. O JSON registra hashes,
amostras, totais e medianas; não se mede RSS neste diagnóstico.

## Execução (PowerShell)

    python -B -m unittest discover -s tooling/benchmarks -p test_data_cli_profile.py -v;
    $profile = Join-Path "$HOME\Downloads" ("absoluta-f4d6f-" + [guid]::NewGuid().ToString("N") + ".json");
    python -B tooling/benchmarks/profile_data_cli.py --output $profile;

Enviar saída resumida e JSON. Não precisa Python venv de referências
para rodar este diagnóstico. Nenhuma instalação, nenhuma rede,
nenhuma mudança em Cargo.lock.

## Validação e decisão posterior

Cinco testes Python de preparação passaram usando a versão conhecida
do adapter: âncoras, ausência de alteração da origem, proteção contra
inserção repetida, rejeição de traces incorretos e contabilização
das fases/medianas. Toolchain Rust indisponível no ambiente de
preparação; build instrumentado e medições reais pendentes no Windows.

Depois do perfil:
1. Priorizar o maior custo **otimizável** medido. Investigar parser
   XML e validação fundida somente se conseguirmos provar equivalência
   de todos os contratos, com testes diferenciais e casos adversariais.
2. Se I/O, metadados ou journal dominarem, reduzir trabalho redundante
   sem trocar verificações por cache inseguro, sem reduzir durabilidade
   ou alterar no-clobber/reconciliação. Qualquer novo modelo exigirá ADR,
   modelagem de falhas e gate próprio. Nenhuma otimização destrutiva.
3. Repetir F4d.6e com binários release **sem instrumentação**, reavaliar
   regressões CSV/JSON e a vantagem de memória. Meta dos 5% permanece.
4. Fechar RF11 apenas após evidência e decisão do autor, matriz completa
   Windows/Linux CI, auditoria e documentação; depois F5.

Este patch contém evidência F4d.6e e ferramentas de diagnóstico, não
uma melhoria de desempenho alegada ou novo código de produção.

## Resultado Windows — aprovado localmente

JSON completo: [F4d_6F_RESULTADOS_WINDOWS.json](F4d_6F_RESULTADOS_WINDOWS.json).
5/5 testes Python, build offline release e seis grupos completos,
42 amostras válidas, seis aquecimentos; todos os oráculos e journals
conferidos. SHA-256 do binário e das fontes registrados.

Medianas das fases, em ms, do caminho de conversão XLSX -> CSV:

| Linhas | Total externo | Open | Admissão | Read | Write | Evaluate sem ports | Seal | Sync total |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 100 | 60,083 | 3,667 | 13,694 | 12,427 | 15,421 | 1,390 | 2,209 | 5,628 |
| 1.000 | 74,139 | 3,477 | 12,616 | 17,837 | 20,778 | 6,004 | 2,603 | 10,947 |
| 10.000 | 143,385 | 3,486 | 15,866 | 21,761 | 31,288 | 54,705 | 4,166 | 24,748 |

Check e preflight juntos ~0,13 ms nas três escalas; não são
gargalos medidos. O sync total é **subconjunto** de admissão, read,
write e seal. Em 10 mil, decompõe-se em medianas individuais:
reserva 3,339 ms, journal 17,755 ms, staging 2,663 ms (a soma
de medianas não é a mediana da soma).
Inspect 10 mil: 97,401 ms externo, evaluate sem ports 47,582 ms,
admissão 13,667 ms, read 21,143 ms, sync total 8,385 ms.

O perfil instrumentado é diagnóstico, não comparável diretamente
à mediana competitiva F4d.6e de 117,816 ms. Variação de IO e efeitos
de instrumentação observados; repetir benchmarks release sem traces.

**Próxima ação:** otimizar [F4d.6g](F4d_6G_CAMINHOS_XML.md) a
decodificação e classificação de eventos/valores sem remover
validação. Em etapa separada, investigar duplicações de trabalho
com handles/metadados, preservando todas as fronteiras de
verificação e durabilidade. Não modificar sync_all por conveniência.
