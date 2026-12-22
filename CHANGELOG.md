# Changelog

All notable changes to Rayo. Format: [Keep a Changelog](https://keepachangelog.com/), versions: [SemVer](https://semver.org/).

**English** · [Español](#español)

## [0.5.0] — 2026-12-22

### Changed

- The **Agents** panel now ranks the AI you use most, by model or by app (Claude Code, Codex, OpenCode), over 24 h, 7 or 30 days, sorted by responses. It replaces the Claude Code usage tiles, the 5 h window bar and the per-model bars.

### Fixed

- OpenCode 2 no longer draws its own session tabs inside a Rayo pane. To keep them, set `"tabs": {"mode": "on"}` in OpenCode's `cli.json` (#18).
- The branch chip could still show the old branch after a very quick command; branch switches made outside the shell (an editor, an agent) are now picked up too (#10).

## [0.4.0] — 2026-12-09

### Fixed

- **Open** on a port in the Ports panel now opens it in the browser, and **Kill** works too: the card's own click area was swallowing the clicks of its buttons (#9).
- Switching branch from the branch chip (or with `git switch` / `git checkout` typed in the shell) now updates the chip; it used to keep showing the old branch until you changed folder (#10).
- The release again ships `rayo.exe.sha256`, so the in-app updater can install it (0.3.0 was published without it and the updater refused it).

## [0.3.0] — 2026-12-01

### Added

- **Side panel** with two tabs, docked on the right (it slides in and the terminals make room; drag its edge to resize):
  - **Ports**: the TCP ports your programs are listening on (dev servers, APIs…), one card each with **Open** (`http://localhost:<port>` in the browser) and **Kill** (ends that process). Refreshes every 2 s; Windows services are left out.
  - **Agents** (replaces the old popover): a card per running AI agent (click to jump to its pane), Claude Code usage as big-number tiles, a progress bar for the 5 h window and per-model bars.

### Fixed

- Apps opened from the terminal (`code .`, `notepad`, `start chrome`…) are no longer closed with the pane or the window, nor by the Ctrl+C clean-up. Only console programs (node, python…) are ended.
- The window no longer freezes for a moment when a command with a lot of output (npm install, long logs) finishes, and stays responsive while that output scrolls.

## [0.2.0] — 2026-11-23

### Security

- The in-app updater verifies the SHA-256 of the downloaded exe against `rayo.exe.sha256` from the release, and refuses releases without it.
- `install.ps1` verifies the same checksum (it only warns for v0.1.0, which predates the file).
- Releases are built with `--locked` and carry a build provenance attestation (`gh attestation verify`).
- Block marks carry a random per-session token, so program output (e.g. `cat` of a file with escape codes) can't fake the end of a block or change the shown folder.

### Fixed

- Resizing the window while a command runs (Claude Code, long builds…) no longer shifts the block: pieces of Rayo's internal command line no longer show up, and the first lines (e.g. the top of a table) are no longer cut off.
- A crash in one pane's I/O thread no longer takes down the whole window: locks survive it and the pane is closed.
- A shell that exits right after starting (wrong program or arguments, broken profile) stays open with its error and a message, instead of vanishing.
- The last output of a shell that exits is no longer lost.
- An invalid `config.toml` is copied to `config.invalid.toml` before anything can overwrite it, and Rayo says so.
- `config.toml` and the session are written atomically; settings are saved once a change settles, not on every frame of a slider drag.
- `history.txt` no longer grows forever: it is trimmed back to the last 5000 commands.
- Ctrl+Shift+V in the editor pastes at the cursor, not at the end.
- Agent detection no longer matches commands like `cd claude-notes`.
- Claude Code usage is read line by line (big logs) and only one scan runs at a time.
- Several tooltips (window buttons, update, close pane, shortcuts) were Spanish-only.
- Fonts are looked up in `%WINDIR%\Fonts`; Git Bash is also found in per-user installs.

### Added

- Closing a pane, tab or the window while a command runs asks first (Settings → Terminal → Confirm on close).
- Commands starting with a space are not saved to the history.
- Panics are written to `%APPDATA%\rayo\crash.log`.
- The exe has version information (Explorer → Properties → Details).
- End-to-end tests over a real ConPTY (PowerShell block with exit code, shell exit).
- **Ctrl+R** searches the history: every typed word must appear, newest first, in the completion list (Ctrl+R again moves down, Enter/Tab picks).
- **Ctrl+F** finds text in the output of finished blocks: Enter next, Shift+Enter previous, Esc closes. The match is selected, so Ctrl+C copies it.
- The taskbar flashes when a command of 10 s or more ends while Rayo isn't in front (Settings → Terminal → Notify when done).
- Frozen block output is capped at 200 000 rows in total per pane; the oldest blocks go first.

## [0.1.0] — 2026-11-23

First public release. A fast, lightweight terminal for Windows 10 (1809+) / 11, written in Rust. No AI built in and no account needed.

### Install

```
irm https://raw.githubusercontent.com/PabloGonSan8/rayo-terminal/main/install.ps1 | iex
```

Or download `rayo.exe` below and run it. Windows may show a SmartScreen warning because the exe isn't code-signed yet: click *More info → Run anyway*.

### Features

- **Command blocks** (PowerShell / pwsh): each command with its folder, git branch, output, exit status and duration. Right click a block to copy or edit it again.
- **Built-in editor**: Shift+Enter for multi-line commands, persistent history, Tab path completion, inline suggestions.
- **Command highlighting**: known commands (`claude`, `git`, `node`, `Get-ChildItem`…) are colored as you type.
- **Tabs and split panes**, resizable by dragging, with focus and zoom shortcuts. Shortcuts can be changed in Settings.
- **6 themes** (Rayo, Grafito, Nord, Gruvbox Dark, Solarized Dark, Claro), with an optional day/night theme switch.
- **AI agents panel**: lists the agents running in your panes (Claude Code, Codex, Gemini CLI…) and shows Claude Code usage estimated from local logs (5 h session, last 7 days, per model). Nothing is sent anywhere.
- **Works with TUIs**: vim, less, fzf and Claude Code get a full terminal view. Shift+Enter inserts a new line in Claude Code.
- **Real Ctrl+C**: interrupting also kills orphaned child processes, and closing a pane closes everything it started.
- **Session restore**: tabs, splits and folders come back when you reopen Rayo.
- **English and Spanish UI**: follows the Windows language, or set it in Settings → Appearance → Language.
- **Windows integration**: `rayo` on the PATH (`rayo C:\project`, `rayo -d C:\project`), **Open in Rayo** on folder right click, uninstall from Settings → Apps.
- **Auto-update**: Rayo tells you when a new version is out and installs it with one click.
- **Light on resources**: OpenGL rendering, about 75 MB of RAM and 0 % CPU when idle.

### Known limitations

- Windows only. Linux and macOS are not supported yet.
- Rayo can't be chosen as Windows 11's default terminal application.
- Command blocks need PowerShell. cmd, WSL and Git Bash run as a classic terminal.

---

## Español

## [0.5.0] — 2026-12-22

### Cambiado

- El panel de **Agentes** ahora muestra un ranking de la IA que más usas, por modelo o por aplicación (Claude Code, Codex, OpenCode), en 24 h, 7 o 30 días, ordenado por respuestas. Sustituye a las cifras de uso de Claude Code, la barra de la ventana de 5 h y las barras por modelo.

### Corregido

- OpenCode 2 ya no dibuja sus propias pestañas de sesión dentro de un panel de Rayo. Para conservarlas, pon `"tabs": {"mode": "on"}` en el `cli.json` de OpenCode (#18).
- El chip de rama aún podía mostrar la rama antigua tras un comando muy rápido; ahora también se detectan los cambios de rama hechos fuera de la shell (un editor, un agente) (#10).

## [0.4.0] — 2026-12-09

### Corregido

- **Abrir** en un puerto del panel de puertos ya lo abre en el navegador, y **Terminar** también funciona: la zona clicable de la tarjeta se comía los clics de sus botones (#9).
- Cambiar de rama desde el chip de rama (o con `git switch` / `git checkout` escrito en la shell) ya actualiza el chip; antes seguía mostrando la rama antigua hasta cambiar de carpeta (#10).
- La release vuelve a incluir `rayo.exe.sha256`, así que el actualizador integrado puede instalarla (la 0.3.0 salió sin él y el actualizador la rechazaba).

## [0.3.0] — 2026-12-01

### Añadido

- **Panel lateral** con dos pestañas, anclado a la derecha (entra deslizándose y las terminales le hacen sitio; arrastra su borde para cambiar el ancho):
  - **Puertos**: los puertos TCP en los que escuchan tus programas (servidores de desarrollo, APIs…), una tarjeta por puerto con **Abrir** (`http://localhost:<puerto>` en el navegador) y **Terminar** (cierra ese proceso). Se actualiza cada 2 s; los servicios de Windows no aparecen.
  - **Agentes** (sustituye al antiguo desplegable): una tarjeta por agente de IA en ejecución (clic para ir a su panel), el uso de Claude Code en tarjetas con cifras grandes, barra de progreso de la ventana de 5 h y barras por modelo.

### Arreglado

- Las aplicaciones abiertas desde la terminal (`code .`, `notepad`, `start chrome`…) ya no se cierran al cerrar el panel o la ventana, ni con la limpieza de Ctrl+C. Solo se terminan los programas de consola (node, python…).
- La ventana ya no se queda pillada un momento cuando termina un comando con mucha salida (npm install, logs largos), y sigue fluida mientras esa salida avanza.

## [0.2.0] — 2026-11-23

### Seguridad

- El actualizador comprueba el SHA-256 del exe descargado con el `rayo.exe.sha256` de la versión y rechaza las versiones que no lo traen.
- `install.ps1` comprueba la misma suma (con v0.1.0, que no la tiene, solo avisa).
- Las versiones se compilan con `--locked` y llevan una atestación de procedencia del build (`gh attestation verify`).
- Las marcas de bloque llevan un token aleatorio por sesión: la salida de un programa (p. ej. `cat` de un archivo con secuencias de escape) ya no puede fingir el final de un bloque ni cambiar la carpeta mostrada.

### Arreglado

- Redimensionar la ventana con un comando en marcha (Claude Code, compilaciones largas…) ya no descoloca el bloque: no aparecen trozos de la línea interna de Rayo ni se cortan las primeras líneas (p. ej. la parte de arriba de una tabla).
- Un fallo en el hilo de E/S de un panel ya no cierra la ventana entera: los bloqueos lo aguantan y se cierra solo ese panel.
- Un shell que se cierra nada más arrancar (programa o argumentos erróneos, perfil roto) se queda abierto con su error y un aviso, en vez de desaparecer.
- Ya no se pierde la última salida de un shell que termina.
- Un `config.toml` inválido se copia a `config.invalid.toml` antes de que nada lo sobrescriba, y Rayo avisa.
- `config.toml` y la sesión se escriben de forma atómica; los ajustes se guardan cuando el cambio se estabiliza, no en cada frame al arrastrar un deslizador.
- `history.txt` ya no crece sin límite: se recorta a los últimos 5000 comandos.
- Ctrl+Shift+V en el editor pega en el cursor, no al final.
- La detección de agentes ya no reconoce comandos como `cd claude-notes`.
- El uso de Claude Code se lee línea a línea (registros grandes) y solo corre un cálculo a la vez.
- Varias ayudas emergentes (botones de ventana, actualizar, cerrar panel, atajos) solo estaban en español.
- Las fuentes se buscan en `%WINDIR%\Fonts`; Git Bash también se encuentra en instalaciones por usuario.

### Añadido

- Cerrar un panel, una pestaña o la ventana con un comando en marcha pide confirmación (Ajustes → Terminal → Confirmar al cerrar).
- Los comandos que empiezan por espacio no se guardan en el historial.
- Los errores fatales se escriben en `%APPDATA%\rayo\crash.log`.
- El exe lleva información de versión (Explorador → Propiedades → Detalles).
- Tests de extremo a extremo sobre ConPTY real (bloque de PowerShell con código de salida, salida del shell).
- **Ctrl+R** busca en el historial: deben aparecer todas las palabras escritas, del más reciente al más antiguo, en la lista de autocompletado (Ctrl+R otra vez baja, Enter/Tab elige).
- **Ctrl+F** busca texto en la salida de los bloques terminados: Enter siguiente, Mayús+Enter anterior, Esc cierra. La coincidencia queda seleccionada, así que Ctrl+C la copia.
- La barra de tareas parpadea cuando termina un comando de 10 s o más y Rayo no está en primer plano (Ajustes → Terminal → Avisar al terminar).
- La salida guardada de los bloques tiene un tope de 200 000 filas en total por panel; se van primero los bloques más antiguos.

## [0.1.0] — 2026-11-23

Primera versión pública. Terminal rápida y ligera para Windows 10 (1809+) / 11, escrita en Rust. Sin IA integrada y sin cuentas.

### Instalar

```
irm https://raw.githubusercontent.com/PabloGonSan8/rayo-terminal/main/install.ps1 | iex
```

O descarga `rayo.exe` abajo y ábrelo. Windows puede mostrar un aviso de SmartScreen porque el exe todavía no está firmado: pulsa *Más información → Ejecutar de todas formas*.

### Novedades

- **Bloques de comandos** (PowerShell / pwsh): cada comando con su carpeta, rama de git, salida, estado y duración. Clic derecho en un bloque para copiarlo o editarlo de nuevo.
- **Editor propio**: Shift+Enter para comandos de varias líneas, historial que se guarda, Tab completa rutas y sugerencias mientras escribes.
- **Comandos en color**: los comandos conocidos (`claude`, `git`, `node`, `Get-ChildItem`…) se colorean mientras escribes.
- **Pestañas y paneles divididos**, que se redimensionan arrastrando, con atajos para mover el foco y maximizar. Los atajos se pueden cambiar en Ajustes.
- **6 temas** (Rayo, Grafito, Nord, Gruvbox Dark, Solarized Dark, Claro), con cambio opcional entre tema de día y de noche.
- **Panel de agentes de IA**: muestra los agentes que corren en tus paneles (Claude Code, Codex, Gemini CLI…) y el uso de Claude Code calculado a partir de los registros locales (sesión de 5 h, últimos 7 días, por modelo). No se envía nada a ningún sitio.
- **Funciona con programas de pantalla completa**: vim, less, fzf y Claude Code se ven en vista de terminal completa. Shift+Enter hace salto de línea en Claude Code.
- **Ctrl+C de verdad**: al interrumpir también se cierran los procesos que se quedan huérfanos, y al cerrar un panel se cierra todo lo que lanzó.
- **Restaurar sesión**: al volver a abrir Rayo vuelven las pestañas, las divisiones y las carpetas.
- **Interfaz en español e inglés**: sigue el idioma de Windows, o se elige en Ajustes → Apariencia → Idioma.
- **Integración con Windows**: `rayo` en el PATH (`rayo C:\proyecto`, `rayo -d C:\proyecto`), **Abrir en Rayo** en el clic derecho de las carpetas y desinstalación desde Configuración → Aplicaciones.
- **Actualización automática**: Rayo avisa cuando hay una versión nueva y la instala con un clic.
- **Consume poco**: renderizado OpenGL, unos 75 MB de RAM y 0 % de CPU en reposo.

### Limitaciones conocidas

- Solo Windows. Linux y macOS todavía no están soportados.
- Rayo no se puede elegir como aplicación de terminal predeterminada de Windows 11.
- Los bloques de comandos necesitan PowerShell. cmd, WSL y Git Bash funcionan como terminal clásica.

[0.5.0]: https://github.com/PabloGonSan8/rayo-terminal/releases/tag/v0.5.0
[0.4.0]: https://github.com/PabloGonSan8/rayo-terminal/releases/tag/v0.4.0
[0.3.0]: https://github.com/PabloGonSan8/rayo-terminal/releases/tag/v0.3.0
[0.2.0]: https://github.com/PabloGonSan8/rayo-terminal/releases/tag/v0.2.0
[0.1.0]: https://github.com/PabloGonSan8/rayo-terminal/releases/tag/v0.1.0
