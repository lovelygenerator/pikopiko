# Descriptions of the synth 2a03, by key (`synth-<synth>`, `-tone-<n>`, `-param-<name>`, `-option-<name>`;
# see pikopiko::synth::text_key). Built into a static table by build.rs (pikopiko-textgen).
# Keep the keys the same in every language.

synth-2a03 = Ricoh 2A03 (the APU of the Famicom / NES, without DPCM). Two pulse channels (tracks A and B), one triangle (track C) and one noise channel (track D). Track C only distinguishes volume 0 from 1 or more; track D ignores pitch (use %noise_period). For samples, use the drums of another synth
synth-2a03-tone-0 = Pulse, 12.5% duty (triangle and noise tracks ignore the tone)
synth-2a03-tone-1 = Pulse, 25% duty
synth-2a03-tone-2 = Pulse, 50% duty (default)
synth-2a03-tone-3 = Pulse, 75% duty (sounds like 25%, with the opposite phase)
synth-2a03-param-noise_mode = Noise type of track D. 0 = long period (white-like, default), 1 = short period (metallic, a 93-step loop)
synth-2a03-param-noise_period = Noise speed of track D, an index into the hardware period table. 0 = highest, 15 = lowest (default 6)
synth-2a03-param-sweep_shift = Sweep amount of the pulse tracks. 0 = off, 1-7 = the pitch moves by value / 2^shift each step
synth-2a03-param-sweep_period = Sweep interval, 0-7. The sweep runs at 120 Hz divided by (value + 1)
synth-2a03-param-sweep_neg = Sweep direction. 0 = pitch goes down (the period grows), 1 = pitch goes up, as on the hardware (the opposite of `dmg`)
synth-2a03-param-pan = Pan position of this track. 0 = left, 8 = center, 16 = right. Not on the real chip (the NES output is mono). Changing it can cause a click
synth-2a03-param-alias = 1 = turn off band-limiting and use the previous sound that samples the waveform at each sample point (high notes get aliasing grit). 0 (default) band-limits the waveform steps for a cleaner sound closer to the real hardware output
synth-2a03-option-clock = Clock frequency (Hz). NTSC = 1789773, PAL = 1662607
