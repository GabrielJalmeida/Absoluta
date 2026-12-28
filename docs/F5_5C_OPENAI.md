# F5.5c — provedor OpenAI e teto de política

`absoluta set ai openai` seleciona o perfil padrão gpt-5.4-mini.
`absoluta set ai openai --model MODELO` permite outro identificador.
A compatibilidade depende do suporte a Chat Completions, modo JSON e limite
de tokens; a preferência não baixa nem testa modelos. A chave vem de
OPENAI_API_KEY, somente na execução explicitamente autorizada por
`--ai openai`. Não há ferramentas, streaming, retries ou fallback.
A resposta bruta passa pelo mesmo contrato estrito do Core. O default foi
escolhido pela disponibilidade documentada de Chat Completions, não por
benchmark de qualidade real da Absoluta.

Referência de protocolo: https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create
Modelo: https://developers.openai.com/api/docs/models/gpt-5.4-mini

Política TOML opcional, no percurso experimental real:

```toml
policy_version = 1
[console]
write = true
[fs]
read_roots = ["entrada"]
write_roots = ["saida"]
[ai]
providers = ["local", "gemini", "openai"]
```

A seção aprovada limita a autorização `--ai`; não a concede.
Se ausente, a política bloqueia IA real. O catálogo e a simulação nunca fazem
inferência. A validação do adaptador OpenAI na CI é sintética.
