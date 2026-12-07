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
| 2026-12-07 | Fichiers existants | Importés au premier lancement (incrément 5), puis suppression proposée ; une règle qui ne vise aucun appareil présent est signalée et ignorée | Éviter deux sources de règles qui se contredisent |
| 2026-12-07 | Classement HDMI | Une carte est HDMI si tous ses profils (hors `off` et `pro-audio`) sont HDMI | Une carte HDMI sans sortie active (profil `off`) reste classée HDMI ; ALSA nomme aussi « hdmi » le DisplayPort |
| 2026-12-07 | Version de WirePlumber | Lue sur la ligne « Linked with libwireplumber » de `wireplumber --version` | C'est la bibliothèque réellement chargée |
| 2026-12-07 | Organisation du code | Règles en fonctions pures testées (`compat.rs`, `devices.rs`) ; tout accès au système dans `system.rs` | Tester sans PipeWire ni BlueZ |
| 2026-12-07 | Marque COSMIC™ | Paquet `cosmic-ext-audio-renamer`, App ID `co.scopa.AudioRenamer`, mention « pour le bureau COSMIC™ » ; dépôt renommé comme le paquet avant une publication | Charte de la marque COSMIC (applications tierces) |
| 2026-12-07 | Langues | Code en anglais (glossaire), commits, branches et interface en français ; textes par Fluent (`i18n/fr/`) | Comme Échelle ; ajouter une langue sans toucher au code |
| 2026-12-07 | Nom du port Bluetooth | Pas d'option pour le changer : le port (« Casque audio » dans « Casque audio - Enceintes ») reste celui que PipeWire déduit de la classe Bluetooth de l'appareil | Une règle WirePlumber (`device.form-factor`) n'y change rien ; BlueZ ne permet pas de forcer la classe (propriété `Class` en lecture seule) ; la classe changée à la main dans `/var/lib/bluetooth/…/info` (root) donne bien « Haut-parleur », mais l'appareil renvoie sa classe d'origine quand il se reconnecte de lui-même (testé avec des enceintes SW-208) |
| 2026-12-07 | Lecture du fichier de règles | Le fichier de l'application est écrit en JSON strict, avec `serde_json`, et relu de la même façon au démarrage ; un fichier illisible désactive « Appliquer » | Le SPA-JSON accepte le JSON (vérifié avec `pw-config`, PipeWire 1.6.8) ; échappement fait par `serde_json` ; ne rien écraser sans accord |
| 2026-12-07 | Cible des règles Bluetooth | `node.name` avec une expression régulière sur la partie stable : `~bluez_output.<adresse>.*` | Le suffixe (`.1`) d'un node Bluetooth peut changer avec le profil |
| 2026-12-07 | Alias BlueZ | Le nom de la sortie, sinon celui de l'entrée ; un alias vide (BlueZ reprend le nom annoncé) quand le renommage est retiré ; seulement pour les appareils dont les règles changent | Un appareil Bluetooth a un seul alias pour sa sortie et son entrée |
| 2026-12-07 | ~~Types proposés~~ | ~~Inchangé, Enceintes, Casque, Casque-micro, Écran / téléviseur, Micro, Webcam, Carte son interne~~ | Remplacée par « Types proposés (avec le Bluetooth) » ci-dessous |
| 2026-12-07 | Types proposés (avec le Bluetooth) | Inchangé, Enceintes (`speaker`), Enceinte portable (`portable`), Chaîne hi-fi (`hifi`), Casque (`headphone`), Casque-micro (`headset`), Kit mains libres (`hands-free`), Écran / téléviseur (`tv`), Voiture (`car`), Micro (`microphone`), Webcam (`webcam`), Carte son interne (`internal`) ; l'icône suit le type (`audio-speakers` pour les trois enceintes, `audio-headset` pour le kit mains libres, `audio-card` pour la voiture) | Tous les types que le module Bluetooth de PipeWire déduit de la classe (vérifié dans `libspa-bluez5.so`), plus ceux de l'USB, de l'HDMI et de la carte son interne |
| 2026-12-07 | ~~« Appliquer »~~ | ~~Boîte de confirmation avant ; puis fichier, alias, relance de WirePlumber, reconnexion Bluetooth, 2 s d'attente, nouvelle recherche~~ | Remplacée par « « Appliquer » (ordre) » et « Attente après « Appliquer » » ci-dessous |
| 2026-12-07 | « Appliquer » (ordre) | Boîte de confirmation avant ; puis fichier, alias, relance de WirePlumber, reconnexion Bluetooth, attente, nouvelle recherche | La relance coupe le son ; laisser WirePlumber recréer les sorties avant de les relire |
| 2026-12-07 | Attente après « Appliquer » | Relire `pw-dump` toutes les 0,5 s jusqu'au retour de toutes les sorties et entrées présentes avant (par leur cible), 30 s au plus | Après la relance de WirePlumber, des enceintes Bluetooth sont revenues au bout d'environ 19 s : la rubrique Bluetooth manquait après 2 s fixes |
| 2026-12-07 | Feature `time` de tokio | Ajoutée (pas de nouvelle dépendance) | Attendre 2 s après la relance de WirePlumber |
| 2026-12-07 | Coverage | `cargo-llvm-cov`, au moins 85 % des lignes, sans `system.rs` ni `main.rs` ; donné à chaque incrément, tests ajoutés s'il descend en dessous | `system.rs` touche au système (non testé, par règle) ; `app.rs` se teste par `update` et `view` sans fenêtre |
| 2026-12-07 | Nom d'origine | Calculé, pas stocké : ALSA = `device.description` + « » + `device.profile.description` du node ; Bluetooth = `Name` de BlueZ ; affiché sous le champ quand il diffère du nom actuel, et en gris dans le champ vide | Fonctionne aussi pour les sorties déjà renommées ; c'est ce que donne « Rétablir » (règles écrites à la main comprises, jusqu'à l'incrément 5) ; vérifié sur les 6 sorties et entrées ALSA du fixture |
| 2026-12-07 | Menu de gauche | Un menu `nav_bar` de libcosmic avec une page par type (Bluetooth, USB, HDMI, Carte son interne), toujours les 4 ; une page vide affiche un message ; la page choisie est gardée entre les recherches ; au premier lancement, la première page qui a des appareils ; pas de menu sur les écrans « incompatible » et « illisible » ; les modifications en attente sont partagées entre les pages | Comme Paramètres COSMIC ; un appareil Bluetooth peut être absent quelques secondes pendant sa reconnexion : son entrée ne doit pas disparaître |
| 2026-12-07 | Fenêtre et libellés | Fenêtre de 1000 × 600 au lancement ; « Nom d'origine » et « Sortie » / « Entrée » en gras sous le champ | Essayé en 1100 × 800 : un peu grand ; lisibilité |
| 2026-12-07 | Ordre des incréments | Le menu de gauche devient l'incrément 4 ; l'import des fichiers existants passe au 5, l'installation au 6 | Demandé après l'incrément 3 |
| 2026-12-07 | Méthode | Petits incréments, une branche chacun, proposition validée avant le code, merge `--no-ff` après accord explicite | Comme Échelle |
