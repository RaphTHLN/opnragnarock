# OpenRagnarock

Simulateur d'ampli **basse** open source écrit en Rust (VST3, CLAP et application autonome).
Licence GPLv3.

> État : **v0.0, squelette**.
> Chaîne actuelle : gain d'entrée → noise gate → ampli **Fenrir** (drive, blend, EQ 3 bandes, oversampling 1×/2×/4×) → volume de sortie.
> L'interface est pour l'instant celle générique du DAW.
> Voir [SPEC.md](SPEC.md) pour la feuille de route.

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
| `crates/or-dsp` | DSP pur : filtres, gate, oversampling, amplis. Sans dépendance, testé avec `cargo test`. |
| `plugin` | Plugin VST3/CLAP (nih-plug). |
| `app` | Application autonome : moteur audio (cpal + ring buffer) et interface egui « style code ». |
| `xtask` | Production des bundles de plugins. |
