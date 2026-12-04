//! Fuzz pedal: thick, saturated fuzz that sustains and breaks up as a note dies. Two knobs,
//! Fuzz and Tone; its level is matched inside, so it is about as loud as the pedal switched
//! off. Runs in front of the amp on one channel, inside the amp's oversampling, or behind the
//! cabinet on two, each with an oversampler of its own: it clips far harder than anything
//! else in the chain, and does that nowhere at the host's rate

use crate::dsp::filters::{Biquad, BiquadCoeffs, OnePoleHp, OnePoleLp, ANTI_DENORMAL};
use crate::dsp::oversample::{factor_for, Oversampler, MAX_FACTOR};
use crate::dsp::pair::Pair;
use crate::dsp::shaper::AsymClipper;
use crate::dsp::{curve, db_to_gain, lerp, smoothing_coeff, Ramp};
use crate::effect::{Effect, EffectSettings, Rates};
use crate::order::Zone;
use nih_plug::prelude::Enum;

// In front of the clipping: the lowest rumble and the pick's fizz stay out of it
const INPUT_HIGHPASS_HZ: f32 = 60.0;
const INPUT_LOWPASS_HZ: f32 = 5000.0;

// Gain into the clipper in dB with Fuzz at 0 and at 10
const FUZZ_DB: [f32; 2] = [26.0, 56.0];

// The bias shifts with what the pedal plays: the average of the clipped signal, followed this
// fast, is taken off the clipper's input (by the pull of the voicing). A hard note pushes the
// operating point away from the side it clips on less, and a note dying away rides an operating
// point that is still on its way back: it thins out and breaks up instead of fading cleanly
const BIAS_MS: f32 = 25.0;

/// How the pedal sounds (#483)
#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FuzzVoicing {
    /// The pedal as it always was
    #[default]
    #[id = "smooth"]
    #[name = "Smooth"]
    Smooth,
    /// The note cuts off sharply as it dies, and the last of it spits
    #[id = "gated"]
    #[name = "Gated"]
    Gated,
    /// More of an octave-like top and a rougher, looser low end
    #[id = "wide_open"]
    #[name = "Wide open"]
    WideOpen,
}

/// What sets a voicing apart. Everything the audio path does differently is a number here
#[derive(Clone, Copy, Debug)]
pub struct FuzzTuning {
    /// Where the clipper tops out, upwards and downwards. The difference leaves the waveform
    /// lopsided, which is what the bias feeds on
    pub limits: [f32; 2],
    /// How strongly the bias is taken off the clipper's input
    pub bias_pull: f32,
    /// The share of the full-wave rectified input mixed in front of the clipper: the octave
    pub rectify_mix: f32,
    /// The level of the driven signal under which the note is gated, 0.0 for no gate
    pub gate_threshold: f32,
    /// What is taken off the output in dB across Fuzz (evenly spaced points), so that the
    /// pedal is about as loud as switched off for a guitar at `PEDAL_DI_DB`, at Tone 5
    pub trim_db: &'static [f32],
}

/// The voicings, in the order of `FuzzVoicing`. Smooth is what the pedal always had: do not
/// touch it (`test_smooth_is_the_pedal_that_was`). The others are tuned by `fuzz_report`
pub const FUZZ_VOICINGS: [FuzzTuning; 3] = [
    FuzzTuning {
        limits: [0.5, 0.75],
        bias_pull: 0.6,
        rectify_mix: 0.0,
        gate_threshold: 0.0,
        trim_db: &[-7.4, -9.7, -10.5],
    },
    FuzzTuning {
        limits: [0.5, 0.75],
        bias_pull: 0.9,
        rectify_mix: 0.0,
        gate_threshold: 3.0,
        trim_db: &[-6.94, -8.67, -9.82, -10.23, -10.53],
    },
    FuzzTuning {
        limits: [0.2, 1.0],
        bias_pull: 0.1,
        rectify_mix: 0.3,
        gate_threshold: 0.0,
        trim_db: &[-6.48, -7.98, -9.25, -9.70, -10.10],
    },
];

impl FuzzVoicing {
    fn index(self) -> usize {
        self as usize
    }

    fn tuning(self) -> &'static FuzzTuning {
        &FUZZ_VOICINGS[self.index()]
    }
}

// The rectified input is the conditioned input, before the Fuzz gain, made this loud: the corner
// of a rectified wave at its zero crossing folds back above the host's half rate the steeper
// the wave is, and a wave scaled by the whole of the Fuzz gain is far too steep for that. Mixed
// in front of the clipper it shifts the operating point with the level of the note, and the
// clipper turns that shift into the even harmonics (the octave)
const RECTIFY_DB: f32 = 17.0;

// The gate: an envelope follower of the driven signal, quick to open and this slow to close
const FUZZ_GATE_ATTACK_MS: f32 = 1.0;
const FUZZ_GATE_RELEASE_MS: f32 = 40.0;

// Tone: a low-pass and a high-pass of the clipped signal, blended. Tone 0 is the low-pass
// alone (dark, woolly), Tone 10 the high-pass alone (thin, biting), and the middle scoops the
// mids between the two corners
const TONE_LOWPASS_HZ: f32 = 650.0;
const TONE_HIGHPASS_HZ: f32 = 1100.0;

// The top of the fuzz is rounded off here, steeply (fourth order, two sections of these Qs):
// it does not fizz, and what is left above the host's half rate of a waveform this square
// is gone before the rate is brought down
const FIZZ_HZ: f32 = 6000.0;
const FIZZ_Q: [f32; 2] = [0.5412, 1.3066];

// What the asymmetric clipping leaves as a constant offset is taken out behind it
const DC_HZ: f32 = 20.0;

// Added across Tone (0, 2.5, 5, 7.5, 10): the scoop in the middle takes away what is heard
// most, and the rest is made as loud as the middle again
const TONE_DB: [f32; 5] = [-3.3, -1.05, 0.0, -1.45, -3.9];

// Crossfade to and from the untouched signal when the pedal is switched
const FADE_MS: f32 = 10.0;
// How fast Fuzz and Tone follow their dials
const DIAL_SMOOTH_MS: f32 = 20.0;
const DIAL_SETTLED: f32 = 1e-5;

// The pedal works through a block in pieces of at most this many samples at the rate it
// is called at
const PIECE: usize = 32;

/// What the knobs say, read once per call. The pedal smooths the values itself
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FuzzSettings {
    pub on: bool,
    /// 0.0 to 1.0: how hard the pedal clips
    pub fuzz: f32,
    /// 0.0 to 1.0: dark to bright, with the mids scooped in the middle
    pub tone: f32,
    /// How the pedal sounds
    pub voicing: FuzzVoicing,
}

impl Default for FuzzSettings {
    fn default() -> Self {
        Self { on: false, fuzz: 0.5, tone: 0.5, voicing: FuzzVoicing::Smooth }
    }
}

/// Where the dials stand for one sample at the rate the pedal is called at
#[derive(Clone, Copy, Default)]
struct Step {
    gain: f32,
    tone: f32,
    trim: f32,
    mix: f32,
    // 0.0 to 1.0 across a change of voicing: the share of the one changed to
    share: f32,
}

/// What a block is clipped by: the voicing, or while it changes the one before and the one
/// after, and the coefficients of the followers (for a pair of samples)
#[derive(Clone, Copy)]
struct Course {
    from: FuzzVoicing,
    to: FuzzVoicing,
    fading: bool,
    bias_coeff: f32,
    gate_attack: f32,
    gate_release: f32,
}

/// One channel of the pedal, at the rate it clips at
struct Voice {
    input_highpass: OnePoleHp,
    input_lowpass: OnePoleLp,
    // One clipper per voicing, each with its limits fixed for good (a voicing is a clipper
    // chosen, never one whose limits move)
    clippers: [AsymClipper; 3],
    // The average of the clipped signal, which shifts the bias
    bias: f32,
    // The envelope of the driven signal, which the gate follows, and whether it is current
    gate_envelope: f32,
    gate_live: bool,
    // The rectified input of a block, for the voicing that mixes it in
    rectified: [f32; PIECE * MAX_FACTOR],
    // What the clipper of the voicing changed to saw last
    last_input: f32,
    tone_lowpass: OnePoleLp,
    tone_highpass: OnePoleHp,
    fizz: [Biquad; 2],
    dc: OnePoleHp,
}

impl Voice {
    fn new() -> Self {
        // Antialiased to the second order: this clips harder than anything else in the chain
        let clipper = |voicing: FuzzVoicing| {
            let mut clipper = AsymClipper::new();
            let [up, down] = voicing.tuning().limits;
            clipper.set_limits(up, down);
            clipper.set_second_order(true);
            clipper.reset(0.0);
            clipper
        };
        Self {
            input_highpass: OnePoleHp::new(),
            input_lowpass: OnePoleLp::new(),
            clippers: [
                clipper(FuzzVoicing::Smooth),
                clipper(FuzzVoicing::Gated),
                clipper(FuzzVoicing::WideOpen),
            ],
            bias: 0.0,
            gate_envelope: 0.0,
            gate_live: false,
            rectified: [0.0; PIECE * MAX_FACTOR],
            last_input: 0.0,
            tone_lowpass: OnePoleLp::new(),
            tone_highpass: OnePoleHp::new(),
            fizz: [Biquad::new(); 2],
            dc: OnePoleHp::new(),
        }
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.input_highpass.set(INPUT_HIGHPASS_HZ, rate);
        self.input_lowpass.set(INPUT_LOWPASS_HZ, rate);
        self.tone_lowpass.set(TONE_LOWPASS_HZ, rate);
        self.tone_highpass.set(TONE_HIGHPASS_HZ, rate);
        for (section, q) in self.fizz.iter_mut().zip(FIZZ_Q) {
            section.set(BiquadCoeffs::lowpass(FIZZ_HZ, q, rate));
        }
        self.dc.set(DC_HZ, rate);
        self.reset();
    }

    fn reset(&mut self) {
        self.input_highpass.reset();
        self.input_lowpass.reset();
        for clipper in &mut self.clippers {
            clipper.reset(0.0);
        }
        self.bias = 0.0;
        self.gate_envelope = 0.0;
        self.gate_live = false;
        self.last_input = 0.0;
        self.tone_lowpass.reset();
        self.tone_highpass.reset();
        for section in &mut self.fizz {
            section.reset();
        }
        self.dc.reset();
    }

    /// The clipper of `voicing` starts from where the input stands
    fn start(&mut self, voicing: FuzzVoicing) {
        self.clippers[voicing.index()].reset(self.last_input);
    }

    /// The pedal's own signal for `block`, in place: `factor` samples to each step
    fn process(&mut self, block: &mut [f32], steps: &[Step], factor: usize, course: &Course) {
        for (index, sample) in block.iter_mut().enumerate() {
            let conditioned = self.input_lowpass.process(self.input_highpass.process(*sample));
            *sample = conditioned * steps[index / factor].gain;
        }
        // Two samples at a time through the clipper (see `AsymClipper::process_pair`), and
        // the bias moves once per pair. A block is always of an even length here: the amp's
        // oversampling or the pedal's own make it so
        debug_assert!(block.len().is_multiple_of(2));
        let rectifying = course.to.tuning().rectify_mix > 0.0
            || (course.fading && course.from.tuning().rectify_mix > 0.0);
        if rectifying {
            let scale = db_to_gain(RECTIFY_DB);
            for (index, sample) in block.iter().enumerate() {
                self.rectified[index] = (sample / steps[index / factor].gain).abs() * scale;
            }
        }
        let gating = course.to.tuning().gate_threshold > 0.0
            || (course.fading && course.from.tuning().gate_threshold > 0.0);
        if !gating {
            self.gate_live = false;
        }
        for (index, pair) in block.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let rect = [self.rectified[2 * index], self.rectified[2 * index + 1]];
            let gate = if gating { self.gate_pair(pair, course) } else { 1.0 };
            let clipped = if course.fading {
                let before = self.voiced_pair(course.from, *pair, rect, gate);
                let after = self.voiced_pair(course.to, *pair, rect, gate);
                let shares =
                    [steps[2 * index / factor].share, steps[(2 * index + 1) / factor].share];
                [
                    before[0] + shares[0] * (after[0] - before[0]),
                    before[1] + shares[1] * (after[1] - before[1]),
                ]
            } else {
                self.voiced_pair(course.to, *pair, rect, gate)
            };
            *pair = clipped;
            self.bias +=
                course.bias_coeff * (0.5 * (clipped[0] + clipped[1]) - self.bias) + ANTI_DENORMAL;
        }
        for (index, sample) in block.iter_mut().enumerate() {
            *sample = self.finish(*sample, &steps[index / factor]);
        }
    }

    /// The gain of the gate for a pair of driven samples: the envelope follows the driven
    /// signal, and a soft knee takes the gain down steeply once it is under the threshold
    fn gate_pair(&mut self, pair: &[f32; 2], course: &Course) -> f32 {
        let level = pair[0].abs().max(pair[1].abs());
        if !self.gate_live {
            self.gate_envelope = level;
            self.gate_live = true;
        }
        let coeff =
            if level > self.gate_envelope { course.gate_attack } else { course.gate_release };
        self.gate_envelope += coeff * (level - self.gate_envelope);
        let threshold = course.to.tuning().gate_threshold.max(course.from.tuning().gate_threshold);
        let share = (self.gate_envelope / threshold).min(1.0);
        // A smooth step that is flat at the threshold and falls with the square below it
        share * share * (3.0 - 2.0 * share)
    }

    /// A pair of driven samples through the clipper of `voicing`
    #[inline(always)]
    fn voiced_pair(
        &mut self,
        voicing: FuzzVoicing,
        pair: [f32; 2],
        rect: [f32; 2],
        gate: f32,
    ) -> [f32; 2] {
        let tuning = voicing.tuning();
        let mut samples = pair;
        if tuning.rectify_mix > 0.0 {
            for (sample, rect) in samples.iter_mut().zip(rect) {
                *sample += tuning.rectify_mix * rect;
            }
        }
        if tuning.gate_threshold > 0.0 {
            for sample in &mut samples {
                *sample *= gate;
            }
        }
        let bias = -tuning.bias_pull * self.bias;
        let driven = Pair::new((samples[0] + bias) as f64, (samples[1] + bias) as f64);
        self.last_input = driven.second() as f32;
        let clipped = self.clip_pair(voicing, driven);
        [clipped.first() as f32, clipped.second() as f32]
    }

    /// Kept out of the loop in `process`, as the drive pedal's: see `Drive::clip_pair`
    #[inline(never)]
    fn clip_pair(&mut self, voicing: FuzzVoicing, driven: Pair) -> Pair {
        self.clippers[voicing.index()].process_pair(driven)
    }

    /// Everything behind the clipping, for one sample
    fn finish(&mut self, clipped: f32, step: &Step) -> f32 {
        let dark = self.tone_lowpass.process(clipped);
        let thin = self.tone_highpass.process(clipped);
        let toned = dark + step.tone * (thin - dark);
        let half = self.fizz[0].process(toned as f64);
        let smooth = self.fizz[1].process(half) as f32;
        self.dc.process(smooth) * step.trim
    }
}

pub struct Fuzz {
    voices: [Voice; 2],
    // Behind the cabinet only: one per channel
    oversamplers: [Oversampler; 2],
    // Samples the pedal clips at per sample it is called with: 1 in front of the amp, whose
    // oversampling it is inside
    factor: usize,
    bias_coeff: f32,
    gate_attack: f32,
    gate_release: f32,

    // Where the dials are, on their way to the settings, and what they make of it
    fuzz: f32,
    tone: f32,
    gain: f32,
    trim: f32,
    // Share of the pedal in its output: 0.0 switched off, 1.0 on
    mix: f32,

    // The voicing asked for, the one clipping now (or fading in) and the one fading out
    wanted: FuzzVoicing,
    to: FuzzVoicing,
    from: FuzzVoicing,
    // 0.0 to 1.0 across a change of voicing, which `fading` says is under way
    crossfade: Ramp,
    fading: bool,

    dial_coeff: f32,
    fade_step: f32,
    fade_steps: u32,

    // Off and faded out: the signal is left alone
    idle: bool,
}

impl Fuzz {
    pub fn new() -> Self {
        let defaults = FuzzSettings::default();
        let mut fuzz = Self {
            voices: [Voice::new(), Voice::new()],
            oversamplers: [Oversampler::new(), Oversampler::new()],
            factor: 1,
            bias_coeff: 1.0,
            gate_attack: 1.0,
            gate_release: 1.0,
            fuzz: defaults.fuzz,
            tone: defaults.tone,
            gain: gain_at(defaults.fuzz),
            trim: trim_at(defaults.fuzz, defaults.tone, defaults.voicing, defaults.voicing, 1.0),
            mix: 0.0,
            wanted: defaults.voicing,
            to: defaults.voicing,
            from: defaults.voicing,
            crossfade: Ramp::new(1.0),
            fading: false,
            dial_coeff: 1.0,
            fade_step: 1.0,
            fade_steps: 1,
            idle: true,
        };
        fuzz.set_sample_rate(176_400.0, false);
        fuzz
    }

    /// The rate the pedal is called at, and whether it raises that rate itself for the
    /// clipping (behind the cabinet) or is called at a raised rate already (in front of the
    /// amp). Never allocates
    pub fn set_sample_rate(&mut self, sample_rate: f32, oversampled_here: bool) {
        self.factor = if oversampled_here { factor_for(sample_rate) } else { 1 };
        for oversampler in &mut self.oversamplers {
            oversampler.set_factor(factor_for(sample_rate));
        }
        let clip_rate = sample_rate * self.factor as f32;
        for voice in &mut self.voices {
            voice.set_sample_rate(clip_rate);
        }
        // Once per pair of samples
        self.bias_coeff = smoothing_coeff(BIAS_MS, 0.5 * clip_rate);
        self.gate_attack = smoothing_coeff(FUZZ_GATE_ATTACK_MS, 0.5 * clip_rate);
        self.gate_release = smoothing_coeff(FUZZ_GATE_RELEASE_MS, 0.5 * clip_rate);
        self.dial_coeff = smoothing_coeff(DIAL_SMOOTH_MS, sample_rate);
        self.fade_step = 1.0 / (FADE_MS * 0.001 * sample_rate);
        self.fade_steps = ((FADE_MS * 0.001 * sample_rate).round() as u32).max(1);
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
    pub fn process_mono(&mut self, settings: &FuzzSettings, block: &mut [f32]) {
        if !self.awake(settings) {
            return;
        }
        for piece in block.chunks_mut(PIECE) {
            let len = piece.len();
            let mut steps = [Step::default(); PIECE];
            let course = self.next_steps(settings, &mut steps[..len]);
            let mut wet = [0.0f32; PIECE];
            wet[..len].copy_from_slice(piece);
            self.voices[0].process(&mut wet[..len], &steps[..len], 1, &course);
            mix_into(piece, &wet[..len], &steps[..len]);
            if self.idle {
                return;
            }
        }
    }

    /// Behind the cabinet: two channels at the host's rate, each raised for the clipping
    pub fn process_stereo(&mut self, settings: &FuzzSettings, left: &mut [f32], right: &mut [f32]) {
        debug_assert_eq!(left.len(), right.len());
        if !self.awake(settings) {
            return;
        }
        let factor = self.factor;
        for (left, right) in left.chunks_mut(PIECE).zip(right.chunks_mut(PIECE)) {
            let len = left.len();
            let mut steps = [Step::default(); PIECE];
            let course = self.next_steps(settings, &mut steps[..len]);
            for (channel, block) in [left, right].into_iter().enumerate() {
                let mut high = [0.0f32; PIECE * MAX_FACTOR];
                let high = &mut high[..len * factor];
                self.oversamplers[channel].upsample(block, high);
                self.voices[channel].process(high, &steps[..len], factor, &course);
                let mut wet = [0.0f32; PIECE];
                self.oversamplers[channel].downsample(high, &mut wet[..len]);
                mix_into(block, &wet[..len], &steps[..len]);
            }
            if self.idle {
                return;
            }
        }
    }

    /// False if the block is to be left alone. Wakes a pedal that was idle and is switched on
    fn awake(&mut self, settings: &FuzzSettings) -> bool {
        if self.idle && !settings.on {
            return false;
        }
        if self.idle {
            // Nothing is heard yet, so there is nothing to smooth
            for voice in &mut self.voices {
                voice.reset();
            }
            for oversampler in &mut self.oversamplers {
                oversampler.reset();
            }
            self.fuzz = settings.fuzz.clamp(0.0, 1.0);
            self.tone = settings.tone.clamp(0.0, 1.0);
            self.gain = gain_at(self.fuzz);
            // A pedal that is off takes the voicing at once
            self.wanted = settings.voicing;
            self.to = self.wanted;
            self.from = self.wanted;
            self.fading = false;
            self.crossfade.snap();
            self.trim = trim_at(self.fuzz, self.tone, self.from, self.to, 1.0);
            self.mix = 0.0;
            self.idle = false;
        }
        true
    }

    /// Begins the change to the voicing asked for: it fades in over the switch time as the
    /// one before fades out, and the trim glides with it
    fn begin_change(&mut self) {
        self.from = self.to;
        self.to = self.wanted;
        self.fading = true;
        for voice in &mut self.voices {
            voice.start(self.to);
        }
        self.crossfade = Ramp::new(0.0);
        self.crossfade.set_target(1.0, self.fade_steps);
    }

    /// Moves the dials and the switch a sample at a time over `steps`, and says what the
    /// block is clipped by
    fn next_steps(&mut self, settings: &FuzzSettings, steps: &mut [Step]) -> Course {
        let (fuzz, tone) = (settings.fuzz.clamp(0.0, 1.0), settings.tone.clamp(0.0, 1.0));
        self.wanted = settings.voicing;
        if !self.fading && self.wanted != self.to {
            self.begin_change();
        }
        let course = Course {
            from: self.from,
            to: self.to,
            fading: self.fading,
            bias_coeff: self.bias_coeff,
            gate_attack: self.gate_attack,
            gate_release: self.gate_release,
        };
        for step in steps.iter_mut() {
            let (fuzz_moves, tone_moves) = (self.fuzz != fuzz, self.tone != tone);
            if fuzz_moves {
                self.fuzz = follow(self.fuzz, fuzz, self.dial_coeff);
                self.gain = gain_at(self.fuzz);
            }
            if tone_moves {
                self.tone = follow(self.tone, tone, self.dial_coeff);
            }
            let share = if self.fading { self.crossfade.next() } else { 1.0 };
            if fuzz_moves || tone_moves || course.fading {
                self.trim = trim_at(self.fuzz, self.tone, self.from, self.to, share);
            }
            if settings.on {
                self.mix = (self.mix + self.fade_step).min(1.0);
            } else {
                self.mix = (self.mix - self.fade_step).max(0.0);
                self.idle = self.mix == 0.0;
            }
            *step =
                Step { gain: self.gain, tone: self.tone, trim: self.trim, mix: self.mix, share };
        }
        // The change is made when its fade has run; the next one begins with the next block
        if self.fading && self.crossfade.value() >= 1.0 {
            self.fading = false;
            self.from = self.to;
        }
        course
    }
}

/// The gain into the clipper at a Fuzz position
fn gain_at(fuzz: f32) -> f32 {
    db_to_gain(lerp(FUZZ_DB[0], FUZZ_DB[1], fuzz))
}

/// The level the pedal's output is set to at a Fuzz and a Tone position, for the voicing `from`
/// and the one `to` that it changes to, `share` of the way (1.0 once it is made)
fn trim_at(fuzz: f32, tone: f32, from: FuzzVoicing, to: FuzzVoicing, share: f32) -> f32 {
    let voicing_db =
        lerp(curve(from.tuning().trim_db, fuzz), curve(to.tuning().trim_db, fuzz), share);
    db_to_gain(voicing_db + curve(&TONE_DB, tone))
}

/// The pedal's signal `wet` into `block`, as much of it as the switch says
fn mix_into(block: &mut [f32], wet: &[f32], steps: &[Step]) {
    for ((sample, &wet), step) in block.iter_mut().zip(wet).zip(steps) {
        if step.mix >= 1.0 {
            *sample = wet;
        } else if step.mix > 0.0 {
            *sample += step.mix * (wet - *sample);
        }
    }
}

/// A step of a one-pole follower that arrives
fn follow(value: f32, target: f32, coeff: f32) -> f32 {
    let next = value + coeff * (target - value);
    if (target - next).abs() < DIAL_SETTLED {
        target
    } else {
        next
    }
}

impl EffectSettings for FuzzSettings {
    fn is_on(&self) -> bool {
        self.on
    }
}

impl Effect for Fuzz {
    type Settings = FuzzSettings;

    fn new() -> Self {
        Fuzz::new()
    }

    fn set_up(&mut self, zone: Zone, rates: Rates) {
        self.set_sample_rate(rates.in_zone(zone), zone == Zone::Back);
    }

    fn put_away(&mut self) {
        self.reset();
    }

    fn is_idle(&self) -> bool {
        true
    }

    fn process_front(&mut self, settings: &FuzzSettings, block: &mut [f32]) {
        self.process_mono(settings, block);
    }

    fn process_back(&mut self, settings: &FuzzSettings, left: &mut [f32], right: &mut [f32]) {
        self.process_stereo(settings, left, right);
    }
}

#[cfg(test)]
mod tests;
