# Descriptions of the singing synth voice (keys `synth-<synth>`, `-tone-<n>`, `-param-<name>`; pikopiko::synth::text_key).
# build.rs (pikopiko-textgen) turns this into a table. Every language has the same keys.

synth-voice = Singing synth. A made-up singer built from general phonetic values (no recordings) sings the melody with the #lyrics text (one singer per track, monophonic). Pitch follows the written notes. Tones are built-in voices; override the voice values with %
synth-voice-tone-0 = plain: an ordinary adult male voice (natural around o3)
synth-voice-tone-1 = sweet: a sweet, soft girl's voice (around o4)
synth-voice-tone-2 = genki: a lively girl's shouting voice (around o4, smooth intonation)
synth-voice-param-lyric = Syllable for the next note. Written by the compiler from #lyrics (do not write it by hand)
synth-voice-param-tract = Vocal tract length (%). 100 is an adult male, 115 to 125 a woman, higher a child
synth-voice-param-oq = Open quotient of the vocal folds (%). Lower is clearer, higher is softer
synth-voice-param-breath = Breath noise (per mille)
synth-voice-param-bright = High-frequency lift (%). 0 means no lift
synth-voice-param-jitter = Pitch jitter per cycle (per mille)
synth-voice-param-shim = Level shimmer per cycle (per mille)
synth-voice-param-vib = Vibrato depth (cents)
synth-voice-param-vrate = Vibrato rate (0.1 Hz units; 55 is 5.5 Hz)
synth-voice-param-vdelay = Time from the start of a note until vibrato begins (ms)
synth-voice-param-cons = Consonant noise level (%)
synth-voice-param-smooth = Smooth intonation (%). Higher values make the pitch overshoot and settle, and keep the level up between joined syllables
synth-voice-param-drift = Slow pitch drift (cents)
synth-voice-param-presence = Presence boost around 3 kHz (dB)
synth-voice-param-swell = Level swell within a syllable (%)
synth-voice-param-ring = Singer's ring boost (a narrow peak around 4 kHz, dB)
synth-voice-param-air = High-frequency air (0 to 30; up to 10 adds upper formants, above that it is a shelf boost from 5 kHz in dB)
synth-voice-param-high = High range correction (%). Widens the mouth resonances with the pitch and keeps the first formant a little above it, so vowels sung high stay at a similar level. 0 means no correction
