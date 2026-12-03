//! Pocket, the small amp turned up, and Solid, the transistor one (#564): what holds them to
//! their voices, and the report they were tuned with

use super::flat_and_velvet::{apart_db, chord_bands, head, response_db, whole, THIRDS_HZ};
use super::*;

/// The amps from before these two: the older amps' octave bands of chords, and the distance
/// between the closest two of them
fn older_amps_and_their_closest_pair() -> (Vec<(Amp, Vec<f32>)>, f32) {
    let older: Vec<(Amp, Vec<f32>)> =
        Amp::ALL[..14].iter().map(|&amp| (amp, chord_bands(amp))).collect();
    let mut closest = f32::MAX;
    for (i, (_, a)) in older.iter().enumerate() {
        for (_, b) in &older[i + 1..] {
            closest = closest.min(apart_db(a, b));
        }
    }
    (older, closest)
}

/// A held 220 Hz note of the given peak level through the amp's head at `gain`: the level of
/// its `n`th harmonic against the fundamental, in dB
fn harmonic_db(amp: Amp, gain: f32, peak_level: f32, n: usize) -> f32 {
    let held = sine(220.0, peak_level, SAMPLE_RATE, 19_200);
    let output = run(&head(amp, gain), &held, SAMPLE_RATE);
    let heard = &output[9600..];
    to_db(level_at(heard, SAMPLE_RATE, 220.0 * n as f32) / level_at(heard, SAMPLE_RATE, 220.0))
}

/// How much louder a note has to be, in dB, for the amp's third harmonic to go from 40 dB to
/// 20 dB under the note (the head at `gain`): the narrower, the more abrupt the knee
fn knee_width_db(amp: Amp, gain: f32) -> f32 {
    let (mut at_40, mut at_20) = (None, None);
    for step in 0..60 {
        let level_db = -70.0 + step as f32;
        let third = harmonic_db(amp, gain, 10f32.powf(level_db / 20.0), 3);
        if at_40.is_none() && third > -40.0 {
            at_40 = Some(level_db);
        }
        if at_20.is_none() && third > -20.0 {
            at_20 = Some(level_db);
        }
    }
    at_20.unwrap_or(0.0) - at_40.unwrap_or(0.0)
}

/// How far a long loud note falls between its start and its end, in dB, through the whole amp
fn sag_db(amp: Amp) -> f32 {
    let burst = sine(220.0, 0.3, SAMPLE_RATE, SAMPLE_RATE as usize * 2);
    // The output turned down, so the safety clip's knee does not hold the peaks level
    let settings = AmpSettings { out_level: 0.25, ..whole(amp, 1.0) };
    let output = run(&settings, &burst, SAMPLE_RATE);
    // The first 20 ms, before the sag has built up, against the last 100 ms
    to_db(peak(&output[240..1200]) / peak(&output[output.len() - 4800..]))
}

#[test]
fn test_pocket_breaks_up_early_and_sags_deeply() {
    // Clean at the bottom of the Gain dial, bent from about Gain 3 for a held note at the
    // level a guitar is recorded at
    let held = |gain: f32| {
        thd_db(
            &run(
                &whole(Amp::Pocket, gain),
                &sine(220.0, HELD_NOTE, SAMPLE_RATE, 19_200),
                SAMPLE_RATE,
            )[9600..],
            SAMPLE_RATE,
            220.0,
        )
    };
    assert!(held(0.0) < -30.0, "Gain 0: {:.1} dB", held(0.0));
    assert!(held(0.3) > -30.0, "Gain 3: {:.1} dB", held(0.3));
    // Strong sag: hard playing pushes the operating point of both stages further than any
    // older amp's does, and the power stage gives way: a long loud note ends over 0.7 dB
    // under its start (about 0.9 dB measured, Glow's 1.4: the power stage here is pushed less
    // than Glow's, so the strong sag is the stages')
    for older in &Amp::ALL[..14] {
        for (pocket, stage) in Amp::Pocket.model().stages[..2].iter().zip(&older.model().stages) {
            assert!(pocket.bias_shift > stage.bias_shift, "{older:?}");
        }
    }
    assert!(sag_db(Amp::Pocket) > 0.7, "{:.1} dB", sag_db(Amp::Pocket));
    // It leans to one side, as a small amp does: at Gain 10 it makes far more even harmonics
    // than Glow, whose ceilings are nearly even
    let (pocket, glow) =
        (harmonic_db(Amp::Pocket, 1.0, 0.15, 2), harmonic_db(Amp::Glow, 1.0, 0.15, 2));
    assert!(pocket > glow + 10.0, "2nd harmonic: Pocket {pocket:.1} dB, Glow {glow:.1} dB");
}

#[test]
fn test_pocket_has_a_mid_hump_and_no_top() {
    let settings = whole(Amp::Pocket, 0.5);
    let level = |freq_hz: f32| response_db(&settings, freq_hz);
    // The hump is at about 900 Hz: above the low mids and the upper mids
    assert!(level(900.0) > level(250.0) + 3.0, "{:.1} against {:.1}", level(900.0), level(250.0));
    assert!(level(900.0) > level(3150.0) + 3.0, "{:.1} against {:.1}", level(900.0), level(3150.0));
    // And the top is gone by 5 kHz
    assert!(
        level(5000.0) < level(900.0) - 10.0,
        "{:.1} against {:.1}",
        level(5000.0),
        level(900.0)
    );
}

#[test]
fn test_solid_is_symmetric_and_has_no_sag() {
    // Equal ceilings up and down, no bias and none that moves, no sag in the power stage
    let model = Amp::Solid.model();
    for stage in &model.stages[..model.stage_count] {
        assert_eq!(stage.headroom[0], stage.headroom[1]);
        assert_eq!((stage.bias, stage.bias_shift), (0.0, 0.0));
    }
    assert_eq!(model.power.sag, 0.0);
    assert!(sag_db(Amp::Solid) < 0.3, "{:.2} dB", sag_db(Amp::Solid));
    // So what it adds to a held note is odd harmonics: the second is far under the third
    for gain in [0.5, 0.75, 1.0] {
        let (second, third) =
            (harmonic_db(Amp::Solid, gain, 0.15, 2), harmonic_db(Amp::Solid, gain, 0.15, 3));
        assert!(second < third - 25.0, "Gain {gain}: 2nd {second:.1} dB, 3rd {third:.1} dB");
    }
}

#[test]
fn test_solid_is_bright_and_its_knee_is_abrupt() {
    // Brighter than any of the crunch amps before it, 1 kHz to 4 kHz of the whole amp
    let tilt =
        |amp: Amp| response_db(&whole(amp, 0.5), 3150.0) - response_db(&whole(amp, 0.5), 400.0);
    for other in [Amp::Glow, Amp::Crack, Amp::Song, Amp::Rumble, Amp::Pocket] {
        assert!(
            tilt(Amp::Solid) > tilt(other),
            "{other:?} {:.1}, Solid {:.1}",
            tilt(other),
            tilt(Amp::Solid)
        );
    }
    // The fizz is held to 5 kHz
    let settings = whole(Amp::Solid, 0.5);
    assert!(
        response_db(&settings, 8000.0) < response_db(&settings, 3150.0) - 12.0,
        "{:.1} dB at 8 kHz, {:.1} dB at 3.15 kHz",
        response_db(&settings, 8000.0),
        response_db(&settings, 3150.0)
    );
    // The knee: the third harmonic climbs from 40 to 20 dB under the note within fewer dB of
    // level than it does for any of the amps that bend softly
    let solid = knee_width_db(Amp::Solid, 0.5);
    for other in [Amp::Glow, Amp::Crack, Amp::Song, Amp::Pocket] {
        let width = knee_width_db(other, 0.5);
        assert!(solid < width, "{other:?} {width:.1} dB, Solid {solid:.1} dB");
    }
}

#[test]
fn test_pocket_and_solid_sit_apart_from_every_older_amp() {
    // Further from any older amp than the two closest of the older amps are from each other
    let (mut older, closest) = older_amps_and_their_closest_pair();
    for new in [Amp::Pocket, Amp::Solid] {
        let bands = chord_bands(new);
        for (amp, other) in &older {
            let apart = apart_db(&bands, other);
            assert!(
                apart > closest,
                "{new:?} and {amp:?} are {apart:.1} dB apart, the closest old pair {closest:.1} dB"
            );
        }
        // Solid is also further from Pocket than that
        older.push((new, bands));
    }
}

/// What Pocket and Solid were tuned with:
///   cargo test -p amp --release pocket_and_solid_report -- --ignored --nocapture
#[test]
#[ignore]
fn pocket_and_solid_report() {
    let riffs = at_rms_db(&guitar_di(SAMPLE_RATE), REFERENCE_DI_DB);
    let held = sine(220.0, HELD_NOTE, SAMPLE_RATE, 19_200);
    let hot_held = sine(220.0, HELD_NOTE * 4.0, SAMPLE_RATE, 19_200);
    let amps = [Amp::Glow, Amp::Crack, Amp::Edge, Amp::Pocket, Amp::Solid];

    println!("\nLoudness (LUFS) of riffs at the reference level, and peak (dBFS), per Gain");
    println!("amp      gain  riffs LUFS   peak");
    for amp in amps {
        for gain in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let output = run(&with_amp(amp, gain), &riffs, SAMPLE_RATE);
            println!(
                "{:<8} {:>4.1} {:>11.1} {:>6.1}",
                format!("{amp:?}"),
                gain * 10.0,
                loudness_lufs(&[&output], SAMPLE_RATE),
                to_db(peak(&output))
            );
        }
    }

    println!("\nTHD of a held note at the reference level and 12 dB over it, per Gain (dB)");
    println!("amp      gain   THD ref  THD +12");
    for amp in amps {
        for gain in [0.0, 0.25, 0.3, 0.5, 0.75, 1.0] {
            let settings = whole(amp, gain);
            let thd = |input: &[f32]| {
                thd_db(&run(&settings, input, SAMPLE_RATE)[9600..], SAMPLE_RATE, 220.0)
            };
            println!(
                "{:<8} {:>4.1} {:>9.1} {:>8.1}",
                format!("{amp:?}"),
                gain * 10.0,
                thd(&held),
                thd(&hot_held)
            );
        }
    }

    println!("\nSecond and third harmonic of a held note at 0.15 peak, head alone, per Gain (dB under the note)");
    println!("amp      gain  2nd    3rd");
    for amp in amps {
        for gain in [0.5, 0.75, 1.0] {
            println!(
                "{:<8} {:>4.1} {:>6.1} {:>6.1}",
                format!("{amp:?}"),
                gain * 10.0,
                harmonic_db(amp, gain, 0.15, 2),
                harmonic_db(amp, gain, 0.15, 3)
            );
        }
    }

    println!("\nKnee: dB of level for the third harmonic to climb from 40 to 20 dB under the note, head at Gain 5 and 10");
    for amp in amps {
        println!(
            "{:<8} {:>6.1} {:>6.1}",
            format!("{amp:?}"),
            knee_width_db(amp, 0.5),
            knee_width_db(amp, 1.0)
        );
    }

    println!("\nSag: how far a long loud note falls between its start and end, whole amp at Gain 10 (dB)");
    for amp in amps {
        println!("{:<8} {:>6.2}", format!("{amp:?}"), sag_db(amp));
    }

    println!("\nThe whole amp (own cabinet) at Gain 5: response to a quiet sine, dB against 1 kHz");
    print!("{:>7}", "Hz");
    for amp in amps {
        print!("{:>9}", format!("{amp:?}"));
    }
    println!();
    for freq_hz in THIRDS_HZ.iter().copied().chain([10000.0, 12500.0]) {
        print!("{freq_hz:>7}");
        for amp in amps {
            let settings = whole(amp, 0.5);
            print!("{:>9.1}", response_db(&settings, freq_hz) - response_db(&settings, 1000.0));
        }
        println!();
    }

    println!("\nChords at the reference level, Gain 5: octave bands in dB against the whole");
    println!(
        "{:<8}{:>7}{:>7}{:>7}{:>7}{:>7}{:>7}{:>7}",
        "Hz from", 62, 125, 250, 500, 1000, 2000, 4000
    );
    for amp in Amp::ALL {
        print!("{:<8}", format!("{amp:?}"));
        for level in chord_bands(amp) {
            print!("{level:>7.1}");
        }
        println!();
    }

    println!("\nHow far apart: the largest octave band difference and the mean one, dB");
    let (older, closest) = older_amps_and_their_closest_pair();
    let mean_apart = |a: &[f32], b: &[f32]| {
        a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum::<f32>() / a.len() as f32
    };
    let mut closest_mean = f32::MAX;
    for (i, (_, a)) in older.iter().enumerate() {
        for (_, b) in &older[i + 1..] {
            closest_mean = closest_mean.min(mean_apart(a, b));
        }
    }
    println!(
        "The closest two of the fourteen older amps: {closest:.1} largest, {closest_mean:.1} mean"
    );
    for new in [Amp::Pocket, Amp::Solid] {
        let bands = chord_bands(new);
        let mut by_distance: Vec<(f32, f32, Amp)> = older
            .iter()
            .map(|(amp, b)| (apart_db(&bands, b), mean_apart(&bands, b), *amp))
            .collect();
        by_distance.sort_by(|a, b| a.0.total_cmp(&b.0));
        print!("{new:?}: nearest");
        for (largest, mean, amp) in by_distance.iter().take(3) {
            print!("  {amp:?} {largest:.1} largest {mean:.1} mean;");
        }
        println!();
        print!("{new:?}: against the two the spec names");
        for (largest, mean, amp) in
            by_distance.iter().filter(|(.., amp)| matches!(amp, Amp::Glow | Amp::Crack))
        {
            print!("  {amp:?} {largest:.1} largest {mean:.1} mean;");
        }
        println!();
    }

    println!(
        "\nAliasing at Gain 10, 44.1 kHz, dB below the whole: Pocket then Solid, at {:?} Hz",
        ALIAS_TONES_HZ
    );
    for amp in [Amp::Pocket, Amp::Solid] {
        for freq_hz in ALIAS_TONES_HZ {
            println!(
                "{:<7} {:>5} Hz {:>7.1}",
                format!("{amp:?}"),
                freq_hz,
                aliasing_db_at(&with_amp(amp, 1.0), freq_hz, 44100.0)
            );
        }
    }
}
