# Descriptions of the extension synth va, by key (`synth-<synth>`, `-tone-<n>`, `-param-<name>`, `-option-<name>`,
# `-preset-<name>`, `-library-<name>`; see pikopiko::synth::text_key). Built into a static table by build.rs
# (pikopiko-textgen); SynthSpec::description and the other methods read it. Keep the keys the same in every language.

synth-va = Virtual analog sound source (modeled on analog synthesizers), for synth music such as trance and future bass. Supersaw, FM, filters (including formant and string-body resonance), bow noise, two LFOs, polyphony, sidechain, drums, reverb and delay
synth-va-tone-0 = Sawtooth wave
synth-va-tone-1 = Supersaw (seven slightly detuned sawtooth waves stacked and spread left and right; default)
synth-va-tone-2 = Square wave
synth-va-tone-3 = Sine wave (sub bass and so on)
synth-va-tone-4 = White noise (combine with the filter for risers and so on)
synth-va-tone-5 = Kick (a sine wave whose pitch drops fast; the played pitch is where it ends, around o1 g). Triggers duck
synth-va-tone-6 = Clap (band-passed noise)
synth-va-tone-7 = Hi-hat (high-passed noise; length is decay; a long decay makes it open)
synth-va-tone-8 = Snare (a body sine wave plus high-passed noise; length is decay)
synth-va-tone-9 = Tom (a sine wave whose pitch drops slightly; the played pitch is the pitch)
synth-va-tone-10 = Cymbal / ride (six square waves at metallic ratios, high-passed; length is decay)
synth-va-tone-11 = 808-style kick (a long sine wave; the played pitch is the pitch, so it can double as bass; use a longer decay). Triggers duck
synth-va-tone-12 = FM (two operators: a sine wave moves the phase of another sine wave. Bells, music boxes, mallets, electric pianos. Set the sound with fm_ratio and fm_index)
synth-va-tone-14 = Sampler (plays a recording registered with VaSynth::set_sample at the pitch of each note, with the usual envelope, filter and effects. Pick the slot with smp, loop it with smp_loop, skip the start with smp_start. One note at a time; in a chord only the first note sounds)
synth-va-tone-15 = Multi-operator FM (2-6 sine operators joined by an algorithm. Each operator has its own ratio, level and decay, so bells and electric pianos get inharmonic partials and upper partials that fade first. Set the count with fmx_ops and the wiring with fmx_algo)
synth-va-tone-16 = Additive (up to 32 sine partials. The shape comes from a few curves: partial count add_n, level slope add_tilt, how much faster upper partials fade add_dtilt, inharmonicity add_inh, hammer strike position add_hammer. For sounds like piano that need partials above 2.5 kHz; fm_uni and fm_det set the number of strings and their detune)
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
synth-va-param-pan = Pan position. 0 = left, 8 = center, 16 = right
synth-va-param-gain = Volume of this track (%). For finer mixing than v
synth-va-param-duck = How deeply this track's volume dips each time the kick (@5) plays (%). Sidechain
synth-va-param-rev = Amount sent to the reverb (%)
synth-va-param-dly = Amount sent to the delay (%)
synth-va-param-drive = Distortion (saturation). Adds overtones for a thicker, more upfront sound. Applied before the volume, so it distorts the same however hard you play (see tdrive)
synth-va-param-sub = Amount of a sine wave one octave below (%). Deep bass that bypasses the filter. Pitched tones only
synth-va-param-ftype = Filter type. 0 = low-pass, 1 = high-pass, 2 = band-pass, 3 = notch. cutoff, res and fenv apply to all of them
synth-va-param-fslope = Filter slope. 0 = 12 dB/oct, 1 = 24 dB/oct (two stages; cuts steeply)
synth-va-param-hpf = High-pass before the filter that removes lows (same unit as cutoff; 0 = off). Use it to cut the supersaw's lows and separate it from the bass
synth-va-param-pw = Pulse width of the square wave (@2) (%). 50 = a plain square wave. Smaller is thinner and more nasal
synth-va-param-lfo_wave = LFO waveform. 0 = sine, 1 = triangle, 2 = sawtooth (falling), 3 = square, 4 = random (a new value every cycle)
synth-va-param-lfo_rate = LFO speed (0.1 Hz units; 50 = 5 Hz). Used when lfo_sync is 0
synth-va-param-lfo_sync = LFO cycle in sixteenth notes (follows the song tempo; 4 = a quarter note, 16 = one bar). 0 = use lfo_rate
synth-va-param-lfo_depth = LFO depth (%). 0 = off. At 100: pitch ±200 cents, cutoff ±64, volume 0–100%, pan ±8, pulse width ±45%, osc2_mix ±50%, FM depth ±5, vowel ±200 (two vowels)
synth-va-param-lfo_dest = What the LFO modulates. 0 = pitch, 1 = cutoff, 2 = volume, 3 = pan, 4 = pulse width (@2), 5 = volume of the second oscillator (osc2_mix), 6 = FM depth (@12), 7 = vowel, 8 = EQ band 1 frequency (wah; set eq_type), 9 = wavetable position (wt_pos, @13), 10 = resonance (res), 11 = reverb send (rev), 12 = delay send (dly), 13 = distortion amount (tdrive), 14 = pitch of the second oscillator (osc2), 15 = hard-sync pitch (sync_pitch; needs sync = 1; ±24 semitones), 16 = amount of the noise layer (noise; ±50%)
synth-va-param-lfo_key = 1 = restart the LFO on every new note. 0 = run it continuously from the start of the song (a swell in time with the beat)
synth-va-param-voices = Number of sawtooth waves stacked in the supersaw (@1). More is thicker
synth-va-param-osc2 = Second oscillator (layer). 0 = none, 1 = sawtooth, 2 = square (follows pw), 3 = sine. Layered on every tone except drums
synth-va-param-osc2_oct = Octave of the second oscillator. 0 = two down, 2 = same, 4 = two up
synth-va-param-osc2_fine = Fine tuning of the second oscillator. 50 = no offset; 0–100 is -50 to +50 cents (a slight offset thickens the sound with beating)
synth-va-param-osc2_mix = Volume of the second oscillator (% of the first)
synth-va-param-cho = Amount sent to the chorus (%). Layers slightly delayed, wobbling copies left and right for width and movement
synth-va-param-duck_release = How fast the volume dipped by the sidechain comes back (10 ms units)
synth-va-param-dly_steps = Delay time in sixteenth notes. 3 = a dotted eighth. Follows the song tempo (including the tempo multiplier)
synth-va-param-dly_fb = How much the delay repeats (%)
synth-va-param-rev_size = Length of the reverb tail
synth-va-param-master = Overall volume (%). A limiter is applied last
synth-va-param-bass_boost = How much to boost the overall deep bass (below about 90 Hz) (dB)
synth-va-param-sat = Distortion over the whole mix. Raises loudness. Applied before the limiter
synth-va-param-cho_rate = Chorus wobble speed (0.1 Hz units; 8 = 0.8 Hz)
synth-va-param-cho_depth = Chorus wobble depth (%)
synth-va-param-rev_pre = Delay before the reverb starts (milliseconds, pre-delay). Adds depth while keeping the original sound clear
synth-va-param-rev_damp = How fast the highs of the reverb tail fade (%). Larger gets darker sooner
synth-va-param-dly_tone = How much of the highs each delay repeat keeps (%). Smaller gets darker sooner
synth-va-param-dly_lowcut = Cuts the lows of the sound sent to the delay (same unit as cutoff; 0 = no cut). Keeps the repeats from getting muddy
synth-va-param-duck_attack = How fast the sidechain dips (milliseconds). Smaller dips more sharply (0 = instant; a sudden volume change can sound like distortion). The corners at the end of the dip and the start of the return are rounded over 0.8 times this time
synth-va-param-shimmer = Shimmer (%). Shifts the reverb tail up an octave and feeds it back into the reverb, so the tail rises and sparkles. 0 = off. Applies to tracks that send to the reverb (rev)
synth-va-param-phaser = Phaser amount (%). Layers a phase-shifted copy and sweeps the moving notches. 0 = off
synth-va-param-ph_rate = Phaser sweep speed (0.1 Hz units; 5 = 0.5 Hz)
synth-va-param-ph_fb = Phaser feedback (%). Larger makes the notches deeper and sharper, with a stronger character
synth-va-param-flanger = Flanger amount (%). Layers a very short, wobbling delayed copy for a jet-like sound. 0 = off
synth-va-param-fl_rate = Flanger sweep speed (0.1 Hz units; 3 = 0.3 Hz)
synth-va-param-fl_fb = Flanger feedback (%). Larger gives a more metallic ring
synth-va-param-crush_bits = Bit crusher bit depth. 0 = off; 16 to 1, smaller is coarser and grittier
synth-va-param-crush_rate = Bit crusher resampling rate (100 Hz units; 80 = 8 kHz). 0 = off. Smaller sounds muffled with a metallic edge (like a game console)
synth-va-param-comp = Compressor amount (%). Larger compresses harder from a lower level to even out the sound, and makes up the gain. 0 = off
synth-va-param-comp_attack = How fast the compressor starts to act (milliseconds). Larger lets the start of the note through for a sharper attack
synth-va-param-comp_release = How fast the compressor recovers (10 ms units; 15 = 150 ms)
synth-va-param-eq_freq = EQ band 1 frequency (same unit as cutoff; 0 = 20 Hz, 64 = about 660 Hz, 127 = about 20 kHz)
synth-va-param-eq_gain = How much EQ band 1 boosts or cuts (24 = 0 dB; 0–48 is -24 to +24 dB). 24 = off
synth-va-param-eq_q = EQ band 1 width (Q in 0.1 units; 10 = 1.0). Larger changes a narrower band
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
synth-va-param-poly = 1 = polyphonic: each note of a chord has its own volume envelope and filter (for double stops, divisi and pianos. Changing part of a chord keeps the held notes sounding, lets the removed notes fade with release and starts only the added notes. The release of a note overlaps the next note). 0 = paraphonic (the chord shares one attack and release; lighter)
synth-va-param-humanize = Per-note variation (%, with poly=1). Delays the second and later notes of a chord by up to 25 ms and detunes each note by up to ±8 cents (like an ensemble or double stops). The variation is the same every time
synth-va-param-vel_cutoff = How much the volume (v) moves the filter (0-100). The lower v is below 15, the more the filter closes, so soft notes sound darker (like brass or strings, which get brighter when played harder). v15 is unchanged. At 100, v12 closes it by about 1 octave and v8 by about 2.2 octaves
synth-va-param-eq_type = EQ band 1 type. 0 = off (a peak when eq_gain is not 24), 1 = peak, 2 = low shelf, 3 = high shelf, 4 = low-pass, 5 = high-pass, 6 = notch. Band 1 uses eq_freq, eq_gain and eq_q
synth-va-param-eq_pre = Place EQ band 1 before the track drive (tdrive). 0 = after, 1 = before (shape the tone before distorting it)
synth-va-param-eq2_type = EQ band 2 type (same values as eq_type)
synth-va-param-eq2_freq = EQ band 2 frequency (same unit as cutoff)
synth-va-param-eq2_gain = EQ band 2 boost or cut (24 = 0 dB; 0–48 is -24 to +24 dB). Not used by low-pass, high-pass and notch
synth-va-param-eq2_q = EQ band 2 width (Q in 0.1 units)
synth-va-param-eq2_pre = Place EQ band 2 before the track drive (tdrive). 0 = after, 1 = before
synth-va-param-eq3_type = EQ band 3 type (same values as eq_type)
synth-va-param-eq3_freq = EQ band 3 frequency (same unit as cutoff)
synth-va-param-eq3_gain = EQ band 3 boost or cut (24 = 0 dB; 0–48 is -24 to +24 dB). Not used by low-pass, high-pass and notch
synth-va-param-eq3_q = EQ band 3 width (Q in 0.1 units)
synth-va-param-eq3_pre = Place EQ band 3 before the track drive (tdrive). 0 = after, 1 = before
synth-va-param-eq4_type = EQ band 4 type (same values as eq_type)
synth-va-param-eq4_freq = EQ band 4 frequency (same unit as cutoff)
synth-va-param-eq4_gain = EQ band 4 boost or cut (24 = 0 dB; 0–48 is -24 to +24 dB). Not used by low-pass, high-pass and notch
synth-va-param-eq4_q = EQ band 4 width (Q in 0.1 units)
synth-va-param-eq4_pre = Place EQ band 4 before the track drive (tdrive). 0 = after, 1 = before
synth-va-param-tdrive = Track drive (0 = off). Distorts the track after its volume, like an amp: the harder you play (v, envelope), the more it distorts. EQ bands with eqN_pre = 1 go before it
synth-va-param-tdrive_type = Track drive type. 0 = soft (tanh), 1 = hard clip, 2 = tube (asymmetric, warm even overtones), 3 = fuzz
synth-va-param-drive_type = Type of drive (same values as tdrive_type)
synth-va-param-tdrive_os = Compute the track drive at twice the rate to reduce aliasing (harsh tones) on high notes. 0 = off, 1 = on
synth-va-param-ord_tdrive = Position of the track drive (tdrive) in the track effect chain (0-9; lower comes first, ties keep the default order). Default 1. EQ bands with eqN_pre = 1 stay just before the drive
synth-va-param-ord_crush = Position of the bit crusher (0-9, default 2)
synth-va-param-ord_eq = Position of the EQ (bands after the drive) (0-9, default 3). Set it below the drive to apply it before the drive
synth-va-param-ord_comp = Position of the compressor (0-9, default 4)
synth-va-param-ord_phaser = Position of the phaser (0-9, default 5)
synth-va-param-ord_flanger = Position of the flanger (0-9, default 6)
synth-va-param-expr = Expression (0-100, default 100 = unchanged). Moves volume, filter brightness and bow noise (bow, scratch) together. Like bow pressure or breath, move it smoothly across notes with %expr=value,length. 50 is about -12 dB, 0 is silent
synth-va-param-grain = Granular amount (%; 0 = off, 100 = grains only). Keeps recording the track and layers small grains of it again with scattered position, pitch, direction and pan. For chopped basses (colour bass, etc.) and ambient clouds. The grain shape is set with gr_*
synth-va-param-gr_size = Grain length (ms). Shorter grains make each grain audible and the texture grainy (5-50 is typical); longer grains keep the shape of the source
synth-va-param-gr_density = Grains per second (1-5000; when gr_track, gr_sync and gr_count are 0). Hundreds or more turn the stream of grains into a buzzing tone
synth-va-param-gr_sync = Lock grains to the beat (one grain every sixteenth note ÷ value; 0 = off). Gives a rhythmic chop
synth-va-param-gr_track = Lock grains to the note (1 = one grain per cycle of the playing note; the first note of a chord). The grain rate becomes the pitch, so the texture follows the chord progression. Takes priority over gr_sync and gr_density
synth-va-param-gr_pos = Where grains read from (%). 0 = the sound playing now, 100 = the oldest recorded sound (about 3 seconds ago). Move it with %gr_pos=value,length
synth-va-param-gr_spread = Random spread of the read position (%; 100 = ±0.5 s)
synth-va-param-gr_pitch = Pitch inside each grain (semitones, 24 = unchanged; 36 = one octave up). With gr_track it keeps the note pitch and works like a formant (vowel brightness)
synth-va-param-gr_jitter = Random pitch per grain (cents). A little makes it spread like a choir
synth-va-param-gr_rev = Share of grains played in reverse (%)
synth-va-param-gr_width = Stereo spread of grains (%)
synth-va-param-gr_freeze = Freeze (1 = stop recording and keep playing grains from what was recorded)
synth-va-param-ord_grain = Position of the granular effect (0-9, default 0 = first)
synth-va-param-gr_count = Spawn grains by count (1 or more = one grain every grain length ÷ value, so this many grains play at once; changing the grain length keeps the density). Used when gr_track and gr_sync are 0
synth-va-param-gr_chord = Chord mode (pick each grain's pitch from a chord: 0 = off, 1 = octaves, 2 = fifth, 3 = major, 4 = minor, 5 = sus4, 6 = major 7th, 7 = minor 7th, 8 = dominant 7th, 9 = add9, 10 = minor 9th, 11 = stacked fifths). Gives sparkles scattered over the high range or grain arpeggios
synth-va-param-gr_crange = Chord mode range (in quarter octaves; 4 = one octave, 16 = four octaves)
synth-va-param-gr_strum = How chord notes are picked (0 = random, 1 = up, 2 = down, 3 = up and down). With gr_sync it becomes a grain arpeggio
synth-va-param-gr_atk = Grain attack length (% of the grain length). 0 gives a sharp attack
synth-va-param-gr_dcy = Grain decay length (% of the grain length). If attack + decay exceed 100, both are scaled down
synth-va-param-gr_curve = Curve of the grain attack and decay (50 = smooth; lower = sharper rise, higher = softer)
synth-va-param-gr_tjit = Random timing of grain spawns (% of the grain interval). 0 = steady
synth-va-param-gr_ljit = Random level per grain (%). Makes sparkles twinkle
synth-va-param-gr_align = Phase alignment (1 = start reading each grain a whole cycle of the playing note back). Makes the pitch of gr_track clearer
synth-va-param-harm = Harmonizer: how much of the pitch-shifted voices to add on top of the track (0-100%, 0 = off). The original sound is always kept
synth-va-param-harm_mode = Harmonizer shifting (0 = fixed semitones, 1 = follow the scale of harm_key/harm_scale so the voices stay in key)
synth-va-param-harm_int = Harmonizer voice 1 interval (0-48, 24 = none). Scale steps in scale mode (+2 = a third, +4 = a fifth, +7 = an octave), semitones in fixed mode
synth-va-param-harm_int2 = Harmonizer voice 2 interval (0-48, 24 = voice 2 off). Same units as harm_int
synth-va-param-harm_key = Harmonizer scale key (0-11, 0 = C, 1 = C#, ...)
synth-va-param-harm_scale = Harmonizer scale (0 = major, 1 = natural minor, 2 = dorian, 3 = mixolydian, 4 = harmonic minor, 5 = major pentatonic, 6 = minor pentatonic)
synth-va-param-harm_det = Harmonizer voice detune (0-50 cents, voice 1 up and voice 2 down). Thickens the added voices
synth-va-param-harm_width = Harmonizer stereo spread of the two voices (0-100, 0 = both centered)
synth-va-param-ord_harm = Position of the harmonizer (0-9, default 7 = last)
synth-va-param-mbc = Multiband compressor on the track (0-100, 0 = off). Splits the sound into low, mid and high bands and pulls the loud parts down and lifts the quiet parts in each band (OTT-style). Higher = stronger
synth-va-param-mbc_low = Multiband compressor lower crossover (40-400 Hz)
synth-va-param-mbc_high = Multiband compressor upper crossover (1000-8000 Hz)
synth-va-param-mbc_speed = Multiband compressor speed (1-100, 50 = standard; higher = faster attack and release)
synth-va-param-ord_mbc = Position of the multiband compressor (0-9, default 4 = right after the compressor)
synth-va-param-mst_mbc = Multiband compressor on the whole mix, before the limiter (0-100, 0 = off). Same sound as mbc but for the master
synth-va-param-mst_mbc_low = Master multiband compressor lower crossover (40-400 Hz)
synth-va-param-mst_mbc_high = Master multiband compressor upper crossover (1000-8000 Hz)
synth-va-param-wt = Wavetable table (0-8: 0 saw-square, 1 pulse sweep, 2 vowels, 3 growl, 4 digital, 5 organ, 6 glass, 7 FM-like, 8 the waveform written with @wave). Used with @13
synth-va-param-wt_pos = Position inside the wavetable (0-100). Slide it with an LFO (lfo_dest 9) or %wt_pos=100,2 for the sweep that makes dubstep growls
synth-va-param-fm_uni = FM unison voices (1-4, 1 = one voice, the same sound as before). Layers detuned FM voices and spreads them with width
synth-va-param-fm_det = FM unison detune (0-100). How far the unison voices are spread in pitch (up to about 60 cents)
synth-va-param-fm_drift = FM drift (0-100, 0 = none). Each voice slowly wanders in pitch (up to about 12 cents) so the sound is not too clean
synth-va-param-bus = Bus: send this track's sound through another track's effects before the master (0 = straight to the master, 1-32 = that track number, 1 = A, 2 = B, ... in name order; only a track after this one). The target track's eq, comp, tdrive, mbc and so on act on the sum, so one track can be a bus for drums or pads
synth-va-param-smp = Sampler slot (0-7). Which recording registered with set_sample the @14 tone plays
synth-va-param-smp_loop = Sampler loop (0 = play once, 1 = loop the whole recording)
synth-va-param-smp_start = Sampler start position (0-100%). Skips the head of the recording
synth-va-param-rrev = Reverse reverb amount (0-100, 0 = off). A reverb tail swells backwards into the start of each note. Only takes effect when #synth va sets rrev_lead (milliseconds). A chord makes one swell
synth-va-param-rrev_len = Reverse reverb swell length (20-500 ms, clamped to rrev_lead). Longer swells cost more processing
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
synth-va-library-hat_closed = Closed hi-hat
synth-va-library-hat_open = Open hi-hat
synth-va-library-ride = Ride cymbal
synth-va-library-crash = Crash cymbal
synth-va-library-tom = Tom (the played pitch is the pitch)
synth-va-library-fb_chord = Future bass wobble chord: a supersaw whose volume and filter move together in eighth notes (follows the tempo), ducking deeply with the kick. Play as a chord 'c e g'
synth-va-library-fb_stab = Bright future bass chord stab that slides in slightly from above and ducks deeply with the kick
synth-va-library-kawaii_pluck = Cute thin-pulse pluck that blips in from an octave above
synth-va-library-pitch_drop_lead = Supersaw lead that falls from an octave above (pdecay sets the speed)
synth-va-library-music_box = Music box (FM, a 3.5 ratio for a metallic ring). Use a high range (around o6)
synth-va-library-fm_bell = Long ringing bell (FM)
synth-va-library-mallet = Mallet that is bright only at the strike (FM)
synth-va-library-e_piano = Soft electric piano (FM). Play chords
synth-va-library-vocal_lead = Voice-like lead (formant). The vowel sways slowly over two bars. Change the vowel with %vowel
synth-va-library-vocal_chop = Stand-in for chopped vocals (formant, a higher voice). Change the vowel per note with %vowel=value
synth-va-library-violin = Violin (body resonance, bow noise). The vibrato deepens partway through held notes. Use ties (&) or portamento for smooth playing
synth-va-library-violin_double = Violin double stops (polyphonic). Write chords such as 'd a'2; each note starts slightly apart. Bowing two strings at once: more bow noise, a slightly smaller body resonance and a wider image
synth-va-library-viola = Viola (a larger body than the violin, a slightly darker tone)
synth-va-library-cello = Cello (large body, slower vibrato). Use o2 to o4
synth-va-library-string_section = String section (polyphonic, per-note variation). Changing part of a chord starts only the changed notes (divisi)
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
synth-va-library-wt_saw_lead = Wavetable lead that sweeps from saw to square right after the note starts (wt_pos moves 0 to 100)
synth-va-library-wt_vowel_lead = Wavetable lead with a vowel-like table that slides into a brighter position as it starts
synth-va-library-wt_pwm_lead = Pulse-width-sweep table with a slow LFO on the table position (@13 and lfo_dest=9) for a moving, thick lead
synth-va-library-wt_organ_lead = A single-voice lead from the drawbar-organ table; plain and steady
synth-va-library-wt_fm_lead = FM-like bright table that opens up after the note starts; sparkly lead
synth-va-library-saw_pluck = A sawtooth pluck whose filter opens and closes quickly; for 16th-note arpeggios
synth-va-library-soft_pad = A soft pad with a slow attack; whole-note chords in the background
synth-va-library-pluck_bass = A bass with a filter-shaped attack and a sub oscillator; for eighth-note riffs
synth-va-library-square_bass = A square-wave bass, slightly rounded with a sub oscillator; a bass with a clear outline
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
synth-va-library-sweep_up = A rising noise sweep whose filter opens over 4 bars from where it is called; before a build-up
synth-va-library-down_sweep = A falling noise sweep whose filter closes over 4 bars from where it is called; for the drop after a build-up

# Comment lines of the built-in tone library files (replaced when get_tones shows a file in the display language). Keys are synth-<synth>-tonefile-<file>-<nth comment>
synth-va-tonefile-all-1 = Includes the whole va tone library (#include "@va/all")
synth-va-tonefile-bass-1 = va tone library: bass (#include "@va/bass"). Use around o2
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
synth-va-tonefile-guitar-1 = va tone library: guitar (#include "@va/guitar"). Use for melodies and riffs in o3-o5. Distorted tones, and a cabinet EQ to add after other distorted tones
synth-va-tonefile-hat-1 = va tone library: hi-hats and rides (#include "@va/hat")
synth-va-tonefile-keys-1 = va tone library: keys (#include "@va/keys"). Use for chords and single notes
synth-va-tonefile-kick-1 = va tone library: kick (#include "@va/kick")
synth-va-tonefile-lead-1 = va tone library: lead (#include "@va/lead"). Use around o5
synth-va-tonefile-pad-1 = va tone library: pad (#include "@va/pad"). Use for chords
synth-va-tonefile-pad-2 = Granular: a shimmer of chord grains (grain pitches are picked from the chord notes)
synth-va-tonefile-pad-3 = Granular: an ambient cloud
synth-va-tonefile-pluck-1 = va tone library: pluck (#include "@va/pluck"). For arpeggios
synth-va-tonefile-snare-1 = va tone library: snares and claps (#include "@va/snare")
synth-va-tonefile-strings-1 = va tone library: strings (#include "@va/strings"). Body resonance and bow noise. Use for melodies and ensembles
synth-va-tonefile-tom-1 = va tone library: tom (#include "@va/tom")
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
synth-va-param-tape = Tape character (0-100, 0 = off). Wow and flutter pitch wobble, a rolled-off top end and soft saturation on the track's sound, drums and samples included. The next four are scales (100 = standard) of the parts
synth-va-param-tape_wow = Tape wow, the slow pitch wobble (0-200, scale of %tape, 100 = standard, 0 = off)
synth-va-param-tape_flutter = Tape flutter, the fast fine pitch wobble (0-200, scale of %tape, 100 = standard, 0 = off)
synth-va-param-tape_sat = Tape saturation (0-200, scale of %tape, 100 = standard, 0 = off)
synth-va-param-tape_tone = Tape top-end roll-off (0-200, scale of %tape; larger darkens, 0 = keep the top)
synth-va-param-ord_tape = Position of the tape effect (0-9, default 9 = last)
synth-va-param-tstop = Tape stop (0-100, 0 = off). The sound slows and drops until it stops; 100 stops it fully. Move it over time like %tstop=100,8. Going back to 0 makes the tape run up to speed again
synth-va-param-ord_tstop = Position of the tape stop (0-9, default 8 = just before the tape effect)
synth-va-param-mst_crk = Record crackle on the master (0-100, 0 = off). The number of pops: about 10 per second at 50 and 40 at 100
synth-va-param-mst_crk_lvl = Record crackle loudness (0-100)
synth-va-param-mst_crk_big = Share of big low pops among the crackle (0-100, %)
synth-va-param-rot = Rotary speaker mix (0-100, 0 = off). The sound is split into horn (highs) and drum (lows), each swirling at its own speed with volume and Doppler wobble, in stereo
synth-va-param-rot_speed = Rotary speed (0-100: 0 = slow chorale, 100 = fast tremolo). The rotors speed up and slow down gradually, so changing it mid-song sounds like flipping the speed switch
synth-va-param-rot_horn = Rotary balance between the horn (highs) and the drum (lows) (0-100, 50 = even, 100 = horn only)
synth-va-param-ord_rot = Position of the rotary effect (0-9, default 8 = just before the tape stop)
synth-va-param-ts_atk = Transient shaper attack (0-200, 100 = unchanged, below softens the onset, above punches it up). Both ts_atk and ts_sus at 100 = off
synth-va-param-ts_sus = Transient shaper sustain (0-200, 100 = unchanged, below shortens the tail, above lengthens it)
synth-va-param-ord_ts = Position of the transient shaper (0-9, default 4 = right before the compressor)
synth-va-param-fold = Wavefolder amount (0-100, 0 = off). Folds the wave back at the top instead of squashing it, adding harmonics (dubstep / neuro bass, west-coast leads)
synth-va-param-fold_sym = Wavefolder asymmetry (0-100). Adds even-order harmonics
synth-va-param-ord_fold = Position of the wavefolder (0-9, default 1 = just before the drive)
synth-va-param-comb = Comb filter mix (0-100, 0 = off). Resonance tuned to the playing note: metallic tones, plucked-string resonance
synth-va-param-comb_fb = Comb filter feedback (0-99). Higher rings longer
synth-va-param-comb_neg = Comb filter inverted feedback (0 or 1). 1 gives a hollow, odd-harmonic tone
synth-va-param-comb_track = Comb filter follows the pitch of the playing note (0 or 1, default 1). 0 uses comb_hz
synth-va-param-comb_hz = Comb filter fixed frequency in Hz (20-2000, default 220). Used when comb_track = 0 or no note is playing
synth-va-param-ord_comb = Position of the comb filter (0-9, default 6 = right after the flanger)
synth-va-param-mute = Palm mute amount (0-100, default 0). Closes the filter and shortens decay and release per note
synth-va-param-mute_vel = How much louder notes (higher v) escape the mute (0-100, default 0). Opens accented notes inside a muted chug
synth-va-param-nharm = Guitar harmonic (0-3, default 0). 1 = 12th fret (2x), 2 = 7th fret (3x), 3 = 5th fret (4x). Write the open-string pitch; the harmonic sounds above it
synth-va-param-nharm_mix = Blend of the harmonic band with the original sound (0-100, default 100)
synth-va-param-fbk = Amp feedback amount (0-100, default 0). A held note slowly grows an octave-up harmonic before the distortion
synth-va-param-fbk_time = Time in milliseconds before the feedback starts to build (50-4000, default 800)
synth-va-param-gr_src = Granular source (0-8, default 0). 0 = the track's own sound; 1-8 = read grains from the recording in sampler slot (value - 1) and stop recording. gr_pos becomes the position within the recording. An empty slot plays no grains
synth-va-param-gr_voices = Granular chord voices (0 or 1, default 0). 1 = each grain follows one note of the playing chord (picked with gr_strum) instead of only the first note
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
synth-va-param-rev_low = Reverb low-frequency boost (0-100, default 0). Strengthens only the part of the tail below 250 Hz, adding the deep body of a hall. Use together with rev_damp, which only darkens the highs
synth-va-param-pedal = Damper pedal (0-1, default 0). 1 presses it: released notes keep sounding while it is down (polyphonic `%poly=1` only), and 0 lets them go. Up to 16 notes can be held
synth-va-param-poly_norm = How strongly stacked notes are levelled (0-100, default 100). 100 divides by the square root of the note count, 0 does not divide (use a lower value for piano, where the pedal piles notes up). Polyphonic only
synth-va-param-reso = String resonance send (0-100, default 0). Adds the sympathetic ringing of 88 strings reacting to what is playing. Only strings whose damper is up ring: all of them while the pedal is down (`%pedal=1`), otherwise only the strings of the keys being held. Lower strings ring longer, and it thickens as chords pile up
synth-va-param-reso_decay = String resonance length (0-100, default 50; about 0.5-8 s). One value for the whole synth
synth-va-param-add_tilt_key = How the additive (@16) partial tilt changes with register (0-100, default 50 = unchanged). Larger values make high notes steeper (closer to a pure tone) and low notes gentler (richer in partials). (value - 50) x 0.2 dB per octave above middle C, a quarter of that below
synth-va-param-add_inh_key = How the additive (@16) inharmonicity changes with register (0-100, default 50 = unchanged). Larger values spread the partials more on high notes and less on low notes. 2^((value - 50) / 25) times per octave
synth-va-param-mod1_src = Source of modulation slot 1. 0 = none, 1 = LFO 1, 2 = LFO 2, 3 = amp envelope, 4 = filter envelope, 5 = velocity (v), 6 = key (C4 is 0), 7 = per-note random, 8 = expression (expr), 9 = general envelope 1 (menv1), 10 = general envelope 2 (menv2; 9 and 10 are 0 when polyphonic), 11 = step modulator (step_*; works when polyphonic), 12 = multi-segment envelope (mseg_*; 0 when polyphonic)
synth-va-param-mod1_dst = Destination of slot 1 (same table as lfo_dest, 0-16)
synth-va-param-mod1_amt = Depth of slot 1. 100 = no effect, 200 = +100%, 0 = -100%
synth-va-param-mod2_src = Source of modulation slot 2. 0 = none, 1 = LFO 1, 2 = LFO 2, 3 = amp envelope, 4 = filter envelope, 5 = velocity (v), 6 = key (C4 is 0), 7 = per-note random, 8 = expression (expr), 9 = general envelope 1 (menv1), 10 = general envelope 2 (menv2; 9 and 10 are 0 when polyphonic), 11 = step modulator (step_*; works when polyphonic), 12 = multi-segment envelope (mseg_*; 0 when polyphonic)
synth-va-param-mod2_dst = Destination of slot 2 (same table as lfo_dest, 0-16)
synth-va-param-mod2_amt = Depth of slot 2. 100 = no effect, 200 = +100%, 0 = -100%
synth-va-param-mod3_src = Source of modulation slot 3. 0 = none, 1 = LFO 1, 2 = LFO 2, 3 = amp envelope, 4 = filter envelope, 5 = velocity (v), 6 = key (C4 is 0), 7 = per-note random, 8 = expression (expr), 9 = general envelope 1 (menv1), 10 = general envelope 2 (menv2; 9 and 10 are 0 when polyphonic), 11 = step modulator (step_*; works when polyphonic), 12 = multi-segment envelope (mseg_*; 0 when polyphonic)
synth-va-param-mod3_dst = Destination of slot 3 (same table as lfo_dest, 0-16)
synth-va-param-mod3_amt = Depth of slot 3. 100 = no effect, 200 = +100%, 0 = -100%
synth-va-param-mod4_src = Source of modulation slot 4. 0 = none, 1 = LFO 1, 2 = LFO 2, 3 = amp envelope, 4 = filter envelope, 5 = velocity (v), 6 = key (C4 is 0), 7 = per-note random, 8 = expression (expr), 9 = general envelope 1 (menv1), 10 = general envelope 2 (menv2; 9 and 10 are 0 when polyphonic), 11 = step modulator (step_*; works when polyphonic), 12 = multi-segment envelope (mseg_*; 0 when polyphonic)
synth-va-param-mod4_dst = Destination of slot 4 (same table as lfo_dest, 0-16)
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
synth-va-param-dly_mode = Delay type (0-2, default 0). 0 = ping-pong (bounces between left and right), 1 = independent left and right (each feeds back into its own line; set the right time with dly_steps_r), 2 = tape (ping-pong with slow wobble and feedback saturation)
synth-va-param-dly_steps_r = Right delay time in sixteenth notes (0-16, default 0). 0 = same as dly_steps. With dly_mode 1, different times widen the stereo image
synth-va-param-dly_feel = Rhythmic feel of the delay time (0-2, default 0). 0 = straight, 1 = dotted (x1.5), 2 = triplet (x2/3)
synth-va-param-dly_wow = Delay time wobble depth (0-100, default 0). Slowly modulates the delay time for a tape feel. With dly_mode 2 a little wobble is added even at 0
synth-va-param-dly_sat = Saturation in the delay feedback (0-100, default 0). Repeats get rounder and warmer. With dly_mode 2 a little is applied even at 0
synth-va-param-rev_type = Reverb type (0-4, default 0). 0 = room (the original sound), 1 = plate (short, dense, shimmering), 2 = gated (rings for rev_len after the sent sound stops, then cuts off), 3 = reverse (plays the sent sound backwards in blocks of rev_len; delayed by one block and swelling toward the end), 4 = hall (a long, smooth reverb; rev_size sets 1.2 to 6 seconds)
synth-va-param-rev_len = Gate length / reverse block (10 ms units, 1-100, default 30). With rev_type 2 it is how long the reverb rings after the sound stops; with 3 it is the length of each reversed block (up to 1 s)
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
synth-va-param-gate_th = Noise gate threshold (0-100, default 0 = off). The gate closes when the sound gets quiet, cutting tails and noise
synth-va-param-gate_rel = How fast the noise gate closes (10 ms units, 1-100, default 20). Larger closes more slowly
synth-va-param-ord_gate = Position of the noise gate in the effect chain (0-9, default 0). Lower values are applied first
synth-va-param-deess = De-esser amount (0-100, default 0 = off). Reduces the high band only when it gets loud
synth-va-param-deess_freq = Lower edge of the band the de-esser reduces (0-127, default 100; same scale as cutoff)
synth-va-param-deess_th = De-esser threshold (1-100, default 30). Smaller starts reducing at quieter highs
synth-va-param-ord_deess = Position of the de-esser in the effect chain (0-9, default 5)
synth-va-param-exc = Exciter amount (0-100, default 0 = off). Adds harmonics made by distorting the highs for gloss and air
synth-va-param-exc_freq = Lower edge of the band the exciter makes harmonics from (0-127, default 90; same scale as cutoff)
synth-va-param-ord_exc = Position of the exciter in the effect chain (0-9, default 6)
synth-va-param-img = Stereo width (0-200, default 100 = unchanged). 0 is mono, 200 doubles the side (left minus right) signal
synth-va-param-img_mono = Removes the side signal below this cutoff, folding the lows to mono (0-127, default 0 = off; same scale as cutoff)
synth-va-param-ord_img = Position of the stereo imager in the effect chain (0-9, default 9)
synth-va-param-fshift = Frequency shifter amount (0-200, default 100 = 0 Hz; 4 Hz per step, so 0 is -400 Hz and 200 is +400 Hz). Breaks the harmonic ratios for a metallic sound
synth-va-param-fshift_mix = Share of the shifted sound in the frequency shifter (0-100, default 50). 0 does not shift
synth-va-param-fshift_fb = Frequency shifter feedback (0-95, default 0): feeds the shifted sound back so it climbs in steps of `fshift` Hz, a swirling riser
synth-va-param-ord_fshift = Position of the frequency shifter in the effect chain (0-9, default 7)
synth-va-param-stut = Stutter: loops the most recent span of the sound, as a note value (0-96, default 0 = off). 16 repeats a 16th note, 12 a triplet; the span is recorded the moment it is switched on and then repeated. Up to about 2 seconds
synth-va-param-stut_gate = Share of each stutter repeat that sounds (1-100, default 100); the rest is a rest, for a gated chop
synth-va-param-stut_dot = Dots for the stutter length (0-2, default 0): 1 makes it 1.5 times as long (a dotted note), 2 makes it 1.75 times (double dotted)
synth-va-param-gate_hold = Noise-gate hold in 10 ms units (0-100, default 0): after the level falls below the threshold the gate stays open this long before it starts to close
synth-va-param-step_key = 1 restarts the step modulation from the first step at every new note (0-1, default 0 = keep running with the song)
synth-va-param-ord_stut = Position of the stutter in the effect chain (0-9, default 9)
synth-va-param-smp_end = Sampler end position (0-100%, default 100 = to the end). With a value below 100 only the span from smp_start to smp_end plays (a slice; looping stays inside it), with a 1 ms fade at the end
