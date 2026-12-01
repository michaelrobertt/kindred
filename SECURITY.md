# Segurança — KINDRED 0.3.0

> **Status:** documento da versão **0.3.0** (2026-12-01). O produto **não foi auditado** por terceiros. As afirmações abaixo descrevem o código e os testes desta versão; não são garantia de segurança. Limites e riscos residuais são explícitos.
>
> O KINDRED é um app desktop Tauri, local, sem telemetria e sem servidor. O ativo principal é a credencial Riot (usuário + senha) e a senha mestra que protege a base local. O adversário mais difícil considerado é **malware rodando como o mesmo usuário do Windows**: ACL, DPAPI e criptografia em repouso não vencem esse adversário.

## 1. Modelo de ameaças em resumo

| Ativo | Proteção atual | Limite |
|---|---|---|
| Usuário/senha Riot | Base local cifrada; senha nunca logada; `SecretString` com Debug redigido e zeroize no drop; IPC não devolve a senha | Texto claro em memória enquanto desbloqueado; keylogger/malware no mesmo usuário |
| Senha mestra | Nunca persistida em claro; opcionalmente DPAPI em `remember.bin` | O fluxo de desbloqueio oferece lembrar; medir a reabertura completa em outro Windows antes de tratar como garantia |
| Chave derivada | Argon2id; `VaultKey` com zeroize no drop | Buffers intermediários de serialização não são todos zerados |
| Conteúdo da base local | XChaCha20-Poly1305, nonce aleatório, header autenticado como AAD | Não auditado; parâmetros de KDF não calibrados para hardware específico |
| Chave sem senha mestra | 32 bytes aleatórios, embrulhados por DPAPI do usuário atual | DPAPI não protege contra o mesmo usuário; cópia em outra máquina falha |
| Backups | Cifrados; ACL restrita na rotação e no comando `backup` | Pasta de dados não tem DACL própria; cópias manuais ficam fora do controle |
| Lockfile / Basic da LCU | Lido do lockfile, mantido em memória, header temporário, zeroize no Drop | Legível por outro processo do mesmo usuário |
| Cookie `tdid` / tokens de sessão da Riot | **Não lidos, copiados ou armazenados** | Outros apps locais podem lê-los |
| PUUID | Apenas SHA-256 persistido | O PUUID bruto transita em memória na resposta da LCU |
| Exportações | Omissão de segredos por padrão; CSV anti-fórmula; escrita atômica + ACL | Exportação com segredos é **texto claro**; ACL não é cifra |
| Clipboard | Cópia explícita de usuário ou senha; limpeza após N segundos; só limpa se o conteúdo ainda for o valor copiado | Histórico do Windows/Recall; outros apps podem ler enquanto exposto |
| WebView | CSP restritiva; sem JS inline; assets locais; `connect-src` apenas IPC | WebView2 é componente do Windows e não é auditado por este projeto |

**Fora de escopo / risco residual:** SO comprometido, administrador local/SYSTEM, rootkit, keylogger, captura de tela, malware no mesmo usuário, comprometimento da Riot/Vanguard, MITM no TLS do cliente oficial, memória forense, hibernação/swap, histórico de clipboard de terceiros, Windows Recall, backups antigos, cópias em nuvem e o usuário exportando segredos deliberadamente.

## 2. Base local cifrada

- **KDF:** Argon2id, salt aleatório de 16 bytes. Defaults: `m=64 MiB`, `t=3`, `p=1`; limites validados antes de derivar.
- **Cifra:** XChaCha20-Poly1305, chave de 32 bytes, nonce aleatório de 24 bytes por gravação. O AAD amarra formato, versão, KDF e salt; alterar o header invalida a abertura.
- **Envelope:** JSON versionado com `format`, `version`, `kdf`, `cipher`, ciphertext e timestamps. Versão desconhecida é rejeitada.
- **Modo sem senha mestra:** o payload continua cifrado; uma chave aleatória de 32 bytes é embrulhada com DPAPI do usuário atual. Isso protege contra outro usuário Windows e contra cópia simples do arquivo, **não** contra malware do mesmo usuário.
- **Senha mestra opcional:** pode ser adicionada, trocada ou removida depois; a operação re-cifra a chave e cria backup.
- **Disco:** arquivo temporário exclusivo no mesmo diretório, `sync_all`, rename e remoção do temporário em caso de erro. Backup antes de sobrescrever; rotação mantém gerações anteriores.
- **Memória:** `SecretString` e `VaultKey` implementam `ZeroizeOnDrop`; o cliente LCU limpa a senha no Drop; a autenticação Basic é montada em `Zeroizing`.

## 3. ACL do Windows

`src/platform/windows_acl.rs` define uma DACL protegida, sem herança, concedendo acesso somente ao SID do usuário atual, e aplica com `SetNamedSecurityInfoW`. É usada ao criar/salvar a base local, trocar a senha, gravar `remember.bin`, rotacionar backups, no comando `backup` e em exportações.

Limitações: a **pasta** de dados não recebe DACL restritiva; o arquivo é restringido depois de criado/renomeado, então existe uma janela curta entre criação e restrição. A ACL não cifra, não impede cópia/movimentação e não vence um administrador local.

## 4. DPAPI e “lembrar neste dispositivo”

O módulo `remember` grava `[versão=1][blob DPAPI]` em `remember.bin`, com `CryptProtectData` no escopo do usuário atual, entropia fixa `riftvault-remember-v1` e `CRYPTPROTECT_UI_FORBIDDEN`. A leitura valida a versão e descriptografa com `CryptUnprotectData`.

**Importante:** o desbloqueio oferece “Lembrar neste dispositivo” e o backend tenta `remember::load` ao iniciar. A reabertura completa após fechar o app **ainda não foi medida** nesta revisão; trate como conveniência parcial, não como recuperação de senha.

## 5. LCU

- A base URL é sempre `https://127.0.0.1:<porta do lockfile>`; não há proxy nem encaminhamento para a rede.
- O certificado self-signed é aceito no cliente HTTP dedicado à LCU. A URL é fixa em loopback e construída a partir do lockfile, mas a configuração é mais ampla do que “aceitar só 127.0.0.1”; deve ser revista.
- A senha do lockfile vai em header Basic temporário e não é logada. O lockfile é validado por formato, PID vivo e resposta HTTP antes do uso. Lockfile stale é rejeitado.
- A UI consulta a LCU por HTTP em polling; **não há WebSocket** nesta versão. A detecção de cliente considera qualquer resposta HTTP local como API viva (um 404 ainda é uma LCU autenticada), evitando falso “cliente fechado”.
- Respostas são limitadas em tamanho; erros não incluem tokens nem credenciais.

## 6. Automação (login e seleção)

O módulo `src/login/` usa UI Automation/teclado, sem injetar código no cliente:

- **Descoberta:** exige janela de classe `Chrome_WidgetWin_1` com nome “Riot Client”; valida o caminho do executável.
- **Foco:** restaura a janela, chama `SetForegroundWindow`, confere `GetForegroundWindow` e, por campo, `SetFocus` + `has_keyboard_focus`.
- **Digitação:** a senha não é lida de volta; o valor do usuário é conferido e o comprimento da senha é validado. Scancode é o caminho padrão; Unicode e clipboard são fallbacks. O clipboard é **opt-in** e limpo depois.
- **Aborto:** hotkey global `Ctrl+Alt+Shift+Q` interrompe a automação. `--dry-run` valida o plano sem digitar.
- **Limite:** uma tentativa real bem-sucedida foi medida, sem captcha/2FA. Captcha, 2FA, “Are you still there?”, DPI >100% e variações de layout **não foram medidos**.

A automação de pick/ban usa apenas endpoints da LCU (PATCH do campeão e POST de confirmação), sem injetar teclado ou mouse no cliente. A trava mestre é local; o padrão é **Pick + confirmar**, o hover é opcional e a confirmação só ocorre no turno do jogador. A seleção real ainda não foi medida.

## 7. Tauri, CSP e segredos no frontend

- A janela carrega apenas assets locais embutidos; não há CDN, fonte remota, analytics ou crash reporter. A checagem de atualizações usa a API pública do GitHub, pelo backend Rust, e só é feita ao abrir **Sobre** ou clicar em **Verificar agora**.
- A CSP permite script apenas de `'self'`; não há JavaScript inline. Estilos inline são permitidos para a lista virtualizada e prévias.
- O frontend recebe dados de exibição, nunca a senha de uma conta depois de gravada. Senhas de conta/mestre cruzam o IPC somente para autenticar, criar ou editar, e são `Zeroizing` no lado Rust.
- Erros de IPC são mensagens curtas; não incluem senhas, tokens, lockfile, PUUID ou Riot ID completo.

## 8. Testes e limites

Passaram: `cargo fmt --all --check`, `cargo clippy --all-targets --all-features -- -D warnings` (raiz e Tauri), `cargo test` (65 unitários + 1 integração de strings), `node --check ui/app.js`. O instalador NSIS é gerado pelo build de release; instalação, atalho e desinstalação são verificados antes da publicação.

Não há auditoria externa, teste de penetração, fuzzing contínuo, cobertura publicada ou teste de DPI 150%/200%. O teste de strings do binário reduz o risco de marcadores óbvios de segredo, mas não prova ausência de segredos em memória.

## 9. Reportar

Abra uma issue privada no GitHub ou contate o mantenedor. **Não** inclua senhas, tokens, lockfile, PUUID ou Riot IDs completos. Se a base local for exposta, troque a senha mestra, troque as senhas das contas fora do app, remova exportações/backups e rode `riftvault doctor`.
