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

Après la publication, avec un compte AUR et sa clé SSH, sous Arch Linux :

```bash
packaging/aur.sh 1.0.0
```

Le script inscrit les sommes de contrôle et produit `.SRCINFO`. Relire, puis envoyer `PKGBUILD` et `.SRCINFO` de chaque répertoire dans `ssh://aur@aur.archlinux.org/tuiverse.git` et `ssh://aur@aur.archlinux.org/tuiverse-bin.git`. La première ligne doit porter le nom de la personne qui maintient le paquet.

Une fois sur crates.io et l'AUR, ajouter ces deux moyens aux README et aux guides.

## Images des README

`docs/banner.svg` est animé en CSS. `docs/demo.webp` est un enregistrement du vrai programme dans un conteneur Arch, captures de tmux redessinées image par image : à refaire si l'interface change.
