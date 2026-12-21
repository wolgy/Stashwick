# Stashwick

[![CI](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml/badge.svg)](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml)

[English](README.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Français](README.fr.md) · **Deutsch**

Ein kostenloser, quelloffener Desktop-Git-Client, mit dem du in vielen Repositories und Worktrees gleichzeitig arbeitest, samt Git-Werkzeugen im Stil der JetBrains-IDEs. Er passt gut zu einem Editor mit einfacher Git-Unterstützung (Zed, Helix, Neovim …).

- **Viele Repos und Worktrees in einem Fenster.** Die Seitenleiste listet jedes Repo deines Workspace mit seinen verknüpften Worktrees darunter, jeweils mit Branch, Änderungen und Ahead/Behind. Worktrees erstellst, öffnest, sperrst, verschiebst und entfernst du direkt in der App.
- **Git-Werkzeuge im JetBrains-Stil.** Du stagest einzelne Zeilen oder Hunks, durchsuchst den Commit-Graphen, löst Konflikte in einem 3-Wege-Merge-Tool, squashst Commits (auch nicht benachbarte) und wechselst Branches über ein durchsuchbares Popup.
- **Kein Konto, kein Abo, keine Telemetrie.** GPL-3.0. Stashwick ruft dein installiertes `git` auf, daher funktionieren deine bestehende Konfiguration, SSH-Schlüssel, Credential-Helper, Hooks und Signierung wie gewohnt.

Gebaut mit Tauri 2 (Rust) und Svelte 5. Der Installer ist etwa 2–5 MB groß.

## Das Wichtigste

- **Ein Workspace für viele Repositories.** Fetch All / Pull All (nur Fast-Forward; Riskantes wird übersprungen), eine Übersicht über alles, was Aufmerksamkeit braucht, Abschnitte für große Workspaces.
- **Ein Worktree pro Aufgabe, von Anfang bis Ende.** Lege ihn mit kopierten `.env`-Dateien an; prüfe alles, was er seit der Abzweigung geändert hat, Datei für Datei, und hake ab, was du gelesen hast; bring ihn per Merge, Squash oder Rebase ein und entferne Worktree und Branch. Gemacht, um mehrere Coding-Agents parallel arbeiten zu lassen.
- **Historie ohne Angst umschreiben.** Nicht benachbarte Commits squashen, Fixup in einen älteren Commit, interaktiver Rebase ohne Editor, Commit rückgängig machen; Commits, die schon auf dem gemeinsamen Hauptbranch liegen, werden abgelehnt.
- **Pushes, die sich erklären.** Ein abgelehnter Push zeigt die Commits, die dir fehlen, und wer sie geschrieben hat; ein Force-Push ist an das gebunden, was du gesehen hast, und trifft nie einen geschützten Branch.
- Außerdem: einzelne Zeilen und Hunks stagen, 3-Wege-Merge-Tool, wortgenaue Diffs und Bild-Diffs, Blame mit Zeilenhistorie, ein Commit-Graph wie in IntelliJ IDEA mit klickbaren `#123`- und Tracker-Links, Pull Request aus dem Branch-Menü, `stashwick .` aus dem Terminal, 7 Sprachen.

Alles, was es kann, nach Bereichen und mit den Tastenkürzeln: **[Benutzerhandbuch](guide/README.md)** (auf Englisch).

## Installation

Lade den Installer für deine Plattform von der Seite [Releases](https://github.com/wolgy/Stashwick/releases) herunter:

- **macOS**: `.dmg` (Apple Silicon und Intel)
- **Windows**: `.msi` oder `-setup.exe`
- **Linux**: `.deb`, `.rpm` oder `.AppImage`

Stashwick setzt voraus, dass `git` 2.36 oder neuer installiert ist und im PATH liegt (Ubuntu 22.04 bringt 2.34 mit: installiere ein neueres aus dem PPA `git-core`). Mit einem älteren git warnt es beim Start, und Worktrees werden nicht aufgelistet.

Die Builds sind noch nicht code-signiert, daher beim ersten Start:

- **macOS** meldet möglicherweise, die App sei „beschädigt“ oder „kann nicht geöffnet werden“. Klicke mit der rechten Maustaste auf die App → *Öffnen*, oder führe einmalig `xattr -cr /Applications/Stashwick.app` aus.
- **Windows** SmartScreen: Klicke auf *Weitere Informationen → Trotzdem ausführen*.

Wie du es selbst baust, steht in [CONTRIBUTING.md](CONTRIBUTING.md).

### Kommandozeile

Wie du den Befehl `stashwick` auf jeder Plattform bekommst: [Benutzerhandbuch → Command line](guide/README.md#command-line) (auf Englisch).

```sh
stashwick .               # the repository you are in (any folder or file inside it)
stashwick ~/code/api      # another one
stashwick                 # same as `stashwick .`
```

## Lizenz

GPL-3.0-only. Siehe [LICENSE](LICENSE).
