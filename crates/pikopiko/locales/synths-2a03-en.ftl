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

# Tone library (`synth-2a03-library-<name>`)
synth-2a03-library-apu_lead = A 25% duty lead with vibrato that comes in after a moment
synth-2a03-library-apu_soft_lead = A 50% duty lead that swells in, with vibrato and a slight wobble
synth-2a03-library-apu_echo_lead = A 12.5% duty lead that flicks up an octave now and then while held
synth-2a03-library-apu_pluck = A 25% duty pluck that decays quickly
synth-2a03-library-apu_fifth_pluck = A 50% duty pluck that starts a fifth up
synth-2a03-library-apu_blip_pluck = A very short 12.5% duty blip
synth-2a03-library-apu_bell = A 12.5% duty bell that starts an octave up and rings out
synth-2a03-library-apu_glass_bell = A short, hard 25% duty bell that drops from two octaves up
synth-2a03-library-apu_chime = A 50% duty chime that quickly runs down a chord
synth-2a03-library-apu_bass = A triangle bass (track C)
synth-2a03-library-apu_drop_bass = A triangle bass that starts an octave up (track C)
synth-2a03-library-apu_short_bass = A triangle bass that cuts off quickly (track C)
synth-2a03-library-apu_kick = A kick from a fast triangle pitch drop (track C)
synth-2a03-library-apu_short_kick = A short kick that drops from high up (track C)
synth-2a03-library-apu_long_kick = A slightly longer kick (track C)
synth-2a03-library-apu_snare = A long-mode noise snare (track D)
synth-2a03-library-apu_short_snare = A short snare from high noise (track D)
synth-2a03-library-apu_low_snare = A snare from low noise (track D)
synth-2a03-library-apu_hat = A closed hi-hat (track D)
synth-2a03-library-apu_open_hat = An open hi-hat (track D)
synth-2a03-library-apu_tick_hat = A metallic tick from short-mode noise (track D)
synth-2a03-library-apu_crash = A crash that rings on after release (track D)
synth-2a03-library-apu_dark_crash = A long crash from lower noise (track D)
synth-2a03-library-apu_splash = A shorter splash (track D)
synth-2a03-library-apu_tom = A triangle tom; the note sets its pitch (track C)
synth-2a03-library-apu_low_tom = A lower, longer tom (track C)
synth-2a03-library-apu_drop_tom = A tom that drops from high up (track C)
synth-2a03-library-apu_strings = A slow-swelling 25% pulse string section with vibrato
synth-2a03-library-apu_solo_strings = A 12.5% pulse solo string with deeper vibrato
synth-2a03-library-apu_tremolo_strings = A 50% pulse tremolo string that shakes the volume quickly like bowed tremolo
synth-2a03-library-apu_brass = A 50% pulse brass that scoops up into the note
synth-2a03-library-apu_fall_brass = A 25% pulse brass whose pitch falls off when released
synth-2a03-library-apu_swell_brass = A 12.5% pulse brass that hits hard, dips and then swells
synth-2a03-library-apu_guitar = A 50% pulse guitar with delayed vibrato on held notes
synth-2a03-library-apu_power_guitar = A 25% pulse power-chord guitar that cycles the root, fifth and octave quickly
synth-2a03-library-apu_mute_guitar = A 12.5% pulse palm-muted guitar that cuts off quickly
synth-2a03-library-apu_timpani = A 50% pulse timpani that starts slightly sharp and rings long
synth-2a03-library-apu_steel_drum = A 25% pulse steel drum that starts an octave up and rings brightly
synth-2a03-library-apu_cowbell = A 12.5% pulse cowbell that flips quickly to a fifth up for a metallic ring
synth-2a03-library-apu_siren = A 50% pulse siren whose pitch slowly sweeps up and down
synth-2a03-library-apu_riser = A 25% pulse riser that climbs from two octaves below
synth-2a03-library-apu_alarm = A 12.5% pulse alarm that alternates between two pitches

# Comments of the tone library files (`synth-2a03-tonefile-<file>-<n>`)
synth-2a03-tonefile-all-1 = Loads the whole 2A03 tone library (#include "@apu/all")
synth-2a03-tonefile-bass-1 = 2A03 tone library: bass (#include "@apu/bass"). The triangle on track C (no volume steps, only on or off). Use around o2
synth-2a03-tonefile-bell-1 = 2A03 tone library: bell (#include "@apu/bell"). Tracks a/b. For single-note melodies around o5
synth-2a03-tonefile-crash-1 = 2A03 tone library: crash (#include "@apu/crash"). Noise on track D. Rings on after release (after the / in @env)
synth-2a03-tonefile-drums-1 = 2A03 tone library: loads all the drums (#include "@apu/drums")
synth-2a03-tonefile-hat-1 = 2A03 tone library: hi-hat (#include "@apu/hat"). Noise on track D. Also sets the noise kind and rate
synth-2a03-tonefile-kick-1 = 2A03 tone library: kick (#include "@apu/kick"). A fast pitch drop on the triangle, track C
synth-2a03-tonefile-lead-1 = 2A03 tone library: lead (#include "@apu/lead"). Pulses on tracks A/B. For melodies around o5. The song's v sets the volume
synth-2a03-tonefile-pluck-1 = 2A03 tone library: pluck (#include "@apu/pluck"). Tracks a/b. For arpeggios
synth-2a03-tonefile-snare-1 = 2A03 tone library: snare (#include "@apu/snare"). Noise on track D. Also sets the noise kind and rate
synth-2a03-tonefile-tom-1 = 2A03 tone library: tom (#include "@apu/tom"). The triangle on track C. The note sets the pitch
synth-2a03-tonefile-strings-1 = 2A03 tone library: strings (#include "@apu/strings"). Pulse on tracks A and B. For melodies around o4
synth-2a03-tonefile-brass-1 = 2A03 tone library: brass (#include "@apu/brass"). Pulse on tracks A and B. For melodies around o4
synth-2a03-tonefile-guitar-1 = 2A03 tone library: guitar (#include "@apu/guitar"). Pulse on tracks A and B. For riffs around o3
synth-2a03-tonefile-perc-1 = 2A03 tone library: pitched percussion (#include "@apu/perc"). Pulse on tracks A and B. Play around o2–o4. Keeps ringing after release (after the / of @env)
synth-2a03-tonefile-fx-1 = 2A03 tone library: effects (#include "@apu/fx"). Pulse on tracks A and B. Transition effects for long notes
