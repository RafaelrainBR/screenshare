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
  - [x] CPU desenhando vídeo 1080p60 recebido (iced × Rune, mesmo vídeo sintético)
  - [x] Tamanho do executável release (limite: iced + 10 MB)
  - [x] Windows 10 sem GPU dedicada (WARP / renderizador de software)
  - [x] Bandeja, `screenshare://`, instância única, autostart, updater (01/12, numa área de
    trabalho escondida, `APPDATA` numa pasta temporária, registro restaurado após cada teste):
    - link `screenshare://?roomId=…` abre o app e entra numa sala real do servidor de produção;
    - segunda instância com outro link sai com código 0, a primeira mostra "Saia da sala para
      entrar em …";
    - o protocolo é registrado em `HKCU\Software\Classes\screenshare` (achado: o iced registrava
      num caminho sem as barras desde o `411aee4`; corrigido em `startup.rs`, `feb0313`);
    - `--autostart` com autostart ligado reentra na sala salva só na bandeja; sem sala, mostra a
      janela, como o iced;
    - com `SENTRY_RELEASE=native-v1.0.0` o updater acha a 1.0.9 e, com a janela aberta, só avisa;
    - a bandeja instala (`has_tray`). Os cliques nela não foram testados (exigiriam a tela).
- [x] 3. Casca do app (janela, estado, motor, tick, bandeja, protocolo, updater; entrar numa sala real)
  - [x] Motor como dependência: `desktop-native` com `default-features = false` (o iced virou a
    feature padrão `iced`, exigida só pelo binário do iced). Sem iced no `Cargo.lock` do Rune.
  - [x] `src/app.rs` traduz o `main.rs` do iced (Message, update, Task → `Effect`s, timers no
    `poll`); `src/main.rs` é a casca (despacho, efeitos de janela, bandeja, instância única,
    `screenshare://`, updater, telemetria, autostart) reaproveitando os módulos do iced por `#[path]`.
  - [x] `src/window.rs`: moldura, sempre no topo, botão na barra de tarefas e posição do painel
    por Win32 na nossa janela (o Rune não muda isso em tempo de execução).
  - [x] Entrar numa sala real com o servidor (link, área escondida; ver passo 2)
- [x] 4. Telas: join, room + dock, video, wizard, panel + profile, permission, feedback, motion
  - 14 cenas headless (`--scene`): join, room, room-video, dock-share-menu, dock-output,
    peer-menu, wizard, wizard-advanced, permission, leave-confirm, feedback, panel, floating, notice.
  - 5 testes de interação no `Runtime` headless (entrar, microfone, menu do share, fonte, trilho).
- [x] 5. Paridade: snapshots lado a lado, diferenças corrigidas
- [ ] 6. Troca (PORTÃO 2, aprovado em 01/12/2026 como RC fechado)
  - [ ] `native-v2.0.0-rc.1`: pré-release só para Windows, instalada à mão por quem quiser testar.
  - [ ] Uma semana de uso, acompanhando no Sentry (`screenshare-native`, release `native-v2.0.0-rc.*`).
  - [ ] `native-v2.0.0` a partir desta branch, que o updater entrega a todos.

## Branches e releases

- `rune` sai do `master` e carrega o Rune até a 2.0. O `master` segue com o iced (1.0.x).
- Correção que serve aos dois vai primeiro ao `master` (PR) e depois entra aqui com
  `git merge origin/master`. Correção só do Rune entra direto aqui.
- A tag é criada nesta branch. O `release-native.yml` builda o `desktop-rune` quando a tag tem
  essa pasta (só Windows; sem build de macOS).
- Uma tag com sufixo (`-rc.N`) vira pré-release. O updater nunca a oferece. Quem instala o RC
  conta como logo abaixo da versão final (`updater::running`) e recebe a 2.0.0 sozinho.
- Para voltar atrás depois da 2.0: publicar uma 2.0.1 a partir do `master` (iced).
- macOS continua no iced. Antes da 2.0 final, decidir o que a tag 2.0.0 entrega no Mac: hoje
  ela não tem asset de macOS, e o updater do Mac só mostraria a página do release.

## Próximo passo

Publicar a `native-v2.0.0-rc.1` e acompanhar no Sentry. Página do PORTÃO 2:
https://claude.ai/artifact/LU9E2gBdPyYzjadU4hRhbz

## Números

| Medida | iced | Rune | Observação |
|---|---|---|---|
| Executável release (protótipo, sem motor) | — | 27,6 MB | só a UI |
| Executável publicado (v1.0.9, portátil) | 45,9 MB | — | build do CI |
| Executável release local, mesmo perfil (`line-tables-only`) | 42,1 MB | 52,0 MB | +9,9 MB; sem Inter embutida, hunspell e Ogg do Rune |
| CPU, sala com vídeo 1080p60 recebido (média de 3 rodadas alternadas) | ~12,2 % | ~9,9 % | % de um núcleo; os dois a ~60 quadros/s |
| Custo por quadro do Rune (update + encode) | — | 0,65 + 0,65 ms | era 2,1 + 1,5 ms com o tick a 60 Hz |
| Conversão I420 → NV12 1080p (CPU) | — | 0,49 ms | `nv12_cost_1080p`, teste ignorado |
| WARP, vídeo 1080p60 recebido (janela real, área escondida) | — | ~12 quadros/s | tudo em software; `WGPU_ADAPTER_NAME="Microsoft Basic Render Driver"` |

Como medir (local, fora do commit): os dois apps num modo `SS_BENCH` que abre a sala de exemplo e
injeta um I420 1920×1080 a 60 Hz em `surface.latest`, lançados numa área de trabalho Win32
escondida (`CreateDesktopW` + `STARTUPINFO.lpDesktop`, `SW_SHOWNOACTIVATE`): nada aparece na tela do
usuário nem pega o foco. CPU por `GetProcessTimes` em 20 s após 6 s de aquecimento. A carga da
máquina varia muito entre rodadas: compare só rodadas alternadas.

## Problemas abertos

- No WARP, o `NativeSurface` do Rune perde o device GPU ao desenhar qualquer vídeo (NV12 ou BGRA;
  com ou sem DXBC). Contorno no app: sem GPU de hardware (DXGI), o vídeo vai por `Pixels` com
  I420→RGBA na CPU, pela metade da resolução acima de 1280 px (`ui/video.rs`). Vale reportar ao
  Rune; um GPU de hardware que o Rune abandona após perdas repetidas ainda usa o `NativeSurface`.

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
- O Rune não desenha janela coberta, minimizada ou fora da tela (`platform/win32/occlusion.rs`),
  mas desenha numa área de trabalho escondida: é o caminho para medir sem aparecer na tela.
- `poll` que devolve `true` reconstrói a view. O vídeo não precisa disso: `NativeSurface` acorda a
  janela sozinho. Quadros entram a 60 Hz em `take_frames` (true só no primeiro quadro de um
  tile); o `Tick` completo fica a 10 Hz, ou 60 Hz só enquanto há animação.
- `rune` com `default-features = false` e as features de volta uma a uma; nada de `rune-x/feat`
  na lista (só features do próprio `rune`).
- Forçar o WARP: `WGPU_ADAPTER_NAME="Microsoft Basic Render Driver"`. `RUNE_GPU_LOG=1` imprime o
  adaptador escolhido (headless, no stderr).
- Testes da casca sem tocar a instalação do usuário: `APPDATA` numa pasta temporária, o evento de
  instância única com outro nome (patch local em `startup.rs`, fora do commit), e o registro
  (protocolo, `Run`) lido antes e restaurado depois de cada teste.
- O updater de build local não verifica nada: só com `SENTRY_RELEASE=native-vX.Y.Z` na compilação.
  Com versão antiga e janela oculta ou `--autostart`, ele instala sozinho: nunca teste assim.
