# F5.5c — perfil personalizado

Sintaxe aprovada:

```powershell
absoluta set ai custom --model MODELO --url URL --key-env NOME_DA_VARIAVEL
absoluta projeto/programa.abs -r entrada -w saida --ai custom
```

URL é a base da API (por exemplo https://api.example.invalid/v1), não a
rota completa de Chat Completions. A implementação acrescenta
/chat/completions. Compatibilidade exige o protocolo de Chat Completions,
modo JSON, max_tokens, resultado único e identificação exata do modelo.
A chave não é armazenada: apenas o nome da variável, em maiúsculas.
Autorização explícita, teto de política quando selecionada e sem retry.

A versão inicial aceita HTTPS em domínio público (porta 443) ou HTTP em
127.0.0.1 com porta explícita, para servidor local confiável. Redirecionamentos,
credenciais na URL, query, fragmento, caminhos ambíguos e destinos privados
resolvidos no DNS remoto são rejeitados. O TLS continua verificando o nome
do domínio. Não há descoberta automática ou garantia de compatibilidade
com todo fornecedor que se anuncie como OpenAI-compatible.

A política opcional pode incluir custom na lista de providers; ainda exige
o mesmo --ai custom e a preferência salva pelo operador. O código .abs
não pode modificar a configuração nem escolher um destino.
