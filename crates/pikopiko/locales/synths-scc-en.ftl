# Descriptions of the synth scc, by key (`synth-<synth>`, `-tone-<n>`, `-param-<name>`, `-option-<name>`;
# see pikopiko::synth::text_key). Built into a static table by build.rs (pikopiko-textgen).
# Keep the keys the same in every language.

synth-scc = Konami SCC (the wavetable sound chip of Konami's MSX cartridges). Five channels (tracks A-E), each with a 32-sample signed 8-bit waveform, a 12-bit period and 4-bit volume. Replace a waveform with @wave (32 values from -128 to 127), or pick a built-in waveform with @0 to @7
synth-scc-tone-0 = Sine wave
synth-scc-tone-1 = Triangle wave
synth-scc-tone-2 = Sawtooth wave
synth-scc-tone-3 = Square wave (default)
synth-scc-tone-4 = Pulse wave, 25% duty
synth-scc-tone-5 = Pulse wave, 12.5% duty
synth-scc-tone-6 = Organ (the first three harmonics)
synth-scc-tone-7 = Odd harmonics (a bright, reed-like tone)
synth-scc-param-share = 0 = the five channels have independent waveforms (default). 1 = like the real chip, track E uses the waveform of track D
synth-scc-param-pan = Pan position of this track. 0 = left, 8 = center, 16 = right. Not on the real chip (the SCC output is mono). Changing it can cause a click
synth-scc-param-alias = 1 = turn off band-limiting and use the previous sound that samples the waveform at each sample point (high notes get aliasing grit). 0 (default) band-limits the waveform steps for a cleaner sound closer to the real hardware output
synth-scc-option-clock = Clock frequency (Hz). The MSX CPU clock, 3579545 (NTSC), is the default
