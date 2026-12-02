use super::*;
use crate::test_util::*;

const FS: f32 = 48_000.0;

fn on(low: f32, mid: f32, freq: f32, high: f32) -> EqSettings {
    EqSettings { on: true, low, mid, freq, high }
}

fn run_mono(eq: &mut Eq, settings: &EqSettings, input: &[f32], block: usize) -> Vec<f32> {
    let mut output = input.to_vec();
    output.chunks_mut(block).for_each(|piece| eq.process_mono(settings, piece));
    output
}

fn run_stereo(
    eq: &mut Eq,
    settings: &EqSettings,
    input: &[f32],
    block: usize,
) -> (Vec<f32>, Vec<f32>) {
    let (mut left, mut right) = (input.to_vec(), input.to_vec());
    for (l, r) in left.chunks_mut(block).zip(right.chunks_mut(block)) {
        eq.process_stereo(settings, l, r);
    }
    (left, right)
}

fn at(rate: f32) -> Eq {
    let mut eq = Eq::new();
    eq.set_sample_rate(rate);
    eq
}

/// The pedal's gain in dB at a frequency, measured on a sine
pub(crate) fn measured_db(settings: &EqSettings, freq_hz: f32, rate: f32) -> f32 {
    let input = sine(freq_hz, 0.1, rate, rate as usize);
    let output = run_mono(&mut at(rate), settings, &input, 64);
    let half = output.len() / 2;
    to_db(level_at(&output[half..], rate, freq_hz) / level_at(&input[half..], rate, freq_hz))
}

#[test]
fn test_dials_map_to_db_and_hz() {
    assert_eq!(band_db(0.0), -12.0);
    assert_eq!(band_db(0.5), 0.0);
    assert_eq!(band_db(1.0), 12.0);
    assert_eq!(band_db(0.4999), 0.0, "A dial a hair from flat is flat");
    assert!((mid_hz(0.0) - 200.0).abs() < 1e-3);
    assert!((mid_hz(1.0) - 5000.0).abs() < 1e-2);
    assert!((mid_hz(0.5) - 1000.0).abs() < 1e-2, "{}", mid_hz(0.5));
    let defaults = EqSettings::default();
    assert!(!defaults.on);
    assert_eq!(
        (defaults.low, defaults.mid, defaults.freq, defaults.high),
        (0.5, 0.5, 0.5, 0.5)
    );
}

#[test]
fn test_off_leaves_the_signal_to_the_bit() {
    let input = guitar_di(FS)[..48_000].to_vec();
    let moved = EqSettings { on: false, ..on(1.0, 0.0, 0.2, 1.0) };
    assert_eq!(run_mono(&mut at(FS), &moved, &input, 64), input);
    let (left, right) = run_stereo(&mut at(FS), &moved, &input, 64);
    assert!(left == input && right == input);
    assert!(at(FS).is_idle());
}

#[test]
fn test_on_with_every_band_flat_leaves_the_signal_to_the_bit() {
    let input = guitar_di(FS)[..48_000].to_vec();
    for freq in [0.0, 0.5, 1.0] {
        let flat = on(0.5, 0.5, freq, 0.5);
        for block in [1, 64, 480] {
            assert_eq!(run_mono(&mut at(FS), &flat, &input, block), input);
        }
        let (left, right) = run_stereo(&mut at(FS), &flat, &input, 64);
        assert!(left == input && right == input);
    }
}

#[test]
fn test_a_band_at_its_ends_is_as_far_as_the_dial_says_on_its_plateau() {
    // The shelves' plateaus are well away from their corners; at 48 kHz and at the rate
    // the pedal runs at in front of the amp at 192 kHz
    for rate in [48_000.0, 192_000.0] {
        for (dial, db) in [(0.0, -12.0), (1.0, 12.0)] {
            let low = measured_db(&on(dial, 0.5, 0.5, 0.5), 20.0, rate);
            assert!((low - db).abs() < 0.5, "Low {dial} at 20 Hz, {rate} Hz: {low} dB");
            let high = measured_db(&on(0.5, 0.5, 0.5, dial), 16_000.0, rate);
            assert!((high - db).abs() < 0.5, "High {dial} at 16 kHz, {rate} Hz: {high} dB");
        }
    }
}

#[test]
fn test_a_band_at_its_middle_is_flat_and_the_others_stay_out_of_its_way() {
    // Everything flat but one band: the far side of each shelf and the rest of the
    // spectrum are within 0.1 dB at a decade from the corner, 0.5 dB at the least room
    for (dial, far) in [(0.0, 12.0), (1.0, 12.0)] {
        let (low, high) = (on(dial, 0.5, 0.5, 0.5), on(0.5, 0.5, 0.5, dial));
        // A shelf is flat a decade away on the other side of its corner
        let away = measured_db(&low, 1_000.0, FS).abs();
        assert!(away < 0.5, "Low {dial} at 1 kHz: {away} dB (of {far})");
        let clear = measured_db(&low, 5_000.0, FS).abs();
        assert!(clear < 0.1, "Low {dial} at 5 kHz: {clear} dB");
        let away = measured_db(&high, 400.0, FS).abs();
        assert!(away < 0.5, "High {dial} at 400 Hz: {away} dB");
        let clear = measured_db(&high, 80.0, FS).abs();
        assert!(clear < 0.1, "High {dial} at 80 Hz: {clear} dB");
    }
    // Mid out of the way of the shelves' plateaus
    for dial in [0.0, 1.0] {
        let mid = on(0.5, dial, 0.5, 0.5);
        for freq in [25.0, 16_000.0] {
            let db = measured_db(&mid, freq, FS).abs();
            assert!(db < 0.5, "Mid {dial} at {freq} Hz: {db} dB");
        }
    }
}

#[test]
fn test_mid_peaks_on_its_centre_across_the_sweep() {
    for rate in [48_000.0, 192_000.0] {
        for freq_dial in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let centre = mid_hz(freq_dial);
            for (dial, db) in [(1.0, 12.0), (0.0, -12.0)] {
                let settings = on(0.5, dial, freq_dial, 0.5);
                let at_centre = measured_db(&settings, centre, rate);
                assert!(
                    (at_centre - db).abs() < 0.3,
                    "Mid {dial} at Freq {freq_dial} ({centre:.0} Hz), {rate} Hz: {at_centre} dB"
                );
                // And it is the extreme of the response, within an eighth of an octave
                let (mut extreme, mut extreme_hz) = (0.0f32, 0.0);
                for step in -8..=8 {
                    let hz = centre * 2.0f32.powf(step as f32 / 8.0 * 2.0);
                    let level = measured_db(&settings, hz, rate);
                    if level.abs() > extreme.abs() {
                        (extreme, extreme_hz) = (level, hz);
                    }
                }
                assert!(
                    (extreme_hz / centre).log2().abs() < 0.13,
                    "Mid {dial} at Freq {freq_dial}: extreme at {extreme_hz:.0} Hz, not {centre:.0}"
                );
            }
        }
    }
}

#[test]
fn test_the_response_is_the_same_on_either_side_of_the_amp() {
    // One channel at the amp's rate and two at the host's: the same curve
    let settings = on(0.9, 0.2, 0.6, 0.1);
    for freq in [50.0, 300.0, 1_500.0, 8_000.0] {
        let one = measured_db(&settings, freq, 192_000.0);
        let two = measured_db(&settings, freq, 48_000.0);
        assert!((one - two).abs() < 0.5, "{freq} Hz: {one} against {two} dB");
    }
    // Both channels get the same
    let input = clean_di(FS)[..48_000].to_vec();
    let (left, right) = run_stereo(&mut at(FS), &settings, &input, 32);
    assert_eq!(left, right);
    // And a side that is silent stays silent
    let (mut left, mut right) = (input.clone(), vec![0.0; input.len()]);
    at(FS).process_stereo(&settings, &mut left, &mut right);
    assert!(rms(&left) > 0.1 * rms(&input));
    // (a filter's anti-denormal bias, 1e-20, is all that comes out)
    assert!(right.iter().all(|&sample| sample.abs() < 1e-12));
}

#[test]
fn test_the_block_size_does_not_matter() {
    let input = guitar_di(FS)[..48_000].to_vec();
    let settings = on(0.8, 0.3, 0.7, 0.2);
    let whole = run_mono(&mut at(FS), &settings, &input, input.len());
    for block in [1, 7, 64, 480] {
        assert!(run_mono(&mut at(FS), &settings, &input, block) == whole, "{block}");
    }
    let stereo = run_stereo(&mut at(FS), &settings, &input, input.len());
    for block in [1, 33, 480] {
        assert!(run_stereo(&mut at(FS), &settings, &input, block) == stereo, "{block}");
    }
}

/// The largest step between samples of the same signal with the dials where they are
fn steady_step(settings: &EqSettings, input: &[f32]) -> f32 {
    let output = run_mono(&mut at(FS), settings, input, 64);
    largest_step(&output[24_000..])
}

/// The most the signal steps with the dials standing anywhere on a straight line between
/// any two of `ends`: a bell passing a tone is louder than at either end
fn own_step(ends: &[EqSettings], tones: &[f32]) -> f32 {
    (0..=10)
        .flat_map(|share| {
            let share = share as f32 / 10.0;
            ends.iter().flat_map(move |from| {
                ends.iter().map(move |to| {
                    let at = |a: f32, b: f32| lerp(a, b, share);
                    on(
                        at(from.low, to.low),
                        at(from.mid, to.mid),
                        at(from.freq, to.freq),
                        at(from.high, to.high),
                    )
                })
            })
        })
        .map(|settings| steady_step(&settings, tones))
        .fold(0.0, f32::max)
}

#[test]
fn test_dials_turned_while_playing_do_not_click() {
    // Two tones and a sweep of every dial from one end to the other, a step in each block
    // of 64 samples, the way a host automates them
    let tones: Vec<f32> = sine(220.0, 0.2, FS, 96_000)
        .iter()
        .zip(sine(1_700.0, 0.1, FS, 96_000))
        .map(|(a, b)| a + b)
        .collect();
    let ends = [on(0.0, 0.0, 0.0, 0.0), on(1.0, 1.0, 1.0, 1.0), on(1.0, 0.0, 0.5, 1.0)];
    // The most the signal steps with the dials standing at any of these
    // along the way too: a bell passing a tone is louder there than at either end
    let own = own_step(&ends, &tones);
    assert!(own > 0.0);
    for (from, to) in [(0, 1), (1, 0), (0, 2), (2, 1)] {
        let mut eq = at(FS);
        let mut output = tones.clone();
        let blocks = output.len() / 64;
        for (index, block) in output.chunks_mut(64).enumerate() {
            let share = (index as f32 / (blocks as f32 * 0.5)).min(1.0);
            let mix = |a: f32, b: f32| lerp(a, b, share);
            let (a, b) = (ends[from], ends[to]);
            let settings = on(
                mix(a.low, b.low),
                mix(a.mid, b.mid),
                mix(a.freq, b.freq),
                mix(a.high, b.high),
            );
            eq.process_mono(&settings, block);
        }
        let step = largest_step(&output[2_000..]);
        assert!(
            step < 1.05 * own,
            "Dials {from} to {to}: a step of {step}, the signal's own is {own}"
        );
    }
    // A dial thrown from one end to the other between two blocks too
    // (all four dials jump at once between ends 12 dB apart: the filters' state, which
    // belongs to the old curve, rings a little into the new one)
    let mut eq = at(FS);
    let mut output = tones.clone();
    for (index, block) in output.chunks_mut(64).enumerate() {
        let settings = if index % 100 < 50 { ends[0] } else { ends[1] };
        eq.process_mono(&settings, block);
    }
    let step = largest_step(&output[2_000..]);
    assert!(step < 1.15 * own, "Thrown: a step of {step}, the signal's own is {own}");
}

#[test]
fn test_switching_on_and_off_does_not_click() {
    let input = sine(220.0, 0.3, FS, 48_000);
    let mut eq = at(FS);
    let loud = on(1.0, 1.0, 0.5, 1.0);
    let mut output = input.clone();
    for (index, block) in output.chunks_mut(64).enumerate() {
        let settings = EqSettings { on: index % 150 < 75, ..loud };
        eq.process_mono(&settings, block);
    }
    let own = largest_step(&run_mono(&mut at(FS), &loud, &input, 64)[24_000..]);
    assert!(largest_step(&output[1_000..]) < 1.05 * own);
}

#[test]
fn test_a_band_let_go_back_to_flat_ends_up_untouched() {
    let input = guitar_di(FS)[..48_000].to_vec();
    let mut eq = at(FS);
    let mut output = input.clone();
    let (first, rest) = output.split_at_mut(12_000);
    for block in first.chunks_mut(64) {
        eq.process_mono(&on(1.0, 0.0, 0.3, 0.0), block);
    }
    for block in rest.chunks_mut(64) {
        eq.process_mono(&on(0.5, 0.5, 0.3, 0.5), block);
    }
    // Well after the glide, nothing of it is left
    assert!(output[24_000..] == input[24_000..]);
    assert_ne!(output[..12_000], input[..12_000]);
}

#[test]
fn test_switched_off_the_pedal_is_idle_once_it_has_faded() {
    let mut eq = at(FS);
    let mut block = [0.1f32; 64];
    assert!(eq.is_idle());
    eq.process_mono(&on(1.0, 0.5, 0.5, 0.5), &mut block);
    assert!(!eq.is_idle());
    let off = EqSettings::default();
    for _ in 0..10 {
        eq.process_mono(&off, &mut block);
    }
    assert!(eq.is_idle());
    // Off for good, it leaves a block as it is
    let mut block = [0.3f32; 64];
    eq.process_mono(&off, &mut block);
    assert_eq!(block, [0.3f32; 64]);
}

#[test]
fn test_moved_to_the_other_side_it_starts_from_rest() {
    let mut eq = at(FS);
    let mut block = [0.2f32; 64];
    eq.process_mono(&on(1.0, 1.0, 0.5, 1.0), &mut block);
    assert!(!eq.is_idle());
    eq.set_sample_rate(192_000.0);
    assert!(eq.is_idle());
}

/// Prints what the pedal does at the dials' ends and middle, and what it costs. Run before
/// and after a change:
///   cargo test -p amp --release eq_report -- --ignored --nocapture
#[test]
#[ignore]
fn eq_report() {
    pin_thread();
    println!("EQ pedal. Gain in dB at a sine, measured through the pedal.");
    println!();
    let freqs = [20.0, 50.0, 100.0, 200.0, 400.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 16_000.0];
    for rate in [48_000.0, 192_000.0] {
        println!(
            "Bands one at a time at {rate} Hz ({}):",
            if rate > 100_000.0 {
                "in front of the amp, at 4x 48 kHz"
            } else {
                "behind the cabinet"
            }
        );
        print!("{:>26}", "dial");
        for freq in freqs {
            print!("{freq:>8.0}");
        }
        println!("   (Hz)");
        for (name, make) in [
            ("Low", (|dial| on(dial, 0.5, 0.5, 0.5)) as fn(f32) -> EqSettings),
            ("Mid at Freq 5 (1 kHz)", |dial| on(0.5, dial, 0.5, 0.5)),
            ("High", |dial| on(0.5, 0.5, 0.5, dial)),
        ] {
            for dial in [0.0, 0.5, 1.0] {
                print!("{:>26}", format!("{name} {:.0}", dial * 10.0));
                for freq in freqs {
                    print!("{:>8.2}", measured_db(&make(dial), freq, rate));
                }
                println!();
            }
        }
        println!();
    }

    println!("Mid across Freq: gain in dB on the centre Freq says, and where the response is");
    println!("furthest from flat (Mid 10 and Mid 0), at 48 kHz.");
    println!();
    println!(
        "{:>8}{:>10}{:>12}{:>12}{:>14}{:>14}",
        "Freq", "centre Hz", "Mid 10 dB", "Mid 0 dB", "peak Hz +", "peak Hz -"
    );
    for freq_dial in [0.0, 0.25, 0.5, 0.75, 1.0] {
        let centre = mid_hz(freq_dial);
        let mut row = Vec::new();
        for dial in [1.0, 0.0] {
            let settings = on(0.5, dial, freq_dial, 0.5);
            row.push(measured_db(&settings, centre, FS));
            let mut extreme = (0.0f32, centre);
            for step in -16..=16 {
                let hz = centre * 2.0f32.powf(step as f32 / 16.0 * 2.0);
                let level = measured_db(&settings, hz, FS);
                if level.abs() > extreme.0.abs() {
                    extreme = (level, hz);
                }
            }
            row.push(extreme.1);
        }
        println!(
            "{:>8.1}{centre:>10.0}{:>12.2}{:>12.2}{:>14.0}{:>14.0}",
            freq_dial * 10.0,
            row[0],
            row[2],
            row[1],
            row[3]
        );
    }

    println!();
    println!("Flat: every band at 5 passes the signal untouched (to the bit): checked by");
    println!("test_on_with_every_band_flat_leaves_the_signal_to_the_bit.");

    println!();
    println!("Dials turned while playing: largest step between samples against the signal's");
    println!("own over the dials' paths (a sweep of all four over 0.5 s, 220 Hz + 1.7 kHz).");
    let tones: Vec<f32> = sine(220.0, 0.2, FS, 96_000)
        .iter()
        .zip(sine(1_700.0, 0.1, FS, 96_000))
        .map(|(a, b)| a + b)
        .collect();
    for (name, from, to) in [
        ("all down to all up", on(0.0, 0.0, 0.0, 0.0), on(1.0, 1.0, 1.0, 1.0)),
        ("all up to all down", on(1.0, 1.0, 1.0, 1.0), on(0.0, 0.0, 0.0, 0.0)),
    ] {
        let own = own_step(&[from, to], &tones);
        let mut eq = at(FS);
        let mut output = tones.clone();
        let blocks = output.len() / 64;
        for (index, block) in output.chunks_mut(64).enumerate() {
            let share = (index as f32 / (blocks as f32 * 0.5)).min(1.0);
            let mix = |a: f32, b: f32| lerp(a, b, share);
            eq.process_mono(
                &on(
                    mix(from.low, to.low),
                    mix(from.mid, to.mid),
                    mix(from.freq, to.freq),
                    mix(from.high, to.high),
                ),
                block,
            );
        }
        println!(
            "  {name:<22} step {:.4}, signal's own {own:.4} ({:.2}x)",
            largest_step(&output[2_000..]),
            largest_step(&output[2_000..]) / own
        );
    }

    println!();
    println!("Cost: the pedal by itself on a guitar playing power chords, median and");
    println!("99th-percentile block as a share of the time the block lasts. In front of the");
    println!("amp it runs on one channel at 4x the host's rate (2x from 88.2 kHz), behind the");
    println!("cabinet on two at the host's rate. Blocks of 64 samples of the host.");
    println!();
    println!(
        "{:>10}{:>12}{:>18}{:>18}",
        "rate Hz", "side", "all flat (on)", "every band moved"
    );
    for rate in [48_000.0f32, 96_000.0, 192_000.0] {
        let factor = if rate < 88_200.0 { 4 } else { 2 };
        for (side, front) in [("in front", true), ("behind", false)] {
            let run_rate = if front { rate * factor as f32 } else { rate };
            let chords = power_chords(run_rate, 2.0);
            let block_len = if front { 64 * factor } else { 64 };
            let mut cells = Vec::new();
            for settings in [on(0.5, 0.5, 0.5, 0.5), on(0.9, 0.2, 0.7, 0.1)] {
                let mut eq = at(run_rate);
                let (mut left, mut right) = (chords.clone(), chords.clone());
                for (l, r) in left.chunks_mut(block_len).zip(right.chunks_mut(block_len)) {
                    if front {
                        eq.process_mono(&settings, l);
                    } else {
                        eq.process_stereo(&settings, l, r);
                    }
                }
                let mut times: Vec<f64> = chords
                    .chunks(block_len)
                    .map(|block| {
                        let (mut l, mut r) = (block.to_vec(), block.to_vec());
                        let start = std::time::Instant::now();
                        if front {
                            eq.process_mono(&settings, &mut l);
                        } else {
                            eq.process_stereo(&settings, &mut l, &mut r);
                        }
                        start.elapsed().as_secs_f64()
                    })
                    .collect();
                times.sort_by(|a, b| a.partial_cmp(b).unwrap());
                let lasts = 64.0 / rate as f64;
                cells.push(format!(
                    "{:.2} / {:.2}",
                    100.0 * times[times.len() / 2] / lasts,
                    100.0 * times[times.len() * 99 / 100] / lasts
                ));
            }
            println!("{rate:>10.0}{side:>12}{:>18}{:>18}", cells[0], cells[1]);
        }
    }
}

/// Renders for listening: a clean riff through Clear and a high-gain riff through Thunder,
/// with the EQ off, Low cut, Mid pushed and High lifted, behind the cabinet and, for the
/// high-gain riff, Low cut in front of the amp too, as 48 kHz stereo WAV files in
/// target/renders (amp_eq_*.wav)
///   cargo test -p amp --release render_eq -- --ignored --nocapture
#[test]
#[ignore]
fn render_eq() {
    use crate::chain::{AmpChain, AmpSettings};
    use crate::order::{ChainOrder, Pedal, Zone};
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/renders");
    std::fs::create_dir_all(&dir).unwrap();
    let clean = at_rms_db(&clean_di(FS), REFERENCE_DI_DB);
    let riff = at_rms_db(&guitar_di(FS), REFERENCE_DI_DB);
    let variants = [
        ("off", EqSettings::default()),
        ("low_cut", on(0.1, 0.5, 0.5, 0.5)),
        ("mid_pushed", on(0.5, 0.75, 0.62, 0.5)),
        ("high_lifted", on(0.5, 0.5, 0.5, 0.9)),
    ];
    let in_front = ChainOrder::default().moved(Pedal::Eq, Zone::Front, 0);
    let mut jobs = Vec::new();
    for (name, eq) in variants {
        jobs.push((
            format!("clean_{name}"),
            &clean,
            crate::Amp::Clear,
            0.35,
            eq,
            ChainOrder::default(),
        ));
        jobs.push((
            format!("highgain_{name}"),
            &riff,
            crate::Amp::Thunder,
            0.7,
            eq,
            ChainOrder::default(),
        ));
    }
    jobs.push((
        "highgain_low_cut_in_front".to_string(),
        &riff,
        crate::Amp::Thunder,
        0.7,
        variants[1].1,
        in_front,
    ));
    for (name, input, amp, gain, eq, order) in jobs {
        let settings = AmpSettings {
            amp,
            gain,
            eq,
            layout: order.into(),
            gate_on: false,
            ..AmpSettings::default()
        };
        let mut chain = AmpChain::new();
        chain.set_sample_rate(FS);
        let (mut left, mut right) = (input.clone(), input.clone());
        for (l, r) in left.chunks_mut(64).zip(right.chunks_mut(64)) {
            chain.process(&settings, l, Some(r));
        }
        println!("{name}: peak {:.2}, rms {:.1} dB", peak(&left), to_db(rms(&left)));
        write_wav(&dir.join(format!("amp_eq_{name}.wav")), &[&left, &right], FS as u32);
    }
}
