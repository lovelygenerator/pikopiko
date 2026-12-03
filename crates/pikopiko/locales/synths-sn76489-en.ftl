# Descriptions of the synth sn76489, by key (`synth-<synth>`, `-tone-<n>`, `-param-<name>`, `-option-<name>`;
# see pikopiko::synth::text_key). Built into a static table by build.rs (pikopiko-textgen).
# Keep the keys the same in every language.

synth-sn76489 = Texas Instruments SN76489 (PSG of the Master System, Mega Drive, Game Gear and BBC Micro). Three square-wave channels (tracks A-C) and one noise channel (track D), 10-bit pitch divider, 4-bit attenuation in 2 dB steps. The noise track ignores pitch; only its volume matters
synth-sn76489-tone-0 = Square wave (track D is always noise)
synth-sn76489-param-noise_mode = Noise type of track D. 0 = periodic noise (a low, pulse-like tone), 1 = white noise (default). Writing it resets the noise shift register
synth-sn76489-param-noise_rate = Noise speed of track D. 0-2 = clock / 512, 1024, 2048 (high to low), 3 = follows the pitch of track C. Writing it resets the noise shift register
synth-sn76489-param-pan = Pan position of this track. 0 = left, 8 = center, 16 = right. A stand-in for the Game Gear stereo register (not on the real chip). Changing it can cause a click
synth-sn76489-param-alias = 1 = turn off band-limiting and use the previous sound that samples the waveform at each sample point (high notes get aliasing grit). 0 (default) band-limits the waveform steps for a cleaner sound closer to the real hardware output
synth-sn76489-option-clock = Clock frequency (Hz). NTSC Master System / Mega Drive = 3579545, PAL = 3546893, BBC Micro = 4000000
