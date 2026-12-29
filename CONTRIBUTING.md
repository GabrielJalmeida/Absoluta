# Contribuir com a Absoluta

Agradecemos relatos de bugs, exemplos e melhorias. A linguagem está em pré-alpha; mantenha exemplos sem dados reais, credenciais ou informações pessoais.

1. Abra uma issue descrevendo o comportamento, a versão/commit, a plataforma e um exemplo mínimo reproduzível. Para vulnerabilidades, veja [SECURITY.md](SECURITY.md).
2. Faça uma branch e envie um pull request pequeno, com testes e documentação pertinentes. Propostas de gramática, sintaxe CLI ou semântica devem ser discutidas antes da implementação; a decisão cabe ao mantenedor.
3. Use a toolchain fixada, `cargo fetch --locked`, `cargo fmt --all -- --check`, Clippy e testes padrão/experimentais. Não relaxe autorização, limites e validação para melhorar benchmarks.
4. A CI usa Windows e Linux; testes com IA real e contas pagas não devem integrar o gate automático. Não introduza serviços ou dependências pagas obrigatórias.
5. Ao enviar a contribuição, indique se há material de terceiros e suas condições. Contribua apenas com material que tem direito de licenciar. A intenção é aceitar contribuições sob MIT OR Apache-2.0, sem impor transferência de direitos autorais.

Consulte [README](README.md) e [roadmap](docs/ROADMAP_BACKEND.md). O repositório não publica crates automaticamente e a especificação ainda não está congelada.
