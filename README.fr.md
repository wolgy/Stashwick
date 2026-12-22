# Stashwick

[![CI](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml/badge.svg)](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml)

[English](README.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · **Français** · [Deutsch](README.de.md)

Un client Git pour travailler sur de nombreux dépôts et arbres de travail (worktrees) à la fois, avec des outils à la manière de JetBrains. Gratuit et open source. Conçu pour accompagner un éditeur qui gère peu Git, comme Zed, Helix ou Neovim.

<img src="media/worktree.svg" alt="Un arbre de travail du début à la fin : le créer, le relire, le squasher dans master, le supprimer" width="100%">

**De nombreux dépôts, une seule fenêtre.** Chaque dépôt de l’espace de travail, avec ses arbres de travail en dessous, affiche sa branche, ses modifications et son avance/retard. Faites un fetch ou un pull de tous à la fois ; les pulls ne font que de l’avance rapide.

![La vue d’ensemble de l’espace de travail : trois dépôts et deux arbres de travail, dont un arrêté dans une fusion](media/overview.png)

**Un arbre de travail par tâche.** Créez-le avec vos fichiers `.env` copiés, relisez ce qu’il a changé fichier par fichier, puis intégrez-le par fusion, squash ou rebase et supprimez-le. Pratique pour faire travailler plusieurs agents de code en parallèle.

![Relecture d’un arbre de travail : ses commits et les fichiers modifiés depuis sa création, cochés une fois lus](media/review.png)

**Des outils à la JetBrains.** Indexez des lignes isolées, résolvez les conflits dans un outil de fusion à 3 volets, parcourez le journal avec son arbre des branches et son graphe, et voyez l’historique de n’importe quelles lignes.

![L’outil de fusion à 3 volets sur un conflit dans la documentation de git](media/merge-tool.png)

**Modifier l’historique sans abîmer la branche partagée.** Squash de commits non adjacents, fixup ou reword de commits anciens, rebase interactif. Les commits déjà sur la branche principale du dépôt distant ne sont jamais réécrits, et un push forcé ne passe que si le dépôt distant est toujours tel que vous l’avez vu.

![Rebase interactif : un fixup déplacé sous le commit qu’il corrige](media/rebase.png)

**Votre propre git.** Stashwick exécute le `git` installé sur votre machine : votre configuration, vos clés SSH, vos assistants d’identifiants, vos hooks et votre signature fonctionnent comme d’habitude. Sans compte, sans télémétrie.

Toutes les fonctions et les raccourcis clavier : **[guide d’utilisation](guide/README.md)** (en anglais).

## Installation

Téléchargez-le depuis [Releases](https://github.com/wolgy/Stashwick/releases) (2–5 Mo) :

| macOS | Windows | Linux |
|---|---|---|
| `.dmg` (Apple Silicon, Intel) | `.msi` ou `-setup.exe` | `.deb`, `.rpm` ou `.AppImage` |

- **Nécessite `git` 2.36 ou plus récent** dans votre PATH. Ubuntu 22.04 fournit la 2.34 : installez-en une plus récente depuis le PPA `git-core`.
- **Pas encore signé.** Sur macOS, faites un clic droit sur l’application → *Ouvrir* (ou exécutez une fois `xattr -cr /Applications/Stashwick.app`). Sur Windows, cliquez sur *Informations complémentaires → Exécuter quand même*.
- **Depuis un terminal :** `stashwick .` ouvre le dépôt où vous vous trouvez ([configuration par plateforme](guide/README.md#command-line)).

Pour le compiler vous-même, voir [CONTRIBUTING.md](CONTRIBUTING.md). Licence : GPL-3.0-only.
