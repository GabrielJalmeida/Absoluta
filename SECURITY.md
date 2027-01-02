# Security / Segurança

Absoluta 0.1.0 is an experimental development release. No stable version or
remediation SLA is offered. Use trusted programs, projects, data and services.

## Reporting vulnerabilities

Use GitHub's private **Report a vulnerability** form in the repository's
Security tab when available. The maintainer has chosen private GitHub reporting
as the only public reporting channel; no direct email is designated.
Do not put credentials, private data or exploitable details in public issues,
pull requests or discussions. If the private form is not enabled yet, do not
submit sensitive material through another GitHub surface. The maintainer must
enable private reporting when opening the repository.

Provide the commit, platform, minimal reproduction without secrets, impact,
and conditions required for the issue.

## Boundaries

- See the [F6f experimental gate and threat model](docs/backend/F6F_5_FINAL_GATE_REVIEW.md) for residual risks and dependency-audit evidence. Passing local gates does not permit production exposure; real authentication, object authorization, RLS, egress enforcement, credentials and TLS remain separate gates.

- The opt-in scoped Rust probe authorizes an exact checked catalog route and selects an operator-bound fixture partition before dispatch. It does not authenticate network users or secure the legacy listener, SQL credentials, per-product ownership or a compromised host. Keep all fixtures isolated and synthetic.
- Experimental backend fixtures are local and unauthenticated. Loopback, Host checks, fixed fixture scope and language grants are not end-user authentication or tenant authorization. Do not expose these fixtures or use real credentials/data.
- File and AI grants are explicit; policy restricts the operator's authorization.
- Simulation does not use the script's real files or services. Real effects
  are experimental, not general system isolation.
- Remote providers receive the selected data and may charge. Do not share
  confidential data without authorization or put keys in scripts, arguments,
  fixtures, logs or Git.
- The file journal is not a general rollback or AI billing audit.
- Tests, advisory audits and publication scans are limited evidence, not a
  security certification. Candidate installers are unsigned.

## Segurança (PT-BR)

Use exclusivamente o formulário privado **Report a vulnerability** do GitHub,
na aba Security, quando estiver ativado. O mantenedor não designou e-mail para
esse fim. Não publique informações sensíveis em issues, PRs ou discussões.
Enquanto o formulário não estiver disponível, não envie detalhes exploráveis.
O canal deverá ser ativado assim que o repositório for aberto.

Inclua commit, plataforma, reprodução mínima sem segredos, impacto e condições
necessárias. A versão 0.1.0 é experimental, não é sandbox e não possui SLA de
correções. Grants e política restringem efeitos; provedores remotos recebem os
dados selecionados e podem cobrar. Não coloque chaves no código ou Git. O journal
não oferece rollback geral. Testes e auditorias são evidências limitadas,
não certificação de segurança. Os instaladores candidatos não são assinados.
