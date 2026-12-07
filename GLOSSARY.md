# Glossaire FR ↔ EN

Ce glossaire donne l'équivalent anglais de chaque terme métier. Dans le code, on utilise **toujours** le terme anglais validé ici.
Si un nouveau terme apparaît, on l'ajoute ici avant de l'utiliser dans le code.

| Français | Anglais (code) | Définition |
|---|---|---|
| appareil | `device` | Une carte son (ALSA) ou un appareil Bluetooth (BlueZ). Dans PipeWire : un objet `Device` de classe `Audio/Device`. |
| sortie ou entrée | `endpoint` | Ce qu'un appareil offre en ce moment, et que les réglages du son listent. Dans PipeWire : un objet `Node`. |
| sortie | `output` (`Direction::Output`) | Un endpoint qui joue le son (`Audio/Sink`). |
| entrée | `input` (`Direction::Input`) | Un endpoint qui capte le son (`Audio/Source`). |
| type d'appareil | `kind` (`Kind`) | Bluetooth, USB, HDMI ou carte son interne (`Internal`). |
| type de sortie ou d'entrée | `form factor` | Enceintes, casque, écran… : ce que WirePlumber appelle `device.form-factor`, qui choisit aussi l'icône. |
| nom technique | `name` (`device.name`, `node.name`) | Nom stable, qui ne change pas quand on renomme : `alsa_output.usb-…`, `bluez_card.00_11_…`. Les règles visent toujours ce nom. |
| nom affiché | `description` | Nom montré dans les réglages du son. C'est lui qu'on renomme. |
| surnom | `nick` | Nom court donné par le pilote (par exemple le nom de l'écran en HDMI). On n'y touche pas. |
| alias | `alias` | Nom d'un appareil Bluetooth dans BlueZ, montré dans le panneau Bluetooth. |
| règle | `rule` | Une entrée du fichier de configuration de WirePlumber : `matches` (quel appareil) et `update-props` (ce qui change). |
| compatibilité | `compat` (`Report`, `Status`) | Le résultat des vérifications du démarrage. |
| recherche (des appareils) | `scan` (`Scan`) | La lecture du système au démarrage et sur « Actualiser ». |
