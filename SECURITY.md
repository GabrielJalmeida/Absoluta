# Segurança

Absoluta 0.1.0 é uma versão experimental de desenvolvimento. Não há versões estáveis mantidas nem SLA de correções. Use programas, projetos, dados e serviços locais confiáveis.

## Relatar vulnerabilidades

Não publique chaves, dados privados ou detalhes exploráveis em issues abertas. Se a aba Security do repositório disponibilizar **Report a vulnerability**, use o canal privado. Caso ainda não esteja ativado, solicite ao mantenedor um canal privado sem informar detalhes sensíveis publicamente. Inclua commit, plataforma, reprodução mínima sem segredos, impacto e condições necessárias.

## Limites

- Grants de arquivo e IA são explícitos; policy restringe o que o operador autoriza.
- Simulação não usa os arquivos/serviços reais do script. Execução com efeitos reais é experimental, não isolamento geral do sistema.
- Provedores remotos recebem os dados selecionados e podem cobrar; não compartilhe dados confidenciais sem autorização. Não coloque chaves em scripts, argumentos, fixtures, logs ou Git.
- O journal de arquivos não oferece rollback geral, nem rastreabilidade de faturamento de IA.
- Os testes, auditoria de advisories e varreduras de publicação são evidências limitadas, não uma certificação de segurança.
