# F5.6 — gate cumulativo S4 (CI aceita)

A CI obrigatória usa a matriz Windows/Linux, padrão/experimental,
debug/release, fmt/check/Clippy, smoke de arquivos, avaliador offline
e smoke ponta a ponta de IA sintética em loopback. O teste exercita a
CLI real e comprova negativos antes de rede/gravação, autorização e
política, contrato, ausência de retry, escrita exclusiva e journal.
Não usa chave real nem chama serviços de IA. A falha de rede é distinta
de uma abstenção ou resultado inválido do modelo.

Auditoria de dependências é executada em job Linux separado, com versão
fixada da ferramenta (cargo-audit 0.23.0); inventário das declarações de
licença não é parecer jurídico. Nenhum advisory é ignorado para forçar
o gate. A CI requer download das dependências travadas e da ferramenta;
os testes de aplicação continuam offline exceto loopback sintético.

Limitações a documentar no aceite: resultados E07 da PoC não são uma
qualificação do novo prompt genérico Rust, Gemini smoke não mede qualidade,
OpenAI-compatible não é universal, no-clobber bloqueia a escrita mas pode
ocorrer depois de chamadas de IA na execução, e journal atual registra
efeitos de arquivos (não evidência durável de chamadas de AI nem preço).
O controle de chamada do engine existe em memória e não é cobrança exata.
A validação real opcional deve usar dados fictícios, consentimento e
credenciais fornecidas localmente pelo operador, sem exigir conta paga
para a validação sintética.

## Evidência observada

CI #41, commit `af090ba`, sucesso Windows/Linux e auditoria Linux; PR #9 integrado à main em `434c033`. Windows: 1.075 padrão, 1.139 experimental, cada um em debug/release, zero falhas e um ignorado por configuração, aprovado explicitamente no teste de symlink. Linux: 1.076 padrão, 1.140 experimental, zero falhas/ignorados. Ambos: 29 testes Python, smoke de arquivos e smoke IA sintética aprovados. Audit: 112 dependências verificadas, exit 0. A qualidade real permanece restrita aos protocolos e resultados anteriormente avaliados; nova avaliação com provedor real no computador do autor não ocorreu nesta CI.
