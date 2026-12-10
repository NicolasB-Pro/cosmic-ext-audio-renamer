app-title = Audio Device Renamer
refresh = Actualiser

scanning = Recherche des appareils audio…
scan-error = Impossible de lire la liste des appareils : { $error }

incompatible-title = Ce système n'est pas compatible
incompatible-help = L'application a besoin de PipeWire et de WirePlumber 0.5 ou plus récent.

check-pipewire = PipeWire
check-wireplumber = WirePlumber
check-bluez = BlueZ (Bluetooth)
check-spa-json-dump = spa-json-dump (import des fichiers existants)
status-ok = OK
status-missing = Absent
status-too-old = Version { $found } trop ancienne (il faut { $required } ou plus)
status-unreadable = Version illisible

bluez-missing = BlueZ est absent : les appareils Bluetooth ne sont pas listés.
empty-bluetooth = Aucun appareil audio Bluetooth connecté. S'il est en train de se reconnecter, cliquez sur « Actualiser » dans quelques secondes.
empty-usb = Aucun appareil audio USB branché.
empty-hdmi = Aucune sortie HDMI ou DisplayPort.
empty-internal = Aucune carte son interne.

kind-bluetooth = Bluetooth
kind-usb = USB
kind-hdmi = HDMI
kind-internal = Carte son interne

output = Sortie
input = Entrée
no-endpoint = Aucune sortie ni entrée active

original-name = Nom d'origine
reset = Rétablir
form-factor-unchanged = Inchangé
form-factor-speaker = Enceintes
form-factor-portable = Enceinte portable
form-factor-hifi = Chaîne hi-fi
form-factor-hands-free = Kit mains libres
form-factor-car = Voiture
form-factor-headphone = Casque
form-factor-headset = Casque-micro
form-factor-tv = Écran / téléviseur
form-factor-microphone = Micro
form-factor-webcam = Webcam
form-factor-internal = Carte son interne

apply = Appliquer
cancel = Annuler
apply-title = Appliquer les modifications ?
apply-body = WirePlumber va être relancé : le son sera coupé quelques secondes. Les appareils Bluetooth seront reconnectés.
applying = Application des modifications… Les appareils Bluetooth peuvent mettre quelques secondes à revenir.
apply-error = Les modifications n'ont pas toutes été appliquées : { $error }
rules-error = Le fichier de règles de l'application est illisible, « Appliquer » est désactivé : { $error }
original-name-label = Nom d'origine :

files-title = Fichiers existants
files-help = Ces fichiers de règles ont été écrits à la main dans le même dossier que celui de l'application. « Importer » reprend leurs règles dans les modifications en attente ; vous pouvez ensuite désactiver le fichier (il est renommé en .conf.bak, WirePlumber l'ignore). « device.description » est le nom de la carte elle-même, « nick » un surnom : l'application ne les reprend pas.
file-error = Fichier illisible : { $error }
rule-whole-file = Fichier entier
rule-imported = Importable : { $names }
rule-already = Déjà renommée par l'application : ignorée
rule-orphan = Ne vise aucun appareil présent : ignorée. S'il s'agit d'un appareil Bluetooth éteint, allumez-le puis cliquez sur « Actualiser » avant d'importer.
rule-nothing = Rien à importer
rule-unsupported = Non prise en charge ({ $why }) : le fichier doit être modifié à la main
rule-lost = Ne sera pas repris :
why-section = section { $name }
why-shape = règle d'une forme inconnue
why-condition = condition sur { $name }
why-property = propriété { $name }
why-form-factor = type { $name }
why-regex = expression régulière illisible { $name }
import = Importer
imported = Importé
import-help = Reprendre ces règles dans les modifications en attente
disable-file = Désactiver ce fichier au prochain « Appliquer »
disable-import-first = Importez d'abord ses règles
disable-impossible = Impossible : une partie du fichier n'est pas prise en charge
apply-disable = Fichiers désactivés (renommés en .conf.bak) : { $files }
rules-changed = le fichier de règles de l'application a changé depuis la recherche (modifié à la main ou par une autre fenêtre) ; rien n'a été écrit. Cliquez sur « Actualiser ».
disable-refused = { $name } ne peut pas être désactivé ; rien n'a été écrit.
disable-missing = { $file } n'existe plus ; rien n'a été écrit.
disable-exists = { $file } existe déjà ; rien n'a été écrit.
spa-json-dump-missing = spa-json-dump est absent (paquet pipewire-bin) : impossible de lire ce fichier.
spa-json-dump-failed = spa-json-dump n'a pas pu lire { $file }
no-home = la variable HOME n'est pas définie
bluez-error = BlueZ : { $error }
restart-failed = la relance de WirePlumber a échoué : { $error }
bluetooth-not-found = BlueZ : appareil { $address } introuvable
bluez-call-failed = BlueZ { $method } : { $error }
about = À propos
repository = Dépôt
