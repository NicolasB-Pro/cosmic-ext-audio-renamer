# Commandes du projet cosmic-ext-audio-renamer (détaillées dans README.md).

name := 'cosmic-ext-audio-renamer'
appid := 'co.scopa.AudioRenamer'

# Installation pour l'utilisateur seul, sans sudo.
prefix := env('HOME') / '.local'
bin-dst := prefix / 'bin' / name
desktop-dst := prefix / 'share' / 'applications' / appid + '.desktop'
icon-dst := prefix / 'share' / 'icons' / 'hicolor' / 'scalable' / 'apps' / appid + '.svg'
metainfo-dst := prefix / 'share' / 'metainfo' / appid + '.metainfo.xml'

# Liste les commandes
default:
    @just --list

# Compile la version optimisée
build-release:
    cargo build --release

# Formatage, linter, tests et coverage (au moins 85 %)
check:
    cargo fmt --check
    cargo clippy --all-targets -- -D warnings
    cargo llvm-cov --ignore-filename-regex '(system|main)\.rs' --fail-under-lines 85

# Vérifie le fichier .desktop et les métadonnées
validate:
    desktop-file-validate res/{{appid}}.desktop
    appstreamcli validate --no-net res/{{appid}}.metainfo.xml

# Construit le paquet .deb (target/debian/) avec cargo-deb
deb:
    cargo deb

# Installe dans ~/.local : binaire, .desktop, icône, métadonnées
install: build-release
    install -Dm0755 target/release/{{name}} {{bin-dst}}
    install -d {{parent_directory(desktop-dst)}}
    sed 's|^Exec=.*|Exec={{bin-dst}}|' res/{{appid}}.desktop > {{desktop-dst}}
    install -Dm0644 res/icons/hicolor/scalable/apps/{{appid}}.svg {{icon-dst}}
    install -Dm0644 res/{{appid}}.metainfo.xml {{metainfo-dst}}

# Désinstalle ce que « install » a copié
uninstall:
    rm -f {{bin-dst}} {{desktop-dst}} {{icon-dst}} {{metainfo-dst}}
