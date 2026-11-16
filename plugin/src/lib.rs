//! OpenRagnarock — plugin nih-plug (VST3 + CLAP).
//!
//! Chaîne complète de `or_dsp` (17 effets), interface générique de l'hôte.
//! L'application autonome est dans le crate `app` (choix des périphériques + GUI).
//! Voir SPEC.md pour la suite.

use std::num::NonZeroU32;
use std::sync::Arc;

use nih_plug::prelude::*;
use or_dsp::chain::Chain;
use or_dsp::Processor;

mod params;
use params::OrParams;

#[derive(Default)]
pub struct OpenRagnarock {
    params: Arc<OrParams>,
    chain: Chain,
}

impl OpenRagnarock {
    /// Lit les paramètres de l'hôte et les applique à la chaîne (une fois par bloc).
    fn sync_params(&mut self) {
        let settings = self.params.to_settings();
        self.chain.set_settings(&settings);
    }
}

impl Plugin for OpenRagnarock {
    const NAME: &'static str = "OpenRagnarock";
    const VENDOR: &'static str = "OpenRagnarock contributors";
    const URL: &'static str = env!("CARGO_PKG_REPOSITORY");
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    // Seul le canal 0 (entrée 1 / gauche = l'instrument) est traité, puis recopié sur
    // toutes les sorties.
    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(2),
            main_output_channels: NonZeroU32::new(2),
            ..AudioIOLayout::const_default()
        },
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(1),
            main_output_channels: NonZeroU32::new(2),
            ..AudioIOLayout::const_default()
        },
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(1),
            main_output_channels: NonZeroU32::new(1),
            ..AudioIOLayout::const_default()
        },
    ];

    const MIDI_INPUT: MidiConfig = MidiConfig::None;
    const SAMPLE_ACCURATE_AUTOMATION: bool = false;

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn initialize(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl InitContext<Self>,
    ) -> bool {
        self.sync_params();
        self.chain.prepare(buffer_config.sample_rate);
        true
    }

    fn reset(&mut self) {
        self.chain.reset();
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        _context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        self.sync_params();

        let channels = buffer.as_slice();
        let Some((main, others)) = channels.split_first_mut() else {
            return ProcessStatus::Normal;
        };
        self.chain.process(main);
        for ch in others.iter_mut() {
            ch.copy_from_slice(main);
        }

        ProcessStatus::Normal
    }
}

impl ClapPlugin for OpenRagnarock {
    const CLAP_ID: &'static str = "org.openragnarock.amp";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("Open source bass amp simulator");
    const CLAP_MANUAL_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] =
        &[ClapFeature::AudioEffect, ClapFeature::Distortion, ClapFeature::Mono];
}

impl Vst3Plugin for OpenRagnarock {
    // Exactement 16 octets ; ne jamais changer après une release.
    const VST3_CLASS_ID: [u8; 16] = *b"OpenRagnarockAmp";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Fx, Vst3SubCategory::Distortion];
}

nih_export_clap!(OpenRagnarock);
nih_export_vst3!(OpenRagnarock);
