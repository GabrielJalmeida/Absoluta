# F5.4a — PoC isolada de modelo local, E07

Data: 28/12/2026. Candidata: harness offline de rede externa, não integração do runtime. Avaliação real concluída e aprovada no Windows: 24 DEV, 120 TEST; macro-F1 TEST 0,95692, contrato válido 100%, zero falhas técnicas. Ollama instalado em F:, modelo qwen3:4b-instruct Q4_K_M, versão 0.40.26. Ver [parecer F5.4](F5_4_ACEITE.md) para métricas e limitações. A alternativa remota [F5.4b Gemini API](F5_4B_GEMINI_API.md) não substitui a avaliação local nem muda a sintaxe. F5.3 passou na matriz Windows (1043 padrão / 1099 experimental, debug e release, zero falhas). CI cumulativa F5 ainda não comprovada.

## Seleção inicial

Com hardware informado (Ryzen 5 5500, RX 6600 e 16 GB de RAM), começar por Qwen3 4B Instruct quantizado Q4_K_M via Ollama local. A página do modelo descreve aproximadamente 2,5 GB de pesos, 4,02B parâmetros e licença Apache 2.0; uso de RAM/VRAM real pode ser maior. Não presumir GPU ativa nem rendimento; a RX 6600 não aparece explicitamente na tabela ROCm consultada. A documentação Windows recomenda Vulkan como opção para sistemas RDNA2 que não exponham ROCm adequado. Confirmar a versão do servidor, digest completo do modelo, variante e uso informado por /api/ps. O candidato é reversível e não estabelece fornecedor obrigatório.

Fontes oficiais (consultadas nesta entrega):
- https://ollama.com/library/qwen3:4b-instruct
- https://docs.ollama.com/windows
- https://docs.ollama.com/gpu
- https://docs.ollama.com/faq (modo local e bind)
- https://docs.ollama.com/api/chat e https://docs.ollama.com/capabilities/structured-outputs
- https://docs.ollama.com/api/tags e https://docs.ollama.com/api/ps

## Instalação e execução explícitas pelo autor

Se necessário, instalar Ollama de https://ollama.com/download/windows; a documentação requer Windows 10 22H2 ou posterior. Verificar espaço: instalação e pesos são independentes. Sem API paga ou login. Em PowerShell:

```powershell
ollama --version
ollama pull qwen3:4b-instruct
```

O pull baixa deliberadamente os pesos. Não misturar com modelos ou tags cloud. Depois, encerrar o aplicativo Ollama na bandeja (se estiver executando). Abrir PowerShell separado e iniciar instância local com configurações apenas da sessão:

```powershell
$env:OLLAMA_HOST = "127.0.0.1:11434";
$env:OLLAMA_NO_CLOUD = "1";
ollama serve;
```

Confirmar no log que cloud está desabilitada. Se a porta estiver ocupada, parar somente a instância anterior do Ollama pelo aplicativo ou terminal que a iniciou; não matar processos desconhecidos. Manter o terminal aberto. Após baixar o modelo, é possível fazer as inferências sem internet. O script não pode provar que o processo servidor não faz egress; a confirmação do modo local pelo autor é obrigatória e a verificação independente de egress é gate futuro E10. Não expor o serviço na rede, não usar dados reais e não fornecer credenciais.

No terminal do projeto:

```powershell
python -B -m unittest discover -s tooling/ai-eval -p "test_*.py" -v;
$dev = Join-Path "$HOME\Downloads" ("absoluta-f5-4a-dev-" + [guid]::NewGuid().ToString("N"));
python -B tooling/ai-eval/local_ollama.py --confirm-offline-server --split dev --output $dev;
Get-Content "$dev\report.json";
```

Aquecimento sintético separado + 24 casos dev, sem tocar no split test. O relatório agregado pode ser compartilhado; respostas brutas ficam em predictions.jsonl, exclusivamente corpus sintético. Se o gate dev falhar, estudar confusão e parâmetros no dev apenas; não escolher com base no test. Caso passe, congelar protocolo e digest. O script oferece --split test --dev-report <report.json> para etapa posterior, exigindo o mesmo servidor/versão, pesos, corpus e parâmetros e gate dev aprovado. O teste congelado foi posteriormente executado com gate DEV aprovado; ver parecer F5.4. Não ajustar o modelo com base no conjunto TEST. Qualidade provisória ≥90% contrato válido, macro-F1 ≥0,75 e zero falhas técnicas; apenas passar dev não homologa S4.

## Contrato do harness

Python stdlib somente, isolado de Cargo e da linguagem. Não baixa modelos, não lê arquivos de usuários ou chaves, não oferece host configurável, não usa proxy, não segue redirect, sem tools, histórico, retries ou arquivos reais da Absoluta. Envia somente prompt de classificação e texto fictício do corpus cujo SHA-256 está congelado. O endpoint HTTP fixo é 127.0.0.1:11434; operações: version, tags, ps e chat. Verificação de identidade inicial e final; sem autenticação da identidade do servidor — premissa é servidor local confiável. O worker tem timeout de socket e limite da resposta HTTP, processo filho por operação com deadline client-side (90s; 180s aquecimento), saída de modelo limitada, num_ctx=2048, num_predict=64, temperatura 0 e seed 42; não garante determinismo entre backends. JSON Schema anyOf das duas formas permitidas; Python valida o conteúdo bruto independentemente do formato solicitado, sem reparo. A resposta truncada, timeout ou falha de transporte impede conclusão; sem reenvio; cancelamento do cliente não prova que o servidor cancelou o cálculo. Não há saída parcial marcada completa. O protocolo é temporário e poderá ser revisto no dev se necessário.

Registra latência HTTP (inclui entrega/parsing), tempo cliente completo (inclui startup Python), fases e tokens reportados pelo Ollama, mediana e P95, memória residente/VRAM informadas pelo servidor (não pico RSS nem alocação física comprovada). Warmup separado. Não confundir tempo do modelo e overhead da linguagem, pois o runtime Rust não participa aqui. Nenhuma comparação com modelos rivais até obter medidas reais.

## Validação e próximos passos

11/11 testes Python da PoC aprovados em ambiente de desenvolvimento com mocks; 5/5 avaliador anterior aprovados na F5.3. Inferência real DEV e TEST posteriormente concluída no Windows; VRAM reportada pelo servidor, não medição independente de GPU. Próximo: integração Rust sem mudar o contrato E07. O adapter Rust e autorização de execução real serão objeto de gate específico posterior; manter fake/replay independentes e sem mudança de sintaxe. Após integração, aceites F5/S4 e antes de backend, executar [F5.7](F5_7_APERFEICOAMENTO.md).
