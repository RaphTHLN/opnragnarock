# OpenRagnarock — Document de conception

> Simulateur d'ampli **basse** (puis guitare) open source, écrit en Rust.
> Plugin VST3 / CLAP et application autonome.
> Licence : GPLv3.

## 1. Vision

Un ampli utilisable au quotidien par son auteur et par n'importe qui, gratuit et libre.
On vise un rack complet : amplis, effets, IR, presets et MIDI.
Tous les noms, visuels, presets et IR sont originaux.

**Interface** : une interface web (HTML/CSS/JS) affichée par une WebView native (wry, qui utilise WebView2 sous Windows), sur le principe « choisis ton style, l'appli s'occupe de tout ».

Le thème s'appelle « Fenrir » : cuir noir, cuivre patiné, verre fumé et lueur de givre, avec la rune ᚠ. L'écran s'organise de haut en bas :
- **Barre du haut** : navigation entre les styles, vu-mètres, bouton marche/arrêt du son, réglages audio.
- **Console vitrée** :
  - accordeur YIN ;
  - métronome avec tap tempo ;
  - **roue 3D en tambour** des 12 styles (Clean, Funk Slap, Motown, Rock, Punk, Metal, Djent, Reggae/Dub, Synth Bass, Fuzz Doom, Jazz, Ambient) ;
  - chaîne du signal ;
  - faders d'entrée et de sortie à LED.
- **Tête d'ampli Fenrir** : façade en bronze brossé, potards acier, interrupteur à levier, sélecteur de baffle.
- **Pedalboard** : pédales en relief (LED, potards, footswitch), filtrables par famille.
- **Skins** (`app/ui/skins.css`) : Fenrir (par défaut), Cyberpunk, Tweed 59, Inferno, **Insanity**. Pour en ajouter un : un bloc `[data-skin="…"]` dans le CSS et une entrée dans `SKINS` (app.js).
  - Points d'accroche disponibles pour les skins :
    - filtres SVG `#f-rough` et `#f-shred` ;
    - calque plein écran `.skin-overlay` ;
    - chaînes `.skin-chains` ;
    - logo généré `.amp-logo-bm` ;
    - formes `--star-clip` et `--amp-clip` ;
    - variable `--rage` (0 à 1 selon le volume de sortie) et classe `.rage` sur `<html>` quand on joue fort.
  - **Insanity** (black metal) :
    - silhouette de l'ampli déchiquetée, façade en parchemin ;
    - logo hérissé d'épines généré en SVG, potards et footswitchs à pointes ;
    - sang qui coule, vitre fissurée, chaînes ;
    - vignettage rouge qui suit le volume, et tremblement au-delà d'environ -3 dBFS.

## 2. Périmètre du MVP (v0.1)

| Élément | Contenu |
|---|---|
| Ampli | **Fenrir** : ampli basse, préampli à saturation douce, égaliseur 3 bandes, voie claire mélangée à la voie saturée (blend clean/drive) |
| Effets | Noise gate, compresseur, overdrive, delay, reverb |
| Baffle | Chargeur d'IR `.wav` (convolution), plus un pack d'IR libres fourni |
| Outils | Accordeur, gestion des presets |
| Formats | VST3, CLAP, application autonome (Windows d'abord) |

**Hors MVP**, à prévoir dans l'architecture :
- chaîne d'effets réordonnable ;
- MIDI Learn et Program Change ;
- chargement de profils NAM ;
- amplis guitare ;
- métronome ;
- macOS et Linux.

## 3. Architecture

```
OpenRagnarock/
├── crates/
│   ├── or-dsp/       # DSP pur, sans dépendance au plugin ; testable et réutilisable
│   └── or-preset/    # (v0.2) format de presets sérialisé (serde + RON)
├── plugin/           # Intégration nih-plug : paramètres, chaîne, éditeur, standalone
└── xtask/            # `cargo xtask bundle` : produit les bundles .vst3 et .clap
```

### Principes

1. **`or-dsp` ne dépend d'aucun framework de plugin.**
   - Chaque bloc implémente le trait `Processor`, qui fournit `prepare(sample_rate)`, `reset()` et `process(&mut [f32])`.
   - On peut ainsi le tester unitairement et le réutiliser ailleurs, en CLI ou en WASM.
2. **Aucune allocation, aucun verrou, aucune entrée/sortie dans le thread audio.**
   - Les buffers sont alloués dans `prepare()`.
   - Le chargement des IR et des presets se fait dans un thread annexe. Le résultat est transmis au thread audio par un échange atomique (`triple_buffer`, ou le mécanisme de tâches en arrière-plan de nih-plug).
3. **Paramètres lissés** : on utilise les `Smoother` de nih-plug pour éviter les clics quand on tourne un potard.
4. **Suréchantillonnage (oversampling)** autour de toute non-linéarité (préampli, overdrive). Le facteur est réglable : 1×, 2× ou 4× (4× par défaut).
5. **Mono en interne.**
   - La basse et la guitare sont mono.
   - Le delay et la reverb pourront ensuite produire du stéréo.

### Chaîne de signal du MVP

```
Entrée ─► Gain d'entrée ─► Noise gate ─► Compresseur ─► Overdrive
       ─► Fenrir (préampli ×N oversampling + égaliseur) ─► IR de baffle
       ─► Delay ─► Reverb ─► Volume de sortie ─► Sortie
```

En v0.2, la chaîne devient une liste ordonnée de modules réordonnables (glisser-déposer). Elle est stockée dans le preset.

## 4. Modélisation de l'ampli

On combine deux approches :

- **DSP « boîte grise »** pour nos amplis. Le modèle Fenrir enchaîne :
  1. un filtre passe-haut (coupure des infrabasses) ;
  2. un filtre de pré-accentuation (pre-emphasis) ;
  3. un waveshaper asymétrique (`tanh` plus un biais), qui simule une lampe ;
  4. un filtre de dés-accentuation (de-emphasis) ;
  5. un égaliseur 3 bandes (low shelf, peak, high shelf) ;
  6. le mélange de la voie claire et de la voie saturée, crucial pour la basse.

  Cette approche est légère, entièrement paramétrable et ne dépend d'aucune capture.
- **Profils NAM** (Neural Amp Modeler), en v0.3. Ils permettent de charger des captures d'amplis réels partagées par la communauté. Deux pistes sont possibles :
  - (a) une inférence WaveNet/LSTM écrite en Rust pur ;
  - (b) un binding vers `NeuralAmpModelerCore` (C++, licence MIT).

  Le choix se fera en v0.3, après un banc d'essai CPU.

## 5. Stack technique

| Besoin | Choix | Raison |
|---|---|---|
| Framework plugin | `nih-plug` | Rust natif ; VST3 et CLAP ; standalone intégré ; licence ISC |
| UI | `vizia` (via `nih_plug_vizia`) | Mise en forme en CSS, idéale pour un thème « code » stylisé |
| Convolution IR | `fft-convolver` (ou une implémentation partitionnée maison) | Faible latence |
| Lecture WAV | `hound` | Simple et pur Rust |
| Presets | `serde` + `ron` | Fichiers lisibles, faciles à partager et à versionner |
| Audio standalone | Backend `cpal` de nih-plug | WASAPI en v0.1, ASIO à évaluer |

**Formats exclus** :
- **AAX** : la SDK d'Avid est sous NDA, ce qui est incompatible avec la GPL.
- **AU** : pas pris en charge nativement, à réévaluer pour macOS.

## 5 bis. Catalogue d'effets (implémenté)

Ordre de la chaîne (fixe pour l'instant) :

| # | Effet | Réglages |
|---|---|---|
| 1 | Noise Gate | seuil, relâche |
| 2 | Compresseur | seuil, ratio, attaque, relâche, gain, mix |
| 3 | Octaver (analogique, sub -1 / +1) | sub, octave +1, direct |
| 4 | Auto-Wah (filtre d'enveloppe SVF) | sensibilité, plage, résonance, mode LP/BP/HP, mix |
| 5 | Pitch Shift (granulaire synchronisé sur la période) | demi-tons ±24, fin, mix |
| 6 | Detune (doubleur) | écart en cents, mix |
| 7 | Drive | type Crunch/Overdrive/Fuzz, gain, tonalité, niveau, blend |
| 7 bis | Thrash (métal haut gain, 2 étages) | gain, tight, médiums, présence, niveau, blend |
| 8 | Fenrir (ampli basse) | drive, blend, basses, médiums, aigus, volume |
| 9 | Baffle (filtres, en attendant les IR) | modèle 4x10/8x10/1x15, brillance, mix |
| 10 | EQ 5 bandes | 80 Hz, 250 Hz, 800 Hz, 2,5 kHz, 6 kHz |
| 11 | Bitcrusher | bits, réduction, mix |
| 12 | Chorus (graves préservés) | vitesse, profondeur, coupe-bas, mix |
| 13 | Flanger | vitesse, profondeur, réinjection, mix |
| 14 | Phaser | vitesse, profondeur, réinjection, étages, mix |
| 15 | Trémolo | vitesse, profondeur, forme |
| 16 | Delay (à bande) | temps, répétitions, tonalité, mix |
| 17 | Reverb (Freeverb, graves préservés) | taille, amorti, coupe-bas, mix |

**Ajouts v0.2** (insérés à leur place dans la chaîne) :

| Effet | Réglages |
|---|---|
| Swell (montée de volume) | seuil, durée de montée |
| Boost (préampli propre) | gain, aigus, graves |
| Wah (pédale ou LFO) | mode, position, vitesse, résonance, mix |
| **Skoll** (ampli guitare 3 canaux) | canal Clean/Crunch/Lead, gain, graves, médiums, aigus, présence, master |
| Baffle | + modèles guitare 4x12, 2x12, 1x12 |
| Ring Mod | fréquence, mix |
| Vibrato | vitesse, profondeur, mix |
| Rotary (cabine Leslie) | vitesse lent/rapide (avec accélération), profondeur, mix |

**Instruments** : chaque style appartient à la basse ou à la guitare (`styles::Instrument`).
- Basculer d'instrument charge le premier style de l'autre instrument.
- L'interface affiche alors l'ampli correspondant (Fenrir ou Skoll), les baffles adaptés et les styles de l'instrument.
- Les deux amplis existent toujours dans la chaîne : les styles n'activent que celui de leur instrument (vérifié par un test).
- Chaque effet a au plus 8 réglages (`MAX_PARAMS`).

**Ajouter un effet** :
1. Écrire une structure qui implémente `fx::Effect`.
2. Ajouter une ligne dans la macro `fx_kinds!` (identifiant, nom, réglages).

L'interface et les paramètres du plugin sont alors générés automatiquement.

**Performance** : les 17 effets actifs avec l'oversampling 4x consomment environ 3 % d'un cœur CPU (48 kHz).

## 6. Feuille de route

| Version | Contenu |
|---|---|
| **v0.0** (squelette) | Workspace qui compile ; plugin VST3/CLAP et standalone ; gain d'entrée, gate, Fenrir, volume ; UI générique de l'hôte |
| **v0.1** | Compresseur, overdrive, delay, reverb ; chargeur d'IR et pack d'IR libres ; accordeur ; première UI vizia au style « code » |
| **v0.2** | Presets (RON, banque utilisateur) ; chaîne réordonnable ; MIDI Learn et Program Change |
| **v0.3** | Chargement NAM ; métronome ; builds macOS et Linux ; intégration continue sur GitHub Actions avec les 3 OS |
| **v0.4+** | Amplis guitare ; looper ; harmoniseur ; skins |

## 7. Qualité et tests

- Tests unitaires DSP dans `or-dsp` :
  - stabilité des filtres ;
  - absence de NaN ou de dénormaux ;
  - gain unitaire quand un bloc est en bypass ;
  - réponse à un sinus.
- Validation des plugins avec `clap-validator` et `pluginval`.
- Repères de performance : moins de 5 % d'un cœur CPU à 48 kHz avec un buffer de 64 échantillons et l'oversampling 4×.

## 8. Questions ouvertes

- Faut-il ASIO dès la v0.1 dans le standalone ? La latence WASAPI peut suffire pour débuter.
- Quelle source d'IR libres faut-il utiliser ? Enregistrer les nôtres, ou reprendre des IR sous licence CC0 ?
- Quelle piste choisir pour NAM : Rust pur ou binding C++ ?
