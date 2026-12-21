# Stashwick

[![CI](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml/badge.svg)](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml)

[English](README.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · **Español** · [Français](README.fr.md) · [Deutsch](README.de.md)

Un cliente Git de escritorio gratuito y de código abierto para trabajar con muchos repositorios y árboles de trabajo a la vez, con herramientas Git al estilo de los IDE de JetBrains. Úsalo junto a un editor con soporte básico de Git (Zed, Helix, Neovim…).

- **Muchos repos y árboles de trabajo en una sola ventana.** La barra lateral lista cada repo de tu espacio de trabajo con sus árboles de trabajo vinculados debajo, cada uno con su rama, sus cambios y los commits por delante/por detrás. Crea, abre, bloquea, mueve y elimina árboles de trabajo desde la app.
- **Herramientas Git al estilo JetBrains.** Prepara líneas o hunks sueltos, explora el grafo de commits, resuelve conflictos en una herramienta de merge a 3 vías, haz squash de commits (incluso no adyacentes) y cambia de rama desde una ventana emergente con búsqueda.
- **Sin cuenta, sin suscripción, sin telemetría.** GPL-3.0. Ejecuta tu `git` instalado, así que tu configuración, tus claves SSH, tus credential helpers, tus hooks y tu firma siguen funcionando como siempre.

Construido con Tauri 2 (Rust) y Svelte 5. El instalador pesa unos 2–5 MB.

## Lo más destacado

- **Un espacio de trabajo para muchos repositorios.** Fetch All / Pull All (solo fast-forward; lo arriesgado se omite), un resumen de lo que requiere atención y secciones para espacios de trabajo grandes.
- **Un árbol de trabajo por tarea, de principio a fin.** Créalo con tus archivos `.env` copiados; revisa todo lo que cambió desde que se bifurcó, archivo por archivo, marcando lo que ya leíste; intégralo con un merge, squash o rebase y elimina el árbol de trabajo y la rama. Pensado para ejecutar varios agentes de programación en paralelo.
- **Reescribe el historial sin miedo.** Squash de commits no adyacentes, fixup en un commit anterior, rebase interactivo sin editor, deshacer commit; los commits que ya están en la rama principal compartida se rechazan.
- **Pushes que se explican.** Un push rechazado muestra los commits que te faltan y quién los escribió; un force push queda fijado a lo que viste y nunca va a una rama protegida.
- Además: preparar líneas y hunks sueltos, herramienta de merge a 3 vías, diffs por palabras y de imágenes, blame con historial de líneas, un grafo de commits como el de IntelliJ IDEA con enlaces `#123` y de tu gestor de incidencias, pull requests desde el menú de una rama, `stashwick .` desde un terminal, 7 idiomas.

Todo lo que hace, por áreas y con los atajos de teclado: **[guía de uso](guide/README.md)** (en inglés).

## Instalación

Descarga el instalador para tu plataforma desde la página de [Releases](https://github.com/wolgy/Stashwick/releases):

- **macOS**: `.dmg` (Apple Silicon e Intel)
- **Windows**: `.msi` o `-setup.exe`
- **Linux**: `.deb`, `.rpm` o `.AppImage`

Stashwick necesita tener `git` 2.36 o posterior instalado y en tu PATH (Ubuntu 22.04 trae la 2.34: instala una más reciente desde el PPA `git-core`). Con un git más antiguo avisa al arrancar, y los árboles de trabajo no se muestran.

Las compilaciones aún no están firmadas, así que en el primer arranque:

- **macOS** puede decir que la app "está dañada" o "no se puede abrir". Haz clic derecho en la app → *Abrir*, o ejecuta una vez `xattr -cr /Applications/Stashwick.app`.
- **Windows** SmartScreen: haz clic en *Más información → Ejecutar de todas formas* (More info → Run anyway).

Para compilarlo tú mismo, consulta [CONTRIBUTING.md](CONTRIBUTING.md).

### Línea de comandos

Cómo tener el comando `stashwick` en cada plataforma: [guía de uso → Command line](guide/README.md#command-line) (en inglés).

```sh
stashwick .               # the repository you are in (any folder or file inside it)
stashwick ~/code/api      # another one
stashwick                 # same as `stashwick .`
```

## Licencia

GPL-3.0-only. Consulta [LICENSE](LICENSE).
