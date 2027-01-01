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

# Tone library (`synth-scc-library-<name>`)
synth-scc-library-scc_lead = A bright odd-harmonic lead with vibrato that comes in after a moment
synth-scc-library-scc_soft_lead = A square lead that swells in, with vibrato and a slight wobble
synth-scc-library-scc_echo_lead = A sawtooth lead that flicks up an octave now and then while held
synth-scc-library-scc_pluck = A square pluck that decays quickly
synth-scc-library-scc_fifth_pluck = A pulse pluck that starts a fifth up
synth-scc-library-scc_blip_pluck = A very short blip on the organ wave
synth-scc-library-scc_bell = A sine bell that starts an octave up and rings out
synth-scc-library-scc_glass_bell = A short, hard narrow-pulse bell that drops from two octaves up
synth-scc-library-scc_chime = A triangle chime that quickly runs down a chord
synth-scc-library-scc_bass = A sawtooth bass
synth-scc-library-scc_pluck_bass = A plucked pulse bass that starts an octave up
synth-scc-library-scc_soft_bass = A soft triangle bass
synth-scc-library-scc_strings = A slow-swelling sawtooth string section with vibrato
synth-scc-library-scc_solo_strings = An odd-harmonic solo string with deeper vibrato
synth-scc-library-scc_brass = A sawtooth brass that scoops up into the note
synth-scc-library-scc_horn = A soft horn on the organ wave
synth-scc-library-scc_kick = A kick from a fast sine pitch drop
synth-scc-library-scc_short_kick = A short triangle kick that drops from high up
synth-scc-library-scc_punch_kick = A hard square kick
synth-scc-library-scc_tom = A sine tom; the note sets its pitch
synth-scc-library-scc_low_tom = A lower, longer triangle tom
synth-scc-library-scc_drop_tom = A sawtooth tom that drops from high up
synth-scc-library-scc_tremolo_strings = An organ wave tremolo string that shakes the volume quickly like bowed tremolo
synth-scc-library-scc_fall_brass = A 25% pulse wave brass whose pitch falls off when released
synth-scc-library-scc_swell_brass = A square wave brass that hits hard, dips and then swells
synth-scc-library-scc_guitar = A sawtooth wave guitar with delayed vibrato on held notes
synth-scc-library-scc_power_guitar = A square wave power-chord guitar that cycles the root, fifth and octave quickly
synth-scc-library-scc_mute_guitar = An odd-harmonic wave palm-muted guitar that cuts off quickly
synth-scc-library-scc_timpani = A sine wave timpani that starts slightly sharp and rings long
synth-scc-library-scc_steel_drum = An organ wave steel drum that starts an octave up and rings brightly
synth-scc-library-scc_cowbell = A 12.5% pulse wave cowbell that flips quickly to a fifth up for a metallic ring
synth-scc-library-scc_siren = A square wave siren whose pitch slowly sweeps up and down
synth-scc-library-scc_riser = A sawtooth wave riser that climbs from two octaves below
synth-scc-library-scc_alarm = An odd-harmonic wave alarm that alternates between two pitches

# Comments of the tone library files (`synth-scc-tonefile-<file>-<n>`)
synth-scc-tonefile-all-1 = Loads the whole SCC tone library (#include "@scc/all")
synth-scc-tonefile-bass-1 = SCC tone library: bass (#include "@scc/bass"). Wave memory on tracks A–E. Use around o2
synth-scc-tonefile-bell-1 = SCC tone library: bell (#include "@scc/bell"). Tracks a–e. For single-note melodies around o5
synth-scc-tonefile-brass-1 = SCC tone library: brass (#include "@scc/brass"). Wave memory on tracks A–E. For melodies around o4
synth-scc-tonefile-drums-1 = SCC tone library: loads all the drums (#include "@scc/drums")
synth-scc-tonefile-kick-1 = SCC tone library: kick (#include "@scc/kick"). A fast pitch drop on the wave (the SCC has no noise)
synth-scc-tonefile-lead-1 = SCC tone library: lead (#include "@scc/lead"). Wave memory on tracks A–E. For melodies around o5. The song's v sets the volume
synth-scc-tonefile-pluck-1 = SCC tone library: pluck (#include "@scc/pluck"). Tracks a–e. For arpeggios
synth-scc-tonefile-strings-1 = SCC tone library: strings (#include "@scc/strings"). Wave memory on tracks A–E. For melodies around o4
synth-scc-tonefile-tom-1 = SCC tone library: tom (#include "@scc/tom"). Wave memory on tracks A–E. The note sets the pitch
synth-scc-tonefile-guitar-1 = SCC tone library: guitar (#include "@scc/guitar"). Wave memory on tracks A–E. For riffs around o3
synth-scc-tonefile-perc-1 = SCC tone library: pitched percussion (#include "@scc/perc"). Wave memory on tracks A–E. Play around o2–o4. Keeps ringing after release (after the / of @env)
synth-scc-tonefile-fx-1 = SCC tone library: effects (#include "@scc/fx"). Wave memory on tracks A–E. Transition effects for long notes
