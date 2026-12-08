# Modelo de ameaças — KINDRED 0.3.0

> **Status:** modelo da versão 0.3.0 implementada, não de uma fase futura. Onde a mitigação não existe, ela está marcada como residual.
> **Escopo:** app desktop Windows 10/11 x64, local, open-source, sem telemetria; base local de credenciais Riot, sync LCU, login automatizado, automação de pick/ban, import/export e escrita cosmética.
> **Fora do escopo de defesa:** SO comprometido, administrador malicioso/SYSTEM, keylogger, malware no mesmo usuário, captura de tela externa e comprometimento da Riot. Isso é residual, não “resolvido”.

## 1. Ativos

| Ativo | Onde vive | Impacto |
|---|---|---|
| Usuário/senha Riot | Base local cifrada; memória durante o login | Acesso à conta e reutilização de senha |
| Senha mestra | Memória; nunca persistida | Abre todas as contas da base local |
| Chave da base local | Memória; DPAPI quando não há senha mestra | Abre o payload |
| Blob DPAPI | Disco, ao lado da base local | Outro usuário Windows não abre; malware do mesmo usuário pode |
| Tokens/lockfile da LCU | YAML/lockfile do Riot; memória do app | Controle local da LCU enquanto o cliente roda |
| Riot ID, elo, LP, histórico | Base local/UI | Privacidade, não autenticação |
| Clipboard | Clipboard do Windows | Exposição a outros apps/histórico |
| Exportações/backups | Disco | Cópias esquecidas da base local |
| Instalador/ZIP/hashes | GitHub/release | Supply chain |

## 2. Fronteiras de confiança

1. **Usuário ↔ app:** ações destrutivas e login exigem intenção explícita; a senha nunca é devolvida ao frontend.
2. **App ↔ base local:** texto claro só em memória enquanto desbloqueado; disco apenas envelope autenticado.
3. **App ↔ LCU:** loopback HTTPS com certificado self-signed e Basic auth do lockfile; nenhuma chamada remota.
4. **App ↔ Riot Client:** automação de UI com validação de processo/janela/foco; não injeta DLL nem altera binários.
5. **App ↔ GitHub:** código público, artefatos com SHA-256; sem auto-update.
6. **App ↔ clipboard:** cópia de senha é ação explícita; limpeza condicional ao valor copiado.

## 3. STRIDE e mitigações implementadas

| Categoria | Ameaça | Mitigação | Residual |
|---|---|---|---|
| Spoofing | Janela falsa recebe a senha digitada | Valida processo, caminho, classe, título e foco; aborta se não bater; `--dry-run` não digita | Riot comprometido; engenharia social |
| Spoofing | Instalador falso | SHA-256 publicado; atestado de proveniência Sigstore verificável com `gh attestation verify`; assinatura Authenticode preparada, ainda não ativa ([docs/SUPPLY_CHAIN.md](docs/SUPPLY_CHAIN.md)) | Usuário não confere o hash nem o atestado |
| Tampering | Base local/backup alterado | XChaCha20-Poly1305, header versionado em AAD, escrita atômica, backups | Rollback para backup antigo |
| Tampering | Binário substituído | Build reproduzível local; hashes de release | Conta GitHub/CI comprometida |
| Repudiation | Ação sem rastro | Sem auditoria; não é prometido | Usuário local pode apagar arquivos |
| Information disclosure | Segredo em log/panic/erro | Sem logs de credenciais; erros IPC genéricos; `Zeroizing`; teste `strings` no binário | Crash dump do SO, keylogger |
| Information disclosure | Clipboard com senha | Cópia explícita; limpeza após timeout e ao bloquear/fechar somente se o clipboard ainda contém o segredo | Histórico do Windows, Recall |
| Information disclosure | Asset remoto ou telemetria | CSP restritiva; somente assets da LCU local; sem cliente HTTP remoto para analytics | LCU comprometida |
| Elevation | Processo sem privilégio abre a base local de outro usuário | DPAPI por usuário; ACL restrita nos arquivos; sem serviço privilegiado | Mesmo usuário comprometido |
| DoS | Base local truncada/corrompida | Envelope validado, backup antes de gravar, erro explícito | Disco cheio/FS corrompido |
| Supply chain | Dependência maliciosa | Dependências fixadas em `Cargo.lock`; CI com `--locked`; revisão de novas crates; SBOM CycloneDX publicado e atestado em cada release | Comprometimento upstream |
| Supply chain | Workflow de release adulterado | Actions fixadas por SHA; permissões mínimas por job; sem cache no build da release; `persist-credentials: false` | Conta GitHub do mantenedor comprometida |

## 4. Senha mestra opcional

Sem senha mestra, o payload continua cifrado; a chave aleatória de 32 bytes é embrulhada com DPAPI do usuário atual. Isso protege contra outro usuário Windows e contra cópia simples do arquivo, **não** contra malware rodando como o mesmo usuário.

Com senha mestra, a chave é derivada com Argon2id e embrulhada com XChaCha20-Poly1305. A senha pode ser adicionada/removida depois; a operação re-cifra o envelope e cria backup.

## 5. Automação e Termos da Riot

O login automatizado e a escrita cosmética usam APIs/UI locais do cliente. Isso pode contrariar os Termos de Serviço da Riot. O app não contorna captcha, 2FA ou anti-cheat; não injeta código no jogo; não garante que uma ação cosmética seja aceita. O usuário decide usar.

## 6. Resposta a incidentes

- Se a base local for exposta: troque a senha mestra, troque as senhas das contas fora do app, remova exportações/backups e rode `riftvault doctor`.
- Se o binário for suspeito: não execute; confira SHA-256 do release e reconstrua a partir do código.
- Relatos de segurança: abra uma issue privada no GitHub ou contate o mantenedor; não inclua senhas, tokens nem Riot IDs completos.
