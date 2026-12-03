# Descriptions of the track mixer's parameters, shared by the synths that use the track mixer (`va`, `sfx-hd`).
# Keys are `mixer-param-<name>`. A synth's own key `synth-<synth>-param-<name>` takes precedence
# (pikopiko::synth::SynthSpec::text). build.rs (pikopiko-textgen) turns this into a table.
# Every language has the same keys.

mixer-param-pan = Pan position. 0 = left, 8 = center, 16 = right
mixer-param-rev = Amount sent to the reverb (%)
mixer-param-dly = Amount sent to the delay (%)
mixer-param-cho = Amount sent to the chorus (%). Layers slightly delayed, wobbling copies left and right for width and movement
mixer-param-dly_steps = Delay time in sixteenth notes. 3 = a dotted eighth. Follows the song tempo (including the tempo multiplier)
mixer-param-dly_fb = How much the delay repeats (%)
mixer-param-rev_size = Length of the reverb tail
mixer-param-master = Overall volume (%). A limiter is applied last
mixer-param-bass_boost = How much to boost the overall deep bass (below about 90 Hz) (dB)
mixer-param-sat = Distortion over the whole mix. Raises loudness. Applied before the limiter
mixer-param-cho_rate = Chorus wobble speed (0.1 Hz units; 8 = 0.8 Hz)
mixer-param-cho_depth = Chorus wobble depth (%)
mixer-param-rev_pre = Delay before the reverb starts (milliseconds, pre-delay). Adds depth while keeping the original sound clear
mixer-param-rev_damp = How fast the highs of the reverb tail fade (%). Larger gets darker sooner
mixer-param-dly_tone = How much of the highs each delay repeat keeps (%). Smaller gets darker sooner
mixer-param-dly_lowcut = Cuts the lows of the sound sent to the delay (same unit as cutoff; 0 = no cut). Keeps the repeats from getting muddy
mixer-param-shimmer = Shimmer (%). Shifts the reverb tail up an octave and feeds it back into the reverb, so the tail rises and sparkles. 0 = off. Applies to tracks that send to the reverb (rev)
mixer-param-phaser = Phaser amount (%). Layers a phase-shifted copy and sweeps the moving notches. 0 = off
mixer-param-ph_rate = Phaser sweep speed (0.1 Hz units; 5 = 0.5 Hz)
mixer-param-ph_fb = Phaser feedback (%). Larger makes the notches deeper and sharper, with a stronger character
mixer-param-flanger = Flanger amount (%). Layers a very short, wobbling delayed copy for a jet-like sound. 0 = off
mixer-param-fl_rate = Flanger sweep speed (0.1 Hz units; 3 = 0.3 Hz)
mixer-param-fl_fb = Flanger feedback (%). Larger gives a more metallic ring
mixer-param-crush_bits = Bit crusher bit depth. 0 = off; 16 to 1, smaller is coarser and grittier
mixer-param-crush_rate = Bit crusher resampling rate (100 Hz units; 80 = 8 kHz). 0 = off. Smaller sounds muffled with a metallic edge (like a game console)
mixer-param-comp = Compressor amount (%). Larger compresses harder from a lower level to even out the sound, and makes up the gain. 0 = off
mixer-param-comp_attack = How fast the compressor starts to act (milliseconds). Larger lets the start of the note through for a sharper attack. 0 acts at once, so a heavily made-up compressor does not spike at the start
mixer-param-comp_release = How fast the compressor recovers (10 ms units; 15 = 150 ms)
mixer-param-eq_freq = EQ band 1 frequency (same unit as cutoff; 0 = 20 Hz, 64 = about 660 Hz, 127 = about 20 kHz)
mixer-param-eq_gain = How much EQ band 1 boosts or cuts (24 = 0 dB; 0–48 is -24 to +24 dB). 24 = off
mixer-param-eq_q = EQ band 1 width (Q in 0.1 units; 10 = 1.0). Larger changes a narrower band
mixer-param-eq_type = EQ band 1 type. 0 = off (a peak when eq_gain is not 24), 1 = peak, 2 = low shelf, 3 = high shelf, 4 = low-pass, 5 = high-pass, 6 = notch. Band 1 uses eq_freq, eq_gain and eq_q
mixer-param-eq_pre = Place EQ band 1 before the track drive (tdrive). 0 = after, 1 = before (shape the tone before distorting it)
mixer-param-eq2_type = EQ band 2 type (same values as eq_type)
mixer-param-eq2_freq = EQ band 2 frequency (same unit as cutoff)
mixer-param-eq2_gain = EQ band 2 boost or cut (24 = 0 dB; 0–48 is -24 to +24 dB). Not used by low-pass, high-pass and notch
mixer-param-eq2_q = EQ band 2 width (Q in 0.1 units)
mixer-param-eq2_pre = Place EQ band 2 before the track drive (tdrive). 0 = after, 1 = before
mixer-param-eq3_type = EQ band 3 type (same values as eq_type)
mixer-param-eq3_freq = EQ band 3 frequency (same unit as cutoff)
mixer-param-eq3_gain = EQ band 3 boost or cut (24 = 0 dB; 0–48 is -24 to +24 dB). Not used by low-pass, high-pass and notch
mixer-param-eq3_q = EQ band 3 width (Q in 0.1 units)
mixer-param-eq3_pre = Place EQ band 3 before the track drive (tdrive). 0 = after, 1 = before
mixer-param-eq4_type = EQ band 4 type (same values as eq_type)
mixer-param-eq4_freq = EQ band 4 frequency (same unit as cutoff)
mixer-param-eq4_gain = EQ band 4 boost or cut (24 = 0 dB; 0–48 is -24 to +24 dB). Not used by low-pass, high-pass and notch
mixer-param-eq4_q = EQ band 4 width (Q in 0.1 units)
mixer-param-eq4_pre = Place EQ band 4 before the track drive (tdrive). 0 = after, 1 = before
mixer-param-tdrive = Track drive (0 = off). Distorts the track after its volume, like an amp: the harder you play (v, envelope), the more it distorts. EQ bands with eqN_pre = 1 go before it
mixer-param-tdrive_type = Track drive type. 0 = soft (tanh), 1 = hard clip, 2 = tube (asymmetric, warm even overtones), 3 = fuzz
mixer-param-tdrive_os = Compute the track drive at twice the rate to reduce aliasing (harsh tones) on high notes. 0 = off, 1 = on
mixer-param-ord_tdrive = Position of the track drive (tdrive) in the track effect chain (0-9; lower comes first, ties keep the default order). Default 1. EQ bands with eqN_pre = 1 stay just before the drive
mixer-param-ord_crush = Position of the bit crusher (0-9, default 2)
mixer-param-ord_eq = Position of the EQ (bands after the drive) (0-9, default 3). Set it below the drive to apply it before the drive
mixer-param-ord_comp = Position of the compressor (0-9, default 4)
mixer-param-ord_phaser = Position of the phaser (0-9, default 5)
mixer-param-ord_flanger = Position of the flanger (0-9, default 6)
mixer-param-grain = Granular amount (%; 0 = off, 100 = grains only). Keeps recording the track and layers small grains of it again with scattered position, pitch, direction and pan. For chopped basses (colour bass, etc.) and ambient clouds. The grain shape is set with gr_*
mixer-param-gr_size = Grain length (ms). Shorter grains make each grain audible and the texture grainy (5-50 is typical); longer grains keep the shape of the source
mixer-param-gr_density = Grains per second (1-5000; when gr_track, gr_sync and gr_count are 0). Hundreds or more turn the stream of grains into a buzzing tone
mixer-param-gr_sync = Lock grains to the beat (one grain every sixteenth note ÷ value; 0 = off). Gives a rhythmic chop
mixer-param-gr_pos = Where grains read from (%). 0 = the sound playing now, 100 = the oldest recorded sound (about 3 seconds ago). Move it with %gr_pos=value,length
mixer-param-gr_spread = Random spread of the read position (%; 100 = ±0.5 s)
mixer-param-gr_pitch = Pitch inside each grain (semitones, 24 = unchanged; 36 = one octave up). With gr_track it keeps the note pitch and works like a formant (vowel brightness)
mixer-param-gr_jitter = Random pitch per grain (cents, 1200 = ±1 octave). A little makes it spread like a choir. gr_quant rounds it to a scale
mixer-param-gr_rev = Share of grains played in reverse (%)
mixer-param-gr_width = Stereo spread of grains (%)
mixer-param-gr_freeze = Freeze (1 = stop recording and keep playing grains from what was recorded)
mixer-param-gr_track = Lock grains to the note (1 = one grain per cycle of the playing note; the first note of a chord). The grain rate becomes the pitch, so the texture follows the chord progression. Takes priority over gr_sync and gr_density
mixer-param-ord_grain = Position of the granular effect (0-9, default 0 = first)
mixer-param-gr_count = Spawn grains by count (1 or more = one grain every grain length ÷ value, so this many grains play at once; changing the grain length keeps the density). Used when gr_track and gr_sync are 0
mixer-param-gr_chord = Chord mode (pick each grain's pitch from a chord: 0 = off, 1 = octaves, 2 = fifth, 3 = major, 4 = minor, 5 = sus4, 6 = major 7th, 7 = minor 7th, 8 = dominant 7th, 9 = add9, 10 = minor 9th, 11 = stacked fifths). Gives sparkles scattered over the high range or grain arpeggios
mixer-param-gr_crange = Chord mode range (in quarter octaves; 4 = one octave, 16 = four octaves)
mixer-param-gr_strum = How chord notes are picked (0 = random, 1 = up, 2 = down, 3 = up and down). With gr_sync it becomes a grain arpeggio
mixer-param-gr_atk = Grain attack length (% of the grain length). 0 gives a sharp attack
mixer-param-gr_dcy = Grain decay length (% of the grain length). If attack + decay exceed 100, both are scaled down
mixer-param-gr_curve = Curve of the grain attack and decay (50 = smooth; lower = sharper rise, higher = softer)
mixer-param-gr_tjit = Random timing of grain spawns (% of the grain interval). 0 = steady
mixer-param-gr_ljit = Random level per grain (%). Makes sparkles twinkle
mixer-param-gr_align = Phase alignment (1 = start reading each grain a whole cycle of the playing note back). Makes the pitch of gr_track clearer
mixer-param-harm = Harmonizer: how much of the pitch-shifted voices to add on top of the track (0-100%, 0 = off). The original sound is always kept
mixer-param-harm_mode = Harmonizer shifting (0 = fixed semitones, 1 = follow the scale of harm_key/harm_scale so the voices stay in key)
mixer-param-harm_int = Harmonizer voice 1 interval (0-48, 24 = none). Scale steps in scale mode (+2 = a third, +4 = a fifth, +7 = an octave), semitones in fixed mode
mixer-param-harm_int2 = Harmonizer voice 2 interval (0-48, 24 = voice 2 off). Same units as harm_int
mixer-param-harm_key = Harmonizer scale key (0-11, 0 = C, 1 = C#, ...)
mixer-param-harm_scale = Harmonizer scale (0 = major, 1 = natural minor, 2 = dorian, 3 = mixolydian, 4 = harmonic minor, 5 = major pentatonic, 6 = minor pentatonic)
mixer-param-harm_det = Harmonizer voice detune (0-50 cents, voice 1 up and voice 2 down). Thickens the added voices
mixer-param-harm_width = Harmonizer stereo spread of the two voices (0-100, 0 = both centered)
mixer-param-ord_harm = Position of the harmonizer (0-9, default 7 = last)
mixer-param-mbc = Multiband compressor on the track (0-100, 0 = off). Splits the sound into low, mid and high bands and pulls the loud parts down and lifts the quiet parts in each band (OTT-style). Higher = stronger
mixer-param-mbc_low = Multiband compressor lower crossover (40-400 Hz)
mixer-param-mbc_high = Multiband compressor upper crossover (1000-8000 Hz)
mixer-param-mbc_speed = Multiband compressor speed (1-100, 50 = standard; higher = faster attack and release)
mixer-param-ord_mbc = Position of the multiband compressor (0-9, default 4 = right after the compressor)
mixer-param-mst_mbc = Multiband compressor on the whole mix, before the limiter (0-100, 0 = off). Same sound as mbc but for the master
mixer-param-mst_mbc_low = Master multiband compressor lower crossover (40-400 Hz)
mixer-param-mst_mbc_high = Master multiband compressor upper crossover (1000-8000 Hz)
mixer-param-bus = Bus: send this track's sound through another track's effects before the master (0 = straight to the master, 1-32 = that track number, 1 = A, 2 = B, ... in name order; only a track after this one). The target track's eq, comp, tdrive, mbc and so on act on the sum, so one track can be a bus for drums or pads
mixer-param-tape = Tape character (0-100, 0 = off). Wow and flutter pitch wobble, a rolled-off top end and soft saturation on the track's sound, drums and samples included. The next four are scales (100 = standard) of the parts
mixer-param-tape_wow = Tape wow, the slow pitch wobble (0-200, scale of %tape, 100 = standard, 0 = off)
mixer-param-tape_flutter = Tape flutter, the fast fine pitch wobble (0-200, scale of %tape, 100 = standard, 0 = off)
mixer-param-tape_sat = Tape saturation (0-200, scale of %tape, 100 = standard, 0 = off)
mixer-param-tape_tone = Tape top-end roll-off (0-200, scale of %tape; larger darkens, 0 = keep the top)
mixer-param-ord_tape = Position of the tape effect (0-9, default 9 = last)
mixer-param-tstop = Tape stop (0-100, 0 = off). The sound slows and drops until it stops; 100 stops it fully. Move it over time like %tstop=100,8. Going back to 0 makes the tape run up to speed again
mixer-param-ord_tstop = Position of the tape stop (0-9, default 8 = just before the tape effect)
mixer-param-mst_crk = Record crackle on the master (0-100, 0 = off). The number of pops: about 10 per second at 50 and 40 at 100
mixer-param-mst_crk_lvl = Record crackle loudness (0-100)
mixer-param-mst_crk_big = Share of big low pops among the crackle (0-100, %)
mixer-param-rot = Rotary speaker mix (0-100, 0 = off). The sound is split into horn (highs) and drum (lows), each swirling at its own speed with volume and Doppler wobble, in stereo
mixer-param-rot_speed = Rotary speed (0-100: 0 = slow chorale, 100 = fast tremolo). The rotors speed up and slow down gradually, so changing it mid-song sounds like flipping the speed switch
mixer-param-rot_horn = Rotary balance between the horn (highs) and the drum (lows) (0-100, 50 = even, 100 = horn only)
mixer-param-ord_rot = Position of the rotary effect (0-9, default 8 = just before the tape stop)
mixer-param-ts_atk = Transient shaper attack (0-200, 100 = unchanged, below softens the onset, above punches it up). Both ts_atk and ts_sus at 100 = off
mixer-param-ts_sus = Transient shaper sustain (0-200, 100 = unchanged, below shortens the tail, above lengthens it)
mixer-param-ord_ts = Position of the transient shaper (0-9, default 4 = right before the compressor)
mixer-param-fold = Wavefolder amount (0-100, 0 = off). Folds the wave back at the top instead of squashing it, adding harmonics (dubstep / neuro bass, west-coast leads)
mixer-param-fold_sym = Wavefolder asymmetry (0-100). Adds even-order harmonics
mixer-param-ord_fold = Position of the wavefolder (0-9, default 1 = just before the drive)
mixer-param-comb = Comb filter mix (0-100, 0 = off). Resonance tuned to the playing note: metallic tones, plucked-string resonance
mixer-param-comb_fb = Comb filter feedback (0-99). Higher rings longer
mixer-param-comb_neg = Comb filter inverted feedback (0 or 1). 1 gives a hollow, odd-harmonic tone
mixer-param-comb_track = Comb filter follows the pitch of the playing note (0 or 1, default 1). 0 uses comb_hz
mixer-param-comb_hz = Comb filter fixed frequency in Hz (20-2000, default 220). Used when comb_track = 0 or no note is playing
mixer-param-ord_comb = Position of the comb filter (0-9, default 6 = right after the flanger)
mixer-param-gr_src = Granular source (0-8, default 0). 0 = the track's own sound; 1-8 = read grains from the recording in sampler slot (value - 1) and stop recording. gr_pos becomes the position within the recording. An empty slot plays no grains
mixer-param-gr_voices = Granular chord voices (0 or 1, default 0). 1 = each grain follows one note of the playing chord (picked with gr_strum) instead of only the first note
mixer-param-rev_low = Reverb low-frequency boost (0-100, default 0). Strengthens only the part of the tail below 250 Hz, adding the deep body of a hall. Use together with rev_damp, which only darkens the highs
mixer-param-reso_decay = String resonance length (0-100, default 50; about 0.5-8 s). One value for the whole synth
mixer-param-dly_mode = Delay type (0-2, default 0). 0 = ping-pong (bounces between left and right), 1 = independent left and right (each feeds back into its own line; set the right time with dly_steps_r), 2 = tape (ping-pong with slow wobble and feedback saturation)
mixer-param-dly_steps_r = Right delay time in sixteenth notes (0-16, default 0). 0 = same as dly_steps. With dly_mode 1, different times widen the stereo image
mixer-param-dly_feel = Rhythmic feel of the delay time (0-2, default 0). 0 = straight, 1 = dotted (x1.5), 2 = triplet (x2/3)
mixer-param-dly_wow = Delay time wobble depth (0-100, default 0). Slowly modulates the delay time for a tape feel. With dly_mode 2 a little wobble is added even at 0
mixer-param-dly_sat = Saturation in the delay feedback (0-100, default 0). Repeats get rounder and warmer. With dly_mode 2 a little is applied even at 0
mixer-param-rev_type = Reverb type (0-6, default 0). 0 = room (delay lines mixed together; dense and smooth), 1 = plate (short, dense, shimmering), 2 = gated (rings for rev_len after the sent sound stops, then cuts off), 3 = reverse (plays the sent sound backwards in blocks of rev_len; delayed by one block and swelling toward the end), 4 = hall (a long, smooth reverb; rev_size sets 1.2 to 6 seconds), 5 = previous room (parallel comb filters), 6 = previous plate
mixer-param-rev_len = Gate length / reverse block (10 ms units, 1-100, default 30). With rev_type 2 it is how long the reverb rings after the sound stops; with 3 it is the length of each reversed block (up to 1 s)
mixer-param-gate_th = Noise gate threshold (0-100, default 0 = off). The gate closes when the sound gets quiet, cutting tails and noise
mixer-param-gate_rel = How fast the noise gate closes (10 ms units, 1-100, default 20). Larger closes more slowly
mixer-param-ord_gate = Position of the noise gate in the effect chain (0-9, default 0). Lower values are applied first
mixer-param-deess = De-esser amount (0-100, default 0 = off). Reduces the high band only when it gets loud
mixer-param-deess_freq = Lower edge of the band the de-esser reduces (0-127, default 100; same scale as cutoff)
mixer-param-deess_th = De-esser threshold (1-100, default 30). Smaller starts reducing at quieter highs
mixer-param-ord_deess = Position of the de-esser in the effect chain (0-9, default 5)
mixer-param-exc = Exciter amount (0-100, default 0 = off). Adds harmonics made by distorting the highs for gloss and air
mixer-param-exc_freq = Lower edge of the band the exciter makes harmonics from (0-127, default 90; same scale as cutoff)
mixer-param-ord_exc = Position of the exciter in the effect chain (0-9, default 6)
mixer-param-img = Stereo width (0-200, default 100 = unchanged). 0 is mono, 200 doubles the side (left minus right) signal
mixer-param-img_mono = Removes the side signal below this cutoff, folding the lows to mono (0-127, default 0 = off; same scale as cutoff)
mixer-param-ord_img = Position of the stereo imager in the effect chain (0-9, default 9)
mixer-param-fshift = Frequency shifter amount (0-200, default 100 = 0 Hz; 4 Hz per step, so 0 is -400 Hz and 200 is +400 Hz). Breaks the harmonic ratios for a metallic sound
mixer-param-fshift_mix = Share of the shifted sound in the frequency shifter (0-100, default 50). 0 does not shift
mixer-param-ord_fshift = Position of the frequency shifter in the effect chain (0-9, default 7)
mixer-param-stut = Stutter: loops the most recent span of the sound, as a note value (0-96, default 0 = off). 16 repeats a 16th note, 12 a triplet; the span is recorded the moment it is switched on and then repeated. Up to about 2 seconds
mixer-param-stut_gate = Share of each stutter repeat that sounds (1-100, default 100); the rest is a rest, for a gated chop
mixer-param-ord_stut = Position of the stutter in the effect chain (0-9, default 9)
mixer-param-gate_hold = Noise-gate hold in 10 ms units (0-100, default 0): after the level falls below the threshold the gate stays open this long before it starts to close
mixer-param-fshift_fb = Frequency shifter feedback (0-95, default 0): feeds the shifted sound back so it climbs in steps of `fshift` Hz, a swirling riser
mixer-param-stut_dot = Dots for the stutter length (0-2, default 0): 1 makes it 1.5 times as long (a dotted note), 2 makes it 1.75 times (double dotted)
mixer-param-gr_fb = Granular feedback (%). Feeds the grain sound back into the recording, for a slowly evolving cloud. No effect while frozen or reading a recording (0-95)
mixer-param-gr_quant = Round the grain pitch to a scale (the played note is the root). 0 = off, 1 = semitones, 2 = major, 3 = minor, 4 = pentatonic. Rounds the gr_pitch and gr_jitter part
mixer-param-sat_os = Compute saturation (sat) at twice the rate (1). Reduces the aliasing grit when high notes are driven hard. Adds about 15 samples of delay
mixer-param-fold_os = Compute the wavefolder (fold) at twice the rate (1). 0 uses a light averaging only. Adds about 15 samples of delay
mixer-param-comp_ratio = Compressor ratio (10 = 1:1, 40 = 4:1, 200 = 20:1). 0 derives it from comp
mixer-param-comp_knee = Compressor knee width (dB). Starts compressing smoothly around the threshold. 0 = hard knee
mixer-param-comp_makeup = How much of the reduction the compressor makes up (%). 50 by default, 100 restores all of it
mixer-param-tape_os = Compute the tape saturation at twice the rate (1). Reduces aliasing. Adds about 15 samples of delay
mixer-param-comp_mix = Mix of the compressed and the original sound (%). 100 by default (compressed only); lower values blend in the original for parallel (New York) compression
mixer-param-trim = Input level of the track (%), before the track's effects; it also applies to sound received over a bus. 100 by default (unchanged), 50 is about -6 dB
mixer-param-fader = Output level of the track (%), after the track's effects and before pan, ducking, bus and sends (a mixer fader). 100 by default (unchanged)
mixer-param-duck = How deeply this track's volume dips each time the kick (@5) plays (%). Sidechain
mixer-param-duck_release = How fast the volume dipped by the sidechain comes back (10 ms units)
mixer-param-duck_attack = How fast the sidechain dips (milliseconds). Smaller dips more sharply (0 = instant; a sudden volume change can sound like distortion). The corners at the end of the dip and the start of the return are rounded over 0.8 times this time
mixer-param-rrev = Reverse reverb amount (0-100, 0 = off). A reverb tail swells backwards into the start of each note. Only takes effect when #synth va sets rrev_lead (milliseconds). A chord makes one swell
mixer-param-rrev_len = Reverse reverb swell length (20-500 ms, clamped to rrev_lead). Longer swells cost more processing
mixer-param-reso = String resonance send (0-100, default 0). Adds the sympathetic ringing of 88 strings reacting to what is playing. Only strings whose damper is up ring: all of them while the pedal is down (`%pedal=1`), otherwise only the strings of the keys being held. Lower strings ring longer, and it thickens as chords pile up
mixer-param-send_pre = Where the reverb, delay and chorus sends are taken from: 0 (default) = after `fader` (post-fader), 1 = before `fader` (pre-fader; lowering `fader` keeps the reverb amount). Pan and sidechain apply either way
