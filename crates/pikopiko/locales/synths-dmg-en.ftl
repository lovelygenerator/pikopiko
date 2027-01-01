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

# Tone library (`synth-dmg-library-<name>`)
synth-dmg-library-gb_lead = A 25% duty lead with vibrato that comes in after a moment
synth-dmg-library-gb_soft_lead = A 50% duty lead that swells in, with vibrato and a slight wobble
synth-dmg-library-gb_echo_lead = A 12.5% duty lead that flicks up an octave now and then while held
synth-dmg-library-gb_pluck = A 25% duty pluck that decays quickly
synth-dmg-library-gb_fifth_pluck = A 50% duty pluck that starts a fifth up
synth-dmg-library-gb_blip_pluck = A very short 12.5% duty blip
synth-dmg-library-gb_bell = A 12.5% duty bell that starts an octave up and rings out
synth-dmg-library-gb_glass_bell = A short, hard 25% duty bell that drops from two octaves up
synth-dmg-library-gb_chime = A 50% duty chime that quickly runs down a chord
synth-dmg-library-gb_bass = A triangle bass (track C)
synth-dmg-library-gb_saw_bass = A plucked sawtooth bass (track C)
synth-dmg-library-gb_soft_bass = A soft sine bass (track C)
synth-dmg-library-gb_kick = A kick from a fast pulse pitch drop
synth-dmg-library-gb_short_kick = A short kick that drops from high up
synth-dmg-library-gb_thin_kick = A thin 25% duty kick
synth-dmg-library-gb_snare = A white-noise snare (track D)
synth-dmg-library-gb_short_snare = A short snare from high noise (track D)
synth-dmg-library-gb_low_snare = A snare from low noise (track D)
synth-dmg-library-gb_hat = A closed hi-hat (track D)
synth-dmg-library-gb_open_hat = An open hi-hat (track D)
synth-dmg-library-gb_tick_hat = A metallic tick from 7-bit noise (track D)
synth-dmg-library-gb_crash = A crash that rings on after release (track D)
synth-dmg-library-gb_dark_crash = A long crash from lower noise (track D)
synth-dmg-library-gb_splash = A shorter splash (track D)
synth-dmg-library-gb_tom = A sine tom; the note sets its pitch (track C)
synth-dmg-library-gb_low_tom = A lower, longer triangle tom (track C)
synth-dmg-library-gb_drop_tom = A sawtooth tom that drops from high up (track C)
synth-dmg-library-gb_strings = A slow-swelling 25% pulse string section with vibrato
synth-dmg-library-gb_solo_strings = A 12.5% pulse solo string with deeper vibrato
synth-dmg-library-gb_tremolo_strings = A 75% pulse tremolo string that shakes the volume quickly like bowed tremolo
synth-dmg-library-gb_brass = A 50% pulse brass that scoops up into the note
synth-dmg-library-gb_fall_brass = A 25% pulse brass whose pitch falls off when released
synth-dmg-library-gb_swell_brass = A 12.5% pulse brass that hits hard, dips and then swells
synth-dmg-library-gb_guitar = A 50% pulse guitar with delayed vibrato on held notes
synth-dmg-library-gb_power_guitar = A 25% pulse power-chord guitar that cycles the root, fifth and octave quickly
synth-dmg-library-gb_mute_guitar = A 12.5% pulse palm-muted guitar that cuts off quickly
synth-dmg-library-gb_timpani = A 50% pulse timpani that starts slightly sharp and rings long
synth-dmg-library-gb_steel_drum = A 25% pulse steel drum that starts an octave up and rings brightly
synth-dmg-library-gb_cowbell = A 12.5% pulse cowbell that flips quickly to a fifth up for a metallic ring
synth-dmg-library-gb_siren = A 50% pulse siren whose pitch slowly sweeps up and down
synth-dmg-library-gb_riser = A 25% pulse riser that climbs from two octaves below
synth-dmg-library-gb_alarm = A 12.5% pulse alarm that alternates between two pitches

# Comments of the tone library files (`synth-dmg-tonefile-<file>-<n>`)
synth-dmg-tonefile-all-1 = Loads the whole DMG tone library (#include "@gb/all")
synth-dmg-tonefile-bass-1 = DMG tone library: bass (#include "@gb/bass"). Wave memory on track C (4 volume steps). Use around o2
synth-dmg-tonefile-bell-1 = DMG tone library: bell (#include "@gb/bell"). Tracks a/b. For single-note melodies around o5
synth-dmg-tonefile-crash-1 = DMG tone library: crash (#include "@gb/crash"). Noise on track D. Rings on after release (after the / in @env)
synth-dmg-tonefile-drums-1 = DMG tone library: loads all the drums (#include "@gb/drums")
synth-dmg-tonefile-hat-1 = DMG tone library: hi-hat (#include "@gb/hat"). Noise on track D. Also sets the noise kind and rate
synth-dmg-tonefile-kick-1 = DMG tone library: kick (#include "@gb/kick"). A fast pitch drop on the pulses, tracks A/B
synth-dmg-tonefile-lead-1 = DMG tone library: lead (#include "@gb/lead"). Pulses on tracks A/B (A only without the sweep). For melodies around o5. The song's v sets the volume
synth-dmg-tonefile-pluck-1 = DMG tone library: pluck (#include "@gb/pluck"). Tracks a/b. For arpeggios
synth-dmg-tonefile-snare-1 = DMG tone library: snare (#include "@gb/snare"). Noise on track D. Also sets the noise kind and rate
synth-dmg-tonefile-tom-1 = DMG tone library: tom (#include "@gb/tom"). Wave memory on track C (4 volume steps). The note sets the pitch
synth-dmg-tonefile-strings-1 = DMG tone library: strings (#include "@gb/strings"). Pulse on tracks A and B. For melodies around o4
synth-dmg-tonefile-brass-1 = DMG tone library: brass (#include "@gb/brass"). Pulse on tracks A and B. For melodies around o4
synth-dmg-tonefile-guitar-1 = DMG tone library: guitar (#include "@gb/guitar"). Pulse on tracks A and B. For riffs around o3
synth-dmg-tonefile-perc-1 = DMG tone library: pitched percussion (#include "@gb/perc"). Pulse on tracks A and B. Play around o2–o4. Keeps ringing after release (after the / of @env)
synth-dmg-tonefile-fx-1 = DMG tone library: effects (#include "@gb/fx"). Pulse on tracks A and B. Transition effects for long notes
