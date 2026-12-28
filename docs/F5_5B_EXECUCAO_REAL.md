# F5.5b — execução experimental com IA real

O catálogo e a preferência não concedem autorização. A execução é autorizada
explicitamente pelo operador, com o mesmo provedor selecionado:

```powershell
absoluta set ai local
absoluta projeto/programa.abs -r entrada -w saida --ai local
absoluta set ai gemini --model gemini-3.1-flash-lite
absoluta projeto/programa.abs -r entrada -w saida --ai gemini
```

A feature experimental-files e a preparação do projeto/journal continuam
obrigatórias. Para Gemini, a variável GEMINI_API_KEY deve existir apenas no
ambiente do operador. Não inserir a chave no código, na linha de comando,
na preferência ou no Git. Cada execução remota consente o envio do texto
classificado ao provedor; não há troca automática de provedor nem retry.
Uma política selecionada ainda não libera IA real nesta entrega.

O Core valida tipos, intenções, limites e todas as chamadas potenciais antes
de iniciar a classificação de uma tabela. O adaptador mantém o limite
temporal da sessão, tamanho de envelope, origem e TLS. Local usa apenas o
loopback fixo e verifica identidade de modelo instalado antes de cada
chamada; isso não prova que o servidor é offline nem impede que um servidor
local comprometido minta sobre o digest. O operador deve confiar nele.
Versões diferentes durante a sessão interrompem a execução.

Os testes da CI são sintéticos, sem chaves ou chamadas pagas. A qualidade
real de cada modelo e a latência de ponta a ponta exigem medição separada.
