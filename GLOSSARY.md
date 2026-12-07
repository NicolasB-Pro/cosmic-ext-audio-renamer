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
| nom d'origine | `original description` | Nom qu'une sortie ou une entrée aurait sans les règles de l'application : ce que donne « Rétablir ». ALSA : nom de la carte + profil ; Bluetooth : nom annoncé. |
| profil | `profile description` (`device.profile.description`) | Partie du nom d'une sortie ALSA qui décrit le profil : « Stéréo analogique », « Mono ». |
| nom annoncé | `name` (BlueZ `Name`) | Nom qu'un appareil Bluetooth annonce lui-même (« SW-208 »). L'alias le remplace dans l'affichage. |
| surnom | `nick` | Nom court donné par le pilote (par exemple le nom de l'écran en HDMI). On n'y touche pas. |
| alias | `alias` | Nom d'un appareil Bluetooth dans BlueZ, montré dans le panneau Bluetooth. |
| règle | `rule` | Une entrée du fichier de configuration de WirePlumber : `matches` (quel appareil) et `update-props` (ce qui change). |
| renommage | `rename` (`Rename`, `Renames`) | Ce que l'utilisateur change sur une sortie ou une entrée : nom affiché et type. Enregistré dans le fichier de règles. |
| cible | `target` | Valeur de `node.name` qu'une règle vise. Pour le Bluetooth, une expression régulière (`~bluez_output.00_11_….*`) qui garde la partie stable du nom. |
| modification en attente | `edit` (`Edit`) | Ce qui est saisi dans la fenêtre, pas encore appliqué. |
| appliquer | `apply` | Écrire le fichier de règles, changer l'alias BlueZ, relancer WirePlumber, reconnecter les appareils Bluetooth (sans les déconnecter). |
| rétablir | `reset` | Retirer le renommage d'une sortie ou d'une entrée : elle reprend son nom et son type d'origine au prochain « Appliquer ». |
| page | `page` | Ce que montre la fenêtre pour un type d'appareil, choisi dans le menu de gauche (`nav_bar`). |
| fichier existant | `existing file` (`ExistingFile`) | Un fichier `.conf` de `wireplumber.conf.d/` écrit à la main, pas par l'application. |
| importer | `import` | Reprendre les règles d'un fichier existant dans les modifications en attente. |
| règle orpheline | `orphan` | Règle d'un fichier existant qui ne vise aucun appareil présent. |
| désactiver (un fichier) | `disable` | Renommer un fichier existant en `.conf.bak` : WirePlumber ne le lit plus. |
| compatibilité | `compat` (`Report`, `Status`) | Le résultat des vérifications du démarrage. |
| recherche (des appareils) | `scan` (`Scan`) | La lecture du système au démarrage et sur « Actualiser ». |
