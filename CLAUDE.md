# CLAUDE.md — cosmic-ext-audio-renamer

Ce fichier guide Claude dans le projet. Il est lu au début de chaque session.
On le met à jour à chaque décision prise. Les décisions sont dans [DECISIONS.md](DECISIONS.md), importé par ce fichier.

---

## 1. Vision

Une petite application de bureau, **pour le bureau COSMIC™** (Pop!_OS 24.04 et suivants), qui permet de **renommer les appareils audio** de manière visuelle : Bluetooth, USB, HDMI et carte son interne.

Exemple : des enceintes Bluetooth qui s'annoncent comme « Casque audio SW-208 » deviennent « Enceintes », avec le type et l'icône d'une enceinte.

### Ce que fait l'application

1. Au démarrage, elle **vérifie la compatibilité** : PipeWire en marche, WirePlumber 0.5 ou plus récent, BlueZ (facultatif : sans lui, pas de Bluetooth).
2. Elle **liste les appareils**, une page par type dans un menu à gauche, avec leurs sorties et leurs entrées.
3. Pour chaque sortie ou entrée, on change le **nom** et le **type** (enceintes, casque, écran…), ce qui change l'icône. Le **nom d'origine** est affiché quand il diffère. « Rétablir » remet les valeurs d'origine.
4. « Appliquer » écrit **un seul fichier de règles** WirePlumber, qui appartient à l'application, met à jour l'**alias BlueZ** des appareils Bluetooth, relance WirePlumber et reconnecte les appareils Bluetooth.

### Ce qu'elle ne fait pas

- Elle ne touche à **aucun fichier système** et ne demande jamais `sudo`.
- Elle ne modifie **pas les `nick`** (par exemple le nom de l'écran lu par le câble HDMI) : seulement le nom affiché (`description`), le type (`form-factor`) et l'icône (`icon-name`).
- Elle ne gère pas PulseAudio : sur un système sans PipeWire, elle affiche ce qui manque.
- Elle ne peut pas changer ce qui vient de la **classe Bluetooth** que l'appareil annonce lui-même : l'icône du panneau Bluetooth, et le **nom du port** (« Casque audio » dans « Casque audio - Enceintes »). Changer la classe en cache dans BlueZ ne tient pas : l'appareil la renvoie à chaque connexion (testé le 2026-12-07, voir [DECISIONS.md](DECISIONS.md)).

### Nom et marque

- La charte de la marque COSMIC™ demande aux applications tierces de ne pas laisser croire qu'elles sont officielles.
- Paquet et binaire : **`cosmic-ext-audio-renamer`** (le préfixe conseillé aux applications tierces). App ID : **`co.scopa.AudioRenamer`**. Jamais de préfixe `cosmic-` seul, ni `com.system76.`.
- On peut écrire « pour le bureau COSMIC™ » (avec le ™), jamais « application COSMIC » ni le logo.
- Avant une publication, le dépôt prend le nom du paquet (`cosmic-ext-audio-renamer`).

---

## 2. Stack technique

### Décidé

| Domaine | Choix | Raison |
|---|---|---|
| Langage | **Rust** (édition 2024) | — |
| Interface | **libcosmic**, fixé à un commit (dépendance git, fonctions par défaut + `wgpu` + `about`) | L'application ressemble aux autres apps COSMIC et suit le thème |
| Lecture des appareils | **`pw-dump`** (JSON lu avec `serde` + `serde_json`) | Pas de C à compiler, code simple |
| BlueZ (présence, alias, reconnexion) | **zbus** 5 (`default-features = false`, feature `tokio`) | D-Bus en Rust pur, déjà utilisé par COSMIC |
| Relance de WirePlumber | `systemctl --user restart wireplumber` | Un seul appel |
| Tâches en arrière-plan | **tokio** (features `process`, `time`) | Exécuteur de libcosmic ; `time` pour attendre le retour des sorties après la relance de WirePlumber |
| Textes de l'interface | **i18n-embed** + **i18n-embed-fl** (Fluent), comme le modèle officiel ; **anglais** (langue de repli, `i18n/en/`) et **français** (`i18n/fr/`) | Ajouter une langue sans toucher au code |
| Langue du code | **Anglais**. Les termes métier ont leur équivalent FR ↔ EN dans [GLOSSARY.md](GLOSSARY.md) | — |
| Langue des commits et des branches | **Français** | — |
| Langues de l'interface | **Anglais** (repli) et **français**, choisies selon la langue du système ; `.desktop` et métadonnées dans les deux | Utilisable hors des systèmes en français |
| Coverage | **cargo-llvm-cov**, au moins **85 %** des lignes, sans `system.rs` ni `main.rs` ; mesuré et donné à chaque incrément, des tests ajoutés s'il descend en dessous | `system.rs` ne se teste pas sans PipeWire ni BlueZ ; l'interface se teste par `update` et `view` |
| Lecture des fichiers existants | **`spa-json-dump`** (PipeWire, paquet `pipewire-bin` comme `pw-dump`) convertit le SPA-JSON en JSON, lu avec `serde_json` | Le vrai parseur de PipeWire, sans dépendance ni parseur écrit à la main |
| Expressions régulières (`~` de WirePlumber) | **regex-lite** | Petite, rapide à compiler, suffisante pour des noms techniques |
| Outil de tâches | **`just`** (`justfile`) : `check`, `validate`, `deb`, `install`, `uninstall` | Comme le modèle officiel et les apps COSMIC |
| Profil `release` | `strip = true` (binaire de 33 Mo au lieu de 46) | `lto` mesuré sans gain |
| Installation | **`just install`** dans `~/.local` (binaire, `.desktop`, icône, métadonnées AppStream), sans `sudo` ; `just uninstall` | Installer pour soi sans toucher au système |
| Licence | **GPL-3.0-only** (`LICENSE`) | Comme les apps COSMIC de System76 |
| Distribution | **Paquet `.deb`** avec **cargo-deb** (`just deb`, configuration dans `Cargo.toml`) ; pas de Flatpak | Dépendances déclarées ; Flatpak demanderait de sortir du bac à sable |
| Format des règles | Fichier de WirePlumber 0.5 écrit en **JSON strict** (le SPA-JSON l'accepte) : `~/.config/wireplumber/wireplumber.conf.d/90-cosmic-ext-audio-renamer.conf` | Le numéro 90 passe après les fichiers écrits à la main ; relu avec `serde_json`, sans parseur SPA-JSON |

### À décider (ne rien supposer, demander)

Rien pour l'instant. Un nouveau sujet ouvert s'ajoute ici, avec sa piste et son statut.

---

## 3. Règles de travail (obligatoires)

### Incréments et branches

- On avance par **petits incréments**.
- Chaque incrément a **sa propre branche git** : `increment-<n>-<sujet>`. Même un changement de documentation passe par une branche, jamais par un commit direct sur `main`.
- Une branche n'est mergée (`--no-ff`, message « Merge de l'incrément n : … ») que si :
  1. Claude l'a testée (tests, `cargo fmt` et `cargo clippy` au vert, application lancée) ;
  2. l'utilisateur a **explicitement confirmé** que le résultat lui convient.
- Ne jamais merger sans cette confirmation. Ne jamais pousser sans accord explicite.
- Seule `main` est poussée sur GitHub (remote `origin`, en SSH) ; les branches d'incréments restent locales.
- Les commits utilisent l'adresse noreply GitHub (`127855857+NicolasB-Pro@users.noreply.github.com`, réglée dans ce dépôt) : jamais d'adresse personnelle dans l'historique publié.
- Un incrément mergé est déplacé dans [docs/HISTORIQUE.md](docs/HISTORIQUE.md), dans le commit de son merge.

### Avant de coder

- **Ne jamais écrire de code sans que l'utilisateur ait relu et validé la proposition.**
  - D'abord : présenter l'approche, les fichiers touchés et des extraits de code.
  - Ensuite : attendre le feu vert.
  - Enfin : implémenter.
- L'utilisateur se perfectionne en Rust : être prêt à expliquer clairement n'importe quel morceau de code (ownership, lifetimes, traits, async, gestion d'erreurs…), et les concepts de libcosmic et d'iced (modèle `Application`, `Message`, `update`, `view`, `Task`).
- **Avant de modifier le système de l'utilisateur** (relancer WirePlumber, écrire dans `~/.config`, changer un alias Bluetooth) en dehors des tests de l'application, demander son accord : la relance de WirePlumber coupe le son quelques secondes.

### Dépendances

- **Ne jamais choisir une dépendance seul.**
- Proposer 2 ou 3 options, avec leurs avantages et inconvénients, plus une recommandation. **L'utilisateur décide.**
- Une fois la décision prise, la noter dans [DECISIONS.md](DECISIONS.md) et dans la section 2.
- Une dépendance git (libcosmic) est toujours fixée à un commit (`rev`).

### Doutes

- **Ne jamais deviner ni interpréter.**
- Au moindre doute, poser la question avant d'agir.

---

## 4. Qualité

### Tests

- Toute nouvelle fonctionnalité est testée.
- **Un test doit pouvoir échouer si la fonctionnalité casse** : pas de test d'une constante comparée à son littéral ni d'un texte fixe.
- **Les règles sont des fonctions pures**, testées par des tests unitaires (module `#[cfg(test)]` du fichier) : lecture de `pw-dump` (`devices.rs`), compatibilité (`compat.rs`), écriture et lecture du fichier de règles (`rules.rs`).
- **Tout ce qui touche au système** (commandes, D-Bus, fichiers) est isolé dans `system.rs`, le plus mince possible. Il se vérifie en lançant l'application.
- Les tests n'ont jamais besoin de PipeWire, de BlueZ, ni d'écrire dans `~/.config` : les données de test sont dans `tests/fixtures/`.
- Les données de test sont **anonymisées** (adresses Bluetooth, numéros de série).

### Linters et formatage

- `cargo fmt` et `cargo clippy --all-targets -- -D warnings` sans aucun warning.
- Les linters et les tests passent avant toute demande de merge.

### Coverage

- Mesuré avec `cargo llvm-cov` (commande dans le README), sans `system.rs` ni `main.rs`.
- **Au moins 85 % des lignes.** Le chiffre est donné à l'utilisateur à chaque incrément ; s'il descend en dessous, on ajoute des tests (qui peuvent échouer, voir plus haut).

### Sécurité et données

- L'application n'écrit **que son propre fichier de règles**. Elle ne modifie jamais le contenu d'un fichier qu'elle n'a pas créé : les fichiers existants sont seulement lus (import), et **désactivés** (renommés en `.conf.bak`, jamais supprimés) seulement si l'utilisateur coche la case et confirme « Appliquer ».
- Un nom saisi est enregistré **sans les espaces de début et de fin**, et **échappé** dans le fichier de règles (guillemets, barres obliques inverses).
- Les règles visent un appareil par son **nom technique** (`node.name`, `device.name`), jamais par son nom affiché.
- Le fichier de règles est **écrit en entier à chaque fois** (fichier temporaire, puis renommage), jamais modifié morceau par morceau.

### Style de code

- Code **simple, lisible et efficace**.
- Pas de fioriture, pas d'abstraction prématurée, pas d'improvisation.
- Ne faire que ce que l'incrément demande, rien de plus.
- Les textes de l'interface passent tous par `fl!()`, en anglais (`i18n/en/`) et en français (`i18n/fr/`) ; un test vérifie que les deux ont les mêmes textes et les mêmes variables.

---

## 5. Structure du dépôt

```
AudioRenamerCosmic/
├── CLAUDE.md, GLOSSARY.md
├── DECISIONS.md          # décisions datées (importé par CLAUDE.md)
├── README.md             # installation, prérequis, toutes les commandes
├── docs/
│   └── HISTORIQUE.md     # incréments déjà mergés
├── LICENSE               # GPL-3.0
├── justfile              # check, validate, deb, install, uninstall
├── Cargo.toml, Cargo.lock, i18n.toml
├── res/                  # .desktop, métadonnées AppStream, icône (hicolor)
├── i18n/en/, i18n/fr/    # textes de l'interface (Fluent), anglais en repli
├── src/
│   ├── main.rs           # lancement : langue, taille de la fenêtre ; tests du .desktop et des métadonnées
│   ├── app/              # la fenêtre libcosmic
│   │   ├── mod.rs        # états, messages, update, menu, ce que fait « Appliquer »
│   │   ├── devices_page.rs  # page d'un type d'appareil : sorties et entrées
│   │   ├── files_page.rs # page « Fichiers existants »
│   │   └── tests.rs      # tests de la fenêtre (update et view, sans fenêtre)
│   ├── compat.rs         # compatibilité (pur, testé)
│   ├── import.rs         # fichiers écrits à la main : import, règles orphelines (pur, testé)
│   ├── devices.rs        # lecture de pw-dump (pur, testé)
│   ├── rules.rs          # fichier de règles, renommages, alias Bluetooth (pur, testé)
│   ├── system.rs         # commandes et D-Bus (seul module qui touche au système)
│   └── i18n.rs           # macro fl!()
└── tests/fixtures/       # données de test anonymisées (pw-dump.json, fichiers écrits à la main convertis en JSON)
```

### Commandes

- **Toutes les commandes sont documentées dans [README.md](README.md).**
- **Ce README doit être maintenu strictement à jour** : toute commande ajoutée, modifiée ou supprimée y est reportée, dans le même commit.

---

## 6. Journal des décisions

Les décisions sont dans [DECISIONS.md](DECISIONS.md), importé ci-dessous. Chaque décision prise ajoute une ligne (date, sujet, choix, raison).

@DECISIONS.md

---

## 7. Prochaines étapes

Les incréments 1 à 12 sont mergés : voir [docs/HISTORIQUE.md](docs/HISTORIQUE.md).

Le dépôt est publié sur GitHub : https://github.com/NicolasB-Pro/cosmic-ext-audio-renamer (`main` et le tag `v0.1.0`).

13. Incrément 13 : conformité avec COSMIC Orbit et le modèle `cosmic-app-template` (™, métadonnées AppStream, page « À propos », marge de l'icône, en-têtes SPDX, version 0.2.0).
14. Plus tard, avec l'accord de l'utilisateur : publier la version 0.2.0, puis demander l'ajout au catalogue COSMIC Orbit.
