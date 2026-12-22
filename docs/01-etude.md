# TUIverse : étude préalable

Établie le 22 décembre 2026, à partir du code source des projets cités (dernier commit de chaque dépôt à cette date) et de mesures faites pour l'occasion. Les conséquences sont tirées dans [02-conception.md](02-conception.md).

## 1. Projets de référence

| Projet | Pile et licence | Ce qu'il fait bien | Limites constatées |
|---|---|---|---|
| [tuistore](https://github.com/Gheat1/tuistore) | Python, GPL-3.0 avec clauses additionnelles (section 7) | Catalogue de 862 entrées, niveau de confiance affiché pour chaque méthode, journal de ce qu'il a installé, CLI | Part du catalogue, pas de la machine. Commandes stockées en texte et exécutées par un shell de connexion. 645 entrées n'ont que des méthodes *devinées*. 40 méthodes de type `curl \| sh`. Pas de lanceur d'applications trouvé dans le code |
| [tui-picker](https://github.com/DiamondEyesFox/tui-picker) | Python, un seul fichier, README « MIT » mais aucun fichier de licence | Seul des cinq à réunir lanceur et boutique | Liste d'applications en dur ; `subprocess.run(..., shell=True)` ; pas de mise à jour ni de désinstallation ; 2 commits, dernier en octobre 2025 |
| [Plaza](https://github.com/StaszeKrk/plaza) | Rust et Ratatui, GPL-3.0-or-later | Le plus abouti : pacman, AUR, apt, dnf, Flatpak ; terminal intégré pour sudo ; file d'attente ; thèmes ; 250 tests environ | Gère des *paquets*, sans notion de TUI ni de lancement. Propose `pacman -S <paquet>` comme mise à jour individuelle, et le commentaire du code reconnaît que c'est une mise à jour partielle |
| [metapak](https://github.com/sreevarshan-xenoz/metapak) | Rust et Ratatui, MIT | Nombreux gestionnaires, simulation avant transaction, instantanés Btrfs/Timeshift | Demande le mot de passe sudo dans sa propre interface ; ajoute `--noconfirm` aux installations pacman et AUR ; hooks exécutés par `sh -c` ; se distribue par `curl \| bash` |
| [awesome-tuis](https://github.com/rothgar/awesome-tuis) | Liste Markdown, **aucune licence** | Environ 750 projets, critères d'admission clairs | Aucune donnée structurée : ni paquet, ni commande |

### Place à prendre

Aucun de ces projets ne part de la question « quelles TUI sont **déjà** sur ma machine, et d'où viennent-elles ? ». TUIverse se distingue par quatre points :

1. un inventaire local expliqué : chaque classement affiche ses preuves ;
2. un lanceur de premier plan, et non un ajout ;
3. la provenance réelle : exécutable, paquet, dépôt, doublons, commandes masquées dans le `PATH` ;
4. des opérations sûres par construction : pas de shell, pas de mot de passe manipulé, pas de `--noconfirm`, pas de mise à jour partielle.

Plaza est le concurrent le plus proche. Refaire un gestionnaire de paquets généraliste n'aurait pas d'intérêt : la valeur est dans l'inventaire et le lancement.

### Ce que les licences permettent

- **awesome-tuis** : sans licence, ses textes sont protégés par défaut. On peut s'en servir pour *découvrir* des projets (un nom, une URL), mais pas importer ses descriptions en bloc. Il faut demander une licence à l'auteur, ou rédiger nos propres descriptions.
- **tuistore, Plaza** : GPL. Aucun code ni extrait de catalogue ne doit être repris si TUIverse choisit une licence permissive.

## 2. Mesure : peut-on reconnaître une TUI sans l'exécuter ?

J'ai analysé 149 logiciels distincts (119 paquets Ubuntu 24.04 et 32 paquets conda-forge, dont 2 en commun), étiquetés à la main : 79 TUI et 70 CLI. Les binaires ont été extraits et lus, jamais exécutés.

| Signal dans le binaire | TUI (79) | CLI (70) |
|---|---:|---:|
| Fonction curses importée (`initscr`, `newterm`…) ou framework intégré (ratatui, crossterm, tcell, bubbletea…) | 52 | 7 |
| Séquence d'écran alternatif `ESC[?1049h` seule | 11 | 1 |
| Terminfo seul (`tputs`, `setupterm`) | 9 | 1 |
| Bibliothèque liée, sans autre signal | 1 | 4 |
| Script (Python, shell) | 6 | 3 |
| Aucun signal | 0 | 54 |

Ce qu'il faut en retenir :

- **Les deux premiers signaux trouvent 63 TUI sur 79 (80 %)**, avec 8 faux positifs sur 70 (11 %).
- **Les faux positifs sont surtout des CLI ayant un mode interactif ou un composant de ce type** : `gdb`, `gh`, `rclone`, `chezmoi`, `goreleaser`, `go-task`, `procs`, `hledger`. L'analyse statique dit « peut occuper l'écran », pas « est une TUI ». Elle plafonne donc à *Probable*.
- **Terminfo seul ne prouve rien** : on y trouve `vim`, `tmux` et `irssi`, mais aussi `less`.
- **Un fichier `.desktop` avec `Terminal=true` est un excellent indice** : 17 TUI, aucune CLI. Il rattrape `ranger`, `visidata` et `joe`, soit 66 TUI sur 79 (84 %).
- **Les scripts échappent à l'analyse binaire** (`glances`, `khal`, `toot`). Il faut le catalogue ou les dépendances du paquet.

Limites : échantillon choisi et étiqueté par moi (`ncal`, rangé en TUI, est discutable), et binaires Ubuntu et conda-forge, pas Arch. Voir la contre-mesure sur Arch au §5.

### Piège propre à Arch

Sur Arch, `libtinfo.so.6` est un lien vers `libncursesw.so.6`. « Le binaire est lié à ncurses » n'y distingue donc pas une TUI : `fdisk`, `more` et `tput` sont liés à `libncursesw`. Il faut regarder les *fonctions importées*. À l'inverse, `top` est plein écran sans appeler `initscr`.

## 3. Mesure : comportement réel de pacman

Vérifié avec pacman 7.1.0 dans le conteneur officiel `archlinux`, sur un dépôt local fabriqué pour le test.

| Vérification | Résultat | Conséquence |
|---|---|---|
| `pacman -Sy` puis `pacman -S toolx`, alors que sa dépendance `libx` a aussi une mise à jour | Seul `toolx` est mis à jour | La mise à jour partielle est **silencieuse**. TUIverse ne doit jamais produire cette séquence |
| `pacman -Qu` sans synchronisation récente | N'affiche rien | « Rien à mettre à jour » n'est vrai qu'à la date de la base. Il faut afficher cette date |
| `pacman -Sy --dbpath <temporaire>` sans root | Refusé ; accepté sous `unshare -r`, sans toucher à la base système | C'est la raison d'être de `checkupdates` (pacman-contrib) |
| `pacman -Rs --print <paquet>` sans root | Donne la liste exacte des retraits, même si la base est verrouillée | Aperçu fiable, sans privilège |
| `pacman -R --print` sur un paquet requis | Échoue en nommant les dépendants | L'explication vient de pacman, pas de nous |
| `pacman -Qm` sans base de dépôt synchronisée | Classe **tout** le système en « étranger » | Ne jamais déduire « AUR » de `-Qm` seul |
| Argument `--config=…` après la cible | Interprété comme option ; après `--`, traité comme nom | Le séparateur `--` est obligatoire |
| `vercmp 1.0-1 1:0.9-1` | L'epoch l'emporte | Utiliser `vercmp`, pas une comparaison sémantique générique |

Le wiki Arch confirme que [les mises à jour partielles ne sont pas prises en charge](https://wiki.archlinux.org/title/System_maintenance#Partial_upgrades_are_unsupported), et que `IgnorePkg` comporte le même risque.

## 4. Mesure : binaire autonome

Un programme d'essai lié à Ratatui 0.30, Crossterm 0.29, nucleo-matcher, clap, serde, toml, goblin et ureq (TLS compris) compile pour `x86_64-unknown-linux-musl`, en **un exécutable statique de 5,9 Mo** qui s'exécute. L'objectif est réaliste.

## 5. Contre-mesure sur Arch avec TUIverse

Faite à la fin de la phase 1 : 220 paquets officiels installés dans un conteneur Arch Linux à jour, soit 2 396 programmes examinés avec leurs dépendances. Ici, c'est TUIverse qui est mesuré, plus le script d'étude.

| Question | Résultat |
|---|---|
| Applications du catalogue installées et confirmées | 98 sur 98 |
| TUI absentes du catalogue, jugées probables | 34 sur 40 (85 %) |
| Paquets CLI ayant une commande jugée TUI à tort | 9 sur 81 (11 %) |
| Applications du catalogue reconnues *sans* le catalogue | 84 sur 98 (86 %) |
| Première analyse, puis analyse suivante | 2,1 s, puis 0,4 s |

- **TUI manquées** : `asciiquarium`, `bashtop`, `bpytop`, `gtop` (scripts), `mg` et `minicom` (terminfo seul).
- **Signalées à tort** : `bat`, `chezmoi`, `delta`, `gh`, `lsd`, `procs`, `rclone`, `task` et `talk` (d'`inetutils`). Ce dernier est bien plein écran : c'est mon étiquette de paquet qui est grossière.
- L'étiquetage est le mien, et le choix des 40 TUI n'est pas un tirage au hasard.
- Les 109 noms de paquets du catalogue ont été vérifiés : 98 dans les dépôts officiels, 11 dans l'AUR.

## 6. Ce qui n'a pas été vérifié

- **CachyOS** : le test de bout en bout y passe, mais avec un dépôt fabriqué, pas avec les dépôts réels de la distribution.
- **Paru et Yay** : leurs sources ont été lues, mais aucun des deux n'a encore été exécuté.
- **Matériel réel** : toutes les mesures viennent de conteneurs.
- **Le nom « tuiverse »** est libre sur crates.io, PyPI et npm au 22 décembre 2026. L'antériorité de marque n'a pas été contrôlée.
