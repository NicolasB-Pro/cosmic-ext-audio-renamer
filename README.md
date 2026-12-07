# cosmic-ext-audio-renamer

Renommer les appareils audio (Bluetooth, USB, HDMI, carte son interne), pour le bureau COSMIC™.

Des enceintes Bluetooth qui s'annoncent comme « Casque audio SW-208 » peuvent devenir « Enceintes », avec l'icône d'une enceinte, dans les réglages du son.

Ce projet n'est pas une application officielle de COSMIC™ ni de System76.

## Prérequis

### Pour utiliser l'application

- **PipeWire**, en marche (le serveur de son de Pop!_OS depuis la 22.04).
- **WirePlumber 0.5** ou plus récent.
- **BlueZ**, facultatif : sans lui, les appareils Bluetooth ne sont pas listés.

L'application vérifie tout cela au démarrage et affiche ce qui manque.

### Pour la compiler

- [rustup](https://rustup.rs), avec une version stable récente de Rust (testé avec la 1.99.1).
- Les bibliothèques de développement dont libcosmic a besoin :

  ```bash
  sudo apt install libxkbcommon-dev pkg-config
  ```

## Commandes

| Commande | Rôle |
|---|---|
| `cargo run` | Compiler et lancer l'application |
| `cargo build --release` | Compiler la version optimisée (`target/release/cosmic-ext-audio-renamer`) |
| `cargo test` | Lancer les tests (sans PipeWire ni BlueZ : données dans `tests/fixtures/`) |
| `cargo fmt` | Formater le code (`cargo fmt --check` pour vérifier seulement) |
| `cargo clippy --all-targets -- -D warnings` | Linter, sans aucun warning toléré |

## Ce que l'application modifie

Pour l'instant (incrément 1), rien : elle lit seulement le système.

À partir de l'incrément 2 :
- elle écrit un seul fichier, `~/.config/wireplumber/wireplumber.conf.d/90-cosmic-ext-audio-renamer.conf`, et ne touche à aucun autre ;
- elle change l'alias BlueZ des appareils Bluetooth renommés ;
- elle relance WirePlumber (`systemctl --user restart wireplumber`) : le son est coupé quelques secondes.

Pour tout annuler : supprimer ce fichier, puis relancer WirePlumber.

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
