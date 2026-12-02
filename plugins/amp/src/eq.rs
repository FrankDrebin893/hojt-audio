//! EQ pedal: three bands to shape the tone, Low and High as shelves and Mid as a bell whose
//! centre Freq sweeps. Each dial is 0.0 to 1.0 (shown 0 to 10) around a flat middle, a band
//! at its middle is skipped, and with all three flat the signal passes untouched. Runs in
//! front of the amp on one channel or behind the cabinet on two, and sounds the same in both

use crate::dsp::filters::{BiquadCoeffs, GlidingBiquad};
use crate::dsp::lerp;
use crate::effect::{Effect, EffectSettings, Rates};
use crate::order::Zone;

/// What a band does with its dial at either end, in dB: the dial's middle is flat
pub const GAIN_DB: f32 = 12.0;

/// The corner of the Low shelf and of the High shelf, in Hz
pub const LOW_HZ: f32 = 100.0;
pub const HIGH_HZ: f32 = 4000.0;

/// Where Mid is centred with Freq at either end, in Hz. The sweep is by octaves
pub const MID_HZ: [f32; 2] = [200.0, 5000.0];

// Shelves with the slope of a Butterworth filter: no bump before the corner. The bell is
// wide enough to be a tone control and not a notch
const SHELF_Q: f32 = 0.707;
const MID_Q: f32 = 0.9;

// A dial this close to its middle is flat: 0.01 dB is a thousandth of a turn
const FLAT_DB: f32 = 0.01;

// A switch fades over this long, and a dial's change is followed over this long
const FADE_MS: f32 = 10.0;
const GLIDE_MS: f32 = 20.0;

// A band that has become flat runs on for this many samples after its coefficients have
// arrived at the identity: its state is then zero and it can be left out
const FLUSH: u32 = 3;

/// What a Low or High dial (0.0 to 1.0) is, in dB
pub fn band_db(dial: f32) -> f32 {
    let db = lerp(-GAIN_DB, GAIN_DB, dial.clamp(0.0, 1.0));
    if db.abs() < FLAT_DB {
        0.0
    } else {
        db
    }
}

/// Where Freq (0.0 to 1.0) puts the centre of Mid, in Hz
pub fn mid_hz(dial: f32) -> f32 {
    MID_HZ[0] * (MID_HZ[1] / MID_HZ[0]).powf(dial.clamp(0.0, 1.0))
}

/// What the knobs say, read once per call. The EQ follows the values itself
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EqSettings {
    pub on: bool,
    /// The dials, 0.0 to 1.0, flat at 0.5
    pub low: f32,
    pub mid: f32,
    /// The centre of Mid, 0.0 to 1.0: see `mid_hz`
    pub freq: f32,
    pub high: f32,
}

impl Default for EqSettings {
    fn default() -> Self {
        Self { on: false, low: 0.5, mid: 0.5, freq: 0.5, high: 0.5 }
    }
}

pub struct Eq {
    // Low, Mid and High, each with a filter for either channel
    bands: [[GlidingBiquad; 2]; 3],
    // What the filters were designed for: the gain of each band in dB, and the centre of Mid.
    // NaN until designed, so that the first design is made
    designed: [f32; 4],
    // A band whose filter is the identity, and how many samples it still has to run before it
    // can be left out
    flat: [bool; 3],
    keep: [u32; 3],
    // Share of the pedal in its output: 0.0 switched off, 1.0 on
    mix: f32,
    fade_step: f32,
    glide_steps: u32,
    rate: f32,
    // Off and faded out: the signal is left alone
    idle: bool,
}

impl Eq {
    /// Allocates nothing: the filters are a few numbers each
    pub fn new() -> Self {
        let mut eq = Self {
            bands: [[GlidingBiquad::new(); 2]; 3],
            designed: [f32::NAN; 4],
            flat: [true; 3],
            keep: [0; 3],
            mix: 0.0,
            fade_step: 1.0,
            glide_steps: 1,
            rate: 48_000.0,
            idle: true,
        };
        eq.set_sample_rate(48_000.0);
        eq
    }

    /// The rate the pedal runs at, which starts it over. Never allocates: it may be called on
    /// the audio thread when the pedal is moved between its two places
    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        self.rate = sample_rate;
        self.fade_step = 1.0 / (FADE_MS * 0.001 * sample_rate);
        self.glide_steps = ((GLIDE_MS * 0.001 * sample_rate).round() as u32).max(1);
        self.reset();
    }

    /// As after a long time switched off. A pedal that is on fades in again
    pub fn reset(&mut self) {
        self.mix = 0.0;
        self.idle = true;
    }

    /// True while the pedal is off and has faded out: the next block comes out as it goes in
    #[cfg(test)]
    pub fn is_idle(&self) -> bool {
        self.idle
    }

    /// In front of the amp: one channel, at the amp's oversampled rate
    pub fn process_mono(&mut self, settings: &EqSettings, block: &mut [f32]) {
        self.process(settings, [block]);
    }

    /// Behind the cabinet: two channels at the host's rate
    pub fn process_stereo(&mut self, settings: &EqSettings, left: &mut [f32], right: &mut [f32]) {
        debug_assert_eq!(left.len(), right.len());
        let len = left.len().min(right.len());
        self.process(settings, [&mut left[..len], &mut right[..len]]);
    }

    /// Designs the filters of the bands whose dials have moved, to be arrived at in `steps`
    /// samples (at once with none)
    fn design(&mut self, settings: &EqSettings, steps: u32) {
        let (low, mid, high) =
            (band_db(settings.low), band_db(settings.mid), band_db(settings.high));
        let hz = mid_hz(settings.freq);
        let rate = self.rate;
        // A flat Mid has no centre to follow
        let mid_moved = mid != self.designed[1] || (mid != 0.0 && hz != self.designed[2]);
        let designs: [(bool, f32, BiquadCoeffs); 3] = [
            (low != self.designed[0], low, BiquadCoeffs::low_shelf(LOW_HZ, SHELF_Q, low, rate)),
            (mid_moved, mid, BiquadCoeffs::peak(hz, MID_Q, mid, rate)),
            (
                high != self.designed[3],
                high,
                BiquadCoeffs::high_shelf(HIGH_HZ, SHELF_Q, high, rate),
            ),
        ];
        for (band, (moved, db, coeffs)) in designs.into_iter().enumerate() {
            if !moved {
                continue;
            }
            let coeffs = if db == 0.0 { BiquadCoeffs::IDENTITY } else { coeffs };
            for filter in &mut self.bands[band] {
                filter.set(coeffs, steps);
            }
            self.flat[band] = db == 0.0;
            if self.flat[band] {
                self.keep[band] = steps + FLUSH;
            }
        }
        self.designed = [low, mid, if mid != 0.0 { hz } else { self.designed[2] }, high];
    }

    /// False if the block is to be left alone. Wakes a pedal that was idle and is switched on
    fn awake(&mut self, settings: &EqSettings) -> bool {
        if self.idle && !settings.on {
            return false;
        }
        if self.idle {
            // Nothing is heard yet, so there is nothing to glide
            for filter in self.bands.iter_mut().flatten() {
                filter.reset();
            }
            self.designed = [f32::NAN; 4];
            self.design(settings, 0);
            self.keep = [0; 3];
            self.mix = 0.0;
            self.idle = false;
        } else {
            self.design(settings, self.glide_steps);
        }
        true
    }

    fn process<const N: usize>(&mut self, settings: &EqSettings, mut channels: [&mut [f32]; N]) {
        if !self.awake(settings) {
            return;
        }
        let len = channels[0].len();
        // The bands that do something now, or still have something of it in them
        let run: [bool; 3] = std::array::from_fn(|band| !self.flat[band] || self.keep[band] > 0);
        for keep in &mut self.keep {
            *keep = keep.saturating_sub(len as u32);
        }
        let target = if settings.on { 1.0 } else { 0.0 };
        for index in 0..len {
            if self.mix != target {
                self.mix = (self.mix + self.fade_step.copysign(target - self.mix)).clamp(0.0, 1.0);
            }
            if self.mix == 0.0 && !settings.on {
                // Faded out: the rest of the block is the input itself
                self.idle = true;
                return;
            }
            if !run.contains(&true) {
                continue;
            }
            for (channel, samples) in channels.iter_mut().enumerate() {
                let dry = samples[index];
                let mut wet = dry as f64;
                for (band, filters) in self.bands.iter_mut().enumerate() {
                    if run[band] {
                        wet = filters[channel].process(wet);
                    }
                }
                let wet = wet as f32;
                samples[index] = if self.mix >= 1.0 { wet } else { dry + self.mix * (wet - dry) };
            }
        }
    }
}

impl EffectSettings for EqSettings {
    fn is_on(&self) -> bool {
        self.on
    }
}

impl Effect for Eq {
    type Settings = EqSettings;

    fn new() -> Self {
        Eq::new()
    }

    fn set_up(&mut self, zone: Zone, rates: Rates) {
        self.set_sample_rate(rates.in_zone(zone));
    }

    fn put_away(&mut self) {
        self.reset();
    }

    fn is_idle(&self) -> bool {
        true
    }

    fn process_front(&mut self, settings: &EqSettings, block: &mut [f32]) {
        self.process_mono(settings, block);
    }

    fn process_back(&mut self, settings: &EqSettings, left: &mut [f32], right: &mut [f32]) {
        self.process_stereo(settings, left, right);
    }
}

#[cfg(test)]
mod tests;
