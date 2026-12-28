# F5.4b — PoC de IA remota: Gemini API

28/12/2026. Candidata, isolada do Rust. Decisão do autor: oferecer IA local **e** APIs de IA, com preferência prática por Gemini Flash-Lite, sem exigir que scripts manipulem JSON do fornecedor.

## Direção da linguagem

O contrato classify@1 e a sintaxe de ai.classify permanecem iguais: a seleção do provider e do modelo pertence à configuração do host; autorização, limites e validação pertencem ao runtime. A PoC não altera a gramática, o interpretador, Cargo ou o replay. Não é uma integração da CLI ainda.

- Local: Ollama/Qwen, sem API paga.
- Remoto inicial: Gemini Flash-Lite, mediante opt-in e chave de API.
- Futuro: adapters separados para protocolos OpenAI-compatible e Anthropic, com validação de origem, autenticação, schema, orçamento e testes próprios. Uma chave isoladamente não identifica protocolo, modelo, permissões ou custo.
- Sem fallback automático local→remoto, nem remessa de documentos inteiros ou prompt real nesta PoC.
- A F5.5 continua sendo o gate de integração real; F5.6, aceite S4; F5.7, aperfeiçoamento e desempenho antes de APIs/backend.

## Experimento

Python stdlib e corpus sintético E07 congelado; reaproveita SYSTEM, digest e avaliador existentes. F5.4a: E07 local real aprovado. F5.4b: 29 testes offline cumulativos aprovados no Windows após preservar variáveis de ambiente no teste SSL. Smoke Gemini real 4/4 completo; repetição interrompida por timeout na segunda tentativa. Evidência limitada de compatibilidade do protocolo; sem homologação de qualidade remota nem fatura verificada. Ver [parecer F5.4](F5_4_ACEITE.md).

Os modelos permitidos são gemini-3.1-flash-lite (default escolhido para a primeira medição) e gemini-3.5-flash-lite. Modelos estáveis listados na documentação consultada; o acesso efetivo depende do projeto/conta/quota. A disponibilidade de camada gratuita não garante custo zero; verifique o plano e a cota no AI Studio. A camada gratuita pode permitir uso do conteúdo para melhoria dos produtos: exclusivamente texto fictício nesta avaliação.

Referências oficiais:
- https://ai.google.dev/gemini-api/docs/models
- https://ai.google.dev/gemini-api/docs/api-key
- https://ai.google.dev/gemini-api/docs/structured-output
- https://ai.google.dev/gemini-api/docs/thinking
- https://ai.google.dev/gemini-api/docs/pricing
- https://ai.google.dev/api/generate-content

## Execução no Windows

Aplicar somente sobre F5.4a. A partir da raiz:

```powershell
python -B -m unittest discover -s tooling/ai-eval -p "test_*.py" -v;
```

Esperado: 29 testes, sem rede. Antes da inferência: obter/selecionar chave Gemini no AI Studio, verificar se billing/quota são aceitáveis. Não colar a chave em chat, arquivos .abs, scripts, git ou argumentos de linha de comando. O comando abaixo reutiliza chave de sessão existente, ou solicita-a sem eco e remove a variável temporária no final. Variável de ambiente é herdada pelo processo filho; não é um cofre de segredos.

```powershell
$createdKey = -not [bool]$env:GEMINI_API_KEY;
if ($createdKey) {
    $secret = Read-Host "Chave Gemini (oculta)" -AsSecureString;
    $env:GEMINI_API_KEY = [System.Net.NetworkCredential]::new("", $secret).Password;
    Remove-Variable secret;
}
$remote = Join-Path "$HOME\Downloads" ("absoluta-f5-4b-gemini-" + [guid]::NewGuid().ToString("N"));
try {
    python -B tooling/ai-eval/remote_gemini.py --allow-remote --model gemini-3.1-flash-lite --max-calls 4 --output $remote;
    if (Test-Path "$remote\report.json") { Get-Content "$remote\report.json"; }
}
finally {
    if ($createdKey) { Remove-Item Env:GEMINI_API_KEY -ErrorAction SilentlyContinue; }
}
```

O comando autoriza quatro envios externos no máximo (um caso de desenvolvimento por rótulo), cada um com maxOutputTokens 128, temperatura 0, thinking MINIMAL e com schema estruturado. O limite de chamadas e de saída não é teto financeiro: cobrança de input, raciocínio e requisições podem depender do fornecedor. Cancelar cliente não garante cancelar servidor. Sem retries, sem warmup remoto. O smoke **não** é gate de qualidade; mesmo se bem sucedido, quatro exemplos não validam o modelo.

Depois de revisar o smoke, é possível executar novamente com --max-calls 24, diretório novo, autorização e chave, para avaliar os 24 casos dev completos. 90% de respostas estruturalmente válidas, macro-F1 >= 0,75 e zero falhas técnicas conforme avaliador local. Não executar o split de teste nesta fatia; nem ajustar modelo baseado no test. Sem comparação definitiva entre Ollama e Gemini até medidas reais comparáveis.

## Contrato de transporte e segurança

POST fixo por HTTPS (TLS com verificação de certificado e hostname) para generativelanguage.googleapis.com/v1beta/models/MODELO:generateContent. Credencial exclusivamente no header x-goog-api-key; sem URL configurável, proxy, redirect, envio de segredo na URL, argv ou logs. Sem ferramentas, grounding solicitado, histórico ou outros canais. Só os textos dev sintéticos selecionados pelo corpus cujo hash é conferido. Requisição <=16 KiB; resposta HTTP <=256 KiB; captura <=8 KiB por resposta; limite semântico do decoder E07 de 1024 bytes; processo filho com deadline 45s e timeout de socket 30s. Respostas JSON duplicadas ou metadados inválidos são rejeitados; exatamente um candidato com STOP e texto; sem reparo do conteúdo gerado. A versão observada precisa ser consistente dentro da rodada.

O diretório deve ser novo. O report.json contém modelo solicitado/versão observada, hash do corpus/protocolo, configuração, tentativas, amostras observadas, tokens recebidos e tempos HTTP/cliente (incluindo startup em Python). Totais de token são metadados observados, não fatura; podem omitir tentativas interrompidas. predictions.jsonl armazena somente respostas de corpus fictício. Falhas técnicas interrompem a rodada, sem retry e sem claim de qualidade. Em caso de 429/401/403, revisar a conta e permissões antes de nova rodada deliberada. A API real pode rejeitar a configuração ou alterar seu comportamento; não presumimos compatibilidade sem smoke. A implementação não promete determinismo ou velocidade do fornecedor.

## Próximo passo

Smoke remoto e avaliação local registrados. O autor decidiu suporte a modelos selecionáveis. Prosseguir com [F5.5 multiprovedor](F5_5_MULTIPROVEDOR.md), deixando a avaliação completa de qualidade remota opcional e explícita; manter testes com host simulado, limites, grants e prova real de integração. A mesma operação de classificação deve funcionar sem alteração de script nos providers suportados.
