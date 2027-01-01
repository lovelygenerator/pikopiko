# Descriptions of the sound-effect synth sfx-hd, by key (`synth-<synth>`, `-tone-<n>`, `-param-<name>`, `-option-<name>`,
# `-preset-<name>`; see pikopiko::synth::text_key). Built into a static table by build.rs
# (pikopiko-textgen); SynthSpec::description and the other methods read it. Keep the keys the same in every language.

synth-sfx-hd = Modern sound-effect synth. Stacks four layers (sine, triangle, sawtooth, square, noise, metallic) and sweeps the pitch and filter of each layer. With distortion, reverb and limiter. Plays once per note (one-shot). Tones are category presets, overridden with %. The note pitch shifts the pitch and filter (o4 c is the base)
synth-sfx-hd-tone-0 = Laser (falling sawtooth and square waves with noise at the start)
synth-sfx-hd-tone-1 = Blaster / gunshot (a burst of noise and a low body)
synth-sfx-hd-tone-2 = Explosion (long noise, a sinking sub boom and falling debris afterwards)
synth-sfx-hd-tone-3 = Impact / hit (a sinking body, a dry crack and a metallic ring)
synth-sfx-hd-tone-4 = Item pickup (two rising notes and a sparkle)
synth-sfx-hd-tone-5 = UI click (very short)
synth-sfx-hd-tone-6 = UI confirm (two notes rising a fifth)
synth-sfx-hd-tone-7 = Whoosh (band-limited noise that swells and rises)
synth-sfx-hd-tone-8 = Charge (three layers rising over one second)
synth-sfx-hd-tone-9 = Electric shock (a fast-falling square wave, metallic sound and highly resonant noise)
synth-sfx-hd-param-l1_src = Layer 1: source. 0 = none, 1 = sine, 2 = triangle, 3 = sawtooth, 4 = square, 5 = noise, 6 = metallic (six square waves at odd ratios)
synth-sfx-hd-param-l1_level = Layer 1: volume (%)
synth-sfx-hd-param-l1_pitch = Layer 1: starting pitch (note number, when played with o4 c; not used for noise)
synth-sfx-hd-param-l1_pend = Layer 1: ending pitch (note number). Approaches it from pitch over ptime
synth-sfx-hd-param-l1_ptime = Layer 1: time for the pitch to reach pend (ms). Moves fast at first, then slowly
synth-sfx-hd-param-l1_attack = Layer 1: attack time (ms)
synth-sfx-hd-param-l1_decay = Layer 1: time to fall to -60 dB after the attack (ms)
synth-sfx-hd-param-l1_delay = Layer 1: delay before it starts (ms)
synth-sfx-hd-param-l1_ftype = Layer 1: filter type. 0 = low-pass, 1 = high-pass, 2 = band-pass
synth-sfx-hd-param-l1_cut = Layer 1: starting filter frequency (same scale as note numbers; 69 = 440 Hz, 135 = about 20 kHz). Follows the note pitch
synth-sfx-hd-param-l1_cend = Layer 1: ending filter frequency. Moves linearly from cut during attack and decay
synth-sfx-hd-param-l1_res = Layer 1: filter resonance
synth-sfx-hd-param-l2_src = Layer 2: source. 0 = none, 1 = sine, 2 = triangle, 3 = sawtooth, 4 = square, 5 = noise, 6 = metallic (six square waves at odd ratios)
synth-sfx-hd-param-l2_level = Layer 2: volume (%)
synth-sfx-hd-param-l2_pitch = Layer 2: starting pitch (note number, when played with o4 c; not used for noise)
synth-sfx-hd-param-l2_pend = Layer 2: ending pitch (note number). Approaches it from pitch over ptime
synth-sfx-hd-param-l2_ptime = Layer 2: time for the pitch to reach pend (ms). Moves fast at first, then slowly
synth-sfx-hd-param-l2_attack = Layer 2: attack time (ms)
synth-sfx-hd-param-l2_decay = Layer 2: time to fall to -60 dB after the attack (ms)
synth-sfx-hd-param-l2_delay = Layer 2: delay before it starts (ms)
synth-sfx-hd-param-l2_ftype = Layer 2: filter type. 0 = low-pass, 1 = high-pass, 2 = band-pass
synth-sfx-hd-param-l2_cut = Layer 2: starting filter frequency (same scale as note numbers; 69 = 440 Hz, 135 = about 20 kHz). Follows the note pitch
synth-sfx-hd-param-l2_cend = Layer 2: ending filter frequency. Moves linearly from cut during attack and decay
synth-sfx-hd-param-l2_res = Layer 2: filter resonance
synth-sfx-hd-param-l3_src = Layer 3: source. 0 = none, 1 = sine, 2 = triangle, 3 = sawtooth, 4 = square, 5 = noise, 6 = metallic (six square waves at odd ratios)
synth-sfx-hd-param-l3_level = Layer 3: volume (%)
synth-sfx-hd-param-l3_pitch = Layer 3: starting pitch (note number, when played with o4 c; not used for noise)
synth-sfx-hd-param-l3_pend = Layer 3: ending pitch (note number). Approaches it from pitch over ptime
synth-sfx-hd-param-l3_ptime = Layer 3: time for the pitch to reach pend (ms). Moves fast at first, then slowly
synth-sfx-hd-param-l3_attack = Layer 3: attack time (ms)
synth-sfx-hd-param-l3_decay = Layer 3: time to fall to -60 dB after the attack (ms)
synth-sfx-hd-param-l3_delay = Layer 3: delay before it starts (ms)
synth-sfx-hd-param-l3_ftype = Layer 3: filter type. 0 = low-pass, 1 = high-pass, 2 = band-pass
synth-sfx-hd-param-l3_cut = Layer 3: starting filter frequency (same scale as note numbers; 69 = 440 Hz, 135 = about 20 kHz). Follows the note pitch
synth-sfx-hd-param-l3_cend = Layer 3: ending filter frequency. Moves linearly from cut during attack and decay
synth-sfx-hd-param-l3_res = Layer 3: filter resonance
synth-sfx-hd-param-l4_src = Layer 4: source. 0 = none, 1 = sine, 2 = triangle, 3 = sawtooth, 4 = square, 5 = noise, 6 = metallic (six square waves at odd ratios)
synth-sfx-hd-param-l4_level = Layer 4: volume (%)
synth-sfx-hd-param-l4_pitch = Layer 4: starting pitch (note number, when played with o4 c; not used for noise)
synth-sfx-hd-param-l4_pend = Layer 4: ending pitch (note number). Approaches it from pitch over ptime
synth-sfx-hd-param-l4_ptime = Layer 4: time for the pitch to reach pend (ms). Moves fast at first, then slowly
synth-sfx-hd-param-l4_attack = Layer 4: attack time (ms)
synth-sfx-hd-param-l4_decay = Layer 4: time to fall to -60 dB after the attack (ms)
synth-sfx-hd-param-l4_delay = Layer 4: delay before it starts (ms)
synth-sfx-hd-param-l4_ftype = Layer 4: filter type. 0 = low-pass, 1 = high-pass, 2 = band-pass
synth-sfx-hd-param-l4_cut = Layer 4: starting filter frequency (same scale as note numbers; 69 = 440 Hz, 135 = about 20 kHz). Follows the note pitch
synth-sfx-hd-param-l4_cend = Layer 4: ending filter frequency. Moves linearly from cut during attack and decay
synth-sfx-hd-param-l4_res = Layer 4: filter resonance
synth-sfx-hd-param-drive = Distortion strength (rounded off with tanh)
synth-sfx-hd-param-rev = Amount sent to the reverb (%)
synth-sfx-hd-param-rev_size = Reverb size (length of the tail)
synth-sfx-hd-param-length = Multiplier applied to all times (ptime, attack, decay, delay) (%)
synth-sfx-hd-param-vol = Volume (%)
synth-sfx-hd-param-pan = Pan position. 0 = left, 8 = center, 16 = right
synth-sfx-hd-library-hd_laser = Laser (tone @0 as is)
synth-sfx-hd-library-hd_laser_heavy = A thick, long laser with a low layer added and stronger distortion
synth-sfx-hd-library-hd_blaster = Blaster (tone @1 as is)
synth-sfx-hd-library-hd_shotgun = Shotgun. A long burst of noise and a heavy body
synth-sfx-hd-library-hd_explosion = Explosion (tone @2 as is)
synth-sfx-hd-library-hd_explosion_big = A big, long explosion with a wide reverb
synth-sfx-hd-library-hd_explosion_small = A small explosion / defeating an enemy
synth-sfx-hd-library-hd_impact = Impact (tone @3 as is)
synth-sfx-hd-library-hd_hit_metal = Hitting metal, with a long metallic ring
synth-sfx-hd-library-hd_pickup = Item (tone @4 as is)
synth-sfx-hd-library-hd_coin = Coin. Two short, high notes
synth-sfx-hd-library-hd_ding = A bell-like pair of long notes that decay slowly
synth-sfx-hd-library-hd_click = Click (tone @5 as is)
synth-sfx-hd-library-hd_confirm = Confirm (tone @6 as is)
synth-sfx-hd-library-hd_cancel = Cancel. Two falling notes
synth-sfx-hd-library-hd_error = Error. A low square wave twice
synth-sfx-hd-library-hd_whoosh = Whoosh (tone @7 as is)
synth-sfx-hd-library-hd_dash = Dash. A short, sharp whoosh
synth-sfx-hd-library-hd_swipe = A quick swipe that cuts off short
synth-sfx-hd-library-hd_charge = Charge (tone @8 as is)
synth-sfx-hd-library-hd_boost = Boost (shorter than tone @8). Rises quickly
synth-sfx-hd-library-hd_levelup = Level up. Three notes rise in turn and the last one rings on
synth-sfx-hd-library-hd_zap = Electric shock (tone @9 as is)

# Comment lines of the built-in tone library files (replaced when get_tones shows a file in the display language). Keys are synth-<synth>-tonefile-<file>-<nth comment>
synth-sfx-hd-tonefile-all-1 = Includes the whole sfx-hd tone library (#include "@sfx-hd/all")
synth-sfx-hd-tonefile-shoot-1 = sfx-hd tone library: shots and lasers (#include "@sfx-hd/shoot"). A sound effect is a tone @n (category) with % overrides, and one note plays it once (o4 c is the reference pitch)
synth-sfx-hd-tonefile-explosion-1 = sfx-hd tone library: explosions (#include "@sfx-hd/explosion"). A sound effect is a tone @n (category) with % overrides, and one note plays it once (o4 c is the reference pitch)
synth-sfx-hd-tonefile-hit-1 = sfx-hd tone library: hits and damage (#include "@sfx-hd/hit"). A sound effect is a tone @n (category) with % overrides, and one note plays it once (o4 c is the reference pitch)
synth-sfx-hd-tonefile-pickup-1 = sfx-hd tone library: pickups (coins, items) (#include "@sfx-hd/pickup"). A sound effect is a tone @n (category) with % overrides, and one note plays it once (o4 c is the reference pitch)
synth-sfx-hd-tonefile-ui-1 = sfx-hd tone library: UI sounds (click, confirm, cancel, error) (#include "@sfx-hd/ui"). A sound effect is a tone @n (category) with % overrides, and one note plays it once (o4 c is the reference pitch)
synth-sfx-hd-tonefile-move-1 = sfx-hd tone library: movement (whoosh, dash) (#include "@sfx-hd/move"). A sound effect is a tone @n (category) with % overrides, and one note plays it once (o4 c is the reference pitch)
synth-sfx-hd-tonefile-powerup-1 = sfx-hd tone library: charge and power-ups (#include "@sfx-hd/powerup"). A sound effect is a tone @n (category) with % overrides, and one note plays it once (o4 c is the reference pitch)
