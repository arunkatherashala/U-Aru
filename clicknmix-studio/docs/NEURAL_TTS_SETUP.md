# Neural TTS setup (Gap #4)

Killer voice today: robotic formant fallback. Neural voice
needs a real local model — none is bundled or auto-downloaded.

## Piper (recommended local neural TTS)
1. Install Piper for your OS (github.com/rhasspy/piper releases)
   and put `piper` on PATH.
2. Download a voice model (.onnx + .onnx.json), e.g. an
   English voice; Telugu/Hindi voices depend on availability.
3. Set the model:
   `export KILLER_PIPER_MODEL=/path/to/voice.onnx`
   (Windows: `set KILLER_PIPER_MODEL=C:\path\voice.onnx`)
4. Killer then uses piper behind `hero.speak(...)` unchanged.
   If piper/model is missing or fails, formant fallback is
   used and the manifest reports the fallback reason.

## Any other backend
`export KILLER_NEURAL_TTS_CMD="your-tts-program"` — contract:
text on stdin, PCM16 mono WAV on stdout, sample rate in
`KILLER_TTS_SAMPLE_RATE`. Silent/truncated/wrong-rate audio
is rejected, never shipped as "neural".

Check readiness with `killer_voice::tts_doctor()`.
