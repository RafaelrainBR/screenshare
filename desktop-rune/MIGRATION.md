# Migração da UI desktop: iced → Rune

Objetivo e regras: `rune-migration-goal.md` (fora do repositório, na sessão que iniciou o loop).
Este arquivo é o estado do loop: cada iteração lê, avança uma fatia e atualiza.

## Progresso

- [~] 1. Avaliação do texto (PORTÃO 1)
  - [x] Snapshots headless dos 10 modos de `FontSmoothing`, sala e entrada, a 1266×753 e escala 1.
  - [x] Página de comparação: https://claude.ai/artifact/HNrh9SVBX8AuTHPpR7dvTR
  - [x] `.exe` release do protótipo (barra que troca o modo ao vivo).
  - [ ] Escolha do usuário. Até lá: `DirectWrite`, definido só em `smoothing()` (`src/main.rs`).
- [ ] 2. Medição de viabilidade
  - [ ] CPU desenhando vídeo 1080p60 recebido (iced × Rune, mesmo vídeo sintético)
  - [ ] Tamanho do executável release (limite: iced + 10 MB)
  - [ ] Windows 10 sem GPU dedicada (WARP / renderizador de software)
  - [ ] Bandeja, `screenshare://`, instância única, autostart, updater
- [ ] 3. Casca do app (janela, estado, motor, tick, bandeja, protocolo, updater; entrar numa sala real)
- [ ] 4. Telas: join, room + dock, video, wizard, panel + profile, permission, feedback, motion
- [ ] 5. Paridade e troca (PORTÃO 2)

## Próximo passo

Passo 2: medir o tamanho do executável release (Rune × iced) e montar a medição de CPU com vídeo
sintético 1080p60 nos dois.

## Números

| Medida | iced | Rune | Observação |
|---|---|---|---|
| Executável release (protótipo, sem motor) | — | 27,6 MB | o iced com motor ainda não foi medido no mesmo perfil |

## Problemas abertos

- Texto claro em fundo escuro sai mais encorpado que no iced nos modos com gama do Chrome.
  Não é a face SemiBold (0 pixels de diferença sem ela). Decide no PORTÃO 1.

## Lições

- `AppSpec` recebe `scenes` no literal da struct (`AppSpec { scenes, ..AppSpec::new(..) }`);
  não existe `App::scenes`.
- O init e funções passadas ao `AppSpec` são `fn`, não closures que capturam.
- Texto que precisa quebrar dentro de uma bolha: `.wrap().shrink()` no texto e `.shrink()` na
  bolha, senão estoura a coluna.
- Snapshot headless: `desktop-rune.exe --snap x.png [--scene room] --scale 1 --size 1266x753`,
  com `SS_TEXT=<modo>` para escolher o modo. Não abre janela nem rouba foco.
- `--snap`/`--scene` só funcionam em build debug (ou com a feature `tooling` do Rune). Um
  release ignora os argumentos e **abre a janela normal**: nunca rode o release com `--snap`.
- `[patch.crates-io]` do Rune só vale na raiz do workspace: `desktop-rune/` é um workspace próprio.
