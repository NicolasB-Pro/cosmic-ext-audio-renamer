# Historique des incréments

Les incréments déjà mergés, dans l'ordre. Les incréments à venir sont dans [CLAUDE.md](../CLAUDE.md) (section 7) ; les décisions dans [DECISIONS.md](../DECISIONS.md).

1. ✅ Incrément 1 (`increment-1-compatibilite-et-liste`) : vérification de la compatibilité au démarrage (PipeWire, WirePlumber ≥ 0.5, BlueZ facultatif) ; liste des appareils audio par type (Bluetooth, USB, HDMI, carte son interne), avec leurs sorties et leurs entrées, en lecture seule ; bouton « Actualiser » ; paquet nommé `cosmic-ext-audio-renamer` (charte COSMIC™). Mergé.
2. ✅ Incrément 2 (`increment-2-renommer`) : nom et type (avec l'icône) de chaque sortie et entrée, bouton « Rétablir » ; « Appliquer » après confirmation : fichier de règles `90-cosmic-ext-audio-renamer.conf` écrit en JSON strict et relu au démarrage, alias BlueZ, relance de WirePlumber, reconnexion des seuls appareils Bluetooth modifiés ; onze types, dont ceux que PipeWire déduit de la classe Bluetooth ; coverage avec `cargo-llvm-cov` (au moins 85 %, 96,9 % au merge). Mergé.
