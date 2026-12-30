# F6c.3k / E4.4b — Prova de quotas de recursos do SO

**30/12/2026. Base:** `6524094c6b383fdf2e918ebf4618ddcf5609912f`.
E4.4a integrada no [PR #36](https://github.com/GabrielJalmeida/Absoluta/pull/36);
[CI](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52670671232)
e [distribuição](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52670671258)
verdes Windows/Linux, macOS opcional pulado. Pós-merge E4.3b também
[CI](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52669748394)
e [distribuição](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52669748513) verdes.
[Resultados E4.4a](evidence/E4_4A_RESULTS.json): 16/16 cenários e
filhos recolhidos nos dois hosts, ZIP/CRC/commit/hash supervisor
conferidos; respostas parciais e excesso não entregues. Tempos de
ciclo simples não são benchmark; relógio Windows quantizado.

## Pergunta

O SO pode impor uma quota a um processo confiável que iniciou
um trabalho excessivo, sem depender dos checkpoints do evaluator?
Esta prova compara comportamentos, não equivalência entre quotas,
nem seleciona plataforma ou executor de produção.

## Políticas fixas de ensaio

| Recurso | Linux | Windows x64 |
|---|---|---|
| Memória | RLIMIT_AS 96 MiB soft/hard (espaço de endereçamento virtual) | Job Object: 96 MiB de commit por processo |
| CPU | RLIMIT_CPU soft 1 s, hard 2 s (tempo CPU); RLIMIT_CORE zero | Job Object: 1 s de CPU em modo usuário por processo |
| Deadline externo | 15 s desde antes de spawn/setup | Mesmo prazo no supervisor |
| Cleanup | Kill/wait/join E4.4a | Mesmo, Job Object próprio com kill-on-close |

Os tetos de memória medem recursos diferentes; nenhum é teto
direto de RSS, nem orçamento agregado do servidor. CPU é tempo
consumido, não % de CPU, nem tempo de parede. O deadline
observável e os limites lógicos permanecem independentes.
Valores são hipóteses fixas de teste, não política de produto.

- Linux: `resource.prlimit` somente no filho direto criado pelo
  supervisor, sem elevar soft/hard herdados. Leitura após escrita
  deve corresponder à configuração. Incompatibilidade, falta de
  permissão ou leitura divergente bloqueia admissão; sem fallback.
  RLIMIT_CORE=0 antes da carga de CPU evita criar core dump.
- Windows: um Job Object anônimo novo por filho, criado e
  configurado pelo operador usando stdlib ctypes (Win32 x64),
  readback de flags/limites, abertura do processo próprio com
  direitos estritamente necessários à associação; associação
  antes de liberar stdin. Handle próprio não herdado, fechamento
  explícito, kill-on-close. Verificar contabilidade após wait;
  CPU exige um processo associado e contagem de terminação
  por violação de limite. Não tentar escapar de Job herdado; se
  restrições/nesting inviabilizam a associação, rejeitar, não
  executar sem proteção.
- Supervisor anterior ganha apenas callback de admissão
  **confiável** antes de criar threads de I/O e enviar input.
  Se callback falhar, matar/recolher filho, nenhum gate enviado.
  Prazo absoluto não reinicia após admissão. O filho direto
  é confiável e espera EOF de entrada antes de trabalho. Startup
  do executável, loader, inicialização ou memória já adquirida
  antes da associação **não estão contidos pelo gate**. Não
  equivale a spawn suspenso ou contenção de code hostil.
- Dois exemplos Rust, sem alterar linguagens/CLI: o worker E4.4a
  com a função fixa e o novo `backend_resource_worker` que aguarda
  token sintético exato antes de cargas finitas. Alocação usa
  try_reserve_exact e toca bytes após sucesso; só outputs fixos.
  CPU usa black_box e fallback de 5 s de parede; nenhuma carga
  interminável ou processo de usuário controlado.
- A prova do limite de CPU Linux exige saída por SIGXCPU, não
  aceita timeout do supervisor, SIGKILL ambíguo ou crash qualquer.
  No Windows exige saída não zero sem saída de dados, contabilidade
  de terminação por quota e user time no limiar; não inferir
  motivo de um exit code genérico. Verificar sucesso e reap
  dos controles. Falha de setup, evidência ausente ou negativa
  reprova o ensaio (sem degradação silenciosa).

## Cenários por SO

| Cenário | Resultado esperado |
|---|---|
| Controle de memória 128 MiB sem quota adicional | allocated |
| 8 MiB sob teto de memória | allocated |
| 128 MiB sob teto de memória | denied, resposta fixa e saída limpa |
| Controle de CPU sem quota adicional | complete, fallback finito |
| CPU excessiva sob quota | terminação atribuída ao SO, sem payload |
| Recuperação com ambas quotas | worker Absoluta real, [6,7] → 42 |

Controles sem quota adicional continuam sujeitos ao ambiente/hard
limits herdados; não alterar configuração do runner. Comparação
pares mesma fixture; um ensaio por cenário/SO. Sem ranking ou
latência de produção. Artefatos contêm SHA de commit/binários/
coletor/supervisor, política/readback/accounting e estados
redigidos. Nenhum caminho, exceção bruta ou dados de request.
Resultados parciais retidos quando o ensaio iniciado falha.

## Testes e gates

18 testes de supervisor (15 anteriores + falha/sucesso de
admissão antes de input, prazo original consumido). 5 testes
de quota locais Linux: memória com controle e recusa, CPU por
sinal específico e recuperação, gate inválido, plataforma
incompatível e teto herdado estrito. Windows executa os quatro
portáveis (o de prlimit herdado é específico de Linux).
No CI, os 6 cenários do Rust em cada SO constituem evidência
adicional, junto ao CI e distribuição integrais.

```sh
python3 -B -m unittest discover -s scripts/ci -p test_backend_process_probe.py -v
python3 -B -m unittest discover -s scripts/ci -p test_backend_resource_probe.py -v
cargo build -p absoluta-core --example backend_process_worker --example backend_resource_worker --release --locked --offline
python3 -B scripts/ci/backend_resource_probe.py --output /tmp/backend-resource-probe/report.json
```

Local Linux: 23/23 testes Python aprovados; Rust e Windows
pendentes de CI. Não alterar sintaxe, dependências, grants,
core, runtime definitivo, HTTP, DB ou release.

## Limites e próximos gates

Não cobre cgroup v2, árvores Linux, criação Windows suspensa,
scheduling quota/rate, sandbox, UID/token, rede/filesystem,
IPC externo, seccomp, privilégios, quotas agregadas ou
contenção de falha de supervisor. O Job Object é por filho
confiável; não generalizar o ensaio para código arbitrário.
G3a permanece aberto. Após evidências verificar lacunas de
autoridade/recursos e iniciar protocolo comparativo E3 apenas
quando o gate permitir, sem decisões de sintaxe ou plataforma.

## Referências técnicas

- [Linux getrlimit/prlimit (RLIMIT_AS, RLIMIT_CPU, sinais)](https://man7.org/linux/man-pages/man2/getrlimit.2.html)
- [Win32 Basic Limit Information](https://learn.microsoft.com/windows/win32/api/winnt/ns-winnt-jobobject_basic_limit_information)
- [Win32 Extended Limit Information (commit por processo)](https://learn.microsoft.com/en-us/windows/desktop/api/winnt/ns-winnt-jobobject_extended_limit_information)
- [Win32 AssignProcessToJobObject (nesting, associação não retroativa)](https://learn.microsoft.com/en-us/windows/desktop/api/jobapi2/nf-jobapi2-assignprocesstojobobject)
- [Win32 Basic Accounting Information](https://learn.microsoft.com/en-us/windows/desktop/api/winnt/ns-winnt-jobobject_basic_accounting_information)
- [Win32 SetInformationJobObject](https://learn.microsoft.com/en-us/windows/desktop/api/jobapi2/nf-jobapi2-setinformationjobobject)
- [Win32 QueryInformationJobObject](https://learn.microsoft.com/en-us/windows/desktop/api/jobapi2/nf-jobapi2-queryinformationjobobject)
