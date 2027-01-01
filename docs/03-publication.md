# Publier une version

La CI construit et essaie tout. Ce qui suit demande vos comptes ou votre décision.

## État

- La 1.0.0 est publiée sur GitHub depuis le 22 décembre 2026, les 1.0.3 et 1.1.0 depuis le 24, les 1.1.1 et 1.1.2 depuis le 29, les 1.1.3 et 1.1.4 depuis le 1er janvier 2027. Le dépôt est public.
- Paru et Yay n'ont pas encore été essayés sur une vraie machine. Un essai prudent : `tuiverse updates`, puis `tuiverse install aur/<paquet> --dry-run`.

## À chaque version

1. Mettre le numéro dans `Cargo.toml` (trois endroits) et les deux `PKGBUILD`. Ajouter la version en tête de `CHANGELOG.md` : ce texte devient celui de la page publiée. Les README pointent toujours vers la dernière version, sans numéro.
2. Attendre que CI et Release soient au vert sur `main`.
3. Sur GitHub, [créer la version](https://github.com/Pierre747/tuiverse/releases/new) avec une étiquette neuve, comme `v1.0.1`, sur `main`, et la publier. Le workflow Release refait tous les essais, puis y ajoute les fichiers et le texte de `CHANGELOG.md`, en une vingtaine de minutes.

   Pendant ce temps, la version est une « pre-release » : les liens des README donnent encore la précédente. Le workflow s'en charge au départ, et la rend « Latest » à la fin. Cocher « Set as a pre-release » en publiant évite même les premières secondes. Si un essai échoue, elle reste en attente et rien ne change pour les utilisateurs.

   Ou en ligne de commande : `git tag v1.0.1 && git push origin v1.0.1`. Le workflow prépare alors un brouillon, à relire et à publier.

## crates.io

**Définitif** : une version publiée ne peut plus être supprimée ni remplacée. Il faut un compte crates.io avec une adresse vérifiée, et `cargo login`.

```bash
cargo publish --workspace --locked
```

Trois noms sont pris, libres le 22 décembre 2026 : `tuiverse`, `tuiverse-core`, `tuiverse-adapters`.

## AUR

Le 22 décembre 2026, les inscriptions à l'AUR étaient fermées temporairement. La réouverture sera annoncée dans les [actualités d'Arch](https://archlinux.org/news/). Les noms `tuiverse` et `tuiverse-bin` étaient libres.

Les deux recettes de la 1.1.4 sont prêtes dans `packaging/aur/`, sommes de contrôle et `.SRCINFO` compris. Le workflow les construit et les installe sous Arch à chaque version ; `makepkg --verifysource` confirme les sommes des fichiers publiés.

Pour une version suivante, une fois ses fichiers en ligne, sous Arch Linux avec `pacman-contrib` :

```bash
packaging/aur.sh 1.0.1
```

Pour envoyer, avec un compte AUR et sa clé SSH, depuis la racine du dépôt :

```bash
packaging/aur-push.sh "Version 1.1.4"
```

Le script montre ce qui change dans chaque paquet et demande avant d'envoyer. Il signe avec l'adresse anonyme de GitHub, car l'historique de l'AUR est public et définitif.

Une fois sur crates.io et l'AUR, ajouter ces deux moyens aux README et aux guides.

## Images des README

`docs/banner.svg` est animé en CSS. `docs/demo.webp` est un enregistrement du vrai programme dans un conteneur Arch, captures de tmux redessinées image par image : à refaire si l'interface change.
