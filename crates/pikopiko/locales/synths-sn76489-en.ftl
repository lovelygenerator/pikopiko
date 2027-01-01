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

# Tone library (`synth-sn76489-library-<name>`)
synth-sn76489-library-psg_lead = A square lead with vibrato that comes in after a moment
synth-sn76489-library-psg_soft_lead = A soft lead that swells in, with vibrato and a slight wobble
synth-sn76489-library-psg_echo_lead = A lead that flicks up an octave now and then while held
synth-sn76489-library-psg_pluck = A square pluck that decays quickly
synth-sn76489-library-psg_fifth_pluck = A pluck that starts a fifth up
synth-sn76489-library-psg_blip_pluck = A very short blip
synth-sn76489-library-psg_bell = A bell that starts an octave up and rings out
synth-sn76489-library-psg_glass_bell = A short, hard bell that drops from two octaves up
synth-sn76489-library-psg_chime = A chime that quickly runs down a chord
synth-sn76489-library-psg_bass = A square bass; use it around o3
synth-sn76489-library-psg_pluck_bass = A plucked bass that starts an octave up
synth-sn76489-library-psg_slap_bass = A slap-like bass that drops from two octaves up
synth-sn76489-library-psg_kick = A low kick from periodic noise (track D)
synth-sn76489-library-psg_short_kick = A short kick from periodic noise (track D)
synth-sn76489-library-psg_noise_kick = A low kick from white noise (track D)
synth-sn76489-library-psg_snare = A white-noise snare (track D)
synth-sn76489-library-psg_short_snare = A short snare from high noise (track D)
synth-sn76489-library-psg_low_snare = A snare from low noise (track D)
synth-sn76489-library-psg_hat = A closed hi-hat (track D)
synth-sn76489-library-psg_open_hat = An open hi-hat (track D)
synth-sn76489-library-psg_tick_hat = A metallic tick from periodic noise (track D)
synth-sn76489-library-psg_crash = A crash that rings on after release (track D)
synth-sn76489-library-psg_dark_crash = A long crash from lower noise (track D)
synth-sn76489-library-psg_splash = A shorter splash (track D)
synth-sn76489-library-psg_strings = A slow-swelling square wave string section with vibrato
synth-sn76489-library-psg_solo_strings = A square wave solo string with deeper vibrato
synth-sn76489-library-psg_tremolo_strings = A square wave tremolo string that shakes the volume quickly like bowed tremolo
synth-sn76489-library-psg_brass = A square wave brass that scoops up into the note
synth-sn76489-library-psg_fall_brass = A square wave brass whose pitch falls off when released
synth-sn76489-library-psg_swell_brass = A square wave brass that hits hard, dips and then swells
synth-sn76489-library-psg_guitar = A square wave guitar with delayed vibrato on held notes
synth-sn76489-library-psg_power_guitar = A square wave power-chord guitar that cycles the root, fifth and octave quickly
synth-sn76489-library-psg_mute_guitar = A square wave palm-muted guitar that cuts off quickly
synth-sn76489-library-psg_timpani = A square wave timpani that starts slightly sharp and rings long
synth-sn76489-library-psg_steel_drum = A square wave steel drum that starts an octave up and rings brightly
synth-sn76489-library-psg_cowbell = A square wave cowbell that flips quickly to a fifth up for a metallic ring
synth-sn76489-library-psg_siren = A square wave siren whose pitch slowly sweeps up and down
synth-sn76489-library-psg_riser = A square wave riser that climbs from two octaves below
synth-sn76489-library-psg_alarm = A square wave alarm that alternates between two pitches
synth-sn76489-library-psg_tom = A square wave tom that drops quickly from an octave above (tracks A–C)
synth-sn76489-library-psg_low_tom = A low square wave tom with a narrower drop that rings a little longer (tracks A–C)
synth-sn76489-library-psg_drop_tom = A square wave tom that falls a long way from a high pitch, like an electronic tom (tracks A–C)

# Comments of the tone library files (`synth-sn76489-tonefile-<file>-<n>`)
synth-sn76489-tonefile-all-1 = Loads the whole SN76489 tone library (#include "@psg/all")
synth-sn76489-tonefile-bass-1 = SN76489 tone library: bass (#include "@psg/bass"). Tracks A–C. Notes below o2a do not exist, so use them around o3
synth-sn76489-tonefile-bell-1 = SN76489 tone library: bell (#include "@psg/bell"). Tracks a–c. For single-note melodies around o5
synth-sn76489-tonefile-crash-1 = SN76489 tone library: crash (#include "@psg/crash"). Noise on track D. Rings on after release (after the / in @env)
synth-sn76489-tonefile-drums-1 = SN76489 tone library: loads all the drums (#include "@psg/drums")
synth-sn76489-tonefile-hat-1 = SN76489 tone library: hi-hat (#include "@psg/hat"). Noise on track D. Also sets the noise kind and rate
synth-sn76489-tonefile-kick-1 = SN76489 tone library: kick (#include "@psg/kick"). Noise on track D. Pitch has no effect. Also sets the noise kind and rate
synth-sn76489-tonefile-lead-1 = SN76489 tone library: lead (#include "@psg/lead"). Square waves on tracks A–C. For melodies around o5. The song's v sets the volume
synth-sn76489-tonefile-pluck-1 = SN76489 tone library: pluck (#include "@psg/pluck"). Tracks a–c. For arpeggios
synth-sn76489-tonefile-snare-1 = SN76489 tone library: snare (#include "@psg/snare"). Noise on track D. Also sets the noise kind and rate
synth-sn76489-tonefile-strings-1 = SN76489 tone library: strings (#include "@psg/strings"). Square wave on tracks A–C. For melodies around o4
synth-sn76489-tonefile-brass-1 = SN76489 tone library: brass (#include "@psg/brass"). Square wave on tracks A–C. For melodies around o4
synth-sn76489-tonefile-guitar-1 = SN76489 tone library: guitar (#include "@psg/guitar"). Square wave on tracks A–C. For riffs around o3
synth-sn76489-tonefile-perc-1 = SN76489 tone library: pitched percussion (#include "@psg/perc"). Square wave on tracks A–C. Play around o2–o4. Keeps ringing after release (after the / of @env)
synth-sn76489-tonefile-fx-1 = SN76489 tone library: effects (#include "@psg/fx"). Square wave on tracks A–C. Transition effects for long notes
synth-sn76489-tonefile-tom-1 = SN76489 tone library: tom (#include "@psg/tom"). Square wave on tracks A–C, with the pitch dropping. Use around o3
