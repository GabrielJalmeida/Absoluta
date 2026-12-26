# F4b.1b — Autorização de efeitos de console

Base Git confirmada: 09365ec (F4a/RF06, 454 testes debug/release offline).
F4b.1a posterior: 470 testes debug, fmt/check/Clippy aprovados e JSON
confirmado pelo autor. F4b.1b: validada no Windows pelo autor após correção da mensagem
de falha do host. Release offline: 485/485 (400 Core e 85 CLI),
15 novos testes Core; trecho final debug: 400/400 Core. Clippy e
build release offline aprovados. Sem auditoria independente.

## Separação de responsabilidades

| Componente | Responsabilidade |
|---|---|
| effects.rs | Requisitos possíveis a partir do programa checado |
| CapabilitySet | Grants imutáveis durante uma execução, vindos do chamador Rust confiável |
| preflight | Reanalisa o programa checado e rejeita grants ausentes antes de executar |
| AuthorizedHost | Revalida espécie e alvo concretos antes de chamar o adapter |
| RuntimeHost | Adapter confiável de console (CLI ou host de teste) |
| EffectOutcome | Resultado interno do efeito: Confirmed, Denied, FailedKnown, Unknown |

Fluxo: check -> requirements -> preflight -> evaluator -> AuthorizedHost
-> RuntimeHost. Nenhum relatório JSON, nome, texto do script, prompt ou
entrada concede autoridade. O check é host-free: informa requisitos,
não autoriza nem tenta operações.

## Autoridade atual

| Effect | Alvo único | API restrita sem grants | CLI normal |
|---|---|---|---|
| console.read | stdin | Negado | Concedido explicitamente |
| console.write | stdout | Negado | Concedido explicitamente |

CapabilitySet::default() e ::none() não concedem nada. ::with(effect)
concede uma única espécie de efeito; ::console() concede as duas
espécies fixas atuais. Não há wildcard ou capacidade de arquivo/rede.
A origem (Span) aponta o efeito solicitado; o preflight usa a origem
representativa estática. Ambos Always e May exigem grant, inclusive
ramos ou laços que não executariam. Funções não chamadas não contribuem.

A API Rust restrita é:

    run_program_with_capabilities(
        &checked,
        &mut host,
        RuntimeLimits::default(),
        CapabilitySet::none().with(Effect::ConsoleWrite),
    )

Com essa configuração, show é autorizado, ask não. Um programa que
inclui show e um ask potencial sem grant é rejeitado antes de qualquer
saída ou leitura. O diagnóstico é ABS-CAP-001 com exit 4 na CLI. A
função pública antiga run_program permanece por compatibilidade e concede
somente as duas operações de console; não é a API para embeddings
restritos. A CLI usa explicitamente a API nova e ::console(), mantendo
absoluta arquivo.abs e ask interativo sem novas flags. Scripts não
podem construir CapabilitySet ou acessar a API Rust.

Confirmado = adapter retornou sucesso (inclusive EOF como resultado
conhecido de uma leitura; o evaluator ainda diagnostica EOF). Denied =
adapter não foi chamado. FailedKnown = Unavailable informa leitura
indisponível sem consumo de entrada, conforme contrato. Unknown = falha
de saída ou de leitura que pode ter emitido/consumido parte dos dados.
Sem retry ou rollback automático. A falha de saída não inclui a
mensagem arbitrária do adapter; mantém o diagnóstico ABS-INT-001/exit 5
e avisa que pode haver saída parcial. Falhas de entrada preservam os
códigos prévios de runtime. Unknown é uma classificação interna, não um
novo status público, journal, ou exit 6 já implementado.

Limites de dados e passos continuam no evaluator; leitura revalida
tamanho retornado pelo adapter. Hosts personalizados são código
confiável e devem cumprir contrato e limites. Este gateway não é um
sandbox de OS e não impede que um adapter malicioso faça I/O próprio.
O modelo atual é de alvos fixos; caminhos/domínios, alvos dinâmicos,
revogação, IDs, quotas específicas de adapter, journal persistente,
segredos e demais superfícies de efeito dependem das próximas etapas.

## Gate local e resultado

    cargo fmt --all
    cargo fmt --all -- --check
    cargo check --workspace --locked
    cargo test --workspace --locked
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test --workspace --release --locked --offline
    cargo build --workspace --release --locked --offline

O primeiro teste debug/release de F4b.1b registrou uma falha na
assertiva de compatibilidade da mensagem de erro de saída. A correção
usa mensagem genérica que mantém "host unavailable", sem reintroduzir
texto arbitrário do adapter; todos os testes release foram então
aprovados. Nenhum teste foi removido ou enfraquecido.

Os novos testes cobrem deny-all, grant independente, alvo incompatível,
revalidação sem preflight, efeitos transitivos/potenciais, nenhuma
chamada ao host em rejeição, pureza, compatibilidade de console e
resultados incertos. A suíte não prova ausência de vulnerabilidades.
O teste de exit code já existente passa a verificar ABS-CAP-001.

Após conferência final de fmt/check e diff, registrar F4b.1 no Git e iniciar F4b.2 (policy e flags).
Ainda não liberar filesystem e não adicionar nova sintaxe.
