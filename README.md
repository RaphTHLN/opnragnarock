<p align="center">
  <img src="docs/images/banner.png" alt="OpenRagnarock — simulateur d'ampli basse libre" width="100%">
</p>

<p align="center">
  <a href="https://github.com/natachaaaaa/opnragnarock/actions/workflows/ci.yml"><img src="https://github.com/natachaaaaa/opnragnarock/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/natachaaaaa/opnragnarock/releases/latest"><img src="https://img.shields.io/github/v/release/natachaaaaa/opnragnarock?include_prereleases&label=t%C3%A9l%C3%A9charger" alt="Dernière version"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-GPL--3.0-blue" alt="Licence GPL-3.0"></a>
  <img src="https://img.shields.io/badge/Rust-100%25-orange?logo=rust" alt="Rust">
  <img src="https://img.shields.io/badge/Windows-x64-0078d4?logo=windows" alt="Windows x64">
</p>

**OpenRagnarock** est un simulateur d'amplis **basse et guitare** et un pedalboard complet, **libre et gratuit**.
Il fonctionne en application autonome (tu branches ton instrument sur ta carte son et tu joues) ou comme plugin **VST3 / CLAP** dans ton logiciel de MAO.
Le son est entièrement écrit en **Rust** ; l'interface est une page web affichée par une WebView native.

> *English: OpenRagnarock is a free and open source bass & guitar amp simulator and pedalboard written in Rust — standalone app and VST3/CLAP plugin. The UI and docs are in French for now; contributions in English are welcome.*

<p align="center">
  <img src="docs/images/skin-fenrir.png" alt="Interface d'OpenRagnarock : console, ampli Fenrir et pedalboard" width="100%">
</p>

## Fonctionnalités

- 🎸 **Basse ou guitare** : un clic en haut à gauche pour changer d'instrument. Chacun a son ampli, ses baffles et ses styles.
- 🎛️ **Roue de 25 styles prêts à jouer** (13 basse, 12 guitare) : tu choisis un style, l'appli règle toute la chaîne. Tu retouches ensuite ce que tu veux.
- 🔥 **Ampli basse Fenrir** : préampli à lampe simulé, *blend* clair/saturé, égaliseur 3 bandes, baffles 4x10 / 8x10 / 1x15.
- ⚡ **Ampli guitare Skoll** : trois canaux Clean / Crunch / Lead, tonestack graves-médiums-aigus, présence, master, baffles 4x12 / 2x12 / 1x12.
- 🧩 **24 effets** : dynamique, saturation, filtres, pitch, modulation, espace (détail plus bas).
- 🎯 **Accordeur** pour la guitare comme pour la basse, jusqu'au Si grave des 5 cordes.
- ⏱️ **Métronome**, avec tap tempo et temps fort accentué.
- 🎨 **5 skins** : du cuivre vintage au black metal.
- 🌌 **Visualiseur** : après une minute sans toucher à la souris ni au clavier, l'écran se transforme en visualiseur qui réagit à ton jeu (spectre, forme d'onde, étincelles sur les attaques). Il s'ouvre aussi avec la touche **V** et se ferme au moindre mouvement.
- 💾 **Réglages sauvegardés** automatiquement.
- 🔌 **Plugin VST3 et CLAP** : tous les réglages sont automatisables (plus de 110 paramètres).
- 🪶 **Léger** : même avec tous les blocs actifs à la fois, le traitement consomme moins de 7 % d'un cœur CPU.

## Télécharger

Les versions Windows sont générées automatiquement à chaque mise à jour de la branche `main`. Elles sont disponibles dans les **[Releases](https://github.com/natachaaaaa/opnragnarock/releases/latest)** :

| Fichier | Contenu |
|---|---|
| `OpenRagnarock-x.y.z.exe` | L'application seule : télécharge et lance, rien à installer. |
| `OpenRagnarock-x.y.z-windows-x64.zip` | L'application et les plugins VST3 / CLAP (voir `LISEZMOI.txt`). |
| `SHA256SUMS.txt` | Les sommes de contrôle pour vérifier les téléchargements. |

**Premier lancement**
1. Ouvre les réglages audio (⚙) et choisis l'entrée de ta carte son, ainsi que le canal où ton instrument est branché.
2. Choisis la sortie (casque conseillé), puis clique sur ▶.

L'application nécessite le runtime **Microsoft WebView2**, déjà présent sur Windows 10 et 11 à jour.

**Plugins** : copie `OpenRagnarock.vst3` dans `C:\Program Files\Common Files\VST3\` et `OpenRagnarock.clap` dans `C:\Program Files\Common Files\CLAP\`, puis relance la détection des plugins dans ton logiciel.

## Skins

<p align="center">
  <img src="docs/images/skins.png" alt="Les 5 skins : Fenrir, Cyberpunk, Tweed 59, Inferno, Insanity" width="100%">
</p>

Le skin **Inferno** reprend l'univers blackwork (encre, os, épines, typographies gothiques). Le skin **Insanity** réagit à ton jeu : l'écran rougit quand tu joues fort, et l'ampli tremble sur les grosses attaques.

## Visualiseur

<p align="center">
  <img src="docs/images/visualizer.png" alt="Visualiseur : spectre circulaire, oscilloscope et étincelles" width="100%">
</p>

Le spectre est calculé en Rust (FFT) à partir du son qui sort de la chaîne, effets compris. Les couleurs suivent le skin actif.

## Les effets

| Famille | Effets |
|---|---|
| Dynamique | Noise Gate · Compresseur · **Swell** (montée de volume façon archet) |
| Saturation | **Boost** · Drive (crunch / overdrive / fuzz) · **Thrash** (métal haut gain, deux étages) · Bitcrusher · Amplis **Fenrir** (basse) et **Skoll** (guitare) |
| Filtres | Auto-Wah (filtre d'enveloppe) · **Wah** (pédale ou auto) · EQ 5 bandes · Baffle (6 modèles) |
| Pitch | Octaver (sub -1 / +1) · Pitch Shift (±2 octaves) · Detune |
| Modulation | **Ring Mod** · Chorus · Flanger · Phaser · **Vibrato** · **Rotary** (cabine Leslie) · Trémolo |
| Espace | Delay (façon bande) · Reverb |

Plusieurs effets sont pensés **pour la basse** :
- le chorus et la reverb laissent les graves intacts ;
- le drive et le Thrash ont un *blend* pour garder la fondamentale propre ;
- le pitch shift se cale sur la note jouée pour une octave propre.

**Styles basse** : Clean, Funk Slap, Motown, Rock, Punk, Metal, Thrash Metal, Djent, Reggae / Dub, Synth Bass, Fuzz Doom, Jazz, Ambient.

**Styles guitare** : Clean, Blues, Funk, Classic Rock, Hard Rock, Grunge, Metal, Thrash Metal, Djent, Shoegaze, Surf, Jazz.

## Comment ça marche

```mermaid
flowchart LR
    IN([Basse ou guitare]) --> CARD[Carte son]
    CARD --> ENGINE

    subgraph ENGINE [Moteur audio Rust]
        direction LR
        G[Gate] --> C[Compresseur] --> FX[Pitch, filtres, saturation] --> AMP[Ampli Fenrir ou Skoll] --> CAB[Baffle] --> MOD[Modulation, delay, reverb]
    end

    ENGINE --> OUT([Casque / enceintes])
    UI[Interface web<br/>HTML, CSS, JS] <-- JSON --> ENGINE
```

| Dossier | Rôle |
|---|---|
| [`crates/or-dsp`](crates/or-dsp) | Tout le traitement du son : catalogue d'effets, ampli, chaîne, styles, accordeur. Aucune dépendance, entièrement testé. |
| [`plugin`](plugin) | Plugin VST3 / CLAP (via [nih-plug](https://github.com/robbert-vdh/nih-plug)). Les paramètres sont générés depuis le catalogue. |
| [`app`](app) | Application autonome : moteur audio temps réel ([cpal](https://github.com/RustAudio/cpal)) et pont vers l'interface ([wry](https://github.com/tauri-apps/wry)). |
| [`app/ui`](app/ui) | Interface : HTML, CSS et JavaScript, sans framework ni étape de build. |
| [`SPEC.md`](SPEC.md) | Document de conception et feuille de route. |

**Ajouter un effet** demande deux étapes :
1. Écrire une structure Rust qui implémente le trait `Effect`.
2. L'ajouter à la liste `fx_kinds!`.

Le potard dans l'interface, la pédale, le paramètre du plugin et la sauvegarde sont alors générés automatiquement.

## Compiler depuis les sources

Prérequis (Windows) :
- [Rust](https://rustup.rs) ;
- les Visual Studio Build Tools avec la charge de travail « Développement Desktop en C++ ».

```bash
cargo test --workspace                     # tests
cargo run -p openragnarock-app --release   # application autonome
cargo xtask bundle openragnarock --release # plugins → target/bundled/
powershell -File scripts/package.ps1       # archive de distribution → dist/
```

### Travailler sur l'interface

- **Dans l'application**, avec rechargement à chaud :
  ```bash
  set OPENRAGNAROCK_UI_DIR=app/ui && cargo run -p openragnarock-app
  ```
  F5 recharge l'interface. F12 ouvre les outils de développement (en build debug).
- **Dans un navigateur, sans Rust** :
  ```bash
  target\release\openragnarock.exe --dump-ui-mock app/ui/dev-mock.js
  ```
  Ouvre ensuite `app/ui/index.html?skin=cyber&style=thrash&demo=1`.
- **Régénérer les images de ce README** : `powershell -File scripts/screenshots.ps1`.

## Contribuer

Les contributions sont les bienvenues : nouveaux effets, styles, skins, corrections ou traductions.
Lis [CONTRIBUTING.md](CONTRIBUTING.md) pour démarrer.

## Licence

OpenRagnarock est distribué sous licence **[GPL-3.0-or-later](LICENSE)**.
Tous les noms, visuels, styles et réglages sont originaux.
