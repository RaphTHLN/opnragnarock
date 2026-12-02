//! Moteur audio : ouvre un flux d'entrée et un flux de sortie avec cpal, les relie par un
//! ring buffer sans verrou, et fait passer le son dans la chaîne `or_dsp::Chain`.
//!
//! ```text
//! [carte son IN] ─► callback entrée ─┬─► ring buffer ─► callback sortie ─► Chain ─► + métronome ─► [OUT]
//!                                    └─► ring buffer accordeur ─► (thread UI : détection de hauteur)
//! ```
//!
//! Le traitement DSP se fait dans le callback de *sortie* : c'est lui qui impose le rythme.

use std::f32::consts::TAU;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;

use anyhow::{anyhow, bail, Context as _, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    BufferSize, Device, FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig, SupportedBufferSize,
    SupportedStreamConfig, SupportedStreamConfigRange,
};
use or_dsp::chain::Chain;
use or_dsp::Processor;

use crate::shared::Shared;

/// Un périphérique audio et son nom lisible.
pub struct NamedDevice {
    pub name: String,
    pub device: Device,
}

fn device_name(d: &Device) -> String {
    d.description().map(|desc| desc.name().to_string()).unwrap_or_else(|_| "<sans nom>".into())
}

/// Liste les entrées et sorties disponibles sur l'hôte par défaut (WASAPI sous Windows).
pub fn list_devices() -> (Vec<NamedDevice>, Vec<NamedDevice>) {
    let host = cpal::default_host();
    let named = |device: Device| NamedDevice { name: device_name(&device), device };
    let inputs = host.input_devices().map(|devs| devs.map(named).collect()).unwrap_or_default();
    let outputs = host.output_devices().map(|devs| devs.map(named).collect()).unwrap_or_default();
    (inputs, outputs)
}

/// Index des périphériques par défaut dans les listes.
pub fn default_indices(inputs: &[NamedDevice], outputs: &[NamedDevice]) -> (Option<usize>, Option<usize>) {
    let host = cpal::default_host();
    let find = |list: &[NamedDevice], d: Option<Device>| {
        let name = device_name(&d?);
        list.iter().position(|n| n.name == name)
    };
    (find(inputs, host.default_input_device()), find(outputs, host.default_output_device()))
}

pub struct EngineConfig {
    /// Canal d'entrée où est branché l'instrument (0 = entrée 1 / gauche).
    pub input_channel: usize,
    pub sample_rate: u32,
    /// `None` = taille choisie par le système.
    pub buffer_size: Option<u32>,
}

/// Un moteur en marche. Le son s'arrête quand on le `drop`.
pub struct Engine {
    _input: Stream,
    _output: Stream,
    pub description: String,
    pub sample_rate: u32,
    /// Copie du signal d'entrée pour l'accordeur (lue par le thread UI).
    pub tuner_feed: rtrb::Consumer<f32>,
    /// Copie du signal de sortie (après effets) pour le visualiseur.
    pub viz_feed: rtrb::Consumer<f32>,
}

/// Ce dont le callback de sortie a besoin.
struct OutputState {
    input: rtrb::Consumer<f32>,
    chain: Chain,
    viz: rtrb::Producer<f32>,
}

/// Nombre maximal de canaux d'entrée du périphérique (0 si inconnu).
pub fn max_input_channels(device: &Device) -> u16 {
    device.supported_input_configs().map(|ranges| ranges.map(|r| r.channels()).max().unwrap_or(0)).unwrap_or(0)
}

/// Choisit une configuration supportée à la fréquence demandée.
/// Préfère le format `f32`, puis le moins de canaux possible (≥ `min_channels`).
fn pick_config(
    ranges: &[SupportedStreamConfigRange],
    rate: u32,
    min_channels: u16,
) -> Option<SupportedStreamConfigRange> {
    let mut candidates: Vec<_> = ranges
        .iter()
        .filter(|r| r.min_sample_rate() <= rate && rate <= r.max_sample_rate() && r.channels() >= min_channels)
        .cloned()
        .collect();
    candidates.sort_by_key(|r| (r.sample_format() != SampleFormat::F32, r.channels()));
    candidates.into_iter().next()
}

fn buffer_size_for(range: &SupportedStreamConfigRange, wanted: Option<u32>) -> BufferSize {
    match (wanted, range.buffer_size()) {
        (Some(n), SupportedBufferSize::Range { min, max }) if *min <= n && n <= *max => BufferSize::Fixed(n),
        _ => BufferSize::Default,
    }
}

/// Ce que le callback d'entrée alimente.
struct InputSinks {
    main: rtrb::Producer<f32>,
    tuner: rtrb::Producer<f32>,
}

impl Engine {
    pub fn start(input: &NamedDevice, output: &NamedDevice, cfg: &EngineConfig, shared: Arc<Shared>) -> Result<Self> {
        let rate = cfg.sample_rate;

        // Une carte mono (un seul canal) n'a pas d'« entrée 2 » : on se rabat alors sur
        // le seul canal disponible plutôt que de refuser de démarrer.
        let in_ranges: Vec<_> =
            input.device.supported_input_configs().context("lecture des formats d'entrée")?.collect();
        let in_range = pick_config(&in_ranges, rate, cfg.input_channel as u16 + 1)
            .or_else(|| pick_config(&in_ranges, rate, 1))
            .ok_or_else(|| anyhow!("« {} » ne supporte pas {rate} Hz", input.name))?;
        let input_channel = cfg.input_channel.min(in_range.channels() as usize - 1);
        let out_ranges: Vec<_> =
            output.device.supported_output_configs().context("lecture des formats de sortie")?.collect();
        let out_range =
            pick_config(&out_ranges, rate, 1).ok_or_else(|| anyhow!("« {} » ne supporte pas {rate} Hz", output.name))?;

        let in_buf = buffer_size_for(&in_range, cfg.buffer_size);
        let out_buf = buffer_size_for(&out_range, cfg.buffer_size);
        let in_cfg = in_range.with_sample_rate(rate);
        let out_cfg = out_range.with_sample_rate(rate);

        // Taille de période réelle : celle demandée si la carte l'accepte, sinon ~10 ms
        // (valeur typique de WASAPI en mode partagé). Le ring buffer est pré-rempli d'une
        // période de silence pour absorber les décalages entre les deux callbacks.
        let period = match out_buf {
            BufferSize::Fixed(n) => n as usize,
            BufferSize::Default => (rate / 100) as usize,
        };
        let prefill = period;
        let (mut producer, consumer) = rtrb::RingBuffer::<f32>::new(rate as usize);
        for _ in 0..prefill {
            let _ = producer.push(0.0);
        }
        let (tuner_producer, tuner_feed) = rtrb::RingBuffer::<f32>::new(rate as usize / 2);
        let (viz_producer, viz_feed) = rtrb::RingBuffer::<f32>::new(rate as usize / 2);

        let mut chain = Chain::default();
        chain.set_settings(&shared.load());
        chain.prepare(rate as f32);

        let sinks = InputSinks { main: producer, tuner: tuner_producer };
        let input_stream = build_input(&input.device, &in_cfg, in_buf, input_channel, sinks, shared.clone())?;
        let sinks = OutputState { input: consumer, chain, viz: viz_producer };
        let output_stream = build_output(&output.device, &out_cfg, out_buf, sinks, prefill, shared)?;

        input_stream.play().context("démarrage du flux d'entrée")?;
        output_stream.play().context("démarrage du flux de sortie")?;

        let buf_txt = |b: BufferSize| match b {
            BufferSize::Fixed(n) => format!("{n}"),
            BufferSize::Default => "auto".into(),
        };
        let description = format!(
            "{}{} kHz · buffer {} · ~{:.0} ms",
            if in_cfg.channels() == 1 { "mono · " } else { "" },
            rate as f32 / 1000.0,
            buf_txt(out_buf),
            // Latence approximative : pré-remplissage + un buffer d'entrée + un de sortie.
            (prefill + 2 * period) as f32 * 1000.0 / rate as f32,
        );

        Ok(Self { _input: input_stream, _output: output_stream, description, sample_rate: rate, tuner_feed, viz_feed })
    }
}

/// Construit un flux, en réessayant avec la taille de buffer par défaut si la taille
/// demandée est refusée.
fn with_fallback(buf: BufferSize, mut build: impl FnMut(BufferSize) -> Result<Stream>) -> Result<Stream> {
    match build(buf) {
        Ok(s) => Ok(s),
        Err(_) if buf != BufferSize::Default => build(BufferSize::Default),
        Err(e) => Err(e),
    }
}

macro_rules! dispatch_format {
    ($fmt:expr, $func:ident, $($args:expr),*) => {
        match $fmt {
            SampleFormat::F32 => $func::<f32>($($args),*),
            SampleFormat::F64 => $func::<f64>($($args),*),
            SampleFormat::I16 => $func::<i16>($($args),*),
            SampleFormat::I32 => $func::<i32>($($args),*),
            SampleFormat::U16 => $func::<u16>($($args),*),
            other => bail!("format d'échantillon non géré : {other:?}"),
        }
    };
}

fn build_input(
    device: &Device,
    cfg: &SupportedStreamConfig,
    buf: BufferSize,
    channel: usize,
    sinks: InputSinks,
    shared: Arc<Shared>,
) -> Result<Stream> {
    // Les producteurs doivent être déplacés dans le callback : on les place dans une
    // Option pour pouvoir réessayer la construction si besoin.
    let mut sinks = Some(sinks);
    with_fallback(buf, |b| {
        let config = StreamConfig { channels: cfg.channels(), sample_rate: cfg.sample_rate(), buffer_size: b };
        let s = sinks.take().ok_or_else(|| anyhow!("flux d'entrée déjà construit"))?;
        dispatch_format!(cfg.sample_format(), input_stream, device, config, channel, s, shared.clone())
    })
}

fn input_stream<T>(
    device: &Device,
    config: StreamConfig,
    channel: usize,
    mut sinks: InputSinks,
    shared: Arc<Shared>,
) -> Result<Stream>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = config.channels as usize;
    let stream = device.build_input_stream::<T, _, _>(
        config,
        move |data: &[T], _| {
            let mut peak = 0.0f32;
            for frame in data.chunks(channels) {
                let s = frame[channel].to_sample::<f32>();
                peak = peak.max(s.abs());
                // Si un buffer est plein, on perd l'échantillon (mieux que de bloquer).
                let _ = sinks.main.push(s);
                let _ = sinks.tuner.push(s);
            }
            shared.in_peak.max(peak);
        },
        |err| eprintln!("[entrée] erreur audio : {err}"),
        None,
    )?;
    Ok(stream)
}

fn build_output(
    device: &Device,
    cfg: &SupportedStreamConfig,
    buf: BufferSize,
    state: OutputState,
    prefill: usize,
    shared: Arc<Shared>,
) -> Result<Stream> {
    let mut state = Some(state);
    with_fallback(buf, |b| {
        let config = StreamConfig { channels: cfg.channels(), sample_rate: cfg.sample_rate(), buffer_size: b };
        let s = state.take().ok_or_else(|| anyhow!("flux de sortie déjà construit"))?;
        dispatch_format!(cfg.sample_format(), output_stream, device, config, s, prefill, shared.clone())
    })
}

/// Métronome synthétisé : un « bip » court et décroissant, plus aigu sur le 1er temps.
struct Metronome {
    sample_rate: f32,
    counter: f32,
    beat: u32,
    click_pos: f32,
    click_freq: f32,
    phase: f32,
}

impl Metronome {
    fn new(sample_rate: f32) -> Self {
        Self { sample_rate, counter: 0.0, beat: 0, click_pos: f32::MAX, click_freq: 1_600.0, phase: 0.0 }
    }

    #[inline]
    fn next(&mut self, shared: &Shared) -> f32 {
        if !shared.metro_on.load(Relaxed) {
            self.counter = 0.0;
            self.beat = 0;
            return 0.0;
        }
        let bpm = shared.metro_bpm.get().clamp(30.0, 300.0);
        let beats_per_bar = shared.metro_beats.load(Relaxed).max(1);
        let samples_per_beat = self.sample_rate * 60.0 / bpm;

        if self.counter <= 0.0 {
            self.counter += samples_per_beat;
            let accent = self.beat % beats_per_bar == 0;
            self.click_freq = if accent { 2_400.0 } else { 1_600.0 };
            self.click_pos = 0.0;
            self.phase = 0.0;
            shared.metro_beat.store(self.beat % beats_per_bar, Relaxed);
            shared.metro_tick.fetch_add(1, Relaxed);
            self.beat = self.beat.wrapping_add(1);
        }
        self.counter -= 1.0;

        // Clic de ~40 ms à enveloppe exponentielle.
        let t = self.click_pos / self.sample_rate;
        if t > 0.04 {
            return 0.0;
        }
        self.click_pos += 1.0;
        self.phase = (self.phase + self.click_freq / self.sample_rate).fract();
        (self.phase * TAU).sin() * (-t / 0.008).exp() * shared.metro_volume.get()
    }
}

fn output_stream<T>(
    device: &Device,
    config: StreamConfig,
    state: OutputState,
    prefill: usize,
    shared: Arc<Shared>,
) -> Result<Stream>
where
    T: SizedSample + FromSample<f32>,
{
    let OutputState { input: mut consumer, mut chain, viz: mut viz_producer } = state;
    let channels = config.channels as usize;
    let mut metronome = Metronome::new(config.sample_rate as f32);
    // Les premiers callbacks peuvent arriver avant que l'entrée n'ait démarré : on ne
    // compte pas ces trous-là.
    let mut warmup_callbacks = 20u32;
    let stream = device.build_output_stream::<T, _, _>(
        config,
        move |data: &mut [T], _| {
            chain.set_settings(&shared.load());

            // Si l'entrée a pris de l'avance (dérive d'horloge), on jette l'excédent
            // pour que la latence ne grossisse pas indéfiniment.
            let frames = data.len() / channels;
            let max_fill = prefill * 3 + frames;
            while consumer.slots() > max_fill {
                let _ = consumer.pop();
            }

            let mut peak = 0.0f32;
            let mut underrun = false;
            for frame in data.chunks_mut(channels) {
                let x = consumer.pop().unwrap_or_else(|_| {
                    underrun = true;
                    0.0
                });
                let y = chain.process_sample(x);
                peak = peak.max(y.abs());
                // Copie pour le visualiseur (perdue si l'UI ne la lit pas : sans effet).
                let _ = viz_producer.push(y);
                // Écrêtage de sécurité pour protéger les oreilles et les enceintes.
                let out = (y + metronome.next(&shared)).clamp(-1.0, 1.0).to_sample::<T>();
                for s in frame.iter_mut() {
                    *s = out;
                }
            }
            shared.out_peak.max(peak);
            if warmup_callbacks > 0 {
                warmup_callbacks -= 1;
            } else if underrun {
                shared.underruns.fetch_add(1, Relaxed);
            }
        },
        |err| eprintln!("[sortie] erreur audio : {err}"),
        None,
    )?;
    Ok(stream)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Test matériel : démarre le moteur sur la première carte « USB » trouvée.
    /// `cargo test -p openragnarock-app -- --ignored --nocapture`
    #[test]
    #[ignore = "nécessite une carte son"]
    fn starts_on_usb_interface() {
        let (inputs, outputs) = list_devices();
        let input = inputs.iter().find(|d| d.name.contains("USB")).expect("pas d'entrée USB");
        let output = outputs.iter().find(|d| d.name.contains("USB")).expect("pas de sortie USB");
        let shared = Arc::new(Shared::new(&or_dsp::chain::ChainSettings::default()));
        let cfg = EngineConfig { input_channel: 0, sample_rate: 48_000, buffer_size: Some(128) };
        let engine = Engine::start(input, output, &cfg, shared.clone()).expect("démarrage");
        println!("{} -> {} : {}", input.name, output.name, engine.description);
        std::thread::sleep(std::time::Duration::from_secs(6));
        println!("underruns = {}", shared.underruns.load(Relaxed));
        drop(engine);
    }
}
