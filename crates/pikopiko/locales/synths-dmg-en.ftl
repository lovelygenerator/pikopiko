# Descriptions of the synth dmg, by key (`synth-<synth>`, `-tone-<n>`, `-param-<name>`, `-option-<name>`;
# see pikopiko::synth::text_key). Built into a static table by build.rs (pikopiko-textgen).
# Keep the keys the same in every language.

synth-dmg = Game Boy (DMG) APU. Two pulse channels (tracks A and B, A has a sweep), one wavetable channel (track C, 32 four-bit samples, replace with @wave) and one noise channel (track D). Track C has only four volume steps (v0 = mute, 1-5 = 25%, 6-10 = 50%, 11-15 = 100%). Track D ignores pitch
synth-dmg-tone-0 = Pulse 12.5% duty (track C: sine wave)
synth-dmg-tone-1 = Pulse 25% duty (track C: triangle wave)
synth-dmg-tone-2 = Pulse 50% duty (default; track C: sawtooth wave)
synth-dmg-tone-3 = Pulse 75% duty (track C: square wave)
synth-dmg-tone-4 = Track C only: pulse wave, 25% duty
synth-dmg-tone-5 = Track C only: pulse wave, 12.5% duty
synth-dmg-tone-6 = Track C only: organ
synth-dmg-tone-7 = Track C only: odd harmonics
synth-dmg-param-noise_shift = Clock shift of the noise (track D), 0-15. Larger is lower. 14 and 15 stop the noise (as on the hardware)
synth-dmg-param-noise_div = Clock divisor of the noise, 0-7. 0 counts as 0.5. Larger is lower
synth-dmg-param-noise_width = 0 = 15-bit shift register (white-like, default), 1 = 7-bit (metallic)
synth-dmg-param-sweep_shift = Sweep amount of track A. 0 = off, 1-7 = the pitch moves by value / 2^shift each step. The note stops if it would pass the highest value
synth-dmg-param-sweep_period = Sweep interval, 0-7. 1-7 = one step every value ticks of 128 Hz, 0 = no sweep (as on the hardware register)
synth-dmg-param-sweep_neg = Sweep direction. 0 = pitch goes up, 1 = pitch goes down, as on the hardware (the opposite of `2a03`)
synth-dmg-param-pan = Pan position of this track. 0 = left, 8 = center, 16 = right. Stands in for the per-channel stereo switch of the real hardware. Changing it can cause a click
synth-dmg-param-alias = 1 = turn off band-limiting and use the previous sound that samples the waveform at each sample point (high notes get aliasing grit). 0 (default) band-limits the waveform steps for a cleaner sound closer to the real hardware output
synth-dmg-option-clock = Clock frequency (Hz). The default is 4194304
