# Stashwick

[![CI](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml/badge.svg)](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml)

[English](README.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Français](README.fr.md) · **Deutsch**

Ein Git-Client, mit dem du in vielen Repositories und Worktrees gleichzeitig arbeitest, mit Werkzeugen im JetBrains-Stil. Kostenlos und quelloffen. Gedacht als Begleiter zu einem Editor mit wenig Git-Unterstützung, etwa Zed, Helix oder Neovim.

<img src="media/worktree.svg" alt="Ein Worktree von Anfang bis Ende: anlegen, prüfen, in master squashen, entfernen" width="100%">

**Viele Repositories, ein Fenster.** Jedes Repository des Workspace zeigt mit seinen Worktrees darunter Branch, Änderungen und Ahead/Behind. Hole oder ziehe alle auf einmal; Pulls machen nur Fast-Forward.

![Die Workspace-Übersicht: drei Repositories und zwei Worktrees, einer in einem Merge angehalten](media/overview.png)

**Ein Worktree pro Aufgabe.** Lege ihn mit kopierten `.env`-Dateien an, prüfe seine Änderungen Datei für Datei, bring ihn dann per Merge, Squash oder Rebase ein und entferne ihn. Praktisch, um mehrere Coding-Agents parallel arbeiten zu lassen.

![Review eines Worktrees: seine Commits und die seit der Abzweigung geänderten Dateien, als gelesen abgehakt](media/review.png)

**Werkzeuge im JetBrains-Stil.** Einzelne Zeilen stagen, Konflikte in einem 3-Wege-Merge-Tool lösen, das Log mit Branch-Baum und Graph durchsuchen und die Historie beliebiger Zeilen sehen.

![Das 3-Wege-Merge-Tool bei einem Konflikt in der Dokumentation von git](media/merge-tool.png)

**Historie bearbeiten, ohne dem gemeinsamen Branch zu schaden.** Nicht benachbarte Commits squashen, alte Commits per Fixup oder Reword ändern, interaktiv rebasen. Commits, die schon auf dem Hauptbranch des Remotes liegen, werden nie umgeschrieben, und ein Force-Push geht nur durch, wenn das Remote noch so ist, wie du es zuletzt gesehen hast.

![Interaktiver Rebase: ein Fixup unter den Commit verschoben, den er korrigiert](media/rebase.png)

**Dein eigenes git.** Stashwick ruft dein installiertes `git` auf, daher funktionieren Konfiguration, SSH-Schlüssel, Credential-Helper, Hooks und Signierung wie gewohnt. Kein Konto, keine Telemetrie.

Alle Funktionen und Tastenkürzel: **[Benutzerhandbuch](guide/README.md)** (Englisch).

## Installation

Lade es von [Releases](https://github.com/wolgy/Stashwick/releases) herunter (2–5 MB):

| macOS | Windows | Linux |
|---|---|---|
| `.dmg` (Apple Silicon, Intel) | `.msi` oder `-setup.exe` | `.deb`, `.rpm` oder `.AppImage` |

- **Braucht `git` 2.36 oder neuer** im PATH. Ubuntu 22.04 bringt 2.34 mit: installiere ein neueres aus dem PPA `git-core`.
- **Noch nicht code-signiert.** Unter macOS klicke mit der rechten Maustaste auf die App → *Öffnen* (oder führe einmalig `xattr -cr /Applications/Stashwick.app` aus). Unter Windows klicke auf *Weitere Informationen → Trotzdem ausführen*.
- **Aus dem Terminal:** `stashwick .` öffnet das Repository, in dem du bist ([Einrichtung je Plattform](guide/README.md#command-line)).

Wie du es selbst baust, steht in [CONTRIBUTING.md](CONTRIBUTING.md). Lizenz: GPL-3.0-only.
