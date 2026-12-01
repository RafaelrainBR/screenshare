# Migração da UI desktop: iced → Rune

Objetivo e regras: `rune-migration-goal.md` (fora do repositório, na sessão que iniciou o loop).
Este arquivo é o estado do loop: cada iteração lê, avança uma fatia e atualiza.

## Progresso

- [x] 1. Avaliação do texto (PORTÃO 1)
  - [x] Snapshots headless dos 10 modos de `FontSmoothing`, sala e entrada, a 1266×753 e escala 1.
  - [x] Página de comparação: https://claude.ai/artifact/HNrh9SVBX8AuTHPpR7dvTR
  - [x] `.exe` release do protótipo (barra que troca o modo ao vivo).
  - [x] Escolha do usuário (01/12/2026): **`DirectWrite`**, definido só em `smoothing()` (`src/main.rs`).
- [ ] 2. Medição de viabilidade
  - [ ] CPU desenhando vídeo 1080p60 recebido (iced × Rune, mesmo vídeo sintético)
  - [ ] Tamanho do executável release (limite: iced + 10 MB)
  - [ ] Windows 10 sem GPU dedicada (WARP / renderizador de software)
  - [ ] Bandeja, `screenshare://`, instância única, autostart, updater
- [~] 3. Casca do app (janela, estado, motor, tick, bandeja, protocolo, updater; entrar numa sala real)
  - [x] Motor como dependência: `desktop-native` com `default-features = false` (o iced virou a
    feature padrão `iced`, exigida só pelo binário do iced). Sem iced no `Cargo.lock` do Rune.
  - [ ] "Entrar" inicia `run_controlled_with_ui` e a sala mostra o estado real
- [ ] 4. Telas: join, room + dock, video, wizard, panel + profile, permission, feedback, motion
- [ ] 5. Paridade e troca (PORTÃO 2)

## Próximo passo

Ligar o botão "Entrar" ao motor (`run_controlled_with_ui`, como `main.rs` do iced faz em
`connect`), com a lista de pessoas e a conversa vindas do `SessionView`. Com o motor de fato
chamado, medir o executável release (o linker descarta o motor enquanto nada o usa).

## Números

| Medida | iced | Rune | Observação |
|---|---|---|---|
| Executável release (protótipo, sem motor) | — | 27,6 MB | só a UI |
| Executável publicado (v1.0.9, portátil) | 45,9 MB | — | iced + motor; o Rune com motor mede depois da ligação |

## Problemas abertos

- (nenhum)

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
- O motor entra no Rune sem o iced: `desktop-native = { path, default-features = false }`. O
  build precisa de `CUDA_PATH=C:/cuda` (NVENC), como o iced.
- `[patch.crates-io]` do Rune só vale na raiz do workspace: `desktop-rune/` é um workspace próprio.
