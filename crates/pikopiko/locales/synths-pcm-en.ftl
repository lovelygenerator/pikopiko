# Descriptions of the pcm synth (keys are `synth-<synth>`, `-tone-<n>`, `-param-<name>`, `-option-<name>`;
# see `pikopiko::synth::text_key`). build.rs (pikopiko-textgen) turns them into static tables.
# Use the same keys in every language.

synth-pcm = 8-bit PCM synth that plays recordings. 4 channels (tracks A to D). WAV files loaded with `#sample` are converted to 8 bits, and `@0`–`@7` choose the slot to play. The key changes the playback speed (the root key plays at the original speed). To add drums, combine it with fm4 or another synth using ranged `#synth` lines
synth-pcm-tone-0 = The recording of `#sample 0`
synth-pcm-tone-1 = The recording of `#sample 1`
synth-pcm-tone-2 = The recording of `#sample 2`
synth-pcm-tone-3 = The recording of `#sample 3`
synth-pcm-tone-4 = The recording of `#sample 4`
synth-pcm-tone-5 = The recording of `#sample 5`
synth-pcm-tone-6 = The recording of `#sample 6`
synth-pcm-tone-7 = The recording of `#sample 7`
synth-pcm-param-pan = Pan position of this track. 0 = left, 8 = center, 16 = right
synth-pcm-param-oneshot = 1 = play to the end (for drums), 0 = stop when the note is released
synth-pcm-param-interp = 0 = no interpolation between samples (coarse, 8-bit feel), 1 = linear interpolation
synth-pcm-param-release = Fade-out length when the note is released (ms, 0–2000; 0 is about 1 ms). Applies to looping recordings and to `%oneshot=0`
synth-pcm-option-rate = Sample rate of the recordings (Hz). The default is 16000 (8000–32000). Higher keeps higher frequencies but makes the recordings bigger
