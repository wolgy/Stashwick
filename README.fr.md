# Stashwick

[![CI](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml/badge.svg)](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml)

[English](README.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · **Français** · [Deutsch](README.de.md)

Un client Git de bureau gratuit et open source, pensé pour travailler sur de nombreux dépôts et arbres de travail (worktrees) à la fois, avec des outils Git à la manière des IDE JetBrains. À utiliser avec un éditeur dont la prise en charge de Git est basique (Zed, Helix, Neovim…).

- **Plusieurs dépôts et arbres de travail dans une seule fenêtre.** La barre latérale liste chaque dépôt de votre espace de travail, avec ses arbres de travail liés en dessous, chacun affichant sa branche, ses modifications et son avance/retard. Créez, ouvrez, verrouillez, déplacez et supprimez des arbres de travail depuis l'application.
- **Des outils Git à la JetBrains.** Indexez des lignes ou des hunks isolés, parcourez le graphe des commits, résolvez les conflits dans un outil de fusion à 3 volets, regroupez des commits par squash (même non adjacents) et changez de branche depuis une fenêtre avec recherche.
- **Sans compte, sans abonnement, sans télémétrie.** GPL-3.0. Stashwick exécute le `git` installé sur votre machine : votre configuration, vos clés SSH, vos assistants d'identifiants, vos hooks et votre signature fonctionnent donc comme d'habitude.

Construit avec Tauri 2 (Rust) et Svelte 5. L'installeur pèse environ 2 à 5 Mo.

## Points forts

- **Un espace de travail pour de nombreux dépôts.** Fetch All / Pull All (avance rapide uniquement ; ce qui est risqué est ignoré), une vue d’ensemble de ce qui demande votre attention, des sections pour les grands espaces de travail.
- **Un arbre de travail par tâche, du début à la fin.** Créez-le avec vos fichiers `.env` copiés ; relisez tout ce qu’il a changé depuis sa création, fichier par fichier, en cochant ce que vous avez lu ; intégrez-le par fusion, squash ou rebase, puis supprimez l’arbre de travail et la branche. Conçu pour faire travailler plusieurs agents de code en parallèle.
- **Réécrire l’historique sans crainte.** Squash de commits non adjacents, fixup dans un commit plus ancien, rebase interactif sans éditeur, annulation de commit ; les commits déjà sur la branche principale partagée sont refusés.
- **Des push qui s’expliquent.** Un push rejeté liste les commits qui vous manquent et leurs auteurs ; un push forcé est verrouillé sur ce que vous avez vu et ne vise jamais une branche protégée.
- Et aussi : indexation par ligne et par hunk, outil de fusion à 3 volets, diffs mot à mot et d’images, blame avec historique des lignes, un graphe des commits dessiné comme celui d’IntelliJ IDEA avec des liens `#123` et vers votre outil de suivi, pull request depuis le menu d’une branche, `stashwick .` depuis un terminal, 7 langues.

Tout ce qu’il fait, par domaine, avec les raccourcis clavier : **[guide d’utilisation](guide/README.md)** (en anglais).

## Installation

Téléchargez l'installeur pour votre plateforme depuis la page [Releases](https://github.com/wolgy/Stashwick/releases) :

- **macOS** : `.dmg` (Apple Silicon et Intel)
- **Windows** : `.msi` ou `-setup.exe`
- **Linux** : `.deb`, `.rpm` ou `.AppImage`

Stashwick nécessite que `git` 2.36 ou plus récent soit installé et présent dans votre PATH (Ubuntu 22.04 fournit la 2.34 : installez-en une plus récente depuis le PPA `git-core`). Avec un git plus ancien, il vous prévient au démarrage, et les arbres de travail ne sont pas listés.

Les builds ne sont pas encore signés, donc au premier lancement :

- **macOS** peut indiquer que l'application « est endommagée » ou « ne peut pas être ouverte ». Faites un clic droit sur l'application → *Ouvrir*, ou exécutez une fois `xattr -cr /Applications/Stashwick.app`.
- **Windows** SmartScreen : cliquez sur *Informations complémentaires → Exécuter quand même*.

Pour le compiler vous-même, voir [CONTRIBUTING.md](CONTRIBUTING.md).

### Ligne de commande

Comment obtenir la commande `stashwick` sur chaque plateforme : [guide d’utilisation → Command line](guide/README.md#command-line) (en anglais).

```sh
stashwick .               # the repository you are in (any folder or file inside it)
stashwick ~/code/api      # another one
stashwick                 # same as `stashwick .`
```

## Licence

GPL-3.0-only. Voir [LICENSE](LICENSE).
