# Descriptions of the pcm synth (keys are `synth-<synth>`, `-tone-<n>`, `-param-<name>`, `-option-<name>`, `-library-<name>`;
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
synth-pcm-option-format = How recordings are stored. pcm8 = 8-bit PCM (default), adpcm = 4-bit ADPCM (about half the size, decoded to 16-bit precision; high sounds get slightly rougher)

synth-pcm-library-pcm_kick = The built-in kick at its recorded speed
synth-pcm-library-pcm_tight_kick = A short kick that cuts off quickly. For fast patterns
synth-pcm-library-pcm_low_kick = A kick lowered to sound fatter and longer
synth-pcm-library-pcm_snare = The built-in snare at its recorded speed
synth-pcm-library-pcm_high_snare = A snare raised to sound lighter
synth-pcm-library-pcm_clap = The built-in clap
synth-pcm-library-pcm_rim = The built-in rim shot
synth-pcm-library-pcm_hat = The built-in closed hi-hat
synth-pcm-library-pcm_open_hat = The built-in open hi-hat
synth-pcm-library-pcm_pedal_hat = The open hi-hat cut short, like a hi-hat closed with the pedal
synth-pcm-library-pcm_crash = The built-in crash at its recorded speed
synth-pcm-library-pcm_splash = A small cymbal raised in pitch that fades quickly
synth-pcm-library-pcm_dark_crash = A dark, long cymbal lowered in pitch
synth-pcm-library-pcm_tom = The built-in tom. Play it at other pitches for different toms
synth-pcm-library-pcm_high_tom = A tom raised in pitch
synth-pcm-library-pcm_low_tom = A floor tom lowered in pitch
synth-pcm-library-pcm_timpani = The tom lowered a lot, a deep drum like a timpani
synth-pcm-library-pcm_gong = The crash lowered a lot, a long ring like a gong
synth-pcm-library-pcm_metal = The open hi-hat lowered, like struck metal

synth-pcm-tonefile-kick-1 = pcm tone library: kick (#include "@pcm/kick"). Loads the built-in kick into slot 0; at o1 a it plays at the recorded speed
synth-pcm-tonefile-snare-1 = pcm tone library: snare (#include "@pcm/snare"). Loads the built-in snare, clap and rim into slots 1, 4 and 7; at o1 a they play at the recorded speed
synth-pcm-tonefile-hat-1 = pcm tone library: hi-hat (#include "@pcm/hat"). Loads the built-in hi-hats into slots 2 and 3; at o1 a they play at the recorded speed
synth-pcm-tonefile-crash-1 = pcm tone library: cymbal (#include "@pcm/crash"). Loads the built-in crash into slot 6; at o1 a it plays at the recorded speed
synth-pcm-tonefile-tom-1 = pcm tone library: tom (#include "@pcm/tom"). Loads the built-in tom into slot 5; at o1 a it plays at the recorded speed. Play it at other pitches to vary it
synth-pcm-tonefile-perc-1 = pcm tone library: pitched percussion (#include "@pcm/perc"). Loads the built-in open hi-hat, tom and crash into slots 3, 5 and 6, and lowers them to stretch the ring
synth-pcm-tonefile-drums-1 = pcm tone library: includes the drums (#include "@pcm/drums")
synth-pcm-tonefile-all-1 = pcm tone library: includes everything (#include "@pcm/all")
