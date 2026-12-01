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
- [x] 3. Casca do app (janela, estado, motor, tick, bandeja, protocolo, updater; entrar numa sala real)
  - [x] Motor como dependência: `desktop-native` com `default-features = false` (o iced virou a
    feature padrão `iced`, exigida só pelo binário do iced). Sem iced no `Cargo.lock` do Rune.
  - [x] `src/app.rs` traduz o `main.rs` do iced (Message, update, Task → `Effect`s, timers no
    `poll`); `src/main.rs` é a casca (despacho, efeitos de janela, bandeja, instância única,
    `screenshare://`, updater, telemetria, autostart) reaproveitando os módulos do iced por `#[path]`.
  - [x] `src/window.rs`: moldura, sempre no topo, botão na barra de tarefas e posição do painel
    por Win32 na nossa janela (o Rune não muda isso em tempo de execução).
  - [ ] Entrar numa sala real com o servidor (só testado headless com dados falsos)
- [x] 4. Telas: join, room + dock, video, wizard, panel + profile, permission, feedback, motion
  - 14 cenas headless (`--scene`): join, room, room-video, dock-share-menu, dock-output,
    peer-menu, wizard, wizard-advanced, permission, leave-confirm, feedback, panel, floating, notice.
  - 5 testes de interação no `Runtime` headless (entrar, microfone, menu do share, fonte, trilho).
- [ ] 5. Paridade e troca (PORTÃO 2)

## Próximo passo

Medições do PORTÃO 2: tamanho do release com o motor, CPU com vídeo 1080p60, WARP, e
bandeja/protocolo/instância única/updater; depois a página iced × Rune de todas as telas.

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
- O libwebrtc pré-compilado usa CRT estático (/MT): `desktop-rune/.cargo/config.toml` liga
  `+crt-static`, senão o link falha com LNK2038.
- Um fundo de modal (`pin` em tudo + `modal_trap`) precisa ser `col()`, não `el()`: o `el`
  não centraliza o filho e o modal fica no canto.
- `TextEdit` implementa `Drop`: não dá para mover `.text`; clone e chame `clear()`.
- `scroll_x()` não recebe argumento; `pixels_fit` e `native_surface` pedem `SurfaceFit`.
- Vídeo: `NativeSurface::push_bytes` com NV12 (BT.601) exige largura e altura pares; o
  conversor corta a última linha/coluna ímpar.
- `rune::Color` é linear: os tokens sRGB do tema passam por `srgb_decode`.
