# Privacidade — KINDRED 0.3.0

> **Status:** política da versão **0.3.0** (2026-12-01). O KINDRED é local-first: **sem conta de nuvem, sem telemetria e sem anúncios**. A única consulta externa é a checagem de atualizações no GitHub, feita quando você abre **Sobre** ou clica em **Verificar agora**.

## 1. Resumo

- **Zero telemetria.** Nenhum evento, métrica, identificador de instalação, crash dump remoto ou analytics.
- **Sem nuvem.** Os dados locais não são sincronizados entre máquinas; não há conta de usuário do KINDRED.
- **Rede local por padrão.** O app fala com a LCU do Riot Client/League em `127.0.0.1`, na porta lida do lockfile. A única exceção é a checagem de atualizações no GitHub, sob demanda.
- **Ações explícitas.** Importar, exportar, abrir o Riot/League, iniciar login e copiar uma senha são atos do usuário. O clipboard no login é opt-in.
- **Assets locais.** Ícones, skins, banners e splashes vêm da LCU local; nenhuma imagem é baixada de CDN.

## 2. Dados tratados

| Dado | Onde fica | Finalidade | Observação |
|---|---|---|---|
| Usuário da conta Riot | Base local cifrada | Identificar a conta | Pode ser mascarado na lista |
| Senha da conta Riot | Base local cifrada | Login | Nunca exibida, logada ou exportada por padrão |
| Senha mestra | Memória | Abrir a base local | Não é gravada em claro |
| Rótulo, notas e tags | Base local cifrada | Organização | Podem conter dados pessoais escritos pelo usuário |
| Riot ID, servidor, nível | Base local cifrada | Exibição e sync | Proveniência por campo |
| Elo Solo/Flex, LP, V/D | Base local cifrada | Exibição | `queueMap` da LCU |
| SHA-256 do PUUID | Base local cifrada | Impedir sync cruzado | PUUID bruto não é persistido |
| Timestamps | Base local cifrada | Estado e staleness | — |
| Lockfile password | Memória | Autenticar na LCU local | Não persistida pelo app |
| `remember.bin` | `%LOCALAPPDATA%\KINDRED Data\config\remember.bin` | Desbloqueio opcional | DPAPI no escopo do usuário; oferta “Lembrar neste dispositivo” na tela de desbloqueio |
| Backups | Ao lado da base local / `data\backups` | Recuperação | Mesma cifra; ACL restrita |
| Exportações JSON/CSV | Caminho escolhido | Portabilidade | Texto claro; segredos só com opção explícita |
| Dados da LCU em memória | Processo | Exibição/sync | Descartados ao final; sujeitos à memória do SO |

O app **não** lê `RiotGamesPrivateSettings.yaml`, logs do League, cookies `tdid`, tokens de sessão ou arquivos de histórico do cliente.

## 3. Rede

| Destino | Quando | O que trafega |
|---|---|---|
| `https://127.0.0.1:<porta>` (LCU do Riot) | Login RSO experimental/leitura de sessão | `username`, `password`, `platformId` somente se o backend RSO for usado; Basic local |
| `https://127.0.0.1:<porta>` (LCU do League) | Sync, perfil, maestria, partidas, ferramentas | GET/PUT/POST locais e Basic do lockfile |
| Janela do Riot Client (UIA/`SendInput`, não é rede) | Login por UI | Usuário/senha digitados no formulário local; nenhum socket do KINDRED |
| `https://api.github.com/repos/michaelrobertt/kindred/releases/latest` | Ao abrir **Sobre** ou clicar em **Verificar agora** | Nenhum dado da conta; o GitHub vê o IP da conexão e o User-Agent `KINDRED/<versão>` |
| `https://github.com/...` | Ao clicar em **Baixar atualização** ou **Abrir release** | O link é aberto no navegador padrão; o download não é feito pelo KINDRED |

- Não há CDN, fonte remota, analytics, crash reporter, auto-update silencioso ou anúncio. A checagem de versão é uma leitura pública da API de releases do GitHub e não envia credenciais, Riot ID, PUUID ou dados do perfil.
- O certificado self-signed da LCU é aceito no cliente dedicado; ver [SECURITY.md](SECURITY.md).
- No login por UI, o Riot Client faz a conexão externa; o KINDRED apenas digita na janela local.
- A afirmação de “rede local por padrão” vem da leitura do código, não de captura de tráfego independente.

## 4. Telemetria e rastreamento

Não há telemetria de nenhum tipo: sem identificador de instalação, eventos de uso, contagem de contas, versão do Windows, crash dump remoto ou opt-in escondido. Não há cookies, fingerprint ou publicidade.

## 5. Retenção e exclusão

- Contas e configurações ficam na base local até o usuário removê-las ou apagar a pasta de dados.
- Backups rotacionam; o usuário pode apagá-los manualmente.
- Exportações ficam onde o usuário escolher e não são apagadas pelo app.
- Desinstalar o app **não** apaga a base local nem os dados em `%LOCALAPPDATA%\KINDRED Data`; isso é intencional para evitar perda. Para apagar tudo, feche o app e remova a pasta manualmente após exportar o que precisar.
- A CLI `riftvault doctor` diagnostica caminhos e permissões sem abrir a base local.

## 6. Contato

Dúvidas de privacidade: abra uma issue no repositório, sem incluir credenciais, tokens ou Riot IDs completos.
