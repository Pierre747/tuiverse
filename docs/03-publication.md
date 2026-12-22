# Publier une version

La CI construit et essaie tout. Ce qui suit demande vos comptes ou votre décision.

## Avant la première version

1. **Essayer sur une vraie machine**, surtout avec Paru ou Yay, jamais testés pour de vrai. Un essai prudent : `tuiverse doctor`, `tuiverse updates`, puis `tuiverse install <paquet> --dry-run`.
2. **Rendre le dépôt public** : Settings, General, Danger Zone, Change visibility. Tant qu'il est privé, personne d'autre ne peut télécharger les fichiers, et les paquets AUR ne se construisent pas. L'historique devient public lui aussi.

## À chaque version

1. Mettre le numéro dans `Cargo.toml` (trois endroits) et les deux `PKGBUILD`. Ajouter la version en tête de `CHANGELOG.md` : ce texte devient celui de la page publiée. Les README pointent toujours vers la dernière version, sans numéro.
2. Attendre que CI et Release soient au vert sur `main`.
3. Sur GitHub, [créer la version](https://github.com/Pierre747/tuiverse/releases/new) avec une étiquette neuve, comme `v1.0.0`, sur `main`, et la publier. Le workflow Release refait tous les essais, puis y ajoute les fichiers et le texte de `CHANGELOG.md`, en une vingtaine de minutes.

   Ou en ligne de commande : `git tag v1.0.0 && git push origin v1.0.0`. Le workflow prépare alors un brouillon, à relire et à publier.

## crates.io

**Définitif** : une version publiée ne peut plus être supprimée ni remplacée. Il faut un compte crates.io avec une adresse vérifiée, et `cargo login`.

```bash
cargo publish --workspace --locked
```

Trois noms sont pris, libres le 22 décembre 2026 : `tuiverse`, `tuiverse-core`, `tuiverse-adapters`.

## AUR

Le 22 décembre 2026, les inscriptions à l'AUR étaient fermées temporairement. La réouverture sera annoncée dans les [actualités d'Arch](https://archlinux.org/news/). Les noms `tuiverse` et `tuiverse-bin` étaient libres.

Les deux recettes de la 1.0.0 sont prêtes dans `packaging/aur/`, sommes de contrôle et `.SRCINFO` compris. Elles ont été construites et installées sous Arch depuis les fichiers publiés.

Pour une version suivante, une fois ses fichiers en ligne, sous Arch Linux avec `pacman-contrib` :

```bash
packaging/aur.sh 1.0.1
```

Pour envoyer, avec un compte AUR et sa clé SSH, depuis la racine du dépôt :

```bash
packaging/aur-push.sh "Version 1.0.0"
```

Le script montre ce qui change dans chaque paquet et demande avant d'envoyer. Il signe avec l'adresse anonyme de GitHub, car l'historique de l'AUR est public et définitif.

Une fois sur crates.io et l'AUR, ajouter ces deux moyens aux README et aux guides.

## Images des README

`docs/banner.svg` est animé en CSS. `docs/demo.webp` est un enregistrement du vrai programme dans un conteneur Arch, captures de tmux redessinées image par image : à refaire si l'interface change.
