//! Bitcrusher : réduit la résolution (bits) et la fréquence d'échantillonnage pour un
//! son de console 8-bit. Ici l'aliasing est voulu !

use super::util::mix;
use super::Effect;

#[derive(Debug, Clone, Default)]
pub struct Bitcrusher {
    steps: f32,
    hold_len: f32,
    counter: f32,
    held: f32,
    mix: f32,
}

impl Effect for Bitcrusher {
    fn prepare(&mut self, _fs: f32) {
        self.reset();
    }
    fn reset(&mut self) {
        self.counter = 0.0;
        self.held = 0.0;
    }
    fn set_params(&mut self, p: &[f32]) {
        self.steps = 2f32.powf(p[0] - 1.0);
        self.hold_len = p[1].max(1.0);
        self.mix = p[2];
    }
    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        self.counter -= 1.0;
        if self.counter <= 0.0 {
            self.counter += self.hold_len;
            self.held = (x * self.steps).round() / self.steps;
        }
        mix(x, self.held, self.mix)
    }
}
