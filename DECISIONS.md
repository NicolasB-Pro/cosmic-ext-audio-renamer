# Décisions — cosmic-ext-audio-renamer

Ce fichier est importé par [CLAUDE.md](CLAUDE.md) : il est chargé au début de chaque session.

**Règles**
- Une ligne par décision : date, sujet, choix, raison.
- Une décision qui en remplace une autre le dit, et l'ancienne ligne est barrée (`~~…~~`) avec la mention de ce qui la remplace.
- Avant de proposer un incrément, relire les décisions qu'il touche.

| Date | Sujet | Décision | Raison |
|---|---|---|---|
| 2026-12-07 | But | Renommer visuellement les sorties et entrées audio (Bluetooth, USB, HDMI, carte son interne), et changer leur type et leur icône | Des enceintes Bluetooth s'annonçaient comme un casque |
| 2026-12-07 | Systèmes visés | Pop!_OS avec COSMIC ; PipeWire, WirePlumber ≥ 0.5 obligatoires ; BlueZ facultatif (sans lui, pas de Bluetooth) ; PulseAudio non géré | Pop!_OS utilise PipeWire depuis la 22.04 ; WirePlumber 0.4 avait un autre format (Lua) ; `pipewire-media-session` n'existe plus en 24.04 |
| 2026-12-07 | Interface | libcosmic, dépendance git fixée à un commit, fonctions par défaut + `wgpu` | Ressemble aux apps COSMIC, suit le thème ; libcosmic n'est pas sur crates.io |
| 2026-12-07 | Lecture des appareils | `pw-dump` lu avec `serde_json` (pas la crate `pipewire`) | Pas de C à compiler ; la crate `pipewire` imposerait une boucle et des threads |
| 2026-12-07 | BlueZ | zbus 5 (présence sur D-Bus, alias, reconnexion) | Appels typés, D-Bus en Rust pur |
| 2026-12-07 | Relance de WirePlumber | `systemctl --user restart wireplumber` | Un seul appel |
| 2026-12-07 | Règles | Un seul fichier, `90-cosmic-ext-audio-renamer.conf`, appartenant à l'application, réécrit en entier à chaque « Appliquer » | Une seule source de vérité ; passe après les fichiers écrits à la main |
| 2026-12-07 | Ce qui est renommé | Chaque sortie et chaque entrée (`node.description`), pas seulement la carte | Renommer la carte seule donne « Arctis Nova Pro Stéréo analogique » |
| 2026-12-07 | Propriétés modifiées | `description`, `form-factor`, `icon-name` ; jamais les `nick` | Le `node.nick` HDMI porte le nom de l'écran (« BenQ XL2411Z ») |
| 2026-12-07 | Sorties et entrées | Les deux | Les micros et la webcam se renomment aussi |
| 2026-12-07 | Fichiers existants | Importés au premier lancement (incrément 4), puis suppression proposée ; une règle qui ne vise aucun appareil présent est signalée et ignorée | Éviter deux sources de règles qui se contredisent |
| 2026-12-07 | Classement HDMI | Une carte est HDMI si tous ses profils (hors `off` et `pro-audio`) sont HDMI | Une carte HDMI sans sortie active (profil `off`) reste classée HDMI ; ALSA nomme aussi « hdmi » le DisplayPort |
| 2026-12-07 | Version de WirePlumber | Lue sur la ligne « Linked with libwireplumber » de `wireplumber --version` | C'est la bibliothèque réellement chargée |
| 2026-12-07 | Organisation du code | Règles en fonctions pures testées (`compat.rs`, `devices.rs`) ; tout accès au système dans `system.rs` | Tester sans PipeWire ni BlueZ |
| 2026-12-07 | Marque COSMIC™ | Paquet `cosmic-ext-audio-renamer`, App ID `co.scopa.AudioRenamer`, mention « pour le bureau COSMIC™ » ; dépôt renommé comme le paquet avant une publication | Charte de la marque COSMIC (applications tierces) |
| 2026-12-07 | Langues | Code en anglais (glossaire), commits, branches et interface en français ; textes par Fluent (`i18n/fr/`) | Comme Échelle ; ajouter une langue sans toucher au code |
| 2026-12-07 | Nom du port Bluetooth | Pas d'option pour le changer : le port (« Casque audio » dans « Casque audio - Enceintes ») reste celui que PipeWire déduit de la classe Bluetooth de l'appareil | Une règle WirePlumber (`device.form-factor`) n'y change rien ; BlueZ ne permet pas de forcer la classe (propriété `Class` en lecture seule) ; la classe changée à la main dans `/var/lib/bluetooth/…/info` (root) donne bien « Haut-parleur », mais l'appareil renvoie sa classe d'origine quand il se reconnecte de lui-même (testé avec des enceintes SW-208) |
| 2026-12-07 | Méthode | Petits incréments, une branche chacun, proposition validée avant le code, merge `--no-ff` après accord explicite | Comme Échelle |
