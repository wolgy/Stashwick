# Stashwick

[![CI](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml/badge.svg)](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml)

[English](README.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · **Español** · [Français](README.fr.md) · [Deutsch](README.de.md)

Un cliente Git para trabajar con muchos repositorios y árboles de trabajo a la vez, con herramientas al estilo JetBrains. Gratuito y de código abierto. Pensado para usarse junto a un editor con poco soporte de Git, como Zed, Helix o Neovim.

<img src="media/worktree.svg" alt="Un árbol de trabajo de principio a fin: crearlo, revisarlo, hacer squash en master y eliminarlo" width="100%">

**Muchos repositorios, una ventana.** Cada repositorio del espacio de trabajo, con sus árboles de trabajo debajo, muestra su rama, sus cambios y los commits por delante/por detrás. Haz fetch o pull de todos a la vez; los pulls solo hacen fast-forward.

![El resumen del espacio de trabajo: tres repositorios y dos árboles de trabajo, uno detenido en un merge](media/overview.png)

**Un árbol de trabajo por tarea.** Créalo con tus archivos `.env` copiados, revisa lo que cambió archivo por archivo y luego intégralo con merge, squash o rebase y elimínalo. Útil para ejecutar varios agentes de programación en paralelo.

![Revisión de un árbol de trabajo: sus commits y los archivos cambiados desde que se bifurcó, marcados al leerlos](media/review.png)

**Herramientas al estilo JetBrains.** Prepara líneas sueltas, resuelve conflictos en una herramienta de merge a 3 vías, explora el registro con su árbol de ramas y su grafo, y ve el historial de cualquier línea.

![La herramienta de merge a 3 vías con un conflicto en la documentación de git](media/merge-tool.png)

**Editar el historial sin dañar la rama compartida.** Squash de commits no adyacentes, fixup o reword de commits antiguos, rebase interactivo. Los commits que ya están en la rama principal del remoto nunca se reescriben, y un force push solo se hace si el remoto sigue como lo viste por última vez.

![Rebase interactivo: un fixup movido debajo del commit que corrige](media/rebase.png)

**Tu propio git.** Ejecuta el `git` que tienes instalado, así que tu configuración, tus claves SSH, tus credential helpers, tus hooks y tu firma funcionan como siempre. Sin cuenta, sin telemetría.

Todas las funciones y atajos de teclado: **[guía de usuario](guide/README.md)** (en inglés).

## Instalación

Descárgalo desde [Releases](https://github.com/wolgy/Stashwick/releases) (2–5 MB):

| macOS | Windows | Linux |
|---|---|---|
| `.dmg` (Apple Silicon, Intel) | `.msi` o `-setup.exe` | `.deb`, `.rpm` o `.AppImage` |

- **Necesita `git` 2.36 o posterior** en tu PATH. Ubuntu 22.04 trae la 2.34: instala una más reciente desde el PPA `git-core`.
- **Aún no está firmado.** En macOS, haz clic derecho en la app → *Abrir* (o ejecuta una vez `xattr -cr /Applications/Stashwick.app`). En Windows, haz clic en *Más información → Ejecutar de todas formas*.
- **Desde un terminal:** `stashwick .` abre el repositorio en el que estás ([configuración por plataforma](guide/README.md#command-line)).

Para compilarlo tú mismo, consulta [CONTRIBUTING.md](CONTRIBUTING.md). Licencia: GPL-3.0-only.
