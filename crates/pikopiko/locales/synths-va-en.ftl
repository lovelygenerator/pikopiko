# Descriptions of the extension synth va, by key (`synth-<synth>`, `-tone-<n>`, `-param-<name>`, `-option-<name>`,
# `-preset-<name>`, `-library-<name>`; see pikopiko::synth::text_key). Built into a static table by build.rs
# (pikopiko-textgen); SynthSpec::description and the other methods read it. Keep the keys the same in every language.

synth-va = Virtual analog sound source (modeled on analog synthesizers), for synth music such as trance and future bass. Supersaw, FM, filters (including formant and string-body resonance), bow noise, two LFOs, polyphony, sidechain, drums, reverb and delay
synth-va-tone-0 = Sawtooth wave
synth-va-tone-1 = Supersaw (seven slightly detuned sawtooth waves stacked and spread left and right; default)
synth-va-tone-2 = Square wave
synth-va-tone-3 = Sine wave (sub bass and so on)
synth-va-tone-4 = White noise (combine with the filter for risers and so on)
synth-va-tone-5 = Kick (a body sine wave whose pitch drops fast, a short second mode, a beater noise and a sub an octave down; the played pitch is where it ends, around o1 g). Triggers duck
synth-va-tone-6 = Clap (noise in two bands, four bursts with the last one strongest, then a short room-like tail)
synth-va-tone-7 = Hi-hat (808-style: six square waves and noise through two band-passes and a high-pass; length is decay; a long decay makes it open. Use choke to cut an open hat with a closed one)
synth-va-tone-8 = Snare (four drumhead modes plus snare-wire noise in two bands; soft hits are mostly wires; length is decay)
synth-va-tone-9 = Tom (three drumhead modes whose pitch drops slightly, with a low noise thump; the played pitch is the pitch)
synth-va-tone-10 = Crash cymbal (six square waves at metallic ratios and noise; the high band fades before the low band; length is decay)
synth-va-tone-11 = 808-style kick (a long sine wave; the played pitch is the pitch, so it can double as bass; use a longer decay). Triggers duck
synth-va-tone-12 = FM (two operators: a sine wave moves the phase of another sine wave. Bells, music boxes, mallets, electric pianos. Set the sound with fm_ratio and fm_index)
synth-va-tone-14 = Sampler (plays a recording registered with VaSynth::set_sample at the pitch of each note, with the usual envelope, filter and effects. Pick the slot with smp, loop it with smp_loop, skip the start with smp_start. One note at a time; in a chord only the first note sounds)
synth-va-tone-15 = Multi-operator FM (2-6 sine operators joined by an algorithm. Each operator has its own ratio, level and decay, so bells and electric pianos get inharmonic partials and upper partials that fade first. Set the count with fmx_ops and the wiring with fmx_algo)
synth-va-tone-16 = Additive (up to 32 sine partials. The shape comes from a few curves: partial count add_n, level slope add_tilt, how much faster upper partials fade add_dtilt, inharmonicity add_inh, hammer strike position add_hammer. For sounds like piano that need partials above 2.5 kHz; fm_uni and fm_det set the number of strings and their detune)
synth-va-tone-17 = Physical-model string (a delay-line loop makes the vibration of a plucked string. Decay str_decay, high-frequency decay str_damp, pluck hardness str_hard, pluck position str_pos. Releasing the key damps the string)
synth-va-tone-18 = Tube driven by noise (breath) (tube_mode 1 = bore and jet: the air jet at the embouchure and a bore delay line, a stable tone with breath on top, for flute and shakuhachi; 0 = resonator bank: breath through sharp resonances on the partials, for sand- or wind-like resonances. Releasing the key stops the breath)
synth-va-tone-19 = Timpani (the vibration of the drumhead played with resonators. The pitch played is the principal tone, with vibrations at about 1.5, 2 and 2.4 times on top. The pitch does not fall, and striking again does not break the ring, so it suits rolls. Mallet hardness timp_mallet, strike position timp_pos, low thump timp_thump, hand damping timp_damp; the ring is decay)
synth-va-tone-20 = Superpulse (slightly detuned pulse waves, as many as voices, stacked and spread left and right. The width is pw; voices, detune, width and uni_* stack it the same way as the supersaw. Thick chiptune-style leads and pads)
synth-va-tone-21 = Rim (808-style: two short resonances around 455 Hz and 1.67 kHz with a click; side stick and rimshot)
synth-va-tone-22 = Cowbell (808-style: 540 Hz and 800 Hz square waves through a band-pass, with a fast first decay; the rest is decay)
synth-va-tone-23 = Shaker (high-band noise with an attack rounded over a few ms)
synth-va-tone-24 = Tambourine (high metallic jingles and noise in three uneven bursts, then the jingle ring; length is decay)
synth-va-tone-25 = Ride cymbal (metal at lower ratios than the crash, a bell that grows with v and a stick ping; length is decay)
synth-va-tone-26 = Reed-driven pipe and free reed (reed_mode 0 = pipe and reed: the pressure difference between the mouth and the bore pushes the vibrating reed closed, and the flow resonates in the bore; reed_bore 0 conical for bagpipe chanters and shawms, 1 cylindrical for drones. 1 = free reed: a reed swinging through its frame, for accordion and concertina. Blowing pressure reed_press, stiffness reed_stiff, wobble reed_wobble. Releasing the key stops the breath)
synth-va-tone-13 = Wavetable (a row of one-cycle waveforms that you slide through with wt_pos. Pick the table with wt, bend the phase with wt_warp. Dubstep growls, vocal-like leads, digital pads. Stack voices with voices and detune like the supersaw; use %voices=1 for a single voice)
synth-va-param-cutoff = How far the low-pass filter is open. 0 = 20 Hz, 127 = about 20 kHz (fully open)
synth-va-param-res = Filter resonance. Larger values give a more pronounced sound
synth-va-param-fenv = How far the filter opens at the start of a note (same unit as cutoff). For pluck sounds
synth-va-param-fdecay = How fast the filter opened by fenv closes (10 ms units)
synth-va-param-attack = Volume attack time (10 ms units)
synth-va-param-decay = How fast the volume falls to sustain (10 ms units). For drums, the length of the sound
synth-va-param-sustain = Volume while the note is held (%)
synth-va-param-release = How fast the sound fades after release (10 ms units)
synth-va-param-detune = Spread of the pitch offsets of the seven supersaw (@1) voices
synth-va-param-width = Stereo width of the supersaw (@1)
synth-va-param-gain = Volume of this track (%). For finer mixing than v
synth-va-param-drive = Distortion (saturation). Adds overtones for a thicker, more upfront sound. Applied before the volume, so it distorts the same however hard you play (see tdrive)
synth-va-param-sub = Amount of a sine wave one octave below (%). Deep bass that bypasses the filter. Pitched tones only
synth-va-param-ftype = Filter type. 0 = low-pass, 1 = high-pass, 2 = band-pass, 3 = notch. cutoff, res and fenv apply to all of them
synth-va-param-fslope = Filter slope. 0 = 12 dB/oct, 1 = 24 dB/oct (two stages; cuts steeply)
synth-va-param-hpf = High-pass before the filter that removes lows (same unit as cutoff; 0 = off). Use it to cut the supersaw's lows and separate it from the bass
synth-va-param-pw = Pulse width of the square wave (@2) and the superpulse (@20) (%). 50 = a plain square wave. Smaller is thinner and more nasal
synth-va-param-lfo_wave = LFO waveform. 0 = sine, 1 = triangle, 2 = sawtooth (falling), 3 = square, 4 = random (a new value every cycle)
synth-va-param-lfo_rate = LFO speed (0.1 Hz units; 50 = 5 Hz). Used when lfo_sync is 0
synth-va-param-lfo_sync = LFO cycle in sixteenth notes (follows the song tempo; 4 = a quarter note, 16 = one bar). 0 = use lfo_rate
synth-va-param-lfo_depth = LFO depth (%). 0 = off. At 100: pitch ±200 cents, cutoff ±64, volume 0–100%, pan ±8, pulse width ±45%, osc2_mix ±50%, FM depth ±5, vowel ±200 (two vowels)
synth-va-param-lfo_dest = What the LFO modulates. 0 = pitch, 1 = cutoff, 2 = volume, 3 = pan, 4 = pulse width (@2), 5 = volume of the second oscillator (osc2_mix), 6 = FM depth (@12), 7 = vowel, 8 = EQ band 1 frequency (wah; set eq_type), 9 = wavetable position (wt_pos, @13), 10 = resonance (res), 11 = reverb send (rev), 12 = delay send (dly), 13 = distortion amount (tdrive), 14 = pitch of the second oscillator (osc2), 15 = hard-sync pitch (sync_pitch; needs sync = 1; ±24 semitones), 16 = amount of the noise layer (noise; ±50%), 17 = granular read position (gr_pos; ±50), 18 = grain length (gr_size; 1/2 to 2 times), 19 = granular amount (grain; ±50)
synth-va-param-lfo_key = 1 = restart the LFO on every new note. 0 = run it continuously from the start of the song (a swell in time with the beat)
synth-va-param-voices = Number of voices stacked in the supersaw (@1), the superpulse (@20) and the wavetable (@13). More is thicker
synth-va-param-osc2 = Second oscillator (layer). 0 = none, 1 = sawtooth, 2 = square (follows pw), 3 = sine. Layered on every tone except drums
synth-va-param-osc2_oct = Octave of the second oscillator. 0 = two down, 2 = same, 4 = two up
synth-va-param-osc2_fine = Fine tuning of the second oscillator. 50 = no offset; 0–100 is -50 to +50 cents (a slight offset thickens the sound with beating)
synth-va-param-osc2_mix = Volume of the second oscillator (% of the first)
synth-va-param-lfo2_wave = Waveform of the second LFO (same as lfo_wave). The two LFOs can target different or the same destination (the same destination adds them up)
synth-va-param-lfo2_rate = Speed of the second LFO (same as lfo_rate)
synth-va-param-lfo2_sync = Cycle of the second LFO (same as lfo_sync)
synth-va-param-lfo2_depth = Depth of the second LFO (same as lfo_depth). 0 = off
synth-va-param-lfo2_dest = What the second LFO modulates (same as lfo_dest). For a "wobble" that moves volume and filter together
synth-va-param-lfo2_key = Whether the second LFO restarts on every new note (same as lfo_key)
synth-va-param-penv = Pitch envelope: pitch offset at the start of a new note (semitones; 48 = none, 0–96 = -48 to +48). Returns to the played pitch at the pdecay speed. For a pitch blip on plucks or a lead that falls into the note
synth-va-param-pdecay = Speed at which the pitch envelope returns to the played pitch (10 ms units)
synth-va-param-fm_ratio = FM (@12) modulator frequency ratio (0.01 units; 100 = the played pitch, 200 = twice). Whole ratios sound like instruments; odd ratios such as 350 or 140 sound like bells and metal
synth-va-param-fm_index = FM (@12) depth (0.1 units; 0 = sine wave, 20 = 2). Larger adds harmonics for a brighter, harder sound
synth-va-param-fm_env = Depth added at the start of an FM (@12) note (same units as fm_index). Decays with fm_decay. For bells and mallets that are bright only at the strike
synth-va-param-fm_decay = Speed at which the depth added by fm_env decays (10 ms units)
synth-va-param-fm_fb = FM (@12) modulator feedback (%). Larger adds sawtooth-like harmonics and grit
synth-va-param-formant = Amount of the formant (vowel) filter (%). 0 = off, 100 = pass only the vowel bands. For voice-like leads instead of vocal chops
synth-va-param-vowel = Vowel. 0 = a, 100 = i, 200 = u, 300 = e, 400 = o. Values in between blend neighboring vowels (moving it with an LFO or %vowel=value,length sounds like talking)
synth-va-param-formant_shift = Shift of the formants (semitones; 12 = none, 0–24 = -12 to +12). Up for a small, cute voice; down for a deep voice
synth-va-param-body = Amount of the string-instrument body resonance (%). 0 = off. Adds the bands a violin body emphasizes (about 275, 460, 540, 1100 and 2900 Hz) so a sawtooth sounds like a bowed string
synth-va-param-body_shift = Pitch of the body resonance (semitones; 24 = violin, 0–36 = -24 to +12). Lower for a larger body: about 19 = viola, 7 = cello, 0 = double bass
synth-va-param-bow = Level of the bow hiss (%). 0 = off. Adds a breathy high noise (about 3200 Hz) while the note sounds; it follows the volume envelope and the filter
synth-va-param-scratch = Level of the scratch at the start of a note (%). 0 = off. Adds a rough noise (about 900 Hz) only during the first few tens of milliseconds
synth-va-param-lfo_fade = Time for the LFO to reach full depth from the start of a new note (10 ms units). 0 = full depth at once. For vibrato that starts partway through a held note (tied notes do not restart it)
synth-va-param-lfo2_fade = Time for the second LFO to reach full depth (10 ms units, like lfo_fade)
synth-va-param-poly = 1 = polyphonic (default): each note has its own volume envelope and filter (as on a typical synth. Changing part of a chord keeps the held notes sounding, lets the removed notes fade with release and starts only the added notes. The release of a note overlaps the next note). 0 = paraphonic (a single note stops the previous one, and a chord shares one attack and release; lighter)
synth-va-param-humanize = Per-note variation (%, with poly=1). Delays the second and later notes of a chord by up to 25 ms and detunes each note by up to ±8 cents (like an ensemble or double stops). The variation is the same every time
synth-va-param-hum_time = Timing variation of successive strikes (%, with poly=1). Delays the whole chord by up to 10 ms at every strike (in rolls and repeated notes, this evens out the partial cancellation that some combinations of pitch and spacing cause). The variation is the same every time
synth-va-param-vel_cutoff = How much the volume (v) moves the filter (0-100). The lower v is below 15, the more the filter closes, so soft notes sound darker (like brass or strings, which get brighter when played harder). v15 is unchanged. At 100, v12 closes it by about 1 octave and v8 by about 2.2 octaves
synth-va-param-drive_type = Type of drive (same values as tdrive_type)
synth-va-param-expr = Expression (0-100, default 100 = unchanged). Moves volume, filter brightness and bow noise (bow, scratch) together. Like bow pressure or breath, move it smoothly across notes with %expr=value,length. 50 is about -12 dB, 0 is silent
synth-va-param-wt = Wavetable table (0-9: 0 saw-square, 1 pulse sweep, 2 vowels, 3 growl, 4 digital, 5 organ, 6 glass, 7 FM-like, 8 the waveform written with @wave, 9 a table imported with #wavetable). Used with @13
synth-va-param-wt_pos = Position inside the wavetable (0-100). Slide it with an LFO (lfo_dest 9) or %wt_pos=100,2 for the sweep that makes dubstep growls
synth-va-param-fm_uni = FM unison voices (1-4, 1 = one voice, the same sound as before). Layers detuned FM voices and spreads them with width
synth-va-param-fm_det = FM unison detune (0-100). How far the unison voices are spread in pitch (up to about 60 cents)
synth-va-param-fm_drift = FM drift (0-100, 0 = none). Each voice slowly wanders in pitch (up to about 12 cents) so the sound is not too clean
synth-va-param-smp = Sampler slot (0-7). Which recording registered with set_sample the @14 tone plays
synth-va-param-smp_loop = Sampler loop (0 = play once, 1 = loop the whole recording; a recording with loop points loops between them either way)
synth-va-param-smp_start = Sampler start position (0-100%). Skips the head of the recording
synth-va-option-rrev_lead = Reverse reverb look-ahead (0-500 ms, 0 = off). The whole song starts sounding twice that late (playback cancels it, so notes stay in place). Also the maximum rrev_len
synth-va-param-wt_warp = Wavetable phase warp (0-100, 0 = none). Bends the phase to add harmonics
# Tones of the tone library that were first added as presets (the preset list is built from the tone library). Keys are synth-va-library-<name>
synth-va-library-trance_lead = A thick supersaw lead. A thin layer one octave up, a filter that moves slowly over two bars, lows cut to separate it from the bass, widened with chorus, delay and reverb
synth-va-library-trance_pluck = A pluck whose filter opens for an instant and closes. For arpeggios
synth-va-library-arp_square = A short, thin pulse sound. Chiptune-style arpeggios
synth-va-library-supersaw_pad = A wide pad with a slow attack. Dips with the kick
synth-va-library-pwm_pad = A pad with slowly wobbling pulse width (for synthwave). A slightly detuned second oscillator is layered
synth-va-library-trance_gate = A gated pad that chops the volume in sixteenth notes (follows the song tempo)
synth-va-library-sub_bass = A sine sub bass. Dips with the kick
synth-va-library-rolling_bass = A trance bass that fills the gaps between kicks (sawtooth + sub)
synth-va-library-reese_bass = A growling bass of two detuned sawtooth waves
synth-va-library-wobble_bass = A wobbling bass whose filter opens and closes in eighth notes (follows the song tempo)
synth-va-library-kick = A trance kick (play around o1 a)
synth-va-library-kick_808 = A long 808-style kick. The played pitch is the pitch, so it can double as bass
synth-va-library-snare = Snare
synth-va-library-clap = Clap
synth-va-library-rim = Rim (side stick)
synth-va-library-cowbell = Cowbell
synth-va-library-hat_closed = Closed hi-hat
synth-va-library-hat_open = Open hi-hat
synth-va-library-ride = Ride cymbal
synth-va-library-shaker = Shaker
synth-va-library-tambourine = Tambourine
synth-va-library-crash = Crash cymbal
synth-va-library-tom = Tom (the played pitch is the pitch)
synth-va-library-fb_chord = Future bass wobble chord: a supersaw whose volume and filter move together in eighth notes (follows the tempo), ducking deeply with the kick. Play as a chord 'c e g'
synth-va-library-fb_stab = Bright future bass chord stab that slides in slightly from above and ducks deeply with the kick
synth-va-library-kawaii_pluck = Cute thin-pulse pluck that blips in from an octave above
synth-va-library-kawaii_pluck_thick = Thicker, rounder version of kawaii_pluck (octave-down layer and chorus)
synth-va-library-kawaii_pluck_sine = kawaii_pluck with a same-pitch sine layer for body and roundness
synth-va-library-pitch_drop_lead = Supersaw lead that falls from an octave above (pdecay sets the speed)
synth-va-library-music_box = Music box (FM, a 3.5 ratio for a metallic ring). Use a high range (around o6)
synth-va-library-fm_bell = Long ringing bell (FM)
synth-va-library-mallet = Mallet that is bright only at the strike (FM)
synth-va-library-e_piano = Soft electric piano (FM). Play chords
synth-va-library-vocal_lead = Voice-like lead (formant). The vowel sways slowly over two bars. Change the vowel with %vowel
synth-va-library-vocal_chop = Stand-in for chopped vocals (formant, a higher voice). Change the vowel per note with %vowel=value
synth-va-library-violin = Violin (detailed body resonance, sympathetic strings, bow position and wavering bow pressure; no added noise). The vibrato deepens over held notes. Tied notes (&) move smoothly
synth-va-library-violin_double = Violin double stops (polyphonic). Write chords such as 'd a'2; each note starts slightly apart. Bowing two strings at once: more bow noise, a slightly smaller body resonance and a wider image
synth-va-library-viola = Viola (a larger body than the violin and lower sympathetic strings, a slightly darker tone). Tied notes (&) move smoothly
synth-va-library-cello = Cello (large body, sympathetic strings, slower vibrato). Use o2 to o4. Tied notes (&) move smoothly
synth-va-library-string_section = String section (polyphonic, per-note variation). Changing part of a chord starts only the changed notes (divisi)
synth-va-library-violin_section = A section of 8 violins (the violin tone, with each player's start, pitch and vibrato different)
synth-va-library-pizzicato = Pizzicato (short plucked strings, polyphonic)
synth-va-library-fb_bass = Bass of two detuned sawtooth waves plus sub, ducking with the kick
synth-va-library-noise_riser = Noise riser. In the song, open the filter with %cutoff=120,%3840 to build up
synth-va-library-grain_chop = Colour-bass chopped chord (granular). Short grains spaced at the pitch of the playing note give a buzzing, pitched texture. Chop chords such as 'c e g' (grains follow the first note)
synth-va-library-grain_buzz = A brighter, distorted grain_chop. Raises the pitch inside the grains for a brighter formant and adds track distortion
synth-va-library-grain_sparkle = Chord-grain sparkle (granular). Scatters grain pitches over an add9 chord up to three octaves and varies level and timing so they twinkle. Hold chords
synth-va-library-grain_glitter = Finer grains (10 ms) than grain_sparkle, scattered over stacked fifths up to four octaves. A crisp, high glitter
synth-va-library-grain_arp = Grain arpeggio locked to the beat (granular). Hold one note and the grains climb a major chord every eighth note
synth-va-library-grain_cloud = Ambient grain cloud (granular). Layers the recent sound with grains scattered in position, pitch, direction and timing. Freeze it with %gr_freeze=1 to sustain
synth-va-library-grain_haze = A hazy pad (granular) of long grains (200 ms) an octave up, widely scattered
synth-va-library-guitar_cab = Guitar amp cabinet (EQ only): cuts below 80 Hz, scoops 400 Hz, lifts 2.5 kHz and cuts above 5 kHz. Add after a distorted tone
synth-va-library-dist_guitar = Distorted guitar: two detuned sawtooth waves into a tube track drive (oversampled), then the cabinet EQ. Play power chords like 'c g'
synth-va-library-palm_guitar = Palm-muted guitar: a short, cut-off distorted sound for chugging riffs
synth-va-knob-bright = Brightness
synth-va-knob-bright-help = How far the filter is open (cutoff) and how much it opens at the start of a note (fenv)
synth-va-knob-thick = Thickness
synth-va-knob-thick-help = Supersaw spread (detune), number of voices (voices) and chorus (cho)
synth-va-knob-attack = Attack
synth-va-knob-attack-help = How slowly the volume rises (attack). Higher is softer, lower is sharper
synth-va-knob-tail = Tail
synth-va-knob-tail-help = How the sound fades after release (release) and while held (decay)
synth-va-knob-space = Space
synth-va-knob-space-help = Stereo width (width) and reverb (rev)
synth-va-knob-drive = Drive
synth-va-knob-drive-help = Distortion (drive). Adds overtones to sounds that are too clean
synth-va-knob-tape = Tape
synth-va-knob-tape-help = Tape wow, flutter and saturation amount (tape)
synth-va-knob-fold = Fold
synth-va-knob-fold-help = Wavefolder amount (fold). Adds bright, metallic overtones
synth-va-knob-rot = Rotary
synth-va-knob-rot-help = Rotary speaker amount (rot)
synth-va-knob-comb = Comb
synth-va-knob-comb-help = Comb filter amount (comb). Adds a pitched, hollow resonance

# Tones of the tone library (#include "@va/<file>"). Keys are synth-va-library-<name>
synth-va-library-saw_lead = A plain lead of two slightly detuned sawtooth waves; keeps the melody clear
synth-va-library-square_lead = A light square-wave lead for chiptune-like melodies
synth-va-library-superpulse_lead = A thick superpulse lead with a little pulse-width movement; harder and brighter than the supersaw
synth-va-library-superpulse_chip = A chiptune-style lead of three thin pulse waves, slightly detuned
synth-va-library-wt_saw_lead = Wavetable lead that sweeps from saw to square right after the note starts (wt_pos moves 0 to 100)
synth-va-library-wt_vowel_lead = Wavetable lead with a vowel-like table that slides into a brighter position as it starts
synth-va-library-wt_pwm_lead = Pulse-width-sweep table with a slow LFO on the table position (@13 and lfo_dest=9) for a moving, thick lead
synth-va-library-wt_organ_lead = A single-voice lead from the drawbar-organ table; plain and steady
synth-va-library-wt_fm_lead = FM-like bright table that opens up after the note starts; sparkly lead
synth-va-library-wm_morph_lead = Wave-memory derivative (MORPH): a lead moving through triangle, saw, square and thin pulse with an LFO that cycles every 2 bars
synth-va-library-wm_warp_pad = Wave-memory derivative (WARP): a pad swaying slowly between a sine and a vowel-like waveform (7 voices)
synth-va-library-wm_adsar_pluck = Wave-memory derivative (ADSAR): a pluck whose brightness falls from a hard staircase wave to a sine with an envelope (lofi)
synth-va-library-wm_time_keys = Wave-memory derivative (TIME): keys that switch through 4 waveforms every eighth note (lofi)
synth-va-library-wm_lofi_bass = A hard bass between square and saw, in the style of an 8-bit wave memory (lofi)
synth-va-library-lay_cinema_pad = 3 layers: a wide pad of a thick supersaw with a swaying wavetable body and high-frequency air
synth-va-library-lay_dust_texture = 3 layers: a texture of a swaying wavetable with sparkling grains one octave up and band-limited noise that moves slowly
synth-va-library-lay_hybrid_lead = 3 layers: a fat lead of a supersaw with a square one octave down and an FM attack only at the start of the note
synth-va-library-lay_tine_keys = 3 layers: FM keys with a sine body; a bell one octave up joins only when played hard (from v9)
synth-va-library-lay_split_bass = 3 layers: a bass of a saw mid range with a sine sub and a noise head (the mid range and the sub are made separately)
synth-va-library-phys_clean_guitar = Clean guitar on the physical-model string (picked; acoustic-guitar body; polyphonic)
synth-va-library-phys_mute_guitar = Muted guitar on the physical-model string (short notes with the palm on the strings; opens a little when played hard)
synth-va-library-phys_harmonics = Natural harmonics on the physical-model string (touching the middle of the string leaves only the partials one octave up)
synth-va-library-lay_string_guitar = 2 layers: the clean physical-model string guitar with a soft supersaw pad
synth-va-library-phys_finger_bass = Finger bass on the physical-model string (a round attack with a little tension)
synth-va-library-phys_harp = Harp on the physical-model string (plucked with a finger at the middle of the string; soundboard body; polyphonic)
synth-va-library-phys_koto = Koto-like tone on the physical-model string (hard, bright pluck near the bridge with a slow beat)
synth-va-library-phys_pluck_bell = Bell struck on the physical-model string (strongly inharmonic metallic partials; polyphonic)
synth-va-library-phys_flute = Flute on the noise-driven tube (bore and jet; breath and a vibrato that comes in late)
synth-va-library-saw_pluck = A sawtooth pluck whose filter opens and closes quickly; for 16th-note arpeggios
synth-va-library-soft_pad = A soft pad with a slow attack; whole-note chords in the background
synth-va-library-superpulse_pad = A superpulse pad whose pulse width sways slowly; chords in the background
synth-va-library-pluck_bass = A bass with a filter-shaped attack and a sub oscillator; for eighth-note riffs
synth-va-library-square_bass = A square-wave bass, slightly rounded with a sub oscillator; a bass with a clear outline
synth-va-library-superpulse_bass = A thick, dark chiptune-style bass of three slightly detuned pulse waves with a heavy sub, kept in the centre so the low end stays tight
synth-va-library-saw_stab = A short chord of two layered sawtooth waves with a filter-shaped attack; for chord rhythms
synth-va-library-glass_bell = A glassy FM bell, slightly driven to add harmonics so it does not sound too clean
synth-va-library-soft_keys = A soft FM electric piano for chords and single notes
synth-va-library-ah_voice = A voice-like "ah" vowel with a slowly moving formant
synth-va-library-deep_kick = A deep 808-style kick, slightly driven so small speakers can still play it
synth-va-library-crunch_snare = A driven snare with a thicker body
synth-va-library-room_clap = A clap with a room reverb
synth-va-library-tick_hat = A very short closed hi-hat for eighth and sixteenth notes
synth-va-library-wide_crash = A long, ringing crash for the start of a bar
synth-va-library-short_crash = A short crash that splashes away; for fills between busy hits
synth-va-library-low_tom = A low tom for fills
synth-va-library-punch_tom = A short, hard tom with added drive; for fills
synth-va-library-timpani = Timpani (medium mallets. The played pitch is the pitch, and rolls keep ringing without breaks)
synth-va-library-timpani_hard = Timpani with hard mallets: a clear edge and a bright stroke
synth-va-library-timpani_soft = Timpani with soft mallets: round, with more low thump and a longer ring
synth-va-library-trumpet = Trumpet (brassiness makes it bright and blaring when blown hard; a light scoop at the start)
synth-va-library-horn = French horn (dark and soft, brightening slowly)
synth-va-library-trombone = Trombone (blares when blown hard; a thick, slightly driven sound)
synth-va-library-tuba = Tuba (low brass with an octave below added)
synth-va-library-brass_section = Brass section (an ensemble of supersaw; chords sound note by note)
synth-va-library-mute_trumpet = Trumpet with a harmon mute (thin and sharp; jazz and spy films)
synth-va-library-plunger_trombone = Trombone with a plunger mute (move %bmute_open for wah; a light growl)
synth-va-library-spy_brass = A strong section for spy films and film scores (blares hard and falls half an octave on release)
synth-va-library-trumpet_section = A section of 3 trumpets (each player's start, pitch and position differ a little)
synth-va-library-horn_section = A section of 4 French horns (a soft, wide ensemble)
synth-va-library-trombone_section = A section of 3 trombones
synth-va-library-sweep_up = A rising noise sweep whose filter opens over 4 bars from where it is called; before a build-up
synth-va-library-down_sweep = A falling noise sweep whose filter closes over 4 bars from where it is called; for the drop after a build-up

# Comment lines of the built-in tone library files (replaced when get_tones shows a file in the display language). Keys are synth-<synth>-tonefile-<file>-<nth comment>
synth-va-tonefile-all-1 = Includes the whole va tone library (#include "@va/all")
synth-va-tonefile-bass-1 = va tone library: bass (#include "@va/bass"). Use around o2
synth-va-tonefile-bass-2 = 3 layers: saw mid range + sine sub + noise head
synth-va-tonefile-bell-1 = va tone library: bell (#include "@va/bell"). Use for single-note melodies around o5
synth-va-tonefile-chord-1 = va tone library: chords (#include "@va/chord"). Use for rhythmic chords
synth-va-tonefile-chord-2 = For future bass (see songs/va/demo_future_bass.mml for a kawaii future bass example)
synth-va-tonefile-chord-3 = Granular: chopped chords for colour bass (grains are lined up to the pitch being played)
synth-va-tonefile-chord-4 = trance_gate is a gated pad that chops the volume in sixteenth notes (hold chords with it)
synth-va-tonefile-chord-5 = Granular: an arpeggio of grains locked to the beat (hold one note or a chord with it)
synth-va-tonefile-crash-1 = va tone library: crash (#include "@va/crash")
synth-va-tonefile-drums-1 = Includes the drums of the va tone library (#include "@va/drums")
synth-va-tonefile-fx-1 = va tone library: transition effects (#include "@va/fx")
synth-va-tonefile-fx-2 = noise_riser is band-limited noise. Build it up by moving the filter in the song, as in %cutoff=120,%7680
synth-va-tonefile-fx-3 = sweep_up is noise whose filter opens over 4 bars (4 whole notes) from where it is called
synth-va-tonefile-fx-4 = down_sweep is noise whose filter closes over 4 bars from where it is called (the drop after a build-up)
synth-va-tonefile-fx-5 = saw_riser is a supersaw whose filter opens over 4 bars from where it is called (a pitched rise)
synth-va-tonefile-guitar-1 = va tone library: guitar (#include "@va/guitar"). Use for melodies and riffs in o3-o5. Distorted tones, and a cabinet EQ to add after other distorted tones
synth-va-tonefile-hat-1 = va tone library: hi-hats and rides (#include "@va/hat")
synth-va-tonefile-keys-1 = va tone library: keys (#include "@va/keys"). Use for chords and single notes
synth-va-tonefile-keys-2 = 3 layers: FM keys + sine body + a bell one octave up that sounds only when played hard (from v9)
synth-va-tonefile-kick-1 = va tone library: kick (#include "@va/kick")
synth-va-tonefile-lead-1 = va tone library: lead (#include "@va/lead"). Use around o5
synth-va-tonefile-lead-2 = 3 layers: supersaw + square one octave down + an FM attack only at the start of the note
synth-va-tonefile-pad-1 = va tone library: pad (#include "@va/pad"). Use for chords
synth-va-tonefile-pad-2 = Granular: a shimmer of chord grains (grain pitches are picked from the chord notes)
synth-va-tonefile-pad-3 = Granular: an ambient cloud
synth-va-tonefile-pad-4 = 3 layers: supersaw + wavetable body + high-frequency air noise
synth-va-tonefile-pad-5 = 3-layer texture: swaying wavetable + grains one octave up + band-limited noise that moves slowly
synth-va-tonefile-pluck-1 = va tone library: pluck (#include "@va/pluck"). For arpeggios
synth-va-tonefile-snare-1 = va tone library: snares and claps (#include "@va/snare")
synth-va-tonefile-strings-1 = va tone library: strings (#include "@va/strings"). Body resonance, sympathetic strings, bow position and wavering. Use for melodies and ensembles
synth-va-tonefile-tom-1 = va tone library: tom (#include "@va/tom")
synth-va-tonefile-perc-1 = va tone library: pitched percussion (#include "@va/perc")
synth-va-tonefile-brass-1 = va tone library: brass (#include "@va/brass")
synth-va-tonefile-vocal-1 = va tone library: voice (#include "@va/vocal"). Use for melodies around o5
synth-va-param-fmx_ops = FM (@15) operator count (2-6)
synth-va-param-fmx_algo = FM (@15) algorithm. With 2 operators: 0 = 2 modulates 1, 1 = both sound. With 3: 0 = 3 > 2 > 1, 1 = 2 and 3 modulate 1, 2 = 3 modulates 2 and both 1 and 2 sound, 3 = all three sound. With 4 (0-7): 0 = 4 > 3 > 2 > 1, 1 = (4+3) > 2 > 1, 2 = 4 and (3 > 2) modulate 1, 3 = (4 > 3) and 2 modulate 1, 4 = 4 > 3 and 2 > 1 both sound, 5 = 4 modulates 3, 2 and 1, 6 = 4 modulates 3 and 1-3 sound, 7 = all four sound. With 5 (0-7) and 6 (0-63; 32-63 are DX7 algorithms 1-32) the algorithms are tables listed in the user guide; operator 1 is always a main carrier and higher numbers sit higher in the stack
synth-va-param-fmx_fb = FM (@15) feedback (%) on the last modulator. Larger adds sawtooth-like harmonics and grit
synth-va-param-fmx1_ratio = FM (@15) operator 1 frequency ratio (0.01 units; 100 = the played pitch). Odd ratios such as 350 give bells
synth-va-param-fmx1_level = FM (@15) operator 1 level (modulation depth when it modulates, loudness when it sounds)
synth-va-param-fmx1_env = FM (@15) operator 1 extra level at the note start, decaying by fmx1_decay. Makes upper partials fade first
synth-va-param-fmx1_decay = FM (@15) operator 1 decay speed of the start boost (1-500, in 0.01 s; smaller is faster)
synth-va-param-fmx1_det = FM (@15) operator 1 pitch offset (100 = none, 1 unit = 1 cent)
synth-va-param-fmx2_ratio = FM (@15) operator 2 frequency ratio (0.01 units; 100 = the played pitch). Odd ratios such as 350 give bells
synth-va-param-fmx2_level = FM (@15) operator 2 level (modulation depth when it modulates, loudness when it sounds)
synth-va-param-fmx2_env = FM (@15) operator 2 extra level at the note start, decaying by fmx2_decay. Makes upper partials fade first
synth-va-param-fmx2_decay = FM (@15) operator 2 decay speed of the start boost (1-500, in 0.01 s; smaller is faster)
synth-va-param-fmx2_det = FM (@15) operator 2 pitch offset (100 = none, 1 unit = 1 cent)
synth-va-param-fmx3_ratio = FM (@15) operator 3 frequency ratio (0.01 units; 100 = the played pitch). Odd ratios such as 350 give bells
synth-va-param-fmx3_level = FM (@15) operator 3 level (modulation depth when it modulates, loudness when it sounds)
synth-va-param-fmx3_env = FM (@15) operator 3 extra level at the note start, decaying by fmx3_decay. Makes upper partials fade first
synth-va-param-fmx3_decay = FM (@15) operator 3 decay speed of the start boost (1-500, in 0.01 s; smaller is faster)
synth-va-param-fmx3_det = FM (@15) operator 3 pitch offset (100 = none, 1 unit = 1 cent)
synth-va-param-fmx4_ratio = FM (@15) operator 4 frequency ratio (0.01 units; 100 = the played pitch). Odd ratios such as 350 give bells
synth-va-param-fmx4_level = FM (@15) operator 4 level (modulation depth when it modulates, loudness when it sounds)
synth-va-param-fmx4_env = FM (@15) operator 4 extra level at the note start, decaying by fmx4_decay. Makes upper partials fade first
synth-va-param-fmx4_decay = FM (@15) operator 4 decay speed of the start boost (1-500, in 0.01 s; smaller is faster)
synth-va-param-fmx4_det = FM (@15) operator 4 pitch offset (100 = none, 1 unit = 1 cent)
synth-va-library-fmx_bell = Bell with inharmonic partials where the upper ones fade first (multi-operator FM @15)
synth-va-library-fmx_epiano = Electric piano with a short tine attack and a slightly detuned body (4-operator FM @15)
synth-va-library-fmx_brass = Brass-like lead whose brightness opens at the attack and settles (2-operator FM @15 with feedback)
synth-va-param-fmx5_ratio = FM (@15) operator 5 frequency ratio (0.01 units; 100 = the played pitch). Odd ratios such as 350 give bells
synth-va-param-fmx5_level = FM (@15) operator 5 level (modulation depth when it modulates, loudness when it sounds)
synth-va-param-fmx5_env = FM (@15) operator 5 extra level at the note start, decaying by fmx5_decay. Makes upper partials fade first
synth-va-param-fmx5_decay = FM (@15) operator 5 decay speed of the start boost (1-500, in 0.01 s; smaller is faster)
synth-va-param-fmx5_det = FM (@15) operator 5 pitch offset (100 = none, 1 unit = 1 cent)
synth-va-param-fmx6_ratio = FM (@15) operator 6 frequency ratio (0.01 units; 100 = the played pitch). Odd ratios such as 350 give bells
synth-va-param-fmx6_level = FM (@15) operator 6 level (modulation depth when it modulates, loudness when it sounds)
synth-va-param-fmx6_env = FM (@15) operator 6 extra level at the note start, decaying by fmx6_decay. Makes upper partials fade first
synth-va-param-fmx6_decay = FM (@15) operator 6 decay speed of the start boost (1-500, in 0.01 s; smaller is faster)
synth-va-param-fmx6_det = FM (@15) operator 6 pitch offset (100 = none, 1 unit = 1 cent)
synth-va-param-mute = Palm mute amount (0-100, default 0). Closes the filter and shortens decay and release per note
synth-va-param-mute_vel = How much louder notes (higher v) escape the mute (0-100, default 0). Opens accented notes inside a muted chug
synth-va-param-nharm = Guitar harmonic (0-3, default 0). 1 = 12th fret (2x), 2 = 7th fret (3x), 3 = 5th fret (4x). Write the open-string pitch; the harmonic sounds above it
synth-va-param-nharm_mix = Blend of the harmonic band with the original sound (0-100, default 100)
synth-va-param-fbk = Amp feedback amount (0-100, default 0). A held note slowly grows an octave-up harmonic before the distortion
synth-va-param-fbk_time = Time in milliseconds before the feedback starts to build (50-4000, default 800)
synth-va-param-add_n = Additive (@16) partial count (1-32, default 16). Reduced automatically before Nyquist for high notes
synth-va-param-add_tilt = Additive (@16) level slope (dB per octave, 0-24, default 6). Larger values weaken upper partials and make the sound darker
synth-va-param-add_decay = Additive (@16) decay length of the fundamental (0.1 s units, 1-255, default 40 = 4 s). Applied in addition to the volume envelope (decay, sustain)
synth-va-param-add_dtilt = Additive (@16) how much faster upper partials fade (0-100, default 50). 50 = inversely proportional to the partial number n, 0 = all the same length
synth-va-param-add_inh = Additive (@16) partial stretch (inharmonicity, 0-100, default 8). Larger values push upper partials sharp, for a metallic string sound
synth-va-param-add_hammer = Additive (@16) hammer strike position (% of the string length, 0-50, default 12; 0 = off). Partials with a node at that position are weakened
synth-va-param-add_after = Additive (@16) share of the long second decay (0-100, default 0). Larger values decay fast at first and leave a long tail
synth-va-param-add_key = Additive (@16) decay change over the keyboard (0-100, default 0). Larger values make low notes ring longer and high notes shorter (100 = the length halves per octave up)
synth-va-param-add_fund = Additive (@16) fundamental boost (dB, 0-24, default 0). Keeps the fundamental strong while add_tilt lowers the upper partials (a clear, nearly sine-like sound)
synth-va-param-add_thump = Additive (@16) key-bottom thump amount (0-100, default 0). Plays low-frequency noise at note onset that dies away in about 0.1 s: the dull thud of a piano key or hammer
synth-va-param-add_thump_hz = Additive (@16) thump center frequency (Hz, 20-400, default 80). Lower is heavier, higher is a sharper knock
synth-va-param-add_even = Additive (@16) boost of the even partials (2nd, 4th, 6th, ...) in dB (0-24, default 0). Gives the rich 2nd/4th partials of a piano
synth-va-param-add_vel = Additive (@16) velocity response (0-100, default 0). Quieter notes (lower v) lose upper partials and thump, so hard notes are bright and soft notes are mellow (no change at v15)
synth-va-param-add_thump_var = Additive (@16) per-note variation of the thump (0-100, default 0). Higher values make each note's thump a different strength (a fixed pseudo-random sequence, so a song always sounds the same)
synth-va-param-add_click = Additive (@16) attack grain (0-100, default 0). Adds a very short (about 10 ms) burst of 2-6 kHz noise at note onset for a granular start
synth-va-param-add_body = Additive (@16) soundboard resonance (0-100, default 0). Boosts fixed frequency regions (about 200-500 Hz and near 1 kHz) and dips near 4 kHz regardless of pitch, adding the sense of a resonating body
synth-va-param-add_beat = Additive (@16) per-partial beating (0-100, default 0). Each partial slowly swells and fades at its own rate and phase, like several strings mixing into a complex ring
synth-va-param-add_strike = Additive (@16) hammer-strike brightness (0-100, default 0). Strengthens upper partials only during the first ~30 ms, giving the hardness of the hammer hitting the string
synth-va-param-add_lev = Additive (@16) loudness compensation across the pitch range (0-100, default 50 = none). Higher values make higher notes louder, lower values quieter (up to +/-10 dB per octave). Evens out the volume jump when a melody moves between low and high notes
synth-va-param-pedal = Damper pedal (0-1, default 0). 1 presses it: released notes keep sounding while it is down, and 0 lets them go. Up to 16 notes can be held
synth-va-param-poly_norm = How strongly stacked notes are levelled (0-100, default 100). 100 divides by the square root of the note count, 0 does not divide (use a lower value for piano, where the pedal piles notes up). Polyphonic only
synth-va-param-add_tilt_key = How the additive (@16) partial tilt changes with register (0-100, default 50 = unchanged). Larger values make high notes steeper (closer to a pure tone) and low notes gentler (richer in partials). (value - 50) x 0.2 dB per octave above middle C, a quarter of that below
synth-va-param-add_inh_key = How the additive (@16) inharmonicity changes with register (0-100, default 50 = unchanged). Larger values spread the partials more on high notes and less on low notes. 2^((value - 50) / 25) times per octave
synth-va-param-mod1_src = Source of modulation slot 1. 0 = none, 1 = LFO 1, 2 = LFO 2, 3 = amp envelope, 4 = filter envelope, 5 = velocity (v), 6 = key (C4 is 0), 7 = per-note random, 8 = expression (expr), 9 = general envelope 1 (menv1), 10 = general envelope 2 (menv2), 11 = step modulator (step_*), 12 = multi-segment envelope (mseg_*). When polyphonic, 3, 4, 9, 10 and 12 are kept per note
synth-va-param-mod1_dst = Destination of slot 1 (same table as lfo_dest, 0-19)
synth-va-param-mod1_amt = Depth of slot 1. 100 = no effect, 200 = +100%, 0 = -100%
synth-va-param-mod2_src = Source of modulation slot 2. 0 = none, 1 = LFO 1, 2 = LFO 2, 3 = amp envelope, 4 = filter envelope, 5 = velocity (v), 6 = key (C4 is 0), 7 = per-note random, 8 = expression (expr), 9 = general envelope 1 (menv1), 10 = general envelope 2 (menv2), 11 = step modulator (step_*), 12 = multi-segment envelope (mseg_*). When polyphonic, 3, 4, 9, 10 and 12 are kept per note
synth-va-param-mod2_dst = Destination of slot 2 (same table as lfo_dest, 0-19)
synth-va-param-mod2_amt = Depth of slot 2. 100 = no effect, 200 = +100%, 0 = -100%
synth-va-param-mod3_src = Source of modulation slot 3. 0 = none, 1 = LFO 1, 2 = LFO 2, 3 = amp envelope, 4 = filter envelope, 5 = velocity (v), 6 = key (C4 is 0), 7 = per-note random, 8 = expression (expr), 9 = general envelope 1 (menv1), 10 = general envelope 2 (menv2), 11 = step modulator (step_*), 12 = multi-segment envelope (mseg_*). When polyphonic, 3, 4, 9, 10 and 12 are kept per note
synth-va-param-mod3_dst = Destination of slot 3 (same table as lfo_dest, 0-19)
synth-va-param-mod3_amt = Depth of slot 3. 100 = no effect, 200 = +100%, 0 = -100%
synth-va-param-mod4_src = Source of modulation slot 4. 0 = none, 1 = LFO 1, 2 = LFO 2, 3 = amp envelope, 4 = filter envelope, 5 = velocity (v), 6 = key (C4 is 0), 7 = per-note random, 8 = expression (expr), 9 = general envelope 1 (menv1), 10 = general envelope 2 (menv2), 11 = step modulator (step_*), 12 = multi-segment envelope (mseg_*). When polyphonic, 3, 4, 9, 10 and 12 are kept per note
synth-va-param-mod4_dst = Destination of slot 4 (same table as lfo_dest, 0-19)
synth-va-param-mod4_amt = Depth of slot 4. 100 = no effect, 200 = +100%, 0 = -100%
synth-va-param-fattack = Attack of the filter envelope (10 ms units, 0-255, default 0). 0 opens the filter instantly at the start of the note; higher values open it slowly (swell)
synth-va-param-fsustain = Sustain of the filter envelope (%, default 0): how far the filter stays open after fdecay. 0 closes it completely
synth-va-param-frelease = How fast the filter closes after the note is released (10 ms units, default 0). 0 keeps closing at the fdecay rate
synth-va-param-menv1_attack = Attack of general envelope 1 (10 ms units, 0 = instant). It has no destination of its own; pick it as a slot source with mod*_src = 9
synth-va-param-menv1_decay = Decay of general envelope 1 (10 ms units): how fast it approaches menv1_sustain
synth-va-param-menv1_sustain = Sustain of general envelope 1 (%, default 0)
synth-va-param-menv1_release = Release of general envelope 1 (10 ms units): how fast it returns to 0 after the note is released
synth-va-param-menv2_attack = Attack of general envelope 2 (10 ms units, 0 = instant). Pick it as a slot source with mod*_src = 10
synth-va-param-menv2_decay = Decay of general envelope 2 (10 ms units): how fast it approaches menv2_sustain
synth-va-param-menv2_sustain = Sustain of general envelope 2 (%, default 0)
synth-va-param-menv2_release = Release of general envelope 2 (10 ms units): how fast it returns to 0 after the note is released
synth-va-param-sync = Hard sync of the second oscillator (0 = off, 1 = on). The second oscillator's phase is reset once per period of the first oscillator's note pitch. Raise sync_pitch for a harmonically rich lead that can be swept
synth-va-param-sync_pitch = How far the second oscillator is raised while hard-synced (semitones, 0-48, default 0). Only has an effect when sync = 1. Can be modulated by LFO/slot destination 15
synth-va-param-ring = Ring modulation (%, default 0). How much of the second oscillator is replaced by its product with the first oscillator (metallic bells, growling leads). Pick osc2 and set the level with osc2_mix
synth-va-param-osc2_voices = Number of stacked second oscillators (1-7, default 1). 1 is the same as before. width spreads them left and right
synth-va-param-osc2_det = Pitch spread of the stacked second oscillators (0-100, default 30; same scale as detune)
synth-va-param-noise = Amount of noise layered on the oscillators (%, default 0). Goes through the filter and the volume envelope. Not applied to drums, and not stacked per note in chords. Can be modulated by LFO/slot destination 16
synth-va-param-noise_tone = Brightness of the noise layer (0-100, default 100). 100 is white noise; lower values are darker
synth-va-library-grand_piano = Additive (@16) grand piano: 32 partials, three unison strings, key thump and attack grain, soundboard resonance and velocity response. For a hall reverb, write rev_size=100 rev_pre=55 rev_damp=80 rev_low=60 in the song's opening #synth va
synth-va-library-phys_dulcimer = Hammered dulcimer on the physical-model string (@17): hammers strike thin metal strings about a seventh of the way along, and the upper partials sit slightly sharp for a metallic ring. Three slightly detuned strings are layered, one adding a bright plucked edge to the attack. The strike sounds centred, then the hall reverb spreads it left and right, and a short echo follows a sixteenth note later (the echo interval dly_steps is shared by the whole synth). The strike times are spread a little (hum_time) and a repeated note strikes the ringing string again (poly_restrike), so rolls overlap cleanly without dropouts. Each note drops a little right after the strike, then rings on; the damper pedal stays down, so released notes ring on and overlap (%pedal=0 cuts the ring)
synth-va-library-punch_kick = A short 808-style kick whose pitch snaps down at the start, for a hard attack
synth-va-library-dist_kick = A heavily distorted 808-style kick for hard styles
synth-va-library-syn_tom = An electronic synth tom: a sine wave whose pitch falls
synth-va-library-room_tom = A tom with added room reverb that rings a little longer
synth-va-library-trash_crash = A rough, shorter cymbal, distorted and band-limited
synth-va-library-china_crash = A sharp, china-style cymbal with the lows cut and some drive
synth-va-library-steel_drum = An FM steel drum with a bright, round metallic ring
synth-va-library-marimba = An FM marimba with a short, woody knock
synth-va-library-saw_riser = A supersaw rise whose filter opens over 4 bars from where it is called; a pitched riser
synth-va-library-impact_boom = A low 808 boom with drive and a long reverb; for the start of a section
synth-va-library-oo_voice = A voice-like "oo" vowel, round and soft
synth-va-library-choir_voice = A thick, choir-like voice stacking voices on an "oh" vowel
synth-va-param-fmode = Filter mode (0-1, default 0). 0 = state variable (ftype picks the kind; fslope 12/24 dB), 1 = ladder (24 dB/oct lowpass; resonance gets fat and nears self-oscillation; ftype and fslope are ignored)
synth-va-param-fdrive = Drive before the filter (0-100, default 0). Rounds the input to add harmonics; with the ladder it gives a thick acid sound
synth-va-param-f2 = Second filter (0-2, default 0). 0 = off, 1 = serial (runs the first filter's output through it), 2 = parallel (runs the same input through both and mixes half and half)
synth-va-param-f2_type = Kind of the second filter (0-3, default 0; same as ftype: 0 = lowpass, 1 = highpass, 2 = bandpass, 3 = notch)
synth-va-param-f2_cut = Cutoff offset of the second filter from the first (0-127, default 64 = same; same scale as cutoff). Above 64 is higher, below is lower
synth-va-param-step_n = Number of steps of the step modulator (1-16, default 8)
synth-va-param-step_rate = Length of one step in sixteenth notes (1-16, default 1). Follows the song tempo
synth-va-param-step_glide = Smoothing between steps (0-100, default 0). 0 keeps hard steps; higher moves to the next value more slowly
synth-va-param-stp1 = Value of step 1 of the step modulator (0-100, default 0). Used as slot source 11
synth-va-param-stp2 = Value of step 2 of the step modulator (0-100, default 0). Used as slot source 11
synth-va-param-stp3 = Value of step 3 of the step modulator (0-100, default 0). Used as slot source 11
synth-va-param-stp4 = Value of step 4 of the step modulator (0-100, default 0). Used as slot source 11
synth-va-param-stp5 = Value of step 5 of the step modulator (0-100, default 0). Used as slot source 11
synth-va-param-stp6 = Value of step 6 of the step modulator (0-100, default 0). Used as slot source 11
synth-va-param-stp7 = Value of step 7 of the step modulator (0-100, default 0). Used as slot source 11
synth-va-param-stp8 = Value of step 8 of the step modulator (0-100, default 0). Used as slot source 11
synth-va-param-stp9 = Value of step 9 of the step modulator (0-100, default 0). Used as slot source 11
synth-va-param-stp10 = Value of step 10 of the step modulator (0-100, default 0). Used as slot source 11
synth-va-param-stp11 = Value of step 11 of the step modulator (0-100, default 0). Used as slot source 11
synth-va-param-stp12 = Value of step 12 of the step modulator (0-100, default 0). Used as slot source 11
synth-va-param-stp13 = Value of step 13 of the step modulator (0-100, default 0). Used as slot source 11
synth-va-param-stp14 = Value of step 14 of the step modulator (0-100, default 0). Used as slot source 11
synth-va-param-stp15 = Value of step 15 of the step modulator (0-100, default 0). Used as slot source 11
synth-va-param-stp16 = Value of step 16 of the step modulator (0-100, default 0). Used as slot source 11
synth-va-param-mseg_l1 = Target level of segment 1 of the multi-segment envelope (0-100, default 100). Used as slot source 12
synth-va-param-mseg_t1 = Time of segment 1 of the multi-segment envelope (10 ms units, 0-255, default 10). 0 jumps to the target
synth-va-param-mseg_l2 = Target level of segment 2 of the multi-segment envelope (0-100, default 60). Used as slot source 12
synth-va-param-mseg_t2 = Time of segment 2 of the multi-segment envelope (10 ms units, 0-255, default 10). 0 jumps to the target
synth-va-param-mseg_l3 = Target level of segment 3 of the multi-segment envelope (0-100, default 60). Used as slot source 12
synth-va-param-mseg_t3 = Time of segment 3 of the multi-segment envelope (10 ms units, 0-255, default 10). 0 jumps to the target
synth-va-param-mseg_l4 = Target level of segment 4 of the multi-segment envelope (0-100, default 0). Used as slot source 12
synth-va-param-mseg_t4 = Time of segment 4 of the multi-segment envelope (10 ms units, 0-255, default 10). 0 jumps to the target
synth-va-param-mseg_loop = Loop the multi-segment envelope (0-1, default 0). 1 returns to the first segment after the last; 0 holds the last value
synth-va-param-hpf_key = How much the high-pass (hpf) follows the pitch of the note (0-100, default 0). The hpf value is the frequency when C4 is played; 100 follows the pitch 1:1 (doubles one octave up), 0 keeps it fixed. A chord follows the first note written
synth-va-param-uni_blend = Balance between the centre voice and the outer voices of the supersaw (0-100, default 50). 50 is unchanged; higher makes the centre louder so the core of the note stands out, lower shrinks the centre and leaves only the spread
synth-va-param-uni_curve = Shape of the supersaw detune spread (0-100, default 50). 50 is unchanged; higher packs the voices tightly near the centre and spreads the outer ones, lower evens them out. The widest offset is still set by detune
synth-va-param-uni_drift = Slow pitch wander of each supersaw voice (0-100, default 0). 100 is +-12 cents. Removes the static, rigid feel of a held note
synth-va-param-phase_mode = Starting phase of the supersaw and the superpulse on each note (0-2, default 0). 0 is a fixed phase (the same every time), 1 varies per note (the same song always sounds the same), 2 is the phase of an oscillator that kept running while silent (free-run)
synth-va-param-lay_of = Parent of a layer track (parent track number + 1; 0 means not a layer). Written by the compiler when you select `@layer2` or `@layer3`; do not write it by hand
synth-va-param-lay_level = Layer volume (0-100%, default 100)
synth-va-param-lay_pan = Layer stereo position (0-100, default 50 = center), applied before the parent pan
synth-va-param-lay_semi = Layer pitch (0-96 semitones, default 48 = no shift)
synth-va-param-lay_cent = Layer fine tuning (0-100, default 50 = no shift, ±50 cents)
synth-va-param-lay_key_lo = Lowest key that plays the layer (0-127, default 0). Key split
synth-va-param-lay_key_hi = Highest key that plays the layer (0-127, default 127)
synth-va-param-lay_vel_lo = Lowest velocity (`v`) that plays the layer (0-15, default 0). Velocity switching
synth-va-param-lay_vel_hi = Highest velocity (`v`) that plays the layer (0-15, default 15)
synth-va-param-lay_fade = Width at the edges of the ranges where the layer fades out (0-100%, default 0 = hard switch). Higher values crossfade with the neighbouring layer
synth-va-param-lay_delay = Start delay of the layer (0-255 ms, default 0). Offsets an attack layer from a body layer
synth-va-param-poly_voices = Number of notes that can sound at once with polyphony (`%poly=1`) (8-32, default 16). Raise it to 20-32 when earlier notes die too early in pads with long tails, with the pedal or with layered timbres; lower it to make the track lighter
synth-va-param-poly_restrike = When set to 1, striking the same key again reuses the note of that key that is still sounding (default 0). On the physical-model string (@17) this strikes the ringing string again, so rolls and repeated notes do not use up the voices and earlier notes are not cut off
synth-va-param-macro1 = Macro knob 1 (0-100, default 0). Moves the destinations `mc1_dst1` to `mc1_dst3` by their amounts `mc1_amt1` to `mc1_amt3`. Also copied to the layers
synth-va-param-mc1_dst1 = Destination 1 of macro knob 1 (same numbers as `lfo_dest`, default 0)
synth-va-param-mc1_amt1 = Amount 1 of macro knob 1 (0-200, default 100 = none; below 100 is inverted)
synth-va-param-mc1_dst2 = Destination 2 of macro knob 1 (same numbers as `lfo_dest`, default 0)
synth-va-param-mc1_amt2 = Amount 2 of macro knob 1 (0-200, default 100 = none; below 100 is inverted)
synth-va-param-mc1_dst3 = Destination 3 of macro knob 1 (same numbers as `lfo_dest`, default 0)
synth-va-param-mc1_amt3 = Amount 3 of macro knob 1 (0-200, default 100 = none; below 100 is inverted)
synth-va-param-macro2 = Macro knob 2 (0-100, default 0). Moves the destinations `mc2_dst1` to `mc2_dst3` by their amounts `mc2_amt1` to `mc2_amt3`. Also copied to the layers
synth-va-param-mc2_dst1 = Destination 1 of macro knob 2 (same numbers as `lfo_dest`, default 0)
synth-va-param-mc2_amt1 = Amount 1 of macro knob 2 (0-200, default 100 = none; below 100 is inverted)
synth-va-param-mc2_dst2 = Destination 2 of macro knob 2 (same numbers as `lfo_dest`, default 0)
synth-va-param-mc2_amt2 = Amount 2 of macro knob 2 (0-200, default 100 = none; below 100 is inverted)
synth-va-param-mc2_dst3 = Destination 3 of macro knob 2 (same numbers as `lfo_dest`, default 0)
synth-va-param-mc2_amt3 = Amount 3 of macro knob 2 (0-200, default 100 = none; below 100 is inverted)
synth-va-param-macro3 = Macro knob 3 (0-100, default 0). Moves the destinations `mc3_dst1` to `mc3_dst3` by their amounts `mc3_amt1` to `mc3_amt3`. Also copied to the layers
synth-va-param-mc3_dst1 = Destination 1 of macro knob 3 (same numbers as `lfo_dest`, default 0)
synth-va-param-mc3_amt1 = Amount 1 of macro knob 3 (0-200, default 100 = none; below 100 is inverted)
synth-va-param-mc3_dst2 = Destination 2 of macro knob 3 (same numbers as `lfo_dest`, default 0)
synth-va-param-mc3_amt2 = Amount 2 of macro knob 3 (0-200, default 100 = none; below 100 is inverted)
synth-va-param-mc3_dst3 = Destination 3 of macro knob 3 (same numbers as `lfo_dest`, default 0)
synth-va-param-mc3_amt3 = Amount 3 of macro knob 3 (0-200, default 100 = none; below 100 is inverted)
synth-va-param-step_key = 1 restarts the step modulation from the first step at every new note (0-1, default 0 = keep running with the song)
synth-va-param-smp_end = Sampler end position (0-100%, default 100 = to the end). With a value below 100 only the span from smp_start to smp_end plays (a slice; looping stays inside it), with a 1 ms fade at the end
synth-va-param-wt_slot = Slot of the imported table played with %wt=9 (0-7, the number given to #wavetable). An empty slot is silent
synth-va-param-str_decay = Time for the low range of the physical-model string (@17) to fall by 60 dB (0-255; 0 is 0.1 s and every 32 doubles it, 140 is about 2 s). The same time at any pitch
synth-va-param-str_damp = How slowly the high range (5 kHz) of the physical-model string (@17) decays (0-100; 100 is as fast as the low range, every 12.5 lower makes the highs fade twice as fast). Lower is rounder, like nylon or old strings
synth-va-param-str_hard = Hardness of the pluck on the physical-model string (@17) (0-100; lower is soft like a fingertip, higher is bright like a pick)
synth-va-param-str_pos = Pluck position on the physical-model string (@17) (0-100; 0 is right by the bridge = hard and thin, 100 is the middle = round. Partials with a node at that point disappear)
synth-va-param-timp_mallet = Mallet hardness of the timpani (@19), 0–100. Softer is rounder; harder is brighter with a sharper edge
synth-va-param-timp_pos = Where the timpani (@19) is struck (distance from the rim, 0–100%). Closer to the centre gives a bigger low thump and a less clear pitch
synth-va-param-timp_thump = Amount of the low thump at the stroke of the timpani (@19), 0–100
synth-va-param-timp_damp = Hand damping of the timpani (@19), 0–100. Larger makes the ring die away sooner
synth-va-param-brass = Brassiness (0-100). The harder it is blown, the faster high harmonics grow (the wave steepens and the filter opens): the "blare" of ff. 0 leaves the sound as it is
synth-va-param-brass_curve = How brassiness grows (10-40, in steps of 0.1 as a power; 25 is the 2.5th power). Larger works only when blown fully
synth-va-param-brass_lag = Delay of the brightness following the blowing strength (0-100, about 1-120 ms): the attack where brightness comes just after the level. Faster when blown harder
synth-va-param-fall = Pitch after release (semitones, 24 = none). Below 24 is a fall (drops down), above 24 a doit (scoops up)
synth-va-param-fall_time = Time of the fall or doit (in 10 ms)
synth-va-param-fall_curve = How much the fall or doit speeds up at the end (0-100; 0 is a straight line)
synth-va-param-fall_fade = How much the level drops during the fall or doit (0-100)
synth-va-param-bmute = Brass mute (0 = none, 1 = straight, 2 = cup, 3 = harmon, 4 = plunger)
synth-va-param-bmute_open = Opening of the mute (0-100). With plunger and harmon the resonance moves (wah)
synth-va-param-bmute_amt = Strength of the mute (0-100)
synth-va-param-flutter = Flutter tonguing (0-100): a fast trembling of the level
synth-va-param-flutter_rate = Speed of the flutter (10-40 Hz)
synth-va-param-growl = Growl (0-100): adds a rough sound an octave below and irregular wobble
synth-va-param-ens = Number of ensemble players (1-8, 1 = none). Plays one note as that many voices, with each player's start, pitch, vibrato, brightness and position a little different (2 or more plays polyphonically)
synth-va-param-ens_time = Largest start offset between players (0-60 ms). Changes per note; the first player (the principal) stays on time
synth-va-param-ens_pitch = Each player's pitch habit (0-30 cents, fixed per player)
synth-va-param-ens_jitter = Pitch wobble per note (0-20 cents)
synth-va-param-ens_vib = How much the vibrato differs between players (0-100): depth differences and a slow wander per player
synth-va-param-ens_tone = How much the brightness differs between players (0-100)
synth-va-param-ens_spread = How widely the players are spread left and right (0-100)
synth-va-param-str_exc = How the physical-model string (@17) is played (0 pick = a bright burst of noise, 1 finger = a round triangle shape peaking at the pluck position, 2 hammer = struck with a short bump)
synth-va-param-str_vel = How much softer the physical-model string (@17) is played at lower velocity (v) (0-100; 0 is the same hardness at any velocity)
synth-va-param-str_inh = Inharmonicity of the physical-model string (@17) (0-100; the stiffness of the string. Higher values stretch the upper partials slightly sharp, giving the tension of a piano, metal strings or a low bass. The fundamental stays in tune)
synth-va-param-str_beat = Offset of the second vibration plane of the physical-model string (@17) (0-100, 1 cent per 20). 0 uses one plane only. Higher values give a two-stage decay and a slow beat
synth-va-param-str_key = How the decay of the physical-model string (@17) changes with pitch (0-100; 0 is the same time at any pitch, 50 halves it per octave above C4)
synth-va-param-body_type = Kind of body resonance (body) (0 violin family, 1 acoustic guitar, 2 soundboard = piano or harp)
synth-va-param-glide = Time to slide from the previous pitch when a tied note (&) changes pitch (milliseconds). 0 = jump. For the note changes of strings and voice (about 30-80)
synth-va-param-glide_dip = How far the bow eases off for a moment when a tied note (&) changes pitch (dB). 0 = off. The volume and brightness drop for about 70 ms and come back, which blends the change (about 4-6)
synth-va-param-bow_pos = Where the bow crosses the string (% of the string length, 0 = off). The harmonics at multiples of that point get weaker, so the harmonics become uneven. About 8-13 for a violin
synth-va-param-bow_drift = Slow wavering of the bow pressure (0-100). The volume, brightness and pitch waver a little and irregularly at a few Hz (about ±1.6 dB and ±8 cents at 100). Adds no noise
synth-va-param-vbody = Detailed body resonance of bowed strings (0-100). 32 sharp resonances with a hump at 2-3.5 kHz and a falling top bring the harmonics close to a real violin. Change the size with body_shift
synth-va-param-symp = Sympathetic strings (0-100). The open strings that are not played start to ring on matching harmonics (tuned by body_shift: violin, viola, cello, double bass)
synth-va-param-tube_mode = How the noise-driven tube (@18) is made (1 bore and jet = for flute and shakuhachi, 0 resonator bank = for sand- or wind-like resonances). Each design reads only its own parameters
synth-va-param-tube_breath = Amount of breath for bore and jet (@18 with tube_mode 1) (0-100; shakes the blowing pressure and adds breath leaking at the embouchure)
synth-va-param-tube_q = Sharpness of the resonances of the resonator bank (@18 with tube_mode 0) (0-100; higher gathers around the pitch, lower is breathier)
synth-va-param-tube_odd = Odd partials only for the resonator bank (@18 with tube_mode 0) (1 = the hollow sound of a closed tube)
synth-va-param-tube_jet = Length ratio of the air jet for bore and jet (@18 with tube_mode 1) (0-100; larger values can jump to a higher register)
synth-va-param-tube_blow = Blowing strength for bore and jet (@18 with tube_mode 1) (0-100; weak gives more breath, strong a clear tone)
synth-va-param-tube_air = Amount of air that does not go through the resonances, for the resonator bank (@18 with tube_mode 0) (0-100)
synth-va-param-tube_dark = How dark the reflection at the end of the bore is, for bore and jet (@18 with tube_mode 1) (0-100; higher is rounder and softer)
synth-va-param-reed_mode = How the reed (@26) is made (0 = pipe and reed: bagpipe, shawm; 1 = free reed: accordion, concertina)
synth-va-param-reed_bore = Bore shape for pipe and reed (@26 with reed_mode 0) (0 = conical: all partials; 1 = cylindrical: strong odd partials)
synth-va-param-reed_press = Blowing pressure of the reed (@26) (0-100; higher is louder and sharper)
synth-va-param-reed_stiff = Stiffness of the reed (@26) (0-100; higher keeps it closed longer, for a buzzier sound)
synth-va-param-reed_breath = Turbulence noise in the flow through the reed (@26) (0-100)
synth-va-param-reed_wobble = Slow wobble of pressure and pitch, and the spread of pressure between notes, for the reed (@26) (0-100; the bag, bellows or player's breath)
synth-va-param-reed_dark = How dark the bore losses or the free reed's chamber are (@26) (0-100; higher is rounder)
synth-va-param-vel_tone = How much the volume (v) changes the brightness of the note (0-100, default 0). It means the same thing for every kind of sound: the lower v is below 15, the softer the tone (FM: modulation depth; additive: harmonic tilt; strings: pick hardness and filter; others: the filter). v15 is unchanged
synth-va-param-vel_amp = How much the volume (v) changes the loudness of the note (%, 0-200, default 100). At 100 one step of v is 1.5 dB, at 50 half of that, at 200 twice, and at 0 the loudness does not follow v. The loudness at v12 is unchanged
synth-va-param-tone_bright = Brightness of the whole tone (0-200, default 100). Higher is brighter, lower is rounder. It works the same way in every tone, however the sound is made (filter, FM, additive, string and so on)
synth-va-param-tone_len = How long a note takes to die away (%, 10-400, default 100). 50 is half, 200 is twice. It scales the decay and release times and means the same in every tone, however the sound is made
synth-va-param-acurve = Curve of the attack of the amplitude envelope (0-100, default 50 = straight). Lower is convex (rises at once and settles slowly, analog-like); higher is concave (starts slowly and rises sharply at the end). The attack time does not change
synth-va-param-dcurve = Curve of the decay of the amplitude envelope (0-100, default 50 = the usual exponential shape). 0 is a straight line; higher drops faster at first and leaves a longer tail. The decay time does not change
synth-va-param-rcurve = Curve of the release of the amplitude envelope (0-100, default 50 = the usual exponential shape). 0 is a straight line; higher drops faster at first and leaves a longer tail. The release time does not change
synth-va-param-facurve = Curve of the attack of the filter envelope (read like acurve, default 50)
synth-va-param-fdcurve = Curve of the decay of the filter envelope (read like dcurve, default 50)
synth-va-param-frcurve = Curve of the release of the filter envelope (read like rcurve, default 50; unused while frelease is 0)
synth-va-param-menv1_acurve = Curve of the attack of general envelope 1 (read like acurve, default 50)
synth-va-param-menv1_dcurve = Curve of the decay of general envelope 1 (read like dcurve, default 50)
synth-va-param-menv1_rcurve = Curve of the release of general envelope 1 (read like rcurve, default 50)
synth-va-param-menv2_acurve = Curve of the attack of general envelope 2 (read like acurve, default 50)
synth-va-param-menv2_dcurve = Curve of the decay of general envelope 2 (read like dcurve, default 50)
synth-va-param-menv2_rcurve = Curve of the release of general envelope 2 (read like rcurve, default 50)
synth-va-param-lfo_phase = LFO start position (percent of a cycle). With lfo_key 1 from the start of each note, with 0 from the start of the song
synth-va-param-lfo2_phase = LFO2 start position (percent of a cycle)
synth-va-param-lfo_once = 1 = run the LFO only once (stops after one cycle and holds the last value; use it like an envelope)
synth-va-param-lfo2_once = 1 = run LFO2 only once
synth-va-param-fdrive_os = Compute the pre-filter drive (fdrive) at twice the rate (1). Reduces aliasing. Adds about 15 samples of delay
synth-va-param-choke = Drum choke group (0 = off). When a drum on a track in the same group is hit, the others still sounding stop in about 10 ms (cut an open hat with a closed one)
synth-va-tonefile-wind-1 = va tone library: wind (#include "@va/wind"). Irish and Celtic whistles, pipes and bellows instruments. Use with ornaments (`(e)d4`, `d4:cut`, `d4.:roll`)
synth-va-tonefile-celtic-1 = Includes the kinds of the va tone library that hold Irish, Celtic and fantasy instruments (#include "@va/celtic")
synth-va-library-tin_whistle = Tin whistle on the noise-blown tube (@18). A bright, breathy high whistle with light vibrato. For fast melodies around o5–o6 with cuts and rolls
synth-va-library-low_whistle = Low whistle on the noise-blown tube (@18). A dark, breathy tone with deeper vibrato. For slow airs around o4–o5
synth-va-library-recorder = Recorder on the noise-blown tube (@18). Little breath, plain and without vibrato. For early-music and medieval melodies
synth-va-library-uilleann_pipes = Uilleann pipes style chanter (sawtooth with an "o"-like formant). A soft, sweet reed. Layer pipe_drone on another track for the drones
synth-va-library-bagpipe = Highland bagpipe style chanter (sawtooth with an "i"-like formant and drive). A bright, piercing reed without dynamics. Layer pipe_drone on another track for the drones
synth-va-library-pipe_drone = Pipe drone. A dark sawtooth that rises slowly and spreads left and right. Hold the tonic and fifth on another track (such as `'d >d'1`)
synth-va-library-accordion = Accordion (musette). Two square waves about 15 cents apart with a little bellows wobble. Plays chords too
synth-va-library-concertina = Concertina. A brighter, lighter bellows tone than the accordion, with a smaller detune. For jig and reel melodies
synth-va-library-irish_fiddle = Irish fiddle. Brighter than the violin, with bow grit and almost no vibrato. For fast reels and rolls
synth-va-library-hurdy_gurdy = Hurdy-gurdy style. A nasal string bowed continuously by a wheel, without vibrato. Layer pipe_drone or similar on another track for the drones
synth-va-library-celtic_harp = Wire-strung Celtic harp on the physical-model string (@17). Bright finger plucks ring long, with sympathetic strings
synth-va-library-bouzouki = Irish bouzouki on the physical-model string (@17). Metallic picked double courses (a slightly detuned layer). For rhythmic accompaniment
synth-va-library-mandolin = Mandolin on the physical-model string (@17). High, short picked double courses. Play tremolo with a roll such as `c4:32`
synth-va-library-lute = Lute on the physical-model string (@17). Round, soft finger-plucked gut double courses. For early-music and medieval accompaniment
synth-va-library-bodhran = Bodhrán (frame drum) made with the timpani (@19). A dry, low membrane struck with a hard tipper. The pitch sets the skin tension (around o2)

# Tones added so every instrument has variations (listed in tones/va/instruments.txt). Keys are synth-va-library-<name>
synth-va-library-sync_lead = Screaming hard-sync lead
synth-va-library-ladder_lead = Fat, gliding mono analog lead for prog
synth-va-library-sine_lead = Gliding sine lead for G-funk
synth-va-library-theremin = Theremin that slides between notes, for ghosts and aliens
synth-va-library-pwm_lead = Thick analog lead with moving pulse width
synth-va-library-acid_lead = Distorted, squealing acid lead
synth-va-library-hoover_lead = Rave hoover lead
synth-va-library-festival_lead = Huge festival supersaw lead
synth-va-library-soft_super_lead = Soft-edged supersaw lead for wistful melodies
synth-va-library-future_lead = Scooping, wobbling future bass lead
synth-va-library-pulse_12_lead = Thin 12.5% pulse for 8-bit melodies
synth-va-library-pulse_50_lead = 50% pulse chip lead with a short echo
synth-va-library-crush_lead = Gritty bit-crushed lead
synth-va-library-arcade_fm_lead = Bright arcade-style FM lead
synth-va-library-soft_fm_lead = Soft, woodwind-like FM lead
synth-va-library-dist_lead = Aggressive distorted lead for battle themes
synth-va-library-formant_lead = Wavetable lead with moving vowels
synth-va-library-digital_lead = Hard, cold digital wavetable lead
synth-va-library-soft_hoover_lead = Soft-edged hoover lead for wistful rave melodies
synth-va-library-nylon_guitar = Finger-picked nylon guitar for bossa nova and quiet villages
synth-va-library-steel_guitar = Picked steel-string acoustic guitar
synth-va-library-strum_guitar = Acoustic guitar with trimmed lows for strummed backing
synth-va-library-twelve_string = Twelve-string guitar with octave courses
synth-va-library-jazz_guitar = Round hollow-body jazz guitar
synth-va-library-chime_guitar = Chiming clean guitar with chorus
synth-va-library-funk_guitar = Tight, compressed guitar for funk cutting
synth-va-library-tremolo_guitar = Wide-open tremolo guitar with springy reverb
synth-va-library-crunch_guitar = Lightly overdriven rock rhythm guitar
synth-va-library-metal_guitar = Scooped, heavy metal guitar for power chords
synth-va-library-lead_guitar = Singing lead guitar whose feedback blooms on held notes
synth-va-library-fuzz_guitar = Squashed fuzz guitar for psych and garage
synth-va-library-wah_guitar = Guitar with a tempo-synced wah
synth-va-library-concert_harp = Orchestral harp in a hall, good for glissandi
synth-va-library-mute_harp = Short harp plucked near the soundboard and damped
synth-va-library-sitar = Sitar with a buzzing bridge and ringing sympathetic strings
synth-va-library-soft_sitar = Gentler, meditative sitar
synth-va-library-banjo = Bright, short banjo with a skin head
synth-va-library-ukulele = Small-bodied ukulele for islands and daily life
synth-va-library-shamisen = Shamisen with the plectrum hitting the skin, for festivals and period pieces
synth-va-library-soft_koto = Soft koto plucked with the fingertips
synth-va-library-guzheng = Metal-strung guzheng for flowing Chinese-style melodies
synth-va-library-pipa = Sharp, fingernail-plucked pipa for tense, fast lines
synth-va-library-oud = Deep-bodied oud for deserts and bazaars
synth-va-library-santur = Santur struck with light mallets, shimmering as notes overlap
synth-va-library-section_pizzicato = Ensemble pizzicato for sneaking and comic scenes
synth-va-library-snap_pizzicato = Hard snap pizzicato with the string slapping the fingerboard
synth-va-library-soft_pluck = Round, sine-based pluck for quiet arpeggios
synth-va-library-super_pluck = Bright supersaw pluck for EDM chords
synth-va-library-acid_pluck = Squelchy, resonant acid pluck
synth-va-library-fm_pluck = Hard, woody FM pluck
synth-va-library-glass_pluck = Thin, glassy wavetable pluck
synth-va-library-chip_pluck = Narrow-pulse chip pluck for fast arpeggios
synth-va-library-comb_pluck = Bright electronic pluck made only from the resonance of a sharply struck string
synth-va-library-soft_bouzouki = Soft, finger-plucked bouzouki for quiet backing
synth-va-library-tremolo_mandolin = Tremolo mandolin for waterside towns and love scenes
synth-va-library-bright_lute = Nail-plucked lute with a clear edge, for taverns and bards
synth-va-library-soft_banjo = Round, old-time banjo played with bare fingers
synth-va-library-strum_ukulele = Bright ukulele for strumming
synth-va-library-soft_shamisen = Quiet, lyrical shamisen for tea houses and rain
synth-va-library-soft_pipa = Quiet pipa for moonlit scenes
synth-va-library-bright_oud = Bright, hard-picked oud for dance melodies
synth-va-library-soft_santur = Soft santur with cloth-wrapped mallets
synth-va-library-warm_pad = Warm analog pad that fits any track
synth-va-library-sweep_pad = Pad with a slow filter sweep
synth-va-library-phase_pad = 70s cosmic pad swirling through a phaser
synth-va-library-sine_pad = Quiet sine-only pad for meditation and underwater scenes
synth-va-library-dark_pad = Low, murky pad for caves and dungeons
synth-va-library-horror_pad = Dissonant, drifting pad for horror
synth-va-library-drone_pad = Heavy, resonating drone in constant motion
synth-va-library-choir_pad = Voice-like pad with drifting vowels
synth-va-library-ooh_pad = Round "ooh" voice pad
synth-va-library-string_pad = Synth pad that can stand in for strings
synth-va-library-octave_string_pad = Bright, octave-stacked string-machine pad
synth-va-library-glass_pad = Clear, glassy pad for ice and crystal
synth-va-library-fm_pad = Soft FM pad in an 80s digital synth style
synth-va-library-lofi_pad = Tape-warped lo-fi pad
synth-va-library-space_pad = Pad drifting through deep space
synth-va-library-shimmer_pad = Heavenly pad with an ever-rising shimmer reverb
synth-va-library-pulse_pad = Pad pulsing in eighth notes
synth-va-library-step_pad = Rhythmic pad with a step-sequenced filter
synth-va-library-house_stab = Short deep-house chord stab
synth-va-library-rave_stab = Raw rave chord hit
synth-va-library-dub_stab = Dub techno chord fading into tape echo
synth-va-library-orchestra_hit = Full orchestra hit
synth-va-library-lofi_orchestra_hit = Crunchy 80s sampler orchestra hit
synth-va-library-piano_stab = Short, chopped house piano chord
synth-va-library-organ_stab = Garage and house organ chord
synth-va-library-super_chord = Wall-of-sound supersaw chord
synth-va-library-soft_chord = Soft-edged supersaw chord for chill tracks
synth-va-library-chip_chord = Pulse-wave chip chord
synth-va-library-soft_chip_chord = Rounded chip chord for town and inn themes
synth-va-library-glockenspiel = Glockenspiel with hard mallets, for outlining melodies
synth-va-library-soft_glockenspiel = Glockenspiel with soft mallets, for lullabies and snow scenes
synth-va-library-celesta = Celesta for magic and night scenes
synth-va-library-bright_celesta = Sparkling celesta with stronger upper partials
synth-va-library-vibraphone = Vibraphone with its motor running, for jazz and lounge
synth-va-library-dry_vibraphone = Short, motor-off vibraphone with the damper on
synth-va-library-bowed_vibraphone = Long, bowed-style vibraphone for quiet tension
synth-va-library-tubular_bells = Tubular bells for ceremonies and the passing of time
synth-va-library-church_bell = Large church bell with its minor-third hum
synth-va-library-hand_bell = Hand bells for winter and chapel scenes
synth-va-library-gamelan = Bronze gamelan with beating paired bars, for tropical temples
synth-va-library-wind_chime = High metallic chimes that scatter through a delay
synth-va-library-crystal_bell = Crystal bell whose reverb shimmers upward
synth-va-library-chip_bell = Chip-style square bell for pickups and town themes
synth-va-library-analog_bell = Clangy analog bell made with ring modulation
synth-va-library-kalimba = Thumb-plucked kalimba, round and short, for forests and villages
synth-va-library-buzz_kalimba = African-style kalimba with buzzing rattles
synth-va-library-old_music_box = Worn, warbling music box for abandoned houses and memories
synth-va-library-bright_piano = Bright grand piano with a clear attack; cuts through pop and rock mixes
synth-va-library-felt_piano = Soft felt piano with close key noise
synth-va-library-upright_piano = Upright piano with a boxy body, slight detuning and a shorter ring
synth-va-library-honkytonk_piano = Detuned honky-tonk saloon piano for ragtime and comic scenes
synth-va-library-lofi_piano = Lo-fi piano as if recorded on old tape, rolled off and gently wobbling
synth-va-library-cinematic_piano = Dark, long-ringing piano in a large hall for underscore
synth-va-library-electric_grand = Electric grand with string pickups, for 80s ballads
synth-va-library-house_piano = Hard, compressed digital piano for house chord stabs
synth-va-library-tine_epiano = Tine electric piano with stereo tremolo
synth-va-library-bark_epiano = Electric piano that barks when played hard, for funk and soul
synth-va-library-reed_epiano = Reed electric piano with a nasal tone and amplitude tremolo
synth-va-library-glass_epiano = Glassy 80s digital electric piano
synth-va-library-phase_epiano = Slowly phasing electric piano for neo-soul and ambient
synth-va-library-lofi_epiano = Muffled, gritty lo-fi electric piano for lofi hip hop
synth-va-library-jazz_organ = Jazz organ: three drawbars with key percussion through a slow rotary speaker
synth-va-library-rock_organ = Overdriven rock organ with a fast rotary speaker
synth-va-library-gospel_organ = Shimmering gospel organ with the lowest and highest drawbars out
synth-va-library-click_organ = Snappy organ with strong key percussion, also for house riffs
synth-va-library-combo_organ = 60s transistor combo organ, thin and bright with fast vibrato
synth-va-library-pipe_organ = Full pipe organ in a cathedral, for grand scenes and final bosses
synth-va-library-flute_organ = Quiet pipe organ with flute stops only, for prayer and memory scenes
synth-va-library-reed_organ = Plain, foot-pumped reed organ (harmonium)
synth-va-library-funk_clav = Struck-string clavinet for tight funk comping
synth-va-library-wah_clav = Clavinet through a tempo-synced wah
synth-va-library-mute_clav = Short muted clavinet that works like percussion
synth-va-library-harpsichord = Plucked harpsichord for baroque pieces and old castles
synth-va-library-grand_harpsichord = Brilliant harpsichord with a second set of strings an octave up
synth-va-library-lute_harpsichord = Soft harpsichord with the buff stop engaged
synth-va-library-toy_piano = Toy piano with small metal rods
synth-va-library-music_keys = Plain square-wave poly synth keys for chord backing
synth-va-library-bell_keys = Digital keys with a bell tail for dreamy scenes
synth-va-library-soft_dulcimer = Soft hammered dulcimer with leather-covered hammers
synth-va-library-bright_toy_piano = Clangy, slightly eerie toy piano
synth-va-library-eh_voice = Solo voice singing "eh" for melodies
synth-va-library-soprano_voice = Operatic soprano for cathedrals and tragedy
synth-va-library-hum_voice = Closed-mouth humming for lullabies and memories
synth-va-library-ooh_choir = Soft choir singing "ooh"
synth-va-library-aah_choir = Large mixed choir singing "aah"
synth-va-library-dark_choir = Heavy low male choir for dark lords and rituals
synth-va-library-boys_choir = Pure boys' choir with little vibrato
synth-va-library-stab_choir = Short shouted choir hit
synth-va-library-talk_synth = Talking synth whose vowel moves with the beat
synth-va-library-airy_voice = Fairy-like voice dissolving into air and reverb
synth-va-library-contrabass = Bowed double bass for low lines and heavy support
synth-va-library-mute_violin = Muted violin, dark and whispering
synth-va-library-solo_violin_expr = Singing solo violin with deep vibrato
synth-va-library-tremolo_violin = Tremolo violin for unease and urgency
synth-va-library-spiccato_violin = Bouncing, short spiccato violin
synth-va-library-solo_cello_expr = Singing solo cello with deep vibrato
synth-va-library-pluck_cello = Finger-plucked cello for jazzy low lines
synth-va-library-mute_viola = Muted viola for dark inner voices
synth-va-library-legato_strings = Smooth string ensemble for both melody and chords
synth-va-library-spiccato_strings = Short spiccato string ensemble for chase and battle rhythms
synth-va-library-tremolo_strings = Tremolo string ensemble for lurking danger
synth-va-library-mute_strings = Muted string ensemble for a quiet, warm background
synth-va-library-low_strings = Heavy low strings: cellos doubled by basses
synth-va-library-marcato_strings = Accented string ensemble for heroic themes
synth-va-library-chamber_strings = Small, intimate chamber strings
synth-va-library-tape_strings = Tape-replay keyboard strings in a 70s prog style
synth-va-library-machine_strings = 70s string machine thickened with chorus
synth-va-library-soft_hurdy_gurdy = Dark, gently cranked hurdy-gurdy
synth-va-library-spiccato_contrabass = Short, bouncing double bass for low battle ostinatos
synth-va-library-bright_trumpet = Piercing solo trumpet for fanfares
synth-va-library-flugelhorn = Round, mellow flugelhorn for sunsets and ballads
synth-va-library-cup_trumpet = Cup-muted trumpet, soft and distant
synth-va-library-straight_trumpet = Straight-muted trumpet, thin and sharp
synth-va-library-hard_horn = Horn blown hard and brassy, for heroes and the hunt
synth-va-library-mute_horn = Distant, muted horn for fog and unease
synth-va-library-bass_trombone = Broad bass trombone for the low end
synth-va-library-soft_trombone = Soft, singing trombone
synth-va-library-hard_tuba = Punchy tuba for marches and big lumbering foes
synth-va-library-power_brass = Huge, layered brass ensemble for final battles and trailers
synth-va-library-soft_brass_ens = Soft brass chorale for solemn backgrounds
synth-va-library-stab_brass = Short, sharp brass hits for funk and big band
synth-va-library-swell_brass = Slowly swelling brass for building transitions
synth-va-library-synth_brass = 80s analog poly synth brass
synth-va-library-warm_synth_brass = Warm, slowly opening synth brass for neon sci-fi nights
synth-va-library-super_brass = Big supersaw synth brass
synth-va-library-fm_brass = Hard, metallic FM brass in a 16-bit console style
synth-va-library-bright_flugelhorn = Flugelhorn pushed a little harder, for jazz melodies
synth-va-library-concert_flute = Orchestral flute, clear with restrained breath
synth-va-library-breathy_flute = Whispering flute with lots of air
synth-va-library-piccolo = High, bright piccolo; use around o6
synth-va-library-flutter_flute = Flutter-tongued flute for eerie woods
synth-va-library-pan_flute = Pan flute with a puff on each note, for highlands and ruins
synth-va-library-shakuhachi = Shakuhachi with scooped attacks and deep vibrato
synth-va-library-shinobue = High, clear shinobue festival flute
synth-va-library-bansuri = Bamboo bansuri that glides between notes
synth-va-library-ocarina = Clay ocarina, plain and round, for adventure melodies
synth-va-library-whistling = Human whistling for desert duels and carefree travel
synth-va-library-soprano_recorder = Bright soprano recorder
synth-va-library-clarinet = Clarinet with a hollow, odd-harmonic tone
synth-va-library-soft_clarinet = Quiet, dark, round clarinet
synth-va-library-bass_clarinet = Low, prowling bass clarinet; use around o3
synth-va-library-oboe = Thin, plaintive oboe
synth-va-library-english_horn = English horn, darker than the oboe, for homesick scenes
synth-va-library-bassoon = Bassoon, comic or sad; use around o3
synth-va-library-soprano_sax = Smooth soprano sax for night cities and soft rock
synth-va-library-alto_sax = Solid alto sax for jazz and funk melodies
synth-va-library-tenor_sax = Broad, breathy tenor sax; use around o4
synth-va-library-growl_sax = Growling, raw sax for rock and roll
synth-va-library-baritone_sax = Barking baritone sax for riffs around o2 to o3
synth-va-library-harmonica = Harmonica with hand vibrato for travel and dusk
synth-va-library-blues_harp = Amplified, bent blues harp
synth-va-library-melodica = Melodica for easygoing towns and dub
synth-va-library-shawm = Loud shawm for bazaars and foreign armies
synth-va-library-duduk = Mournful, sliding duduk for deserts and loss
synth-va-library-woodwind_ens = Woodwind ensemble for pastoral chords
synth-va-library-breathy_pan_flute = Airy pan flute carrying across a valley
synth-va-library-soft_shakuhachi = Restrained, meditative shakuhachi
synth-va-library-soft_shinobue = Soft, airy shinobue for summer nights
synth-va-library-bright_bansuri = Bright, focused bansuri for lively melodies
synth-va-library-bass_ocarina = Large, breathy low ocarina for caves and ruins; use around o3 to o4
synth-va-library-soft_whistling = Breathy whistling from far away
synth-va-library-staccato_bassoon = Short, comic bassoon for sneaking and pranks
synth-va-library-dub_melodica = Dub melodica sinking into tape echo
synth-va-library-soft_shawm = Gentler indoor reed pipe for medieval courts
synth-va-library-bright_duduk = Tense, pleading duduk
synth-va-library-staccato_woodwinds = Short, light woodwind ensemble for critters and morning towns
synth-va-library-round_finger_bass = Round, thick finger bass for ballads and soul
synth-va-library-pick_bass = Hard picked bass for rock
synth-va-library-slap_bass = Thumb-slapped bass for funk and fusion
synth-va-library-mute_bass = Palm-muted, short bass for Motown-style lines
synth-va-library-fretless_bass = Singing, sliding fretless bass
synth-va-library-upright_bass = Plucked upright bass for jazz
synth-va-library-mute_upright_bass = Short, bouncy upright bass for swing and rockabilly
synth-va-library-acid_bass = Squelching acid bass
synth-va-library-ladder_bass = Fat analog bass through a ladder filter
synth-va-library-fm_bass = Hard, bouncy FM bass for 80s and 16-bit styles
synth-va-library-solid_fm_bass = Multi-operator FM bass with a defined attack
synth-va-library-organ_bass = 90s house organ bass
synth-va-library-hoover_bass = Roaring rave hoover bass
synth-va-library-growl_bass = Dubstep growl bass locked to the beat
synth-va-library-neuro_bass = Neuro bass with moving notches for drum and bass
synth-va-library-fold_bass = Metallic bass made by wavefolding a sine
synth-va-library-slide_808 = Sliding 808 bass for trap
synth-va-library-dist_808 = Distorted 808 bass that reads on small speakers
synth-va-library-triangle_bass = Triangle-wave console bass
synth-va-library-pulse_chip_bass = Pulse-wave chip bass
synth-va-library-dub_bass = Deep, round dub and reggae bass
synth-va-library-offbeat_bass = Bouncy offbeat trance bass
synth-va-library-psy_bass = Tight, short psytrance bass
synth-va-library-rock_kick = Acoustic rock kick with a clear beater
synth-va-library-jazz_kick = Small, round, open jazz kick
synth-va-library-orchestral_bass_drum = Orchestral bass drum rolling like distant thunder
synth-va-library-house_kick = Tight four-on-the-floor house kick
synth-va-library-techno_kick = Rumbling techno kick with a short room
synth-va-library-trance_kick = Trance kick with a sharp click
synth-va-library-hardstyle_kick = Hardstyle kick with a falling, heavily distorted body
synth-va-library-trap_kick = Trap kick with a long low tail and short knock
synth-va-library-lofi_kick = Dull, gritty lo-fi kick
synth-va-library-chip_kick = Chip-style pitch-drop kick
synth-va-library-rock_snare = Full-bodied rock snare
synth-va-library-tight_snare = Short, dry snare for funk
synth-va-library-brush_snare = Brushed snare for jazz and ballads
synth-va-library-military_snare = Marching snare with lively wires
synth-va-library-gate_snare = 80s gated-reverb snare
synth-va-library-snare_808 = Light 808-style snare with a tuned body
synth-va-library-snare_909 = 909-style snare with strong noise
synth-va-library-trap_snare = High, cutting trap snare
synth-va-library-edm_snare = Wide EDM snare with a big tail
synth-va-library-lofi_snare = Crunchy, muffled lo-fi snare
synth-va-library-chip_snare = Chip-style snare of coarse noise
synth-va-library-tight_clap = Short, dry clap
synth-va-library-big_clap = Huge clap with a wide plate
synth-va-library-finger_snap = Finger snap for R&B and jazz
synth-va-library-low_cowbell = Muffled, slightly longer cowbell
synth-va-library-tight_hat = Very short, high hat for fast patterns
synth-va-library-rock_hat = Slightly loose, thick rock hat
synth-va-library-lofi_hat = Rough, rounded lo-fi hat
synth-va-library-chip_hat = Chip-style noise hat
synth-va-library-trash_hat = Washy, trashy open hat
synth-va-library-long_hat = Long open hat for wide choruses
synth-va-library-pedal_hat = Soft foot-closed hat
synth-va-library-bell_ride = Ride played on the bell
synth-va-library-dark_ride = Dark, long jazz ride
synth-va-library-maracas = Short, fine maracas
synth-va-library-cabasa = Cabasa with scraping metal beads
synth-va-library-jingle_bells = Sleigh bells for snowy nights
synth-va-library-dark_crash = Dark, long crash for ballads and scores
synth-va-library-splash = Small, short splash cymbal
synth-va-library-gong = Large gong that blooms after the hit
synth-va-library-lofi_crash = Bit-crushed crash
synth-va-library-swell_cymbal = Mallet cymbal swell for build-ups
synth-va-library-small_gong = Small, pitch-bending gong for opera stages and dojos
synth-va-library-rock_tom = Rock tom with a clear attack
synth-va-library-jazz_tom = Small, round jazz tom
synth-va-library-gate_tom = 80s gated tom
synth-va-library-tom_808 = 808-style tom with a gentle pitch drop
synth-va-library-chip_tom = Pulse-wave chip tom
synth-va-library-xylophone = Hard xylophone for skeletons and comic motion
synth-va-library-soft_marimba = Round, yarn-mallet marimba for minimal patterns
synth-va-library-hard_marimba = Clear marimba with hard mallets
synth-va-library-balafon = West African balafon with buzzing gourds
synth-va-library-bright_steel_drum = Bright steel pan for tropical beaches
synth-va-library-taiko = Deep taiko for battles and festivals
synth-va-library-taiko_rim = Dry hits on the rim of a taiko
synth-va-library-taiko_ensemble = Massed taiko in a wide space for epic battles
synth-va-library-conga = Open-hand conga
synth-va-library-bongo = High, short bongo
synth-va-library-djembe = Djembe with a deep body and sharp slap
synth-va-library-tabla = Tabla with a rising pitch bend
synth-va-library-wood_block = Hollow wood block
synth-va-library-temple_block = Round temple block for temples and tiptoeing
synth-va-library-timpani_mute = Short, hand-damped timpani
synth-va-library-bright_xylophone = Bone-dry, extra-hard xylophone
synth-va-library-soft_bodhran = Low, hand-played bodhran for storytelling and marching
synth-va-library-slap_conga = Sharp, slapped conga
synth-va-library-low_bongo = Rounder tone of the larger bongo drum
synth-va-library-slap_djembe = Sharp, high djembe slap
synth-va-library-bass_tabla = Bayan (the left-hand tabla drum) with a deep, swooping bend
synth-va-library-white_noise_sweep = Rising noise sweep with flanging
synth-va-library-pitch_riser = Riser with climbing pitch
synth-va-library-tension_riser = Trembling tension riser
synth-va-library-sub_drop = Low tone falling into the abyss
synth-va-library-noise_down = Noise falling away after a downbeat
synth-va-library-big_impact = Trailer-style giant impact
synth-va-library-metal_impact = Metallic impact like striking an iron door
synth-va-library-reverse_swell = Reverse-style cymbal swell that cuts off
synth-va-library-wind_noise = Howling wind
synth-va-library-ocean_noise = Waves rolling in and out
synth-va-library-sci_fi_drone = Humming machine-room ambience
synth-va-library-alarm_fx = Two-tone alarm
synth-va-library-radio_fx = Broken radio static

# Instrument names (tones/va/instruments.txt). Keys are synth-va-instrument-<name>
synth-va-instrument-supersaw_lead = supersaw lead
synth-va-instrument-analog_lead = analog lead
synth-va-instrument-chip_lead = chip lead
synth-va-instrument-wavetable_lead = wavetable lead
synth-va-instrument-synth_brass = synth brass
synth-va-instrument-flute = flute
synth-va-instrument-rave_lead = rave lead
synth-va-instrument-fm_lead = FM lead
synth-va-instrument-electric_guitar = electric guitar
synth-va-instrument-acoustic_guitar = acoustic guitar
synth-va-instrument-synth_pluck = synth pluck
synth-va-instrument-pizzicato = pizzicato
synth-va-instrument-harp = harp
synth-va-instrument-koto = koto
synth-va-instrument-bouzouki = bouzouki
synth-va-instrument-mandolin = mandolin
synth-va-instrument-lute = lute
synth-va-instrument-sitar = sitar
synth-va-instrument-banjo = banjo
synth-va-instrument-ukulele = ukulele
synth-va-instrument-shamisen = shamisen
synth-va-instrument-pipa = pipa
synth-va-instrument-oud = oud
synth-va-instrument-santur = santur
synth-va-instrument-analog_pad = analog pad
synth-va-instrument-digital_pad = digital pad
synth-va-instrument-dark_pad = dark pad
synth-va-instrument-choir_pad = choir pad
synth-va-instrument-string_pad = string pad
synth-va-instrument-rhythmic_pad = rhythmic pad
synth-va-instrument-supersaw_chord = supersaw chord
synth-va-instrument-synth_stab = synth stab
synth-va-instrument-orchestra_hit = orchestra hit
synth-va-instrument-chip_chord = chip chord
synth-va-instrument-music_box = music box
synth-va-instrument-synth_bell = synth bell
synth-va-instrument-glockenspiel = glockenspiel
synth-va-instrument-celesta = celesta
synth-va-instrument-vibraphone = vibraphone
synth-va-instrument-bells = bells
synth-va-instrument-kalimba = kalimba
synth-va-instrument-electric_piano = electric piano
synth-va-instrument-piano = piano
synth-va-instrument-dulcimer = dulcimer
synth-va-instrument-synth_keys = synth keys
synth-va-instrument-organ = organ
synth-va-instrument-clavinet = clavinet
synth-va-instrument-harpsichord = harpsichord
synth-va-instrument-toy_piano = toy piano
synth-va-instrument-synth_voice = synth voice
synth-va-instrument-solo_voice = solo voice
synth-va-instrument-choir = choir
synth-va-instrument-violin = violin
synth-va-instrument-viola = viola
synth-va-instrument-cello = cello
synth-va-instrument-string_ensemble = string ensemble
synth-va-instrument-hurdy_gurdy = hurdy-gurdy
synth-va-instrument-contrabass = contrabass
synth-va-instrument-synth_strings = synth strings
synth-va-instrument-trumpet = trumpet
synth-va-instrument-horn = french horn
synth-va-instrument-trombone = trombone
synth-va-instrument-tuba = tuba
synth-va-instrument-brass_ensemble = brass ensemble
synth-va-instrument-flugelhorn = flugelhorn
synth-va-instrument-tin_whistle = tin whistle
synth-va-instrument-recorder = recorder
synth-va-instrument-bagpipe = bagpipe
synth-va-instrument-accordion = accordion
synth-va-instrument-pan_flute = pan flute
synth-va-instrument-shakuhachi = shakuhachi
synth-va-instrument-shinobue = shinobue
synth-va-instrument-bansuri = bansuri
synth-va-instrument-ocarina = ocarina
synth-va-instrument-whistling = whistling
synth-va-instrument-clarinet = clarinet
synth-va-instrument-oboe = oboe
synth-va-instrument-bassoon = bassoon
synth-va-instrument-saxophone = saxophone
synth-va-instrument-harmonica = harmonica
synth-va-instrument-melodica = melodica
synth-va-instrument-shawm = shawm
synth-va-instrument-duduk = duduk
synth-va-instrument-woodwind_ensemble = woodwind ensemble
synth-va-instrument-sub = sub bass
synth-va-instrument-synth_bass = synth bass
synth-va-instrument-modern_bass = modern bass
synth-va-instrument-chip_bass = chip bass
synth-va-instrument-electric_bass = electric bass
synth-va-instrument-acoustic_bass = acoustic bass
synth-va-instrument-acoustic_kick = acoustic kick
synth-va-instrument-electronic_kick = electronic kick
synth-va-instrument-acoustic_snare = acoustic snare
synth-va-instrument-clap = clap
synth-va-instrument-cowbell = cowbell
synth-va-instrument-electronic_snare = electronic snare
synth-va-instrument-closed_hat = closed hi-hat
synth-va-instrument-open_hat = open hi-hat
synth-va-instrument-ride = ride cymbal
synth-va-instrument-shaker = shaker
synth-va-instrument-tambourine = tambourine
synth-va-instrument-cymbal = cymbal
synth-va-instrument-gong = gong
synth-va-instrument-acoustic_tom = acoustic tom
synth-va-instrument-electronic_tom = electronic tom
synth-va-instrument-timpani = timpani
synth-va-instrument-steel_drum = steel drum
synth-va-instrument-marimba = marimba
synth-va-instrument-bodhran = bodhran
synth-va-instrument-xylophone = xylophone
synth-va-instrument-taiko = taiko
synth-va-instrument-conga = conga
synth-va-instrument-bongo = bongo
synth-va-instrument-djembe = djembe
synth-va-instrument-tabla = tabla
synth-va-instrument-wood_block = wood block
synth-va-instrument-riser = riser
synth-va-instrument-downer = downer
synth-va-instrument-impact = impact
synth-va-instrument-ambience = ambience and signals
