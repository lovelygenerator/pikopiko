# Descriptions of the sound-effect synth sfx, by key (`synth-<synth>`, `-tone-<n>`, `-param-<name>`, `-option-<name>`,
# `-preset-<name>`; see pikopiko::synth::text_key). Built into a static table by build.rs
# (pikopiko-textgen); SynthSpec::description and the other methods read it. Keep the keys the same in every language.

synth-sfx = Retro (8-bit style) sound-effect synth. Plays one sfxr-style parameter set once per note (one-shot). Tones are category presets (coin, laser, explosion, power-up, hit, jump, select, plain), overridden with %. The note pitch shifts the sound (o4 c is the pitch of %freq)
synth-sfx-tone-0 = Coin / item pickup (a short square wave that jumps up)
synth-sfx-tone-1 = Laser / shot (drops quickly from a high pitch)
synth-sfx-tone-2 = Explosion (low noise that lingers)
synth-sfx-tone-3 = Power-up (a rising sound repeated at short intervals)
synth-sfx-tone-4 = Damage / hit (a rough sound that drops quickly)
synth-sfx-tone-5 = Jump (the pitch rises)
synth-sfx-tone-6 = Select (a very short high sound)
synth-sfx-tone-7 = Plain (a short square wave; a starting point for your own sounds)
synth-sfx-param-wave = Waveform. 0 = square, 1 = sawtooth, 2 = sine, 3 = noise, 4 = triangle
synth-sfx-param-freq = Starting pitch (note number; the pitch when played with the note o4 c. 60 = o4 c, 69 = o4 a)
synth-sfx-param-slide = Pitch sweep. 100 = none; smaller falls, larger rises. For a difference d from 100, d³/1000 semitones/second (±100 is ±1000 semitones/second)
synth-sfx-param-dslide = Sweep acceleration. 100 = none. For a difference d from 100, d³/100 semitones/second²
synth-sfx-param-min_freq = Stops the sound when the pitch falls below this note number. 0 = never stop
synth-sfx-param-vib_depth = Vibrato depth (10-cent units; 100 is ±1000 cents)
synth-sfx-param-vib_speed = Vibrato speed (0.5 Hz units; 100 is 50 Hz)
synth-sfx-param-arp = Arpeggio: how far the pitch jumps after arp_time. 48 = none; the difference from 48 is the number of semitones (±48)
synth-sfx-param-arp_time = Time until the arpeggio jumps (10 ms units). 0 = no jump
synth-sfx-param-attack = Volume attack time (10 ms units)
synth-sfx-param-sustain = Time the volume is held after the attack (10 ms units)
synth-sfx-param-punch = How much the volume is raised at the start of sustain (%). It returns to normal during sustain
synth-sfx-param-decay = Time for the volume to fall to 0 (10 ms units)
synth-sfx-param-duty = Square wave duty cycle (%). 50 = a plain square wave; smaller is thinner
synth-sfx-param-duty_sweep = Duty cycle sweep. 100 = none; (difference from 100) × 4 %/second
synth-sfx-param-repeat = Interval at which the pitch, arpeggio and duty cycle restart (10 ms units). 0 = never
synth-sfx-param-lpf = Low-pass filter frequency. 30 Hz × 2^(value/10). 100 = off
synth-sfx-param-lpf_sweep = Low-pass frequency sweep. 100 = none; (difference from 100) × 1/second (in lpf units)
synth-sfx-param-lpf_res = Low-pass resonance
synth-sfx-param-hpf = High-pass filter frequency. 30 Hz × 2^(value/10). 0 = off
synth-sfx-param-hpf_sweep = High-pass frequency sweep. 100 = none; (difference from 100) × 1/second (in hpf units)
synth-sfx-param-flange = Flanger delay (layers a slightly delayed copy) (0.1 ms units, up to 10 ms). 0 = off
synth-sfx-param-flange_sweep = Flanger delay sweep. 100 = none; (difference from 100) × 0.05 ms/second
synth-sfx-param-vol = Volume (%)
synth-sfx-param-pan = Pan position (when played by the synth). 0 = left, 8 = center, 16 = right
synth-sfx-param-alias = 1 = stop computing the oscillator 4 times per sample and averaging, and use the previous sound that samples it at each sample point (high notes get aliasing grit). 0 (default) gives a cleaner sound with less aliasing
synth-sfx-library-coin = Coin (tone @0 as is)
synth-sfx-library-coin_double = A coin that jumps up twice (an octave up)
synth-sfx-library-item_get = Item pickup. A soft triangle wave rising a fifth
synth-sfx-library-laser = Laser (tone @1 as is)
synth-sfx-library-laser_heavy = A thick, long laser, thickened with the flanger
synth-sfx-library-shot = A short shot (a noisy pulse)
synth-sfx-library-explosion = Explosion (tone @2 as is)
synth-sfx-library-explosion_big = A big, long explosion that sinks low and slowly
synth-sfx-library-explosion_small = A small explosion / defeating an enemy
synth-sfx-library-powerup = Power-up (tone @3 as is)
synth-sfx-library-levelup = Level up. A sawtooth that keeps rising for a long time
synth-sfx-library-powerup_fast = A fast power-up. A short upward run
synth-sfx-library-hit = Damage (tone @4 as is)
synth-sfx-library-hit_noise = A noisy hit
synth-sfx-library-hit_heavy = A heavy, dull impact. Low and muffled
synth-sfx-library-jump = Jump (tone @5 as is)
synth-sfx-library-jump_high = A big jump that rises high and long
synth-sfx-library-jump_low = A low-pitched jump that rises from a low note
synth-sfx-library-select = Select (tone @6 as is)
synth-sfx-library-confirm = Confirm. Rises in two short steps
synth-sfx-library-cancel = Cancel. Falls briefly
synth-sfx-library-cursor = Cursor move. A very short triangle wave
synth-sfx-library-heart = A health pickup. A triangle wave that jumps up once
synth-sfx-library-laser_rapid = A very short shot for rapid fire
synth-sfx-library-explosion_far = A distant explosion, muffled and quieter
synth-sfx-library-powerdown = A power-down. A square wave whose pitch falls
synth-sfx-library-hit_soft = A light hit. A short, muffled sound
synth-sfx-library-jump_double = A double jump. The pitch jumps partway up the rise
synth-sfx-library-error_buzz = A buzzer for an action that is not allowed. A low, short square wave

# Comment lines of the built-in tone library files (replaced when get_tones shows a file in the display language). Keys are synth-<synth>-tonefile-<file>-<nth comment>
synth-sfx-tonefile-all-1 = Includes the whole sfx tone library (#include "@sfx/all")
synth-sfx-tonefile-pickup-1 = sfx tone library: pickups (coins, items) (#include "@sfx/pickup"). A sound effect is a tone @n (category) with % overrides, and one note plays it once (o4 c is the pitch of %freq)
synth-sfx-tonefile-shoot-1 = sfx tone library: shots and lasers (#include "@sfx/shoot"). A sound effect is a tone @n (category) with % overrides, and one note plays it once (o4 c is the pitch of %freq)
synth-sfx-tonefile-explosion-1 = sfx tone library: explosions (#include "@sfx/explosion"). A sound effect is a tone @n (category) with % overrides, and one note plays it once (o4 c is the pitch of %freq)
synth-sfx-tonefile-powerup-1 = sfx tone library: power-ups and level-ups (#include "@sfx/powerup"). A sound effect is a tone @n (category) with % overrides, and one note plays it once (o4 c is the pitch of %freq)
synth-sfx-tonefile-hit-1 = sfx tone library: hits and damage (#include "@sfx/hit"). A sound effect is a tone @n (category) with % overrides, and one note plays it once (o4 c is the pitch of %freq)
synth-sfx-tonefile-jump-1 = sfx tone library: jumps (#include "@sfx/jump"). A sound effect is a tone @n (category) with % overrides, and one note plays it once (o4 c is the pitch of %freq)
synth-sfx-tonefile-ui-1 = sfx tone library: UI sounds (select, confirm, cancel, cursor) (#include "@sfx/ui"). A sound effect is a tone @n (category) with % overrides, and one note plays it once (o4 c is the pitch of %freq)
