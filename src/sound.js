// Phase 6: professional sound, all generated with WebAudio (no audio files).
// Cheerful kid-safe effects tied to moves, plus a happy music loop.
// The AudioContext is created lazily on first resume() (user gesture).

export const SOUND_NAMES = ["boing", "pop", "sparkle", "whoosh", "cheer", "blast", "hit"];

// Happy C-major progression: C - G - Am - F, arpeggiated for the music loop.
export const MUSIC_CHORDS = [
  [261.63, 329.63, 392.0, 523.25], // C
  [196.0, 246.94, 293.66, 392.0], // G
  [220.0, 261.63, 329.63, 440.0], // Am
  [174.61, 220.0, 261.63, 349.23], // F
];
export const MUSIC_TEMPO = 132; // beats per minute, bouncy kids pop

/** Note frequency for a step of the music loop (pure, testable). */
export function musicNote(step) {
  const bar = Math.floor(step / 8) % MUSIC_CHORDS.length;
  const chord = MUSIC_CHORDS[bar];
  const pattern = [0, 1, 2, 3, 2, 1, 2, 3];
  return chord[pattern[step % 8]];
}

export function createSoundEngine() {
  let audio = null, master = null, out = null, musicTimer = null, step = 0;
  let volume = 0.8, muted = false;

  const ensure = () => {
    if (audio) return true;
    const Ctx = globalThis.AudioContext || globalThis.webkitAudioContext;
    if (!Ctx) return false;
    audio = new Ctx();
    master = audio.createGain();
    master.gain.value = muted ? 0 : volume;
    master.connect(audio.destination);
    out = audio.createMediaStreamDestination(); // for video recording
    master.connect(out);
    return true;
  };

  const tone = ({ from, to, len, type = "sine", gain = 0.5, delay = 0 }) => {
    const now = audio.currentTime + delay;
    const osc = audio.createOscillator(), g = audio.createGain();
    osc.type = type;
    osc.frequency.setValueAtTime(from, now);
    if (to) osc.frequency.exponentialRampToValueAtTime(Math.max(20, to), now + len);
    g.gain.setValueAtTime(gain, now);
    g.gain.exponentialRampToValueAtTime(0.001, now + len);
    osc.connect(g); g.connect(master);
    osc.start(now); osc.stop(now + len + 0.02);
  };

  const noise = ({ len, gain = 0.3, delay = 0, sweep = [400, 2400] }) => {
    const now = audio.currentTime + delay;
    const buffer = audio.createBuffer(1, audio.sampleRate * len, audio.sampleRate);
    const data = buffer.getChannelData(0);
    for (let i = 0; i < data.length; i++) data[i] = Math.random() * 2 - 1;
    const src = audio.createBufferSource(); src.buffer = buffer;
    const filter = audio.createBiquadFilter(); filter.type = "bandpass"; filter.Q.value = 1.2;
    filter.frequency.setValueAtTime(sweep[0], now);
    filter.frequency.exponentialRampToValueAtTime(sweep[1], now + len);
    const g = audio.createGain();
    g.gain.setValueAtTime(0.001, now);
    g.gain.exponentialRampToValueAtTime(gain, now + len * 0.35);
    g.gain.exponentialRampToValueAtTime(0.001, now + len);
    src.connect(filter); filter.connect(g); g.connect(master);
    src.start(now); src.stop(now + len + 0.02);
  };

  const play = (name) => {
    if (!ensure()) return;
    audio.resume?.();
    switch (name) {
      case "boing": tone({ from: 160, to: 520, len: 0.28, type: "sine", gain: 0.55 }); break;
      case "pop": tone({ from: 620, to: 180, len: 0.12, type: "triangle", gain: 0.6 }); break;
      case "sparkle":
        [1318.5, 1568, 2093, 2637].forEach((f, i) =>
          tone({ from: f, len: 0.32, type: "sine", gain: 0.28, delay: i * 0.07 }));
        break;
      case "whoosh": noise({ len: 0.32, gain: 0.4, sweep: [350, 2600] }); break;
      case "cheer":
        [523.25, 659.25, 783.99, 1046.5].forEach((f, i) =>
          tone({ from: f, len: 0.42, type: "triangle", gain: 0.4, delay: i * 0.09 }));
        noise({ len: 0.5, gain: 0.12, sweep: [900, 1800] });
        break;
      case "blast":
        tone({ from: 140, to: 38, len: 0.65, type: "sine", gain: 0.85 });
        noise({ len: 0.55, gain: 0.35, sweep: [2400, 300] });
        [1046.5, 1318.5, 1568].forEach((f, i) =>
          tone({ from: f, len: 0.4, gain: 0.22, delay: 0.08 + i * 0.07 }));
        break;
      case "hit": tone({ from: 180, to: 40, len: 0.2, gain: 0.7 }); break;
      default: break;
    }
  };

  const musicStep = () => {
    if (!audio) return;
    const beat = 60 / MUSIC_TEMPO / 2; // eighth notes
    tone({ from: musicNote(step), len: beat * 1.7, type: "triangle", gain: 0.22 });
    if (step % 8 === 0) tone({ from: MUSIC_CHORDS[Math.floor(step / 8) % 4][0] / 2, len: beat * 7, type: "sine", gain: 0.3 });
    if (step % 4 === 2) noise({ len: 0.06, gain: 0.08, sweep: [5000, 7000] }); // soft clap-ish tick
    step++;
  };

  return {
    get stream() { return ensure() ? out.stream : null; },
    resume() { if (ensure()) audio.resume?.(); },
    play,
    hit: (big) => play(big ? "blast" : "hit"),
    setVolume(v) {
      volume = Math.min(1, Math.max(0, v));
      if (master && !muted) master.gain.value = volume;
    },
    setMuted(m) {
      muted = !!m;
      if (master) master.gain.value = muted ? 0 : volume;
    },
    get muted() { return muted; },
    get musicOn() { return musicTimer !== null; },
    startMusic() {
      if (!ensure() || musicTimer) return;
      audio.resume?.();
      step = 0;
      musicStep();
      musicTimer = setInterval(musicStep, (60 / MUSIC_TEMPO / 2) * 1000);
    },
    stopMusic() {
      if (musicTimer) clearInterval(musicTimer);
      musicTimer = null;
    },
  };
}

/** Back-compat name used by earlier app versions. */
export const createSound = createSoundEngine;
