# OpenRagnarock

Simulateur d'ampli **basse** open source écrit en Rust (VST3, CLAP et application autonome).
Licence GPLv3.

> État : **v0.1 en cours**.
> - **18 effets** : gate, compresseur, octaver, auto-wah, pitch shift, detune, drive, **thrash**, ampli **Fenrir**, baffle, EQ 5 bandes, bitcrusher, chorus, flanger, phaser, trémolo, delay, reverb.
> - **5 skins** : Fenrir, Cyberpunk, Tweed 59, Inferno, Insanity (black metal, réagit au volume joué).
> - **Application autonome**, avec une interface web (HTML/CSS/JS dans une WebView native) :
>   - console vitrée : accordeur, métronome, roue 3D de 12 styles, chaîne du signal ;
>   - tête d'ampli Fenrir et pedalboard ;
>   - réglages sauvegardés automatiquement.
> - **Plugin VST3/CLAP** : tous les réglages sont automatisables.
>
> Voir [SPEC.md](SPEC.md) pour le catalogue et la feuille de route.

## Prérequis (Windows)

1. **Rust** via [rustup](https://rustup.rs) :
   ```powershell
   winget install Rustlang.Rustup
   ```
2. **Visual Studio Build Tools** avec la charge de travail « Développement Desktop en C++ ».
   Rust en a besoin pour l'éditeur de liens MSVC.

## Compiler et lancer

```powershell
# Tests du DSP
cargo test -p or-dsp

# Application autonome (interface graphique : choix entrée/sortie + réglages)
cargo run -p openragnarock-app --release
# → ou directement : target\release\openragnarock.exe

# Test matériel du moteur audio (nécessite une carte son « USB »)
cargo test -p openragnarock-app --release -- --ignored --nocapture

# Plugins VST3 + CLAP → target/bundled/
cargo xtask bundle openragnarock --release
```

Pour l'installer, copier `target/bundled/OpenRagnarock.vst3` dans `C:\Program Files\Common Files\VST3\`
et `OpenRagnarock.clap` dans `C:\Program Files\Common Files\CLAP\`.

## Structure

| Dossier | Rôle |
|---|---|
| `crates/or-dsp` | DSP pur : catalogue d'effets (`fx/`), ampli Fenrir, chaîne, styles. Sans dépendance, testé avec `cargo test`. |
| `plugin` | Plugin VST3/CLAP (nih-plug). |
| `app` | Application autonome : moteur audio (cpal), pont JSON Rust ↔ interface web (wry/WebView2). |
| `app/ui` | Interface : `index.html`, `style.css`, `app.js` (sans framework ni étape de build). |

## Travailler sur l'interface

L'interface est entièrement générée à partir du catalogue d'effets envoyé par Rust.

- **Dans l'application** : lancer avec `OPENRAGNAROCK_UI_DIR=app/ui`. Les fichiers sont alors lus depuis le disque, et il suffit d'appuyer sur F5 pour recharger. Les outils de développement (F12) sont actifs en build debug.
- **Dans un navigateur, sans Rust** : générer d'abord l'état factice avec `target\release\openragnarock.exe --dump-ui-mock app/ui/dev-mock.js`, puis servir le dossier avec `python -m http.server -d app/ui` et ouvrir `http://localhost:8000`.
| `xtask` | Production des bundles de plugins. |
