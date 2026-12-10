# cosmic-ext-audio-renamer

Renomme les appareils audio (Bluetooth, USB, HDMI, carte son interne), pour le bureau COSMIC™.

Des enceintes Bluetooth qui s'annoncent comme « Casque audio SW-208 » peuvent devenir « Enceintes PC », avec l'icône d'une enceinte, dans les réglages du son de POP OS.

Ce projet n'est pas une application officielle de COSMIC™ ni de System76.

Dépôt : https://github.com/NicolasB-Pro/cosmic-ext-audio-renamer

L'interface est en anglais et en français, selon la langue du système.

## Prérequis

### Pour utiliser l'application

- **PipeWire**, en marche (le serveur de son de Pop!_OS depuis la 22.04), avec son outil `pw-dump` (paquet `pipewire-bin`, installé avec PipeWire).
- **`spa-json-dump`**, du même paquet, facultatif : sans lui, les fichiers de règles écrits à la main ne peuvent pas être importés.
- **WirePlumber 0.5** ou plus récent.
- **BlueZ**, facultatif : sans lui, les appareils Bluetooth ne sont pas listés.

L'application vérifie tout cela au démarrage et affiche ce qui manque.

### Pour la compiler

- [rustup](https://rustup.rs), avec une version stable récente de Rust (testé avec la 1.99.1).
- Les bibliothèques de développement dont libcosmic a besoin :

  ```bash
  sudo apt install libxkbcommon-dev pkg-config
  ```

- [just](https://github.com/casey/just), pour les commandes d'installation et de vérification :

  ```bash
  sudo apt install just
  ```

## Installation

Pour vous seul, dans `~/.local`, sans droits administrateur :

```bash
just install
```

L'application apparaît alors dans le lanceur. Pour la retirer :

```bash
just uninstall
```

### Paquet `.deb`

Pour tout le système, dans `/usr`. Il faut [cargo-deb](https://github.com/kornelski/cargo-deb), une fois :

```bash
cargo install cargo-deb
```

Construire le paquet (`target/debian/cosmic-ext-audio-renamer_<version>_amd64.deb`) :

```bash
just deb
```

L'installer (il déclare ses dépendances : `pipewire-bin`, `wireplumber` 0.5 ou plus récent, et `bluez` en recommandé) :

```bash
sudo apt install ./target/debian/cosmic-ext-audio-renamer_0.2.0-1_amd64.deb
```

Si l'application est aussi installée dans `~/.local`, retirez d'abord cette version (`just uninstall`) : sinon, c'est elle que le lanceur ouvre. Si l'application était installée dans `~/.local` pendant que la session était ouverte, le lanceur peut garder l'ancienne icône en mémoire : fermez puis rouvrez la session. Une première installation n'a pas ce problème (vérifié : l'icône apparaît tout de suite). Pour retirer le paquet :

```bash
sudo apt remove cosmic-ext-audio-renamer
```

## Commandes

| Commande | Rôle |
|---|---|
| `cargo run` | Compiler et lancer l'application |
| `cargo build --release` | Compiler la version optimisée (`target/release/cosmic-ext-audio-renamer`) |
| `cargo test` | Lancer les tests (sans PipeWire ni BlueZ : données dans `tests/fixtures/`) |
| `cargo llvm-cov --ignore-filename-regex '(system\|main)\.rs' --fail-under-lines 85` | Coverage des tests (sans `system.rs` ni `main.rs`), en échec sous 85 % des lignes ; il faut [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov) (`cargo install cargo-llvm-cov`) |
| `cargo fmt` | Formater le code (`cargo fmt --check` pour vérifier seulement) |
| `cargo clippy --all-targets -- -D warnings` | Linter, sans aucun warning toléré |
| `just` | Lister les commandes du `justfile` |
| `just check` | Formatage, linter, tests et coverage (les quatre commandes ci-dessus) |
| `just validate` | Vérifier le fichier `.desktop` et les métadonnées AppStream (`desktop-file-validate`, `appstreamcli`) |
| `just deb` | Construire le paquet `.deb` dans `target/debian/` (il faut `cargo-deb`) |
| `just install` | Compiler et installer dans `~/.local` : binaire, `.desktop`, icône, métadonnées |
| `just uninstall` | Retirer ce que `just install` a copié |

## Ce que l'application modifie

Quand on clique sur « Appliquer » (et seulement à ce moment-là) :
- elle écrit un seul fichier, `~/.config/wireplumber/wireplumber.conf.d/90-cosmic-ext-audio-renamer.conf`, et ne touche à aucun autre ;
- elle change l'alias BlueZ des appareils Bluetooth renommés (le nom de la sortie, sinon celui de l'entrée) ;
- elle relance WirePlumber (`systemctl --user restart wireplumber`) : le son est coupé quelques secondes ;
- elle reconnecte les appareils Bluetooth présents, sans les déconnecter, dès que WirePlumber est prêt : leur son revient en quelques secondes. Si une étape Bluetooth échoue (appareil éteint entre-temps, reconnexion refusée), elle continue quand même, relance WirePlumber et affiche ce qui a échoué ;
- si vous l'avez demandé dans la page « Fichiers existants », elle désactive vos fichiers de règles écrits à la main en les renommant en `.conf.bak` (WirePlumber les ignore alors). Elle ne les supprime jamais et ne change jamais leur contenu.

Ce fichier est écrit en JSON strict (que WirePlumber accepte) : l'application le relit au démarrage. S'il a été modifié à la main et n'est plus lisible, « Appliquer » est désactivé. S'il a changé entre la recherche et « Appliquer » (modifié à la main ou par une autre fenêtre), rien n'est écrit : il faut cliquer sur « Actualiser ». Il est écrit dans un fichier temporaire, forcé sur le disque, puis renommé : jamais à moitié écrit.

Pour tout annuler : supprimer ce fichier, enlever `.bak` aux fichiers désactivés, puis relancer WirePlumber.

```bash
rm ~/.config/wireplumber/wireplumber.conf.d/90-cosmic-ext-audio-renamer.conf
```

```bash
systemctl --user restart wireplumber
```

## Documentation du projet

- [CLAUDE.md](CLAUDE.md) : vision, stack, règles de travail, prochaines étapes.
- [DECISIONS.md](DECISIONS.md) : les décisions prises, datées.
- [GLOSSARY.md](GLOSSARY.md) : les termes métier, en français et en anglais.
- [docs/HISTORIQUE.md](docs/HISTORIQUE.md) : les incréments déjà mergés.

## Licence

GPL-3.0-only : voir [LICENSE](LICENSE).
