#!/usr/bin/env node
// Checks the theory of the Chord Progressions tool (site/resources/chord-progressions/theory.js)
// against the Guitar Chord Atlas data (site/resources/guitar-chords/data.js): every key and mode
// gives seven diatonic chords made of notes of the scale, the next-chord table names chords of
// its mode and has every function, the mood presets stay inside their mode and the row limit,
// the share fragment round-trips and a broken one falls back, and every chord the page can name
// has a guitar shape in the chosen key. Exits non-zero and says which one fails.
//   node scripts/check-progressions.js
'use strict';
const fs = require('fs');
const path = require('path');

const site = path.join(__dirname, '..', 'site', 'resources');
const T = require(path.join(site, 'chord-progressions', 'theory.js'));
const A = new Function(
  fs.readFileSync(path.join(site, 'guitar-chords', 'data.js'), 'utf8') + '\nreturn { TYPES, shapesFor };'
)();

const errors = [];
let checks = 0;
function check(ok, msg) { checks++; if (!ok && errors.length < 60) errors.push(msg); }

const LETTER_PC = { C: 0, D: 2, E: 4, F: 5, G: 7, A: 9, B: 11 };
function notePc(name) {
  let pc = LETTER_PC[name.charAt(0)];
  for (const ch of name.slice(1)) pc += ch === '♯' ? 1 : ch === '♭' ? -1 : NaN;
  return ((pc % 12) + 12) % 12;
}
const typeOf = (id) => A.TYPES.find((t) => t.id === id);

check(T.KEYS.length === 12 && T.KEYS.every((k, i) => k.pc === i), 'keys: not the twelve pitch classes in order');
check(new Set(T.KEYS.map((k) => k.token)).size === 12, 'keys: share tokens are not unique');
check(['maj', 'min', 'dor', 'mix'].every((id) => T.modeById(id)), 'modes: Major, Minor, Dorian or Mixolydian missing');

T.MODES.forEach((mode) => {
  check(mode.steps.length === 7 && mode.types.length === 7 && mode.numerals.length === 7,
    mode.id + ': not seven degrees');
  check(new Set(mode.numerals.map((n) => n.replace('°', 'o'))).size === 7, mode.id + ': numerals are not unique');
  for (let key = 0; key < 12; key++) {
    const where = mode.id + ' in key ' + key;
    const scale = new Set(mode.steps.map((s) => (key + s) % 12));
    const chords = T.diatonic(key, mode.id);
    check(chords.length === 7, where + ': not seven diatonic chords');
    const letters = new Set(chords.map((c) => c.root.charAt(0)));
    check(letters.size === 7, where + ': the scale repeats a letter (' + chords.map((c) => c.root).join(' ') + ')');
    chords.forEach((c, i) => {
      const w = where + ' degree ' + (i + 1) + ' (' + c.name + ')';
      check(/^[A-G][♯♭]?(m|dim)?$/.test(c.name), w + ': name has a double accidental or is not a chord name');
      check(c.notes.length === 3 && c.notes.every((n) => !Number.isNaN(notePc(n)) && scale.has(notePc(n))),
        w + ': a note is not in the scale');
      const t = typeOf(c.typeId);
      check(!!t, w + ': chord type ' + c.typeId + ' is not in the atlas');
      if (t) {
        const want = t.iv.map((x) => (c.rootPc + x) % 12).filter((x, j) => j < 3).sort((a, b) => a - b).join();
        const got = c.notes.map(notePc).sort((a, b) => a - b).join();
        check(want === got, w + ': notes ' + c.notes.join(' ') + ' are not the triad ' + t.id);
        check(notePc(c.root) === c.rootPc, w + ': root name and pitch class differ');
        // every chord the page can name has an atlas shape in this key
        check(A.shapesFor(c.typeId, c.rootPc, false).length > 0, w + ': the atlas has no shape for it');
        check(A.shapesFor(c.typeId, c.rootPc, true).length > 0, w + ': the atlas has no shape (all voicings)');
      }
      // next chords: names a chord of the mode, each function present
      const next = T.nextChords(mode.id, c.degree);
      check(T.FUNCTIONS.every((fn) => next.some((n) => n.fn === fn)), w + ': a function has no suggestion');
      next.forEach((n) => {
        check(n.degree >= 1 && n.degree <= 7 && n.numeral === mode.numerals[n.degree - 1],
          w + ': suggestion ' + n.degree + ' is not a chord of the mode');
        check(n.fn === T.FUNCTION_OF[n.degree], w + ': suggestion ' + n.numeral + ' carries the wrong function');
      });
      check(new Set(next.map((n) => n.degree)).size === next.length, w + ': a suggestion is listed twice');
    });
  }
  // moods
  T.MOODS.forEach((mood) => {
    const w = mode.id + ' mood ' + mood.id;
    const row = T.moodRow(mode.id, mood.id);
    check(row.length > 0 && row.every((d) => Number.isInteger(d) && d >= 1 && d <= 7), w + ': does not parse into the mode');
    check(T.fitsRow(row.length, 1), w + ': longer than the row limit');
    for (let d = 1; d <= 7; d++) {
      const plain = T.nextChords(mode.id, d), mooded = T.nextChords(mode.id, d, mood.id);
      const key = (l) => l.map((n) => n.degree).sort().join();
      check(key(plain) === key(mooded), w + ': changes which chords are suggested after degree ' + d);
      const firstUnused = mooded.findIndex((n) => row.indexOf(n.degree) === -1);
      check(firstUnused === -1 || mooded.slice(firstUnused).every((n) => row.indexOf(n.degree) === -1),
        w + ': chords of the preset are not first after degree ' + d);
    }
    // the preset survives the share fragment
    const s = { keyPc: 9, modeId: mode.id, tempo: 90, perChord: 1, row };
    check(JSON.stringify(T.decodeShare(T.encodeShare(s))) === JSON.stringify(s), w + ': does not round-trip through a link');
  });
});

// the share fragment
(function () {
  const s = { keyPc: 6, modeId: 'min', tempo: 133, perChord: 2, row: [1, 6, 3, 7] };
  const frag = T.encodeShare(s);
  check(frag === 'k=Fs&m=min&t=133&b=2&p=i,VI,III,VII', 'share: unexpected fragment ' + frag);
  check(JSON.stringify(T.decodeShare('#' + frag)) === JSON.stringify(s), 'share: encode then decode is not equal');
  const dim = { keyPc: 0, modeId: 'maj', tempo: 40, perChord: 1, row: [1, 7, 5] };
  check(JSON.stringify(T.decodeShare(T.encodeShare(dim))) === JSON.stringify(dim), 'share: a diminished chord does not round-trip');
  for (let key = 0; key < 12; key++) for (const m of T.MODES) {
    const x = { keyPc: key, modeId: m.id, tempo: 100, perChord: 1, row: [1, 2, 3, 4, 5, 6, 7] };
    check(JSON.stringify(T.decodeShare(T.encodeShare(x))) === JSON.stringify(x), 'share: key ' + key + ' ' + m.id + ' does not round-trip');
  }
  const empty = T.defaults();
  ['', '#', 'junk', '#k=&m=&t=&p=', 'k=Z&m=lyd&t=abc&b=x&p=!!', '%E0%A4%A', null, undefined, 42].forEach((bad) => {
    let got;
    try { got = T.decodeShare(bad); } catch (e) { got = 'threw ' + e.message; }
    check(JSON.stringify(got) === JSON.stringify(empty), 'share: a broken fragment (' + String(bad) + ') does not fall back: ' + JSON.stringify(got));
  });
  check(T.decodeShare('k=A&m=min&p=i,VI,XX').row.length === 0, 'share: a row with an unknown chord is not emptied');
  check(T.decodeShare('k=A&m=maj&p=i').row.length === 0, 'share: a chord of another mode is accepted');
  check(T.decodeShare('k=A&m=maj&t=9999').tempo === T.MAX_TEMPO && T.decodeShare('k=A&t=1').tempo === T.MIN_TEMPO, 'share: tempo is not clamped');
  check(T.decodeShare('k=A&m=maj&b=9').perChord === T.MAX_PER_CHORD, 'share: bars per chord are not clamped');
  check(T.decodeShare('k=A&m=maj&b=4&p=' + new Array(5).join('I,') + 'I').row.length === 0, 'share: a row over the bar limit is accepted');
  check(T.decodeShare('k=A&m=maj&b=1&p=' + new Array(16).join('I,') + 'I').row.length === 16, 'share: a row of exactly the limit is refused');
})();

if (errors.length) { console.error(errors.join('\n')); console.error(errors.length + ' problem(s)'); process.exit(1); }
console.log('chord progressions: ' + checks + ' checks (4 modes x 12 keys x 7 chords, 5 moods, the share link), all fine');
