# Descriptions of the fm4 synth (keys are `synth-<synth>`, `-tone-<n>`, `-param-<name>`, `-option-<name>`, `-library-<name>`;
# see `pikopiko::synth::text_key`). build.rs (pikopiko-textgen) turns them into static tables.
# Use the same keys in every language.

synth-fm4 = 4-operator FM synth for 16-bit games (a fictional chip). 6 FM channels (tracks A to F), the usual 8 FM algorithms and envelopes, and pitch quantized by an 11-bit F-number and block. It has no PSG, so combine it with sn76489 or another synth using ranged `#synth` lines
synth-fm4-tone-0 = Sine wave (one operator)
synth-fm4-tone-1 = Electric piano
synth-fm4-tone-2 = Bass
synth-fm4-tone-3 = Brass
synth-fm4-tone-4 = Bell
synth-fm4-tone-5 = Organ
synth-fm4-tone-6 = Strings (slow attack)
synth-fm4-tone-7 = Lead
synth-fm4-param-pan = Pan position of this track. 0 = left, 8 = center, 16 = right
synth-fm4-param-lfo = LFO speed (whole synth). 0 = off, 1–8 = about 3.98, 5.56, 6.02, 6.37, 6.88, 9.63, 48.1, 72.2 Hz
synth-fm4-param-ams = Depth of this track's volume wobble. 0 = none, 1–3 = about 1.4, 5.9, 11.8 dB. Only operators whose AM is 1 in the patch wobble
synth-fm4-param-pms = Depth of this track's pitch wobble. 0 = none, 1–7 = about 3.4, 6.7, 10, 14, 20, 40, 80 cents
synth-fm4-param-bits = Output resolution (whole synth, bits). 14 = as is, 9 = coarse like a hardware DAC
synth-fm4-param-ssg1 = SSG-EG shape of operator 1 on this track. 0–7 = off, 8–15 = the usual 8 FM shapes (8 repeat, 9 fall and stop, 10 up and down, 11 fall then hold loud, 12 inverted repeat, 13 rise and hold, 14 inverted up and down, 15 rise then stop silent)
synth-fm4-param-ssg2 = SSG-EG shape of operator 2 on this track. 0–7 = off, 8–15 = the usual 8 FM shapes (8 repeat, 9 fall and stop, 10 up and down, 11 fall then hold loud, 12 inverted repeat, 13 rise and hold, 14 inverted up and down, 15 rise then stop silent)
synth-fm4-param-ssg3 = SSG-EG shape of operator 3 on this track. 0–7 = off, 8–15 = the usual 8 FM shapes (8 repeat, 9 fall and stop, 10 up and down, 11 fall then hold loud, 12 inverted repeat, 13 rise and hold, 14 inverted up and down, 15 rise then stop silent)
synth-fm4-param-ssg4 = SSG-EG shape of operator 4 on this track. 0–7 = off, 8–15 = the usual 8 FM shapes (8 repeat, 9 fall and stop, 10 up and down, 11 fall then hold loud, 12 inverted repeat, 13 rise and hold, 14 inverted up and down, 15 rise then stop silent)
synth-fm4-param-sd1 = Pitch offset of operator 1 on this track, in cents. 2400 = none, 1200 = one octave down, 3600 = one octave up. Replaces the FM channel 3 special mode and works on every track
synth-fm4-param-sd2 = Pitch offset of operator 2 on this track, in cents. 2400 = none, 1200 = one octave down, 3600 = one octave up. Replaces the FM channel 3 special mode and works on every track
synth-fm4-param-sd3 = Pitch offset of operator 3 on this track, in cents. 2400 = none, 1200 = one octave down, 3600 = one octave up. Replaces the FM channel 3 special mode and works on every track
synth-fm4-param-sd4 = Pitch offset of operator 4 on this track, in cents. 2400 = none, 1200 = one octave down, 3600 = one octave up. Replaces the FM channel 3 special mode and works on every track
synth-fm4-option-clock = Clock frequency (Hz). The default is 8000000. Changes the pitch steps and envelope speed
synth-fm4-library-fm4_lead = A sawtooth-like lead made with feedback. Same as built-in @7
synth-fm4-library-fm4_square_lead = A square-like lead rich in odd harmonics from modulators at twice the pitch
synth-fm4-library-fm4_organ = An organ with four carriers at 0.5, 1, 2 and 3 times the pitch. Same as built-in @5
synth-fm4-library-fm4_epiano = An electric piano with a hard tine and a soft body that decays quickly. Same as built-in @1
synth-fm4-library-fm4_clav = A short, nasal clavinet pluck from a stack of modulators
synth-fm4-library-fm4_bell = A bell that rings with non-integer ratios and decays. Same as built-in @4
synth-fm4-library-fm4_glock = A bright, short glockenspiel
synth-fm4-library-fm4_bass = A 16-bit style bass whose modulators drop quickly for a punchy attack. Same as built-in @2
synth-fm4-library-fm4_sub_bass = A low, round bass with few harmonics
synth-fm4-library-fm4_brass = A brass that swells in with a slower attack. Same as built-in @3
synth-fm4-library-fm4_syn_brass = A bright synth brass made with feedback and a stack of modulators
synth-fm4-library-fm4_strings = Strings that rise slowly and spread with detune. Same as built-in @6
synth-fm4-library-fm4_kick = A low kick with few harmonics (no pitch drop)
synth-fm4-library-fm4_snare = A snare made noisy with high ratios and strong feedback
synth-fm4-library-fm4_tom = A tom that decays quickly; play it at different pitches
synth-fm4-library-fm4_harp = A harp that is softly plucked and fades quickly
synth-fm4-library-fm4_tubular = A tubular bell that rings long with metallic overtones
synth-fm4-library-fm4_slap_bass = A slap bass with a bright attack from a fast-falling modulator
synth-fm4-library-fm4_horn = A horn that swells in softly, with vibrato
synth-fm4-library-fm4_slow_strings = Strings that swell in very slowly, with vibrato
synth-fm4-library-fm4_solo_strings = A bright solo string with deeper vibrato
synth-fm4-library-fm4_short_kick = A short kick that dies away at once
synth-fm4-library-fm4_punch_kick = A punchy kick whose pitch drops in an instant
synth-fm4-library-fm4_short_snare = A short, tight snare close to noise
synth-fm4-library-fm4_low_snare = A lower snare with more body
synth-fm4-library-fm4_low_tom = A low tom with few harmonics that rings a little longer
synth-fm4-library-fm4_drop_tom = A tom that falls a long way from a high pitch, like an electronic tom
synth-fm4-library-fm4_hat = A short closed hi-hat made from feedback and high multiples
synth-fm4-library-fm4_open_hat = An open hi-hat that rings a little longer
synth-fm4-library-fm4_tick_hat = A very short hi-hat for ticking rhythms
synth-fm4-library-fm4_crash = A crash cymbal that rings long after release
synth-fm4-library-fm4_ride = A ride cymbal with less noise and some sense of pitch
synth-fm4-library-fm4_splash = A splash cymbal that fades sooner
synth-fm4-library-fm4_timpani = A timpani whose pitch dips slightly as it is struck
synth-fm4-library-fm4_marimba = A short marimba with a woody knock
synth-fm4-library-fm4_cowbell = A bright, metallic cowbell
synth-fm4-library-fm4_siren = A siren whose pitch slowly sweeps up and down
synth-fm4-library-fm4_riser = A riser that climbs up from two octaves below
synth-fm4-library-fm4_laser = A laser-like sound whose pitch falls from high to low over and over
synth-fm4-library-fm4_guitar = A distorted guitar from strong feedback and serial modulators
synth-fm4-library-fm4_clean_guitar = A clean guitar that is plucked and rings on
synth-fm4-library-fm4_mute_guitar = A palm-muted guitar for short chugs
synth-fm4-tonefile-lead-1 = fm4 tone library: lead (#include "@fm4/lead"). Leads around o5. organ lines up four carriers on the harmonics
synth-fm4-tonefile-lead-2 = Order of the @fm values: algorithm feedback / AR DR SR RR SL TL KS ML DT AM of operators 1–4
synth-fm4-tonefile-pluck-1 = fm4 tone library: pluck (#include "@fm4/pluck"). Struck and plucked sounds for o4–o5
synth-fm4-tonefile-pluck-2 = Order of the @fm values: algorithm feedback / AR DR SR RR SL TL KS ML DT AM of operators 1–4
synth-fm4-tonefile-bell-1 = fm4 tone library: bell (#include "@fm4/bell"). Bells for o5–o6
synth-fm4-tonefile-bell-2 = Order of the @fm values: algorithm feedback / AR DR SR RR SL TL KS ML DT AM of operators 1–4
synth-fm4-tonefile-bass-1 = fm4 tone library: bass (#include "@fm4/bass"). Basses around o2
synth-fm4-tonefile-bass-2 = Order of the @fm values: algorithm feedback / AR DR SR RR SL TL KS ML DT AM of operators 1–4
synth-fm4-tonefile-brass-1 = fm4 tone library: brass (#include "@fm4/brass"). Brass around o4
synth-fm4-tonefile-brass-2 = Order of the @fm values: algorithm feedback / AR DR SR RR SL TL KS ML DT AM of operators 1–4
synth-fm4-tonefile-strings-1 = fm4 tone library: strings (#include "@fm4/strings"). Strings around o4 (slow attack)
synth-fm4-tonefile-strings-2 = Order of the @fm values: algorithm feedback / AR DR SR RR SL TL KS ML DT AM of operators 1–4
synth-fm4-tonefile-kick-1 = fm4 tone library: kick (#include "@fm4/kick"). A kick played at o1–o2
synth-fm4-tonefile-kick-2 = Order of the @fm values: algorithm feedback / AR DR SR RR SL TL KS ML DT AM of operators 1–4
synth-fm4-tonefile-snare-1 = fm4 tone library: snare (#include "@fm4/snare"). A snare played at o1–o2
synth-fm4-tonefile-snare-2 = Order of the @fm values: algorithm feedback / AR DR SR RR SL TL KS ML DT AM of operators 1–4
synth-fm4-tonefile-tom-1 = fm4 tone library: tom (#include "@fm4/tom"). A tom played at o1–o3
synth-fm4-tonefile-tom-2 = Order of the @fm values: algorithm feedback / AR DR SR RR SL TL KS ML DT AM of operators 1–4
synth-fm4-tonefile-guitar-1 = fm4 tone library: guitar (#include "@fm4/guitar"). Guitars around o3
synth-fm4-tonefile-guitar-2 = Order of the @fm values: algorithm feedback / AR DR SR RR SL TL KS ML DT AM of operators 1–4
synth-fm4-tonefile-perc-1 = fm4 tone library: perc (#include "@fm4/perc"). Pitched percussion for o2–o4. Keeps ringing after release
synth-fm4-tonefile-perc-2 = Order of the @fm values: algorithm feedback / AR DR SR RR SL TL KS ML DT AM of operators 1–4
synth-fm4-tonefile-fx-1 = fm4 tone library: fx (#include "@fm4/fx"). Transition effects for long notes
synth-fm4-tonefile-fx-2 = Order of the @fm values: algorithm feedback / AR DR SR RR SL TL KS ML DT AM of operators 1–4
synth-fm4-tonefile-hat-1 = fm4 tone library: hat (#include "@fm4/hat"). Hi-hats played at o1. Feedback 7 and high multiples make a metallic noise
synth-fm4-tonefile-hat-2 = Order of the @fm values: algorithm feedback / AR DR SR RR SL TL KS ML DT AM of operators 1–4
synth-fm4-tonefile-crash-1 = fm4 tone library: crash (#include "@fm4/crash"). Cymbals played at o1. Keeps ringing after release
synth-fm4-tonefile-crash-2 = Order of the @fm values: algorithm feedback / AR DR SR RR SL TL KS ML DT AM of operators 1–4
synth-fm4-tonefile-drums-1 = fm4 tone library: includes the drums (#include "@fm4/drums")
synth-fm4-tonefile-all-1 = fm4 tone library: includes everything (#include "@fm4/all")
