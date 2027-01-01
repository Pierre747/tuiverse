# TUIverse : conception

Conception validée le 22 décembre 2026, décisions D1 à D5 comprises. Elle s'appuie sur les mesures de [01-etude.md](01-etude.md). Les écarts constatés pendant la phase 1 sont au §12.

## 1. Décisions

| # | Sujet | Proposition | Raison |
|---|---|---|---|
| D1 | Licence | `MIT OR Apache-2.0` pour le code, CC0 pour les données du catalogue | Usage courant en Rust, contributions simples. En contrepartie, rien ne peut être repris de tuistore ou Plaza (GPL). GPL-3.0 est l'alternative si vous voulez empêcher les dérivés fermés |
| D2 | Mise à jour d'un seul paquet sous Arch | Refusée pour les dépôts pacman : `u` propose la mise à jour complète. Autorisée pour l'AUR | Le §7 du cahier des charges demande à la fois la mise à jour individuelle et l'absence de mise à jour partielle. Sous Arch, les deux sont incompatibles |
| D3 | Ordre des phases | Avancer en phase 1 la *lecture* de pacman et un petit catalogue embarqué (environ 100 entrées) | Sans eux, ni provenance ni statut « Confirmée » |
| D4 | Tokio | Pas au départ : threads et canaux | Le MVP lance des processus et lit des fichiers, sans réseau propre. Des adaptateurs synchrones sont plus simples à écrire et à tester. À réexaminer en phase 5 |
| D5 | Stockage | Fichiers TOML, JSON et JSONL, pas SQLite | Quelques milliers d'entrées tiennent en mémoire, les choix de l'utilisateur restent lisibles et versionnables. À réexaminer si l'historique demande des requêtes |

Les autres choix ci-dessous sont réversibles à faible coût.

## 2. Contraintes techniques

- **Aucune détection ne sera exhaustive.** L'analyse statique plafonne à *Probable*. Seuls le catalogue et l'utilisateur donnent une certitude.
- **Vérifier les mises à jour d'Arch sans root** demande `checkupdates` (paquet `pacman-contrib`). À défaut, TUIverse lit la base existante et affiche sa date.
- **Le terminal est une ressource exclusive.** Pendant qu'une application tourne, TUIverse ne doit lire aucune touche.
- **Le `PATH` peut contenir des doublons**, des liens et des commandes masquées. Un même chemin est réduit à sa forme canonique avant comparaison.
- **Toutes les données ne sont pas disponibles partout.** Un champ absent s'affiche « inconnu ». Il n'est jamais deviné.

## 3. Architecture

Un espace de travail Cargo de trois crates. Les dépendances vont toujours vers `core`.

```text
tuiverse (binaire)          TUI Ratatui · CLI clap · lanceur · exécution des plans
   │            │
   │            └──► tuiverse-adapters     pacman · paru · yay · (puis apt, cargo…)
   │                        │
   └────────────────────────┴──► tuiverse-core
                                  modèle · découverte · classification · catalogue
                                  rapprochement · recherche · stockage · configuration
```

`core` ne connaît ni Ratatui ni aucun gestionnaire concret. Ajouter un gestionnaire revient à écrire un module dans `adapters` et à l'inscrire dans la liste des adaptateurs.

### Flux d'inventaire

```text
cache ──► affichage immédiat
PATH, .desktop, bases des paquets ──► rapprochement ──► classification ──► affichage mis à jour ──► cache
```

1. L'interface s'ouvre sur le dernier inventaire en cache.
2. Un thread relit les répertoires du `PATH` (pas le reste du disque) et les bases des gestionnaires.
3. Chaque exécutable est rattaché à son paquet par la **liste de fichiers du paquet**, jamais par ressemblance de nom.
4. L'analyse d'un binaire est mise en cache selon chemin, inode, taille et date de modification. Seuls les binaires nouveaux ou modifiés sont relus.

### Règles de classification

La première règle applicable l'emporte. Toutes les preuves restent affichées.

| Ordre | Preuve | Interface | Confiance |
|---|---|---|---|
| 1 | Choix de l'utilisateur | celle choisie | Manuelle |
| 2 | Paquet *et* commande correspondant au catalogue | celle du catalogue | Confirmée |
| 3 | `.desktop` avec `Terminal=true` | TUI | Probable |
| 4 | `.desktop` avec `Terminal=false` | Graphique | Probable |
| 5 | Fonction curses, framework TUI ou écran alternatif | TUI ou hybride | Probable |
| 6 | Terminfo seul, script, aucun signal | Inconnue | Inconnue |

Depuis la 1.0.1, seules les applications vérifiées sont listées (§ 22). Les *Probables* et les *Inconnues* restent sous « Every program ».

## 4. Modèle de données

Le modèle est dans [`model.rs`](../crates/core/src/model.rs). Quatre partis pris :

- une **application** regroupe plusieurs **installations** ;
- un paquet fournit plusieurs exécutables ;
- la nature de l'interface et la confiance sont deux axes séparés ;
- « inconnu » est une valeur explicite.

Deux installations ne sont réunies que si le catalogue relie leurs paquets à la même application. Un nom identique ne suffit pas.

### Contrat d'un adaptateur

Le contrat est dans [`adapter.rs`](../crates/core/src/adapter.rs). En phase 1, il se limite à la lecture : le moteur donne une liste de fichiers, l'adaptateur dit quel paquet possède chacun d'eux. La recherche, les mises à jour et la planification s'y ajouteront en phases 3 et 4.

Une opération se fait en trois temps : `plan` (lecture seule), confirmation, exécution du plan affiché. `--dry-run` s'arrête après le premier.

### Entrée de catalogue

Un fichier par application, pour des pull requests sans conflit. Une entrée contient des noms de paquets, **jamais de commande d'installation** : c'est l'adaptateur qui construit la commande.

```toml
id = "bottom"
name = "bottom"
interface = "tui"                 # tui | hybrid
commands = ["btm"]
categories = ["system-monitoring"]
tags = ["cpu", "processes"]
language = "Rust"
homepage = "https://github.com/ClementTsang/bottom"

[description]
en = "Graphical process and system monitor"
fr = "Moniteur graphique de processus et du système"

[packages]
pacman = ["bottom"]
```

## 5. Comportement sous Arch

| Action | Commande | Règle |
|---|---|---|
| Installer (dépôts) | `sudo /usr/bin/pacman -S -- <paquet>` | Si des mises à jour sont en attente dans la base système, proposer `-Syu -- <paquet>`. **Jamais `-Sy` seul** |
| Installer (AUR) | `paru -S -- <paquet>` ou `yay -S -- <paquet>` | Sans root. La relecture du PKGBUILD reste celle de l'outil |
| Tout mettre à jour | `sudo /usr/bin/pacman -Syu`, `paru` ou `yay -Syu` | L'utilisateur voit les changements annoncés |
| Mettre à jour un paquet AUR | `paru -S -- <paquet>` | Avertir si les dépôts ont des mises à jour en attente |
| Supprimer | `-R`, ou `-Rs` avec dépendances inutiles | Aperçu obtenu par `--print` |

- `--noconfirm` n'est jamais ajouté. pacman recalcule la transaction et pose sa propre question, ce qui couvre un changement survenu depuis l'aperçu.
- **Exclure une application** masque sa notification dans TUIverse, sans modifier `pacman.conf`. L'interface précise qu'une mise à jour complète la concernera quand même.
- **AUR ou dépôt** : un paquet n'est dit « étranger » que si les bases de dépôts sont présentes. Il n'est dit « AUR » qu'après confirmation par paru ou yay.
- **Fichiers de configuration** : la suppression ne touche pas au répertoire personnel. Un nettoyage serait une étape séparée, chemin par chemin, après le MVP.

## 6. Lancement et terminal

1. Aucun thread ne lit le clavier : pendant l'exécution, toutes les touches vont au programme.
2. Quitter l'écran alternatif et le mode raw, puis rétablir l'état du terminal enregistré au démarrage.
3. Lancer le programme directement (chemin absolu, arguments séparés, dossier choisi), sans shell. Un profil peut ajouter des variables d'environnement.
4. Ignorer Ctrl-C et Ctrl-\ dans TUIverse pendant l'exécution. Ctrl-Z suspend les deux, `fg` les reprend.
5. Au retour, désactiver souris et collage encadré laissés actifs, vider l'entrée, reprendre l'écran et afficher un code de sortie non nul.

Un gestionnaire de panique et la gestion de SIGTERM assurent la même restauration. Les opérations de paquets passent par ce mécanisme au MVP : pacman et sudo ont le vrai terminal, donc TUIverse ne voit jamais le mot de passe et la progression est native. En contrepartie, l'interface est masquée pendant l'opération. Un panneau intégré (pseudo-terminal) lèverait cette limite, mais il a été écarté : voir § 18.

## 7. Choix technologiques

| Besoin | Choix | Alternative écartée |
|---|---|---|
| Interface | `ratatui` 0.30, `crossterm` 0.29 | aucune, imposé |
| Recherche floue | `nucleo-matcher` | `fuzzy-matcher` |
| Lecture des binaires | `goblin` | appeler `readelf`, absent de certaines machines |
| Base pacman installée | lire `/var/lib/pacman/local` | crate `alpm` : lie libalpm, donc plus de binaire statique, et ajoute une contrainte GPL |
| Comparaison de versions | `vercmp` | comparaison sémantique, fausse avec les epochs |
| CLI, configuration | `clap`, `serde`, `toml` | aucune |
| Signaux, terminal | `rustix`, `signal-hook` | `nix` |
| Langue | anglais américain seul, textes réunis dans `words.rs` (§ 21) | fichiers Fluent : utiles seulement avec beaucoup de langues |

Version minimale de Rust : 1.88, imposée par Ratatui 0.30. Le binaire statique `musl` a été vérifié (5,9 Mo).

### Fichiers

| Emplacement | Contenu | Perte |
|---|---|---|
| `~/.config/tuiverse/config.toml` | thème, touches, chemins supplémentaires | réglages |
| `~/.local/share/tuiverse/library.toml` | favoris, notes, classements manuels, profils, masquées | **données de l'utilisateur** |
| `~/.local/state/tuiverse/*.jsonl` | historique de lancement, journal des opérations | historique |
| `~/.cache/tuiverse/` | inventaire, analyses de binaires | aucune, recalculé |

Écriture par fichier temporaire puis renommage, avec un verrou contre deux instances simultanées.

## 8. Risques de sécurité

| Risque | Parade |
|---|---|
| Injection de commande | Aucun shell. Programme et arguments séparés |
| Nom de paquet pris pour une option | Validation selon les règles du gestionnaire, **et** séparateur `--` |
| Faux `pacman` ou `sudo` plus tôt dans le `PATH` | Chemins absolus pris dans des répertoires appartenant à root, pour toute commande privilégiée |
| Séquences d'échappement dans une description de paquet ou un nom de fichier | Caractères de contrôle retirés avant affichage, dans la TUI et la CLI |
| Binaire piégé lors de l'analyse | Lecture seule, taille plafonnée, analyse sans panique, tests par fuzzing |
| Catalogue compromis | Il ne contient aucune commande. Noms validés, relecture des pull requests, version embarquée dans le binaire |
| Homonyme malveillant sur l'AUR | Dépôts officiels d'abord, source toujours affichée, jamais de substitution automatique |
| Exécution de TUIverse en root | Opérations refusées, avec explication |
| Mot de passe sudo | Jamais demandé ni lu par TUIverse |
| Secrets dans un profil de lancement | Fichier en mode 0600. Valeurs exclues du journal et des exports |
| Fuite de l'inventaire | Aucune télémétrie. Aucun accès réseau propre avant la phase 5, puis sur action explicite |

Une limite demeure : installer un paquet AUR revient à exécuter du code tiers. TUIverse le signale mais ne peut pas le rendre sûr.

## 9. Feuille de route

Chaque phase se termine par une version utilisable. Pas de dates : seulement un ordre et une condition de sortie.

| Phase | Contenu | Terminée quand |
|---|---|---|
| 1. Découverte | `core`, lecture de pacman, catalogue de 100 entrées environ ; commandes `scan`, `list`, `info`, `doctor`, sortie JSON ; CI | `tuiverse list` donne un inventaire juste et expliqué sur Arch |
| 2. Interface | Liste, recherche, filtres, fiche, lancement, favoris, français et anglais | On peut remplacer son lanceur. **Version 0.1** |
| 3. Pacman, Paru, Yay | Recherche dans les dépôts et l'AUR, statuts de mise à jour | Les statuts concordent avec `checkupdates` et l'outil AUR |
| 4. Opérations | Installer, mettre à jour, supprimer ; aperçu, journal, `--dry-run` | Critères du §10 remplis. **MVP, version 0.2** |
| 5. Catalogue | Vue Catalogue, validation en CI, contributions, versions amont | Une contribution externe suit le guide sans aide |
| 6. Confort | Thèmes, symboles, touches, profils, notes, collections, import et export | Fait, sauf le panneau intégré et les logos graphiques (§ 18) |
| 7. Autres gestionnaires | Cargo, pipx, uv, npm, Go, APT, DNF, Flatpak, Homebrew | Fait : chaque adaptateur a ses fixtures et un test en conteneur (§ 19) |
| 8. Publication | Fuzzing, performances, paquets AUR, deb, rpm, crates.io, ARM64 | Prête (§ 20). Reste à [publier](03-publication.md) la version 1.0 |

## 10. Critères d'acceptation du MVP

**Découverte**
- [ ] Sur un jeu étiqueté d'Arch, au moins 95 % des applications du catalogue installées sont trouvées, et au moins 80 % des TUI hors catalogue sont *Probables*. Le taux de faux positifs est publié.
- [ ] Aucun binaire analysé n'est exécuté, vérifié par `strace` en CI.
- [ ] Chaque classement affiche ses preuves et peut être corrigé. La correction survit à une nouvelle analyse.
- [ ] Deux copies d'un même programme sont visibles, avec celle que le `PATH` choisit.

**Lancement**
- [ ] Après une sortie normale, une erreur, un `kill -9` ou un Ctrl-C de l'application lancée, le terminal est intact. Testé dans un pseudo-terminal.
- [ ] Aucune touche n'est interceptée pendant l'exécution.

**Opérations**
- [ ] Chaque opération montre commande, provenance, version et changements avant confirmation.
- [ ] Aucun chemin du code ne produit `-Sy` sans `-u`, ni `--noconfirm`. Vérifié par un test.
- [ ] Installation, mise à jour et suppression réussissent dans un conteneur Arch avec dépôt local.
- [ ] Un refus, une base verrouillée ou une coupure réseau donnent un message clair et laissent l'inventaire exact.
- [ ] Sans mise à jour vérifiée, l'interface affiche « inconnu », jamais « à jour ».

**Général** (cibles à mesurer, pas encore des résultats)
- [ ] Première image en moins de 100 ms avec cache. Première analyse en moins de 3 s pour 5 000 exécutables.
- [ ] Interface utilisable en 80×24, en monochrome et sans Nerd Fonts.
- [ ] `fmt`, `clippy -D warnings` et tests passent en CI.

## 11. Stratégie de test

- **Fixtures** : bases pacman, sorties de commandes et binaires minimaux compilés pour les tests.
- **Conteneur Arch hors ligne** : dépôt `file://` avec paquets fabriqués en versions 1 et 2. La méthode a déjà servi pour l'étude et ne dépend d'aucun miroir.
- **Pseudo-terminal** : restauration de l'état après chaque type de sortie.
- **Interface** : instantanés du tampon Ratatui à plusieurs tailles.
- **Entrées hostiles** : noms comme `--config=x`, `a;b`, `../x`, séquences d'échappement, binaires tronqués.

## 12. Écarts constatés en phase 1

- **Unité d'inventaire.** Hors catalogue, une ligne correspond à un *programme*, pas à un paquet. `util-linux` fournit plus de cent commandes, dont `cfdisk` est l'une des rares TUI : classer le paquet entier n'aurait aucun sens.
- **Homonymes sans paquet.** Un `~/.local/bin/nvim` sans propriétaire est *Probable*, grâce à son nom, mais reste une ligne distincte. Rien ne prouve que c'est le même programme.
- **Variantes AUR.** `lazygit-git` est reconnu par le champ `provides` de son paquet.
- **Dépôt d'origine.** Le pacman de CachyOS l'enregistre à l'installation (`INSTALLED_DB`). Celui d'Arch 7.1.0 ne le fait pas : TUIverse le déduit de `pacman -Sl` et répond « inconnu » si plusieurs dépôts conviennent.
- **Licence d'un logiciel.** Elle est lue dans le paquet installé et ne figure pas dans le catalogue, où elle finirait par devenir fausse.
- **Scripts.** Un script est *Probable* si son paquet dépend d'une bibliothèque TUI connue, comme `python-urwid`.
- **Inventaire en cache.** Seules les analyses de binaires sont conservées. Le cache d'inventaire viendra avec l'interface, qui en a besoin pour s'afficher aussitôt.

## 13. Écarts constatés en phase 2

- **Fermeture brutale de la fenêtre.** Crossterm 0.29 lit en boucle un terminal disparu et occupe un cœur entier. Un thread attend donc uniquement la fermeture du terminal, sans rien lire, et termine le programme.
- **Retour au plein écran.** `Terminal::clear` demande la position du curseur au terminal et échoue si la réponse tarde. TUIverse passe par `resize`, qui efface sans rien demander.
- **Sorties courtes.** Un programme qui se termine en moins d'une seconde, ou en erreur, laisse sa sortie à l'écran jusqu'à une pression sur Entrée.
- **Programmes qui ne sont pas des TUI.** La vue « Tous les programmes » contient aussi `reboot`. Entrée y ouvre toujours le formulaire de lancement, jamais le programme.
- **Arguments.** Le formulaire comprend guillemets et barres obliques inverses, mais ne développe ni variable, ni motif, ni commande. L'historique ne les enregistre pas : ils peuvent contenir un secret.
- **Recherche.** Floue sur chaque nom, commande ou paquet ; par mots dans les descriptions, où une recherche floue trouverait presque tout.
- **Reporté.** Touches configurables et notes : phase 6. Le numéro de version installée est affiché, mais pas encore de statut de mise à jour (phase 3).

## 14. Écarts constatés en phase 3

- **Vérification par `checkupdates`.** TUIverse lui donne son propre répertoire de bases (`CHECKUPDATES_DB`), réutilisé ensuite par la recherche. Les bases du système ne bougent pas : les rafraîchir seules préparerait une mise à jour partielle.
- **Sans `pacman-contrib`.** Les bases du système restent lues. Ce qu'elles annoncent de plus récent est affiché, mais aucun paquet n'est dit « à jour ».
- **Une réponse vaut pour une version.** Chaque résultat garde la version installée au moment de la comparaison. Si elle a changé depuis, le statut redevient « inconnu ».
- **AUR par `-Si`, pas `-Qua`.** `-Qua` sort avec le code 1, qu'il n'y ait rien ou qu'il y ait une erreur. `-Si` donne la version de chaque paquet, et une absence se voit. La comparaison revient à `vercmp`.
- **Paquets `-git`.** L'AUR affiche la version du jour où la recette a été modifiée. Sans version plus récente, la réponse est « inconnu ».
- **Recherche en texte simple.** `pacman -Ss` attend des expressions régulières : `c++` y trouve presque tout. Les mots sont échappés.
- **Nature des résultats.** Seul le catalogue permet de dire qu'un paquet non installé est une TUI. Les autres sont affichés sans type.
- **Programmes auxiliaires.** Ils reçoivent un `PATH` limité au système : `checkupdates` appelle `pacman` et `fakeroot` par leur nom, et un homonyme dans `~/.local/bin` serait exécuté.
- **Non vérifié.** Les vrais Paru et Yay. Les tests utilisent un remplaçant écrit d'après leur code source.

## 15. Écarts constatés en phase 4

- **Aperçu par pacman lui-même.** `pacman --print` calcule la transaction sans privilège ni modification. TUIverse ne résout aucune dépendance.
- **Installer un paquet.** Aucune mise à jour en attente : `-S`. Sinon, ou si le paquet manque aux bases du système : `-Syu`, avec tous les changements affichés.
- **Deux confirmations.** Celle de TUIverse, puis celle du gestionnaire, qui n'est jamais court-circuitée. Un test parcourt les sources à la recherche de `--noconfirm`, `-Sy` seul et options semblables.
- **Pas de réponse par accident.** Entrée ne confirme pas, et les touches pressées pendant la préparation sont ignorées.
- **Suppression.** `-R` par défaut. `-Rs` sur demande : sur une machine de test, il aurait aussi emporté `git` et `perl`, installés comme dépendances.
- **AUR.** Le dépôt est imposé (`aur/nom`). Paru ou Yay est lancé sans privilège, avec l'environnement de l'utilisateur dont la construction a besoin.
- **Verrou.** Une base verrouillée arrête tout. TUIverse ne propose pas de supprimer le verrou.
- **Conflits.** Sans question possible pendant l'aperçu, un remplacement de paquet en conflit y est refusé. Pour la mise à jour complète, la liste vient alors de `-Qu` et l'aperçu est annoncé incomplet.

## 16. État des critères du MVP

| Critère | État |
|---|---|
| Découverte : 95 % du catalogue, 80 % hors catalogue | Mesuré dans l'étude pour les seuls signaux : 80 %, avec 11 % de faux positifs. **Pas remesuré** sur le programme fini |
| Aucun binaire analysé n'est exécuté | Vérifié en CI par des programmes piégés, **pas par `strace`** |
| Classement expliqué et corrigeable, copies visibles | Vérifié en CI |
| Terminal intact, aucune touche interceptée | Vérifié en pseudo-terminal |
| Opérations : aperçu, options interdites, réussite, échecs clairs | Vérifié en conteneur avec un dépôt local. `tig` a aussi été installé depuis les vrais dépôts. **AUR : remplaçant seulement** |
| Première image en moins de 100 ms | Environ 50 ms |
| Première analyse en moins de 3 s pour 5 000 exécutables | 2,8 s pour 6 275, sur 4 cœurs et sans pacman |
| 80×24 et monochrome | Vérifié |

## 17. Écarts constatés en phase 5

- **Versions amont par `git ls-remote --tags`.** Le même mécanisme vaut pour toutes les forges, sans API, ni jeton, ni bibliothèque HTTP dans le binaire. `git` est lancé avec un environnement presque vide : HTTPS seulement, aucun identifiant, aucune configuration de l'utilisateur, 20 secondes au plus.
- **Lire une version dans une étiquette.** Préversions et étiquettes d'autres composants sont écartées. Si dates et numéros se mélangent, la réponse est « inconnu ».
- **Aucun verdict.** La version du projet est affichée à côté de celle du dépôt, sans alerte : une distribution a ses raisons d'attendre.
- **Contrôle réel des paquets.** Un script vérifie dans les bases d'Arch que chaque paquet existe et fournit la commande. Premier passage : 98 paquets des dépôts et 11 de l'AUR, tous présents. `helix` y est installé sous ce nom et non `hx`, d'où la règle : une seule des commandes suffit.
- **Contributions.** `draft` prépare l'entrée mais laisse vides description et catégorie, que `check-entry` refuse tant qu'elles le sont. En CI, une pull request n'est contrôlée que sur ses propres entrées ; tout le catalogue l'est chaque semaine.
- **Guide éprouvé.** Un agent sans autre contexte que le dépôt a suivi le guide et produit deux entrées valides. Il a aussi trouvé que `cargo run -- check-entry` plantait sur une entrée fautive, déjà compilée dans le programme. C'est corrigé. Une contribution humaine reste à venir.
- **Non vérifié.** La lecture des étiquettes est testée avec le vrai `git` sur un dépôt local, pas encore sur une forge publique.

## 18. Écarts constatés en phase 6

- **Pas de panneau intégré.** Dans un pseudo-terminal, chaque frappe passe par TUIverse, donc aussi le mot de passe demandé par `sudo`. Cela contredit la règle du § 8. Demander `sudo` avant d'ouvrir le panneau ne suffit pas : par défaut, l'autorisation ne vaut que pour le terminal où elle a été donnée. Les opérations gardent donc le vrai terminal.
- **Pas de logos graphiques.** Il faudrait des images dont la licence autorise la redistribution, projet par projet, et aucune source fiable ne le dit. Les télécharger demanderait du réseau pour un simple affichage. À la place, un symbole par catégorie, facultatif et désactivé par défaut. Aucune autorisation d'auteur n'est en jeu, et rien n'est à détecter dans le terminal.
- **Symboles.** Chacun occupe une colonne et existe dans DejaVu Sans Mono. Les icônes Nerd Fonts sont prises dans la plage Font Awesome 4. La console Linux n'en affiche aucune.
- **Thèmes.** Un test calcule le contraste : 4,5 au moins pour `dark` et `light`, 7 pour `contrast`. Rien n'est garanti pour `terminal` ni pour les couleurs personnalisées. `NO_COLOR` l'emporte toujours.
- **Touches.** Seules les commandes à une lettre changent. Deux commandes sur la même touche sont refusées, car l'une d'elles peut supprimer un logiciel. Les touches des fenêtres de confirmation ne changent pas.
- **Profils.** Les variables sont lues comme `NOM=valeur`, sans shell ni substitution. Elles sont stockées en clair, dans un fichier lisible par vous seul. `info` et `export` n'en montrent au plus que le nom du profil.
- **Import.** Le fichier nomme des paquets, jamais des commandes. Chaque nom est validé, puis cherché par le gestionnaire local. Dépôts et AUR donnent deux opérations, chacune avec son plan. Un refus arrête tout, favoris et notes compris. Sinon, ils s'ajoutent à ce qui existe, sans rien remplacer.
- **Import entre gestionnaires.** Un paquet venu d'un autre gestionnaire est signalé, pas traduit : fait en phase 7 (§ 19).
- **Restent à faire.** Alias, sélection multiple, souris (faite, § 21), lancement dans un nouveau terminal, notifications.
- **Non vérifié.** Les icônes Nerd Fonts n'ont pas été vues dans un terminal équipé de cette police. L'import depuis l'AUR est testé avec un remplaçant de Paru.

## 19. Écarts constatés en phase 7

- **Un seul gestionnaire de système.** Pacman, sinon APT, sinon DNF. Un second, installé comme simple outil, n'est pas utilisé. `u` et `upgrade` sans précision s'adressent à lui.
- **Le nom du gestionnaire se donne avec `:`.** `cargo:nom`, car `/` sert déjà aux dépôts, aux noms npm (`@portée/nom`) et aux modules Go.
- **Deux familles d'adaptateurs.** Pacman, APT et DNF implémentent le contrat directement. Les sept autres partagent `source.rs`, qui applique les mêmes contrôles à tous : nom valide, paquet présent ou absent, version fixée, paquets dépendants.
- **Programmes du `PATH` de l'utilisateur.** Cargo, npm, uv, pipx, Go et Homebrew s'installent souvent dans le répertoire personnel. L'exigence d'un chemin détenu par root (§ 8) ne vaut donc que pour ce qui obtient les droits de root. Pour les autres : le fichier et son répertoire doivent appartenir à root ou à l'utilisateur et n'être modifiables par personne d'autre. Ils tournent sans privilège, depuis `/`, pour ignorer les réglages d'un projet.
- **Lecture sans exécution, sauf exceptions.** Go n'a pas de liste : `go version -m` lit les binaires de `GOBIN` sans les lancer. Flatpak et rpm sont interrogés par leurs propres commandes.
- **APT.** La vérification télécharge les listes dans notre cache, sans toucher à celles du système. L'aperçu vient de `apt-get -s`. `apt-get update` précède toute mise à jour, dans le même plan : s'il échoue, rien ne suit. Un nom terminé par `-` est refusé, car APT y verrait une suppression.
- **DNF.** La simulation demande root. L'aperçu se limite donc à la demande, et le dit. Les dépendants sont trouvés par `rpm -e --test`. DNF retire par défaut les dépendances devenues inutiles : TUIverse passe `--noautoremove`, sauf demande contraire.
- **Homebrew.** Les dépendants sont lus dans les reçus d'installation. Lors d'un essai sans accès à son serveur, `brew uninstall` a commencé à supprimer une dépendance encore utilisée. La cause n'est pas établie ; TUIverse vérifie donc lui-même. Homebrew retire aussi les dépendances devenues inutiles, et seule une variable l'en empêche : la commande affichée commence donc par `env HOMEBREW_NO_AUTOREMOVE=1`.
- **npm.** Les versions sont comparées à l'étiquette `latest`. Les paquets de `/usr/lib` appartiennent au système et sont ignorés.
- **Fixtures.** Elles reprennent la forme de réponses réelles, raccourcies.
- **Noms du catalogue.** `tests/names.py` les propose et les revérifie. Un nom n'est retenu que si le paquet déclare le même projet et fournit la commande, avec deux exceptions : Homebrew ne publie pas ses commandes, et sous Ubuntu le même nom que sous Arch suffit si la commande y est. Les noms pour DNF et Flatpak restent à faire.
- **Homonymes.** Un programme dont le catalogue ignore le paquet n'est plus écarté : sa commande donne un verdict *Probable*, jamais *Confirmé*.

## 20. Écarts constatés en phase 8

- **Aucune attente sans fin.** Un gestionnaire a 90 secondes pour répondre à une recherche ou à une vérification, dont 60 au plus pour les bases de pacman ; toute autre question s'arrête à cinq minutes. Le programme trop lent est arrêté avec ses enfants, et les autres réponses sont montrées. Un gestionnaire ne peut pas poser de question sur le terminal.
- **Fuzzing.** Trois cibles : programmes, fichiers, réponses des gestionnaires. La CI les lance une minute à chaque envoi, vingt chaque semaine. Une panique de la bibliothèque `goblin` y serait visible, alors que TUIverse la rattrape à l'usage.
- **Performances.** Avec 5 000 programmes et 4 cœurs déjà occupés : première image en 29 à 60 ms, première analyse en 2,6 s, analyse avec cache en 0,25 s. Les objectifs étant tenus, rien n'a été optimisé.
- **APT sans index.** Dans un conteneur Debian, `apt-cache policy` reconstruit son index à chaque appel et ajoute plus d'une seconde. Une installation ordinaire le conserve.
- **Un seul programme statique** par architecture, commun au `.deb`, au `.rpm` et à l'archive. Le paquet AUR `tuiverse` compile les sources, `tuiverse-bin` reprend l'archive.
- **RPM non signé.** La commande `rpm` de Fedora 45 le refuse. `dnf install` l'accepte et signale l'absence de signature. Signer demande une clé qui appartient à la personne qui publie.
- **Licences.** Un programme statique contient ses bibliothèques : `THIRD-PARTY.md`, produit à chaque construction, reprend leurs licences.
- **ARM64.** Construit et testé sur une machine ARM de GitHub, dans des conteneurs Debian, Ubuntu, Fedora et AlmaLinux. Pas essayé sur Arch Linux ARM ni sur un Raspberry Pi.
- **Rien n'est publié automatiquement.** Quelqu'un crée la version sur GitHub, et le workflow y ajoute les fichiers. Une étiquette seule ne prépare qu'un brouillon.

## 21. Refonte de l'interface, après le premier essai réel

- **Ce que l'essai a montré.** Neuf vues dont les noms ne disaient rien, des applications installées introuvables, une suppression cachée derrière une touche. Le dessin « Aurora » a été choisi parmi trois maquettes.
- **Trois onglets.** Installées, catalogue, mises à jour. Les autres vues sont dans un menu (`o`). La recherche ignore les onglets : installées, catalogue, puis réseau sur demande.
- **Des boutons plutôt que des touches à retenir.** Un bouton équivaut à sa touche habituelle, même si l'utilisateur a changé les siennes. Toute opération garde sa fenêtre de confirmation, où Entrée ne confirme pas.
- **Rien n'est deviné.** Tant que rien n'a été vérifié, l'onglet des mises à jour affiche un tiret, pas zéro.
- **Souris.** Seuls les clics et la molette sont demandés au terminal, pas les déplacements. Un clic hors d'une fenêtre l'abandonne, sauf si l'on y tape du texte.
- **Animations.** `motion.rs` ne contient que des positions et une horloge : sans lui, tout est à sa place finale. Onze images par seconde au repos, trente pendant un mouvement, aucune après une minute sans touche ou sans le focus. Désactivées par SSH, où elles coûteraient du réseau.
- **Coût mesuré.** 1 % d'un cœur et 160 Kio/s en 90×24, 3 % et 510 Kio/s en 220×60, rien sans animations. Première image en moins de 20 ms.
- **Couleurs.** 24 bits si le terminal l'annonce, sinon la plus proche parmi 256. Le contraste est vérifié aussi sur la ligne choisie et pour chaque catégorie.
- **Anglais seul.** Le réglage `language` est accepté et ignoré. Les descriptions françaises du catalogue restent dans les données, et la recherche les trouve encore. Celles des paquets viennent du gestionnaire, dans la langue qu'il choisit.
- **AppImage.** Le programme est déjà statique : l'AppImage n'ajoute qu'un fichier unique et une icône. Son lanceur vient du projet AppImage, à une version fixée et vérifiée par somme de contrôle. TUIverse ne transmet pas ses variables (`APPDIR`, `ARGV0`…) aux applications ouvertes, car certaines s'y trompent.

## 22. Seulement des applications vérifiées (1.0.1)

- **Ce que l'usage a montré.** Sur un Arch de 120 programmes, 36 des 97 lignes étaient *Probables*, et la plupart n'étaient pas des applications : Fish, `brltty-ttb`, `pinentry`… Utiliser curses ne prouve pas qu'un programme s'ouvre en plein écran.
- **La règle.** Une application est listée si le catalogue la connaît, par son paquet ou à défaut par sa commande, ou si l'utilisateur l'a confirmée (type, ajout, favori). Dans le doute, elle n'apparaît pas, même dans une recherche. « Every program » montre tout, et `c` corrige.
- **`not-apps.txt`.** Les commandes connues pour ne pas être des applications sont classées comme commandes ordinaires. Elles ne peuvent pas être aussi dans le catalogue : un test le vérifie.
- **`needs_arguments`.** Certaines vraies applications n'ouvrent rien sans fichier ni adresse. TUIverse les demande avant de lancer.
- **Pas de vérification en ligne depuis l'application.** Interroger GitHub enverrait la liste des programmes installés. La vérification est faite une fois pour tous, dans le catalogue.

## 23. Ouverture à la souris (1.0.2)

- **Ce que l'usage a montré.** Un double-clic ne fournit pas de terminal : le programme s'arrêtait, et son message n'était visible nulle part.
- **La fenêtre.** Sans terminal mais avec un bureau, TUIverse devient un terminal qui le relance : `TERMINAL`, `xdg-terminal-exec`, celui du bureau, puis les autres connus. Une AppImage est relancée par son fichier, car son contenu monté disparaît avec elle.
- **Le menu.** Proposé une fois par version, seulement à un fichier téléchargé. Trois fichiers dans le répertoire personnel, écrits après accord : le programme, l'entrée, l'icône.
- **Limite.** Un navigateur retire le droit d'exécution des fichiers qu'il télécharge. Seule l'archive le conserve.

## 24. Un catalogue vivant

Exigence de l'utilisateur, le 24 décembre 2026 : tout le catalogue est contrôlé chaque semaine, et les projets abandonnés en sont retirés automatiquement.

- **Ce qui est contrôlé.** Pour chaque projet : son dépôt répond, il n'est pas archivé, la date du dernier changement, ses versions, ses paquets. `tests/activity.py` le fait pour GitHub et GitLab, `tests/names.py --check` et `tests/catalog.sh` pour les paquets. Les autres sites sont lus à la main.
- **Quand un projet est retiré.** Son auteur l'a archivé ; ou son dépôt a disparu, constaté deux semaines de suite ; ou rien n'a changé depuis 24 mois et ni Arch ni un paquet Debian ne le maintient ; ou plus aucun gestionnaire ne le fournit. S'il a un successeur reconnu, la fiche le suit.
- **Pourquoi pas la date seule.** Au premier contrôle, dix projets n'avaient pas changé depuis 24 mois, dont cmatrix, w3m et nload. Ils fonctionnent, et les distributions les corrigent encore.
- **Une version absente n'est qu'un signal.** Certains projets n'en publient jamais. Une version qui disparaît est signalée, pas sanctionnée.
- **Retiré, pas effacé.** `retired = true` : l'application n'est plus proposée ni trouvée par la recherche, mais elle reste reconnue, ouverte et désinstallable là où elle est installée. Rien n'est désinstallé. Le retrait se défait en ôtant la ligne.
- **Toujours gardé.** christ-cli, par décision de l'utilisateur le 25 décembre 2026 : jamais retiré automatiquement, même archivé, silencieux ou sans paquet. `tests/activity.py` le signale par `kept`, et l'utilisateur est prévenu.
- **Un paquet, pas forcément Arch.** Une application entre au catalogue si au moins un gestionnaire connu de TUIverse la fournit, et si elle marche une fois installée. Gloom attend : son paquet npm a besoin de Bun sans le déclarer.
- **Recherche de nouveautés.** Chaque lundi, une tâche planifiée de Claude Code, extérieure à ce dépôt, cherche de nouvelles applications : tickets `[App]`, GitHub, awesome-ratatui, awesome-tuis, Terminal Trove. Elle envoie une liste à l'utilisateur et n'ajoute rien sans son accord ; à partir de cinq bons candidats environ, sinon elle les garde pour la semaine suivante.
- **Garde-fou.** Au-delà de cinq retraits d'un coup, rien n'est changé sans demander : c'est plus probablement une panne du contrôle.
- **Quand l'utilisateur le voit.** Avec le catalogue téléchargé (§25), sinon avec la version suivante. Chaque retrait est annoncé avec sa raison.
- **Premier contrôle.** castero et wiki-tui, archivés par leurs auteurs, sont retirés. Amfora, bmon et OpenCode avaient changé d'adresse.

## 25. Un catalogue séparé du programme (1.1.0)

Demande de l'utilisateur, le 24 décembre 2026 : le catalogue change sans nouvelle version de TUIverse.

- **Un seul fichier.** À chaque envoi sur `main`, si les contrôles passent, la CI écrit tout le catalogue dans `v1.json`, seul sur la branche `catalog`. Personne ne le modifie à la main.
- **Accord d'abord.** La question est posée une fois. Oui : un téléchargement par jour au plus, à l'ouverture. Non : rien, et `r` dans le catalogue repose la question. `catalog_updates` dans `config.toml` l'emporte.
- **Vie privée.** L'adresse est toujours la même et rien de la machine n'est envoyé. GitHub voit l'adresse IP, comme pour tout téléchargement.
- **Pas de bibliothèque réseau.** `curl`, à défaut `wget`, du système : chemin absolu, environnement vidé, sans les réglages de l'utilisateur, HTTPS seul, sans redirection, 20 secondes et 4 Mio au plus.
- **Ce qui est vérifié.** Les mêmes règles que pour une fiche écrite à la main : noms de paquets et de commandes, adresses HTTPS, textes sans caractère de contrôle. Une fiche refusée est ignorée. Un fichier qui perd plus de la moitié des applications est refusé entier, et l'ancien est gardé.
- **Compatibilité.** Un programme ancien ignore les champs et les catégories qu'il ne connaît pas. Un changement incompatible s'appellerait `v2.json`, et `v1.json` resterait.
- **Une version, son catalogue.** Le fichier gardé porte la version du programme : après une mise à jour, le catalogue du nouveau programme sert jusqu'au téléchargement suivant.
- **Risque accepté.** Qui contrôlerait le dépôt GitHub pourrait proposer un mauvais paquet plus vite qu'avec une version. Il ne pourrait ni lancer une commande, ni installer sans confirmation. Une signature, avec une clé gardée hors de GitHub, reste possible plus tard.

## 26. TUIverse se met à jour (1.1.2)

Demande de l'utilisateur, le 29 décembre 2026 : proposer dans Updates la nouvelle version de TUIverse.

- **Seulement sur demande.** `v`, `tuiverse updates` et `tuiverse upgrade tuiverse` lisent `SHA256SUMS` de la dernière version : ses noms de fichiers donnent le numéro, ses sommes servent ensuite. Rien n'est cherché à l'ouverture.
- **Comme il a été installé.** Le fichier en cours appartient à un paquet du projet : le nouveau paquet passe par pacman, APT, DNF ou zypper, avec leur propre confirmation. AppImage ou archive : le fichier est remplacé d'un coup, sans droits de plus. Tout le reste (Cargo, paquet d'un tiers, fichier du système sans paquet) est refusé avec une explication.
- **Une confirmation.** Le fichier, la commande ou le chemin remplacé sont montrés avant tout téléchargement. Un fichier dont la somme diffère est jeté.
- **Sans dépôt.** Le programme est statique : DNF et zypper n'ont pas à joindre leurs dépôts.
- **Jamais en arrière.** Seul un numéro plus grand est proposé, et une version en pre-release ne l'est pas.
- **Limite.** Les sommes viennent du même endroit que les fichiers : elles écartent un fichier abîmé, pas une prise de contrôle du dépôt GitHub. Une signature, avec une clé gardée hors de GitHub, y répondrait.

## 27. Une partie d'un paquet, ouverte par un mot (1.1.3)

Demande de l'utilisateur, le 1er janvier 2027 : proposer qbit-ops. Son paquet Python n'installe l'application qu'avec l'option `[tui]`, et elle s'ouvre par `qbit-ops tui`.

- **`subcommand`.** Un seul mot, sans tiret au début : un catalogue téléchargé ne peut donc pas glisser d'option à un programme. Il est ajouté si l'utilisateur ne donne ni argument ni profil, et se voit dans la fenêtre de lancement.
- **Options de paquet.** `nom[option]` seulement pour pipx et uv. Le paquet installé porte le nom seul : c'est lui qui sert à le reconnaître, le mettre à jour et le désinstaller. Une installation demandée sans option reçoit celle du catalogue, visible dans la commande avant l'accord.
- **Versions anciennes.** Jusqu'à la 1.1.2, le crochet est refusé dans un nom : la fiche est laissée de côté, et le reste du catalogue est lu.

## 28. Une ancienne copie qui passe devant (1.1.4)

Arrivé à l'utilisateur, le 1er janvier 2027 : une 1.1.0 dans `~/.local/bin` s'ouvrait à la place du paquet plus récent.

- **Rien n'est exécuté.** La version se lit dans le fichier. Depuis la 1.1.0, le programme contient le nom `catalog-<version>.json`. Une AppImage est compressée : la date de son archive désigne les versions publiées jusqu'à la 1.1.3, et le même nom suit l'archive depuis la 1.1.4. Ce qui n'est pas reconnu est ignoré.
- **Une confirmation, et non une suppression automatique.** L'utilisateur souhaitait que l'ancienne copie parte toute seule. La règle « pas de suppression non confirmée » reste : une fenêtre à l'ouverture, `y` supprime, Entrée ne fait rien. Garder les deux est retenu jusqu'à ce qu'une des copies change.
- **Un seul fichier.** Il doit être dans le dossier personnel, ne pas être un lien, n'appartenir à aucun gestionnaire, et avoir encore la version annoncée. L'entrée de menu qui l'ouvrait ouvre la nouvelle copie, ou disparaît si un paquet a déjà la sienne.
- **Dans les deux sens.** Si c'est l'ancienne qui est ouverte, elle s'efface et la nouvelle prend la suite.
- **Limite.** Les versions jusqu'à la 1.1.3 ne savent pas le signaler : il faut ouvrir la nouvelle une fois.
