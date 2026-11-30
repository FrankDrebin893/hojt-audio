# Recorded cabinets: can the amp ship real impulse responses?

The evaluation of issue 521, milestone B. Screened 2026-11-30 from the sources' own pages. Nothing was downloaded and
nothing recorded is in the repository or in a build.

## Verdict so far: ship none yet

Seven recordings pass the licence screen. None has been heard: each needs a signed-in download. The verdict (none, new
cabinets beside the built-in ones, or a hybrid) is recorded here once they have been auditioned.

## The licence rule

The plugins are GPLv3 or later. A response may ship under CC0 or public domain, or under a licence that asks only for
a credit. Out: personal or non-commercial use only, no redistribution, share-alike, or no licence stated.

This screen shortlists **CC0 only**. Two real-cabinet recordings under CC BY 4.0 were found too, but there are CC0
candidates, so no credit line is needed to go on. To widen it, say so on the issue.

## Shortlist

Each is described on its page as a response of a real guitar speaker cabinet. What the pages say about who captured
it: for A1 to A6, that the responses are taken from the uploader's own cabinet (they do not say in so many words
that the uploader recorded them); for B1, that it was captured with a named microphone (not by whom). That the
uploader captured each, and so may release it, is therefore **inferred**, and should be weighed before shipping one.
Each sound's own page was read and shows the licence as "Creative Commons 0", with the site's explanation that it may
be used "even for commercial purposes, all without the need of asking permission to the author." The links are the
site's short form. Cabinets, speakers and microphones are not named here (ADR 0004).

| Id | Page | Cabinet | Format | Length | Size on the page |
|----|------|---------|--------|--------|------------------|
| A1 | https://freesound.org/s/618897/ | A, its two kinds of speaker mixed | 48 kHz, 24 bit, mono | 1.275 s | 179.4 KB |
| A2 | https://freesound.org/s/618896/ | A, speaker kind 1 | 48 kHz, 24 bit, mono | 1.275 s | 179.4 KB |
| A3 | https://freesound.org/s/616705/ | A, speaker kind 2 | 48 kHz, 24 bit, mono | 1.196 s | 168.3 KB |
| A4 | https://freesound.org/s/616704/ | A, speaker kind 2 | 48 kHz, 24 bit, mono | 1.196 s | 168.3 KB |
| A5 | https://freesound.org/s/616703/ | A, speaker kind 2, another microphone | 48 kHz, 24 bit, mono | 1.196 s | 168.3 KB |
| A6 | https://freesound.org/s/616702/ | A, speaker kind 2 | 48 kHz, 24 bit, mono | 1.196 s | 168.3 KB |
| B1 | https://freesound.org/s/507167/ | B | 96 kHz, 24 bit, mono | 0.500 s | 141.3 KB |

So there are seven files but only two cabinets. A is a cabinet of four speakers (the count is read off its model's name, which
the uploader gives) of two kinds; what B holds, its page does not say.

## Screened out, or not readable

| Source | Result |
|--------|--------|
| A free pack whose terms were read at https://overdriven.fr/overdriven/index.php/about/ | Out: audio software or hardware vendors "are not allowed to distribute these files with their products" without a written agreement |
| Eleven sounds on the same site as the shortlist, CC0 (one of them: https://freesound.org/s/129399/) | Out: each page says it is the output of a modelling unit, not a microphone on a speaker; 5 ms long |
| One real-cabinet sound under CC BY 4.0, https://freesound.org/s/648392/, and another, https://freesound.org/s/116748/ | Held back: acceptable only with a credit, see the rule above |
| Two public code repositories of collected responses | Out: no licence for the files, many gathered from others |
| One single free response (https://cosmiccrucible.com/ccbl-free-ir/) | Out: no licence stated |
| A tool maker's bundled starter packs (https://darwinscat.com/sound-utils/cabinet-ir-utility) | Not used. The page calls one of its two packs CC0 (the other free for commercial use without credit), but it is not the author's page, and the author's own pages did not resolve. The real-cabinet CC0 uploads found from that author are A1 to A6 |
| A community library described in a forum post as public domain | Not readable (a TLS error and a 403); a forum sentence is not a licence |
| One artifact archive (musical-artifacts.com) | Not readable (403) |

To check the screen again:

- The CC0 search of the shortlist's site, https://freesound.org/search/?q=guitar+cabinet+impulse+response&f=license%3A%22Creative+Commons+0%22,
  reports 18 results but showed only 3 in the page that could be read. The two packs those results belong to (the one
  A1 to A6 are in, and the modelled one with its eleven sounds) were read in full. B1's uploader has 77 CC0 sounds, of
  which only B1 was opened, so there may be more.
- The community library's forum post: https://www.kvraudio.com/forum/viewtopic.php?t=529289. The archive:
  https://musical-artifacts.com/artifacts?formats=wav&tags=guitar,impulse+response.
- No download step in CI was tried for the two sources that could not be read: neither is on the shortlist, and a
  forum sentence or an unread archive adds no candidate until its licence can be read.
- The two code repositories are not linked: their addresses hold a person's account name.

## What is out of reach, and what to bring

The seven files download only for a signed-in user of the site, which an agent does not do. Somebody signs in,
downloads A1 to A6 and B1 from the pages above, and puts the WAV files in `bench/ref/irs/` of the checkout (the
folder is gitignored). Check each page still shows "Creative Commons 0" when downloading.

## Audition (once the files are there)

No new code is needed: the bench plays any WAV through the player's-cabinet path (`--ir`, the same loading and
levelling the plugin uses: mono, resampled, trimmed, cut to 40 ms). For each file, through Clear and through Thunder,
beside the tuned built-in cabinets it would sit next to through the same amp: `4x12-mid`, `4x12-tight` and
`4x12-heavy` for A1 to A6, and those three and `2x12-open` for B1, whose size is not known. The band response in the fit
report is measured against the same ones.

The two dry guitar recordings the commands read, `bench/di/di_clean.wav` and `di_metal.wav`, are gitignored: they are on
the machine the amps were tuned on. On another, any dry mono 48 kHz recording of clean and of high-gain playing does.

```bash
cargo build -p amp --bin amp_bench --profile optimised
target/optimised/amp_bench --amp clear   --ir bench/ref/irs/<file>.wav   --di bench/di/di_clean.wav --gain 0.3 --out bench/runs/recorded/clear_<id>.wav
target/optimised/amp_bench --amp clear   --speaker <built-in id>         --di bench/di/di_clean.wav --gain 0.3 --out bench/runs/recorded/clear_<built-in id>.wav
target/optimised/amp_bench --amp thunder --ir bench/ref/irs/<file>.wav   --di bench/di/di_metal.wav --gain 0.7 --out bench/runs/recorded/thunder_<id>.wav
target/optimised/amp_bench --amp thunder --speaker <built-in id>         --di bench/di/di_metal.wav --gain 0.7 --out bench/runs/recorded/thunder_<built-in id>.wav
```

Then match the renders for listening. This sets each to the same RMS level (-18 dB, turned down further if a peak
would pass -0.5 dB, in which case that file stays quieter than the rest), which is not the same as equal LUFS:

```bash
python -c "import sys, glob, os; sys.path.insert(0, 'tools/amp_opt'); from audio import read_mono_wav, write_mono_wav, match_loudness; [write_mono_wav('bench/runs/recorded/matched/' + os.path.basename(f), match_loudness(x), r) for f in glob.glob('bench/runs/recorded/*.wav') for x, r in [read_mono_wav(f)]]"
```

Tried on 2026-11-30 with a file in place of a recording: the first command, given
`target/renders/cabinets/1x10-small.wav` (which `cargo test -p amp --release export_cabinets -- --ignored` writes),
and the matching line.

## Fit: what is known before the audition

- **Length.** Every file is 0.5 to 1.3 s. The plugin keeps at most 40 ms (`USER_IR_MS`); the designed cabinets are at
  most 20 ms. How much of each response lies past 20 ms is not known until it is measured.
- **Level-band response** against the cabinet it would sit beside: not measured.
- **Size in a build.** 40 ms at 48 kHz is 1,920 samples: 7.5 KB as 32-bit floats, 3.75 KB as 16-bit. All seven
  would add about 53 KB or 26 KB.
- **Engine.** Nothing to build to play one: the cabinet already convolves 40 ms.

## Does a recording fit the product?

The spec asks this (its question 1), since the built-in cabinets are called designs of our own. **Recommendation, as
the spec's:** yes, if one is clearly worth it in the audition, as a group of cabinets of its own, said to be recorded.
The alternative is designed cabinets only, which ends milestone B at this screen. Somebody may overrule either way.

## If the verdict is "yes"

As the spec recommends: new built-in cabinets with new ids at the end of `SPEAKERS`, under names of our own, never in
place of an existing one; the files as data in `assets/`, decoded into the same `CabIr` as the designed ones; the
amps' own cabinets stay synthetic. It needs a spec and an approval of its own, and an ADR, and these change with it:
every line that calls the amp or its cabinets our own design. Find them with
`git grep -n -i "own design\|designs of"`; on 2026-11-30 the ones that would stop being true are on the public page
(`site/dsp/index.html`, which changes with the release), in `plugins/README.md`, `plugins/amp/CLAUDE.md`,
`plugins/amp/notes/cabinets.md`, `plugins/amp/tests/rules.rs` (its doc comment and failure message) and ADR 0004's
title. `README.md` speaks of the amps, which stay our own.

### NOTICE.md draft

For CC0 files nothing is required. This line would still say what is recorded:

> Some of the Guitar Amp's cabinets are recorded impulse responses released into the public domain under CC0 1.0.

A CC BY 4.0 file would also need its author's name, the title, the source, the licence's link and a note that it was
shortened and levelled, in `NOTICE.md` and in the plugin's about text, as the spec recommends.
