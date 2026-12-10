app-title = Audio Device Renamer
refresh = Refresh

scanning = Looking for audio devices…
scan-error = Can't read the list of devices: { $error }

incompatible-title = This system isn't compatible
incompatible-help = The application needs PipeWire and WirePlumber 0.5 or later.

check-pipewire = PipeWire
check-wireplumber = WirePlumber
check-bluez = BlueZ (Bluetooth)
check-spa-json-dump = spa-json-dump (import of existing files)
status-ok = OK
status-missing = Missing
status-too-old = Version { $found } is too old ({ $required } or later is needed)
status-unreadable = Unreadable version

bluez-missing = BlueZ is missing: Bluetooth devices aren't listed.
empty-bluetooth = No Bluetooth audio device connected. If it's reconnecting, click “Refresh” in a few seconds.
empty-usb = No USB audio device plugged in.
empty-hdmi = No HDMI or DisplayPort output.
empty-internal = No internal sound card.

kind-bluetooth = Bluetooth
kind-usb = USB
kind-hdmi = HDMI
kind-internal = Internal sound card

output = Output
input = Input
no-endpoint = No active output or input

original-name = Original name
reset = Reset
form-factor-unchanged = Unchanged
form-factor-speaker = Speakers
form-factor-portable = Portable speaker
form-factor-hifi = Hi-fi system
form-factor-hands-free = Hands-free kit
form-factor-car = Car
form-factor-headphone = Headphones
form-factor-headset = Headset
form-factor-tv = Screen / TV
form-factor-microphone = Microphone
form-factor-webcam = Webcam
form-factor-internal = Internal sound card

apply = Apply
cancel = Cancel
apply-title = Apply the changes?
apply-body = WirePlumber will restart: the sound will stop for a few seconds. Bluetooth devices will be connected again.
applying = Applying the changes… Bluetooth devices can take a few seconds to come back.
apply-error = Not all changes were applied: { $error }
rules-error = The application's rules file can't be read, so “Apply” is turned off: { $error }
original-name-label = Original name:

files-title = Existing files
files-help = These rules files were written by hand in the same folder as the application's. “Import” brings their rules into the pending changes; you can then disable the file (it's renamed to .conf.bak, and WirePlumber ignores it). “device.description” is the name of the card itself, “nick” a short name: the application doesn't take them over.
file-error = Unreadable file: { $error }
rule-whole-file = Whole file
rule-imported = Can be imported: { $names }
rule-already = Already renamed by the application: ignored
rule-orphan = Targets no device present: ignored. If it's a Bluetooth device that's switched off, switch it on and click “Refresh” before importing.
rule-nothing = Nothing to import
rule-unsupported = Not supported ({ $why }): the file has to be changed by hand
rule-lost = Won't be taken over:
why-section = section { $name }
why-shape = rule of an unknown shape
why-condition = condition on { $name }
why-property = property { $name }
why-form-factor = type { $name }
why-regex = unreadable regular expression { $name }
import = Import
imported = Imported
import-help = Bring these rules into the pending changes
disable-file = Disable this file at the next “Apply”
disable-import-first = Import its rules first
disable-impossible = Not possible: part of the file isn't supported
apply-disable = Files disabled (renamed to .conf.bak): { $files }
rules-changed = the application's rules file changed since the scan (edited by hand or by another window); nothing was written. Click “Refresh”.
disable-refused = { $name } can't be disabled; nothing was written.
disable-missing = { $file } no longer exists; nothing was written.
disable-exists = { $file } already exists; nothing was written.
spa-json-dump-missing = spa-json-dump is missing (pipewire-bin package): this file can't be read.
spa-json-dump-failed = spa-json-dump couldn't read { $file }
no-home = the HOME variable isn't set
bluez-error = BlueZ: { $error }
restart-failed = restarting WirePlumber failed: { $error }
bluetooth-not-found = BlueZ: device { $address } not found
bluez-call-failed = BlueZ { $method }: { $error }
about = About
repository = Repository
