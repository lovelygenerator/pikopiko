# Descriptions of the built-in synths (basic, ay-3-8912, ym2149, buzzer), by key (`synth-<synth>`, `-tone-<n>`, `-param-<name>`, `-option-<name>`,
# `-preset-<name>`, `-library-<name>`; see pikopiko::synth::text_key). Built into a static table by build.rs
# (pikopiko-textgen); SynthSpec::description and the other methods read it. Keep the keys the same in every language.

term-range = –
synth-basic = The standard pikopiko sound source. Each track has its own single voice, and every track can use the five tones
synth-basic-tone-0 = Square wave (12.5% duty)
synth-basic-tone-1 = Square wave (25%)
synth-basic-tone-2 = Square wave (50%, default)
synth-basic-tone-3 = Triangle wave (32 steps)
synth-basic-tone-4 = Noise (15-bit LFSR; the pitch changes the grain)
synth-basic-tone-5 = Wave memory (32 values, rewritten with `@wave`; a triangle at first)
synth-basic-param-pan = Pan position of this track. 0 = left, 8 = center, 16 = right. Changing it can cause a click
synth-basic-param-alias = 1 = turn off band-limiting and use the previous sound that samples the waveform at each sample point (high notes get aliasing grit). 0 (default) band-limits the waveform steps for a cleaner sound closer to the real hardware output
synth-ay-3-8912 = General Instrument AY-3-8910/8912 (PSG). Three square-wave channels, shared noise, hardware envelope (16 steps)
synth-ay-3-8912-tone-0 = Square wave (tone only, default)
synth-ay-3-8912-tone-1 = Noise only
synth-ay-3-8912-tone-2 = Square wave + noise
synth-ay-3-8912-param-env = 1 leaves this channel's volume to the hardware envelope (v is ignored). The envelope restarts on every note
synth-ay-3-8912-param-env_shape = Envelope shape (register 13). 0–3 = decay then silence, 4–7 = attack then silence, 8 = repeated decay, 9 = decay then silence, 10 = decay and attack back and forth, 11 = decay then hold at maximum, 12 = repeated attack, 13 = attack then hold at maximum, 14 = attack and decay back and forth, 15 = attack then silence
synth-ay-3-8912-param-env_period = Envelope period (registers 11 and 12). One period = 256 × value ÷ clock seconds
synth-ay-3-8912-param-noise = Noise period (register 6). Smaller is higher. 0 is the same as 1
synth-ay-3-8912-param-pan = Pan position of this channel. 0 = left, 8 = center, 16 = right. Until written, the position from the #synth pan option (8 with mono). An extension not on real hardware; changing it can cause a click
synth-ay-3-8912-param-alias = 1 = turn off band-limiting and use the previous sound that samples the waveform at each sample point (high notes get aliasing grit). 0 (default) band-limits the waveform steps for a cleaner sound closer to the real hardware output
synth-ay-3-8912-option-clock = Clock frequency (Hz). ZX Spectrum 128 = 1773400, MSX = 1789772, Amstrad CPC = 1000000
synth-ay-3-8912-option-pan = Initial pan position of each channel. mono = all channels centered, abc = A left, B center, C right, acb = A left, C center, B right. Each can be changed with %pan
synth-ym2149 = Yamaha YM2149 (compatible with the AY-3-8910). The envelope has 32 steps
synth-ym2149-tone-0 = Square wave (tone only, default)
synth-ym2149-tone-1 = Noise only
synth-ym2149-tone-2 = Square wave + noise
synth-ym2149-param-env = 1 leaves this channel's volume to the hardware envelope (v is ignored). The envelope restarts on every note
synth-ym2149-param-env_shape = Envelope shape (register 13). 0–3 = decay then silence, 4–7 = attack then silence, 8 = repeated decay, 9 = decay then silence, 10 = decay and attack back and forth, 11 = decay then hold at maximum, 12 = repeated attack, 13 = attack then hold at maximum, 14 = attack and decay back and forth, 15 = attack then silence
synth-ym2149-param-env_period = Envelope period (registers 11 and 12). One period = 256 × value ÷ clock seconds
synth-ym2149-param-noise = Noise period (register 6). Smaller is higher. 0 is the same as 1
synth-ym2149-param-pan = Pan position of this channel. 0 = left, 8 = center, 16 = right. Until written, the position from the #synth pan option (8 with mono). An extension not on real hardware; changing it can cause a click
synth-ym2149-param-alias = 1 = turn off band-limiting and use the previous sound that samples the waveform at each sample point (high notes get aliasing grit). 0 (default) band-limits the waveform steps for a cleaner sound closer to the real hardware output
synth-ym2149-option-clock = Clock frequency (Hz). Atari ST = 2000000
synth-ym2149-option-pan = Initial pan position of each channel. mono = all channels centered, abc = A left, B center, C right, acb = A left, C center, B right. Each can be changed with %pan
synth-buzzer = Drives a piezo buzzer (passive) with a PWM square wave. Only one note sounds at a time: several tracks are mixed with a fast arpeggio, and sound effects take priority over BGM
synth-buzzer-tone-0 = Square wave (50% duty, default)
synth-buzzer-tone-1 = Square wave (25%). On a buzzer this changes the timbre rather than the volume
synth-buzzer-tone-2 = Square wave (12.5%)
synth-buzzer-param-alias = 1 = turn off band-limiting of the square wave played on a PC and use the previous sound that samples it at each sample point (high notes get aliasing grit). 0 (default) band-limits the steps for a cleaner sound closer to a real buzzer. The PWM output on a microcontroller does not change
synth-buzzer-option-slot = How long each track plays (milliseconds) when several tracks are sounding. Shorter sounds more like a chord, longer more like an arpeggio

# Tones of the built-in tone libraries (#include "@basic/..." and "@ay/..."). Keys are synth-<synth>-library-<name>
synth-basic-library-pulse_lead = A 25% pulse lead. Vibrato comes in after a moment; fades about 0.7 s after release
synth-basic-library-thin_lead = A thin 12.5% pulse lead with a nasal tone and shallow vibrato
synth-basic-library-pulse_pluck = A 25% pulse pluck that decays quickly
synth-basic-library-echo_pluck = A 50% square pluck with a slightly longer tail
synth-basic-library-chip_bell = A bell from a slowly decaying 12.5% pulse
synth-basic-library-tri_bell = A soft triangle bell, one octave up only at the start
synth-basic-library-tri_bass = A triangle bass: the thick low end of classic consoles
synth-basic-library-pulse_bass = A 50% square bass with a clear outline
synth-basic-library-tri_kick = A kick that drops the pitch of a triangle wave quickly
synth-basic-library-noise_snare = A noise snare
synth-basic-library-noise_hat = A hi-hat of fine noise
synth-basic-library-noise_crash = A crash of fine noise that rings about 2 s after release
synth-basic-library-tri_tom = A triangle tom (the played pitch is the tom pitch)
synth-basic-library-square_lead = 50% square-wave lead. Round and full, with a slow vibrato
synth-basic-library-thin_bass = 25% pulse bass. Thinner, so it cuts through a mix
synth-basic-library-tri_pluck = Triangle-wave pluck. Round and soft
synth-basic-library-soft_bell = Soft 25% pulse bell. Only the attack sits an octave higher
synth-basic-library-short_kick = Short, tight triangle-wave kick
synth-basic-library-pulse_kick = 50% square-wave kick. Punchier than the triangle kick
synth-basic-library-tone_snare = Snare with a pulse-wave body
synth-basic-library-short_snare = Short, dry noise snare
synth-basic-library-open_hat = Open hi-hat with a longer tail
synth-basic-library-tick_hat = Very short ticking hi-hat
synth-basic-library-long_crash = Darker crash with a long ring (about 3 seconds after release)
synth-basic-library-splash = Short splash cymbal
synth-basic-library-low_tom = Lower, longer tom
synth-basic-library-pulse_tom = Square-wave tom. Harder than the triangle tom
synth-basic-library-pulse_strings = A slow-swelling 25% pulse string section with vibrato
synth-basic-library-solo_strings = A 12.5% pulse wave solo string with deeper vibrato
synth-basic-library-tremolo_strings = A triangle wave tremolo string that shakes the volume quickly like bowed tremolo
synth-basic-library-pulse_brass = A 50% square wave brass that scoops up into the note
synth-basic-library-fall_brass = A 25% pulse wave brass whose pitch falls off when released
synth-basic-library-swell_brass = A 12.5% pulse wave brass that hits hard, dips and then swells
synth-basic-library-pulse_guitar = A 50% square wave guitar with delayed vibrato on held notes
synth-basic-library-power_guitar = A 25% pulse wave power-chord guitar that cycles the root, fifth and octave quickly
synth-basic-library-mute_guitar = A 12.5% pulse wave palm-muted guitar that cuts off quickly
synth-basic-library-tri_timpani = A triangle wave timpani that starts slightly sharp and rings long
synth-basic-library-steel_drum = A 25% pulse wave steel drum that starts an octave up and rings brightly
synth-basic-library-cowbell = A 12.5% pulse wave cowbell that flips quickly to a fifth up for a metallic ring
synth-basic-library-siren = A 50% square wave siren whose pitch slowly sweeps up and down
synth-basic-library-riser = A 25% pulse wave riser that climbs from two octaves below
synth-basic-library-alarm = A 12.5% pulse wave alarm that alternates between two pitches
synth-ay-3-8912-library-ay_lead = A square lead with vibrato that comes in after a moment
synth-ay-3-8912-library-ay_swell_lead = A square lead that swells in slowly, widened by vibrato and a wavering pitch
synth-ay-3-8912-library-ay_pluck = A square pluck that decays quickly
synth-ay-3-8912-library-ay_octave_pluck = A square pluck that jumps one octave up at the start
synth-ay-3-8912-library-ay_bell = A slowly decaying bell, one octave up only at the start
synth-ay-3-8912-library-ay_bass = A square bass
synth-ay-3-8912-library-ay_pluck_bass = A punchy bass, one octave up only at the start
synth-ay-3-8912-library-ay_kick = A kick that drops the pitch of a square wave quickly
synth-ay-3-8912-library-ay_snare = A snare mixing square and noise (the noise pitch is the synth-wide %noise)
synth-ay-3-8912-library-ay_hat = A noise hi-hat (the noise pitch is the synth-wide %noise)
synth-ay-3-8912-library-ay_crash = A noise crash that rings about 2 s after release
synth-ay-3-8912-library-ay_tom = A square tom (the played pitch is the tom pitch)
synth-ay-3-8912-library-ay_square_lead = Sustained lead; an occasional octave-up flick adds sparkle
synth-ay-3-8912-library-ay_thin_bass = Thin bass sounding an octave up
synth-ay-3-8912-library-ay_stab_pluck = Very short pluck that cuts off quickly, for staccato figures
synth-ay-3-8912-library-ay_short_bell = Short bell; only the attack sounds a fifth higher
synth-ay-3-8912-library-ay_chime = Short chime that runs down through a chord
synth-ay-3-8912-library-ay_short_kick = Short, tight kick
synth-ay-3-8912-library-ay_noise_kick = Heavier kick with noise mixed in
synth-ay-3-8912-library-ay_short_snare = Short, dry noise snare
synth-ay-3-8912-library-ay_tone_snare = Snare with a stronger body
synth-ay-3-8912-library-ay_open_hat = Open hi-hat with a longer tail
synth-ay-3-8912-library-ay_tick_hat = Very short ticking hi-hat, hardened with a high tone
synth-ay-3-8912-library-ay_long_crash = Crash with a long ring (about 3 seconds after release), made metallic with a high tone
synth-ay-3-8912-library-ay_splash = Short splash cymbal
synth-ay-3-8912-library-ay_low_tom = Lower, longer tom
synth-ay-3-8912-library-ay_noise_tom = Tom with noise mixed in; a raspy sound
synth-ay-3-8912-library-ay_strings = A slow-swelling square wave string section with vibrato
synth-ay-3-8912-library-ay_solo_strings = A square wave solo string with deeper vibrato
synth-ay-3-8912-library-ay_tremolo_strings = A square wave tremolo string that shakes the volume quickly like bowed tremolo
synth-ay-3-8912-library-ay_brass = A square wave brass that scoops up into the note
synth-ay-3-8912-library-ay_fall_brass = A square wave brass whose pitch falls off when released
synth-ay-3-8912-library-ay_swell_brass = A square wave brass that hits hard, dips and then swells
synth-ay-3-8912-library-ay_guitar = A square wave guitar with delayed vibrato on held notes
synth-ay-3-8912-library-ay_power_guitar = A square wave power-chord guitar that cycles the root, fifth and octave quickly
synth-ay-3-8912-library-ay_mute_guitar = A square wave palm-muted guitar that cuts off quickly
synth-ay-3-8912-library-ay_timpani = A square wave timpani that starts slightly sharp and rings long
synth-ay-3-8912-library-ay_steel_drum = A square wave steel drum that starts an octave up and rings brightly
synth-ay-3-8912-library-ay_cowbell = A square wave cowbell that flips quickly to a fifth up for a metallic ring
synth-ay-3-8912-library-ay_siren = A square wave siren whose pitch slowly sweeps up and down
synth-ay-3-8912-library-ay_riser = A square wave riser that climbs from two octaves below
synth-ay-3-8912-library-ay_alarm = A square wave alarm that alternates between two pitches
synth-buzzer-library-buzz_lead = A 50% square lead with vibrato that comes in after a moment
synth-buzzer-library-buzz_thin_lead = A thin 12.5% pulse lead with a nasal tone and shallow vibrato
synth-buzzer-library-buzz_octave_lead = A 25% pulse lead that jumps up an octave every few frames, so one note sounds fuller
synth-buzzer-library-buzz_bass = A plain 50% square bass
synth-buzzer-library-buzz_pulse_bass = A plain 25% pulse bass with a slightly thinner tone
synth-buzzer-library-buzz_walk_bass = A 50% square bass that jumps up an octave every few frames, for a walking feel
synth-buzzer-library-buzz_siren = A 50% square siren whose pitch slowly sweeps up and down
synth-buzzer-library-buzz_riser = A 25% pulse riser that climbs up from two octaves below
synth-buzzer-library-buzz_alarm = A 12.5% pulse alarm that alternates between two pitches

# Comment lines of the built-in tone library files (replaced when get_tones shows a file in the display language). Keys are synth-<synth>-tonefile-<file>-<nth comment>
synth-basic-tonefile-all-1 = Includes the whole basic tone library (#include "@basic/all")
synth-basic-tonefile-bass-1 = basic tone library: bass (#include "@basic/bass"). Use around o2
synth-basic-tonefile-bell-1 = basic tone library: bell (#include "@basic/bell"). Use for single-note melodies around o5
synth-basic-tonefile-crash-1 = basic tone library: crash (#include "@basic/crash"). Keeps ringing after release (after the / of @env)
synth-basic-tonefile-drums-1 = Includes the drums of the basic tone library (#include "@basic/drums")
synth-basic-tonefile-hat-1 = basic tone library: hi-hat (#include "@basic/hat")
synth-basic-tonefile-kick-1 = basic tone library: kick (#include "@basic/kick"). Drops the pitch of a triangle wave quickly
synth-basic-tonefile-lead-1 = basic tone library: lead (#include "@basic/lead"). Use for melodies around o5. The volume is set by v in the song
synth-basic-tonefile-pluck-1 = basic tone library: pluck (#include "@basic/pluck"). For arpeggios
synth-basic-tonefile-snare-1 = basic tone library: snare (#include "@basic/snare"). The played pitch sets how fine the noise is
synth-basic-tonefile-tom-1 = basic tone library: tom (#include "@basic/tom"). The played pitch is the tom pitch
synth-basic-tonefile-strings-1 = basic tone library: strings (#include "@basic/strings"). For melodies around o4
synth-basic-tonefile-brass-1 = basic tone library: brass (#include "@basic/brass"). For melodies around o4
synth-basic-tonefile-guitar-1 = basic tone library: guitar (#include "@basic/guitar"). For riffs around o3
synth-basic-tonefile-perc-1 = basic tone library: pitched percussion (#include "@basic/perc"). Play around o2–o4. Keeps ringing after release (after the / of @env)
synth-basic-tonefile-fx-1 = basic tone library: effects (#include "@basic/fx"). Transition effects for long notes
synth-ay-3-8912-tonefile-all-1 = Includes the whole AY / YM tone library (#include "@ay/all")
synth-ay-3-8912-tonefile-bass-1 = AY / YM tone library: bass (#include "@ay/bass"). Use around o2
synth-ay-3-8912-tonefile-bell-1 = AY / YM tone library: bell (#include "@ay/bell"). Use for single-note melodies around o5
synth-ay-3-8912-tonefile-crash-1 = AY / YM tone library: crash (#include "@ay/crash"). Noise only. Keeps ringing after release (after the / of @env)
synth-ay-3-8912-tonefile-drums-1 = Includes the drums of the AY / YM tone library (#include "@ay/drums")
synth-ay-3-8912-tonefile-hat-1 = AY / YM tone library: hi-hat (#include "@ay/hat"). Noise only. The noise pitch is the synth-wide %noise
synth-ay-3-8912-tonefile-kick-1 = AY / YM tone library: kick (#include "@ay/kick"). Drops the pitch of a square wave quickly
synth-ay-3-8912-tonefile-lead-1 = AY / YM tone library: lead (#include "@ay/lead"). Use for melodies around o5. The volume is set by v in the song
synth-ay-3-8912-tonefile-pluck-1 = AY / YM tone library: pluck (#include "@ay/pluck"). For arpeggios
synth-ay-3-8912-tonefile-snare-1 = AY / YM tone library: snare (#include "@ay/snare"). Mixes a square wave and noise. The noise pitch is the synth-wide %noise
synth-ay-3-8912-tonefile-tom-1 = AY / YM tone library: tom (#include "@ay/tom"). The played pitch is the tom pitch
synth-ay-3-8912-tonefile-strings-1 = AY / YM tone library: strings (#include "@ay/strings"). For melodies around o4
synth-ay-3-8912-tonefile-brass-1 = AY / YM tone library: brass (#include "@ay/brass"). For melodies around o4
synth-ay-3-8912-tonefile-guitar-1 = AY / YM tone library: guitar (#include "@ay/guitar"). For riffs around o3
synth-ay-3-8912-tonefile-perc-1 = AY / YM tone library: pitched percussion (#include "@ay/perc"). Play around o2–o4. Keeps ringing after release (after the / of @env)
synth-ay-3-8912-tonefile-fx-1 = AY / YM tone library: effects (#include "@ay/fx"). Transition effects for long notes
synth-buzzer-tonefile-all-1 = Includes the whole buzzer tone library (#include "@buzzer/all")
synth-buzzer-tonefile-lead-1 = buzzer tone library: lead (#include "@buzzer/lead"). Use for melodies around o4-o6. The volume never changes, so tones are made from the waveform (duty), vibrato and arpeggio
synth-buzzer-tonefile-bass-1 = buzzer tone library: bass (#include "@buzzer/bass"). Use around o3. A buzzer has trouble with low notes, so use a higher range
synth-buzzer-tonefile-fx-1 = buzzer tone library: effects (#include "@buzzer/fx"). Transition effects for long notes. The volume never changes, so they are made from pitch movement
