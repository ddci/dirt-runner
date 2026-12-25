//! Fully synthesised audio: engine, tyres in mud, water, wind. No samples are loaded.
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Default, Debug)]
pub struct AudioParams {
    pub rpm: f32,
    /// an electric car: the engine is its quiet generator, and the motor (speed in rpm, effort 0..1) whines
    pub electric: bool,
    pub motor: f32,
    pub effort: f32,
    pub load: f32,
    pub slip: f32,
    pub mud: f32,
    pub water: f32,
    pub speed: f32,
    pub interior: f32,
    pub paused: bool,
    /// impact sounds queued by the game: a small ring, `hit_seq` counts everything ever queued
    pub hits: [Hit; 8],
    pub hit_seq: u32,
    // village and forest ambience (gains already include distance)
    pub bark: f32,
    pub cluck: f32,
    pub chop_seq: u32,
    pub chop_gain: f32,
    pub night: f32,
    /// how close the listener is to the village (0..1)
    pub village: f32,
    /// rain intensity 0..1
    pub rain: f32,
}

/// One thing hitting another: what it sounded like and how hard.
#[derive(Clone, Copy, Default, Debug)]
pub struct Hit {
    pub kind: u8,
    pub gain: f32,
}
/// sheet metal and a heavy chassis: the truck running into something solid
pub const HIT_METAL: u8 = 0;
/// timber snapping: fence boards, a trunk, a pole
pub const HIT_CRACK: u8 = 1;
/// a log or a plank knocking against something
pub const HIT_KNOCK: u8 = 2;
/// an empty drum, a bucket, a milk churn
pub const HIT_HOLLOW: u8 = 3;
/// something heavy landing on soft ground, hay
pub const HIT_THUD: u8 = 4;
pub const HIT_GLASS: u8 = 5;
pub const HIT_SPLASH: u8 = 6;
pub const HIT_STONE: u8 = 7;

impl AudioParams {
    /// Queue an impact sound (gain 0..1, already attenuated for distance).
    pub fn hit(&mut self, kind: u8, gain: f32) {
        if gain < 0.015 {
            return;
        }
        self.hits[(self.hit_seq % 8) as usize] = Hit { kind, gain: gain.min(1.0) };
        self.hit_seq = self.hit_seq.wrapping_add(1);
    }
}

pub struct Audio {
    shared: Arc<Mutex<AudioParams>>,
    #[cfg(feature = "audio")]
    _stream: Option<cpal::Stream>,
}

struct Synth {
    sr: f32,
    p: AudioParams,
    rpm: f32,
    load: f32,
    phase: f32,
    cycle_jit: [f32; 8],
    noise: u32,
    lp1: f32,
    lp2: f32,
    mud_bp: (f32, f32),
    mud_env: f32,
    mud_lfo: f32,
    water_hp: f32,
    water_lp: f32,
    wind_lp: f32,
    road_lp: f32,
    gain: f32,
    slip_s: f32,
    mud_s: f32,
    water_s: f32,
    speed_s: f32,
    motor_s: f32,
    effort_s: f32,
    motor_ph: f32,
}

impl Synth {
    fn new(sr: f32) -> Synth {
        Synth { sr, p: AudioParams { rpm: 650.0, ..Default::default() }, rpm: 650.0, load: 0.0, phase: 0.0, cycle_jit: [1.0; 8], noise: 0x1234567, lp1: 0.0, lp2: 0.0, mud_bp: (0.0, 0.0), mud_env: 0.0, mud_lfo: 0.0, water_hp: 0.0, water_lp: 0.0, wind_lp: 0.0, road_lp: 0.0, gain: 0.0, slip_s: 0.0, mud_s: 0.0, water_s: 0.0, speed_s: 0.0, motor_s: 0.0, effort_s: 0.0, motor_ph: 0.0 }
    }
    #[inline]
    fn rnd(&mut self) -> f32 {
        self.noise ^= self.noise << 13;
        self.noise ^= self.noise >> 17;
        self.noise ^= self.noise << 5;
        (self.noise >> 8) as f32 / 8388608.0 - 1.0
    }
    fn sample(&mut self) -> f32 {
        let k = 1.0 - (-1.0 / (0.06 * self.sr)).exp();
        self.rpm += (self.p.rpm.max(300.0) - self.rpm) * k;
        self.load += (self.p.load - self.load) * k;
        self.slip_s += (self.p.slip.min(8.0) - self.slip_s) * k * 0.5;
        self.mud_s += (self.p.mud - self.mud_s) * k * 0.5;
        self.water_s += (self.p.water - self.water_s) * k * 0.5;
        self.speed_s += (self.p.speed - self.speed_s) * k * 0.5;
        let target_gain = if self.p.paused { 0.0 } else { 1.0 };
        self.gain += (target_gain - self.gain) * k * 0.3;

        // ---- engine: one 4-stroke cycle = 2 revolutions; 8 uneven firing pulses per cycle
        let cyc = self.rpm / 120.0;
        self.phase += cyc / self.sr;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            for i in 0..8 {
                self.cycle_jit[i] = 1.0 + self.rnd() * 0.16;
            }
        }
        let ph = self.phase * 8.0;
        let cyl = (ph as usize).min(7);
        let f = ph - cyl as f32;
        // each firing: sharp attack, exponential decay; cross-plane style uneven emphasis
        let emph = [1.0, 0.72, 0.9, 0.62, 1.0, 0.7, 0.86, 0.66][cyl] * self.cycle_jit[cyl];
        let pulse = (-(f * (5.0 + 3.0 * self.load))).exp() * (f * 34.0).min(1.0);
        let tau = std::f32::consts::TAU;
        let tone = (self.phase * tau * 8.0).sin() * 0.5 + (self.phase * tau * 4.0).sin() * 0.55 + (self.phase * tau * 16.0).sin() * 0.22 + (self.phase * tau * 2.0).sin() * 0.3 + (self.phase * tau * 12.0 + 0.7).sin() * 0.18;
        let n = self.rnd();
        let raw = pulse * emph * (0.75 + 0.5 * n * (0.3 + self.load)) + tone * (0.32 + 0.3 * self.load);
        // low-pass opens up with revs and load
        let cutoff = 200.0 + self.rpm * 0.5 + self.load * 800.0 - self.p.interior * 120.0;
        let a = 1.0 - (-tau * cutoff / self.sr).exp();
        self.lp1 += (raw - self.lp1) * a;
        self.lp2 += (self.lp1 - self.lp2) * a;
        let engine = self.lp2 * (0.42 + 0.5 * self.load + self.rpm / 9000.0);

        // ---- a small four-cylinder far away behind insulation, and the gears and magnets of the motor
        let engine = if self.p.electric {
            self.motor_s += (self.p.motor - self.motor_s) * k;
            self.effort_s += (self.p.effort - self.effort_s) * k;
            let hz = self.motor_s / 60.0;
            self.motor_ph = (self.motor_ph + hz / self.sr).fract();
            let whine = (self.motor_ph * tau * 8.0).sin() * 0.6 + (self.motor_ph * tau * 24.0).sin() * 0.16 * crate::util::saturate(1.0 - hz / 160.0);
            engine * 0.3 * crate::util::saturate(self.p.rpm / 1000.0) + whine * (0.012 + 0.05 * self.effort_s) * crate::util::saturate(hz / 25.0) * (1.0 - 0.4 * self.p.interior)
        } else {
            engine
        };

        // ---- mud squelch: band-passed noise with a lumpy envelope
        let n2 = self.rnd();
        self.mud_lfo += (self.rnd() * 0.5 + 0.5 - self.mud_lfo) * (9.0 / self.sr);
        let bp_f = 180.0 + 500.0 * self.mud_lfo + self.slip_s * 40.0;
        let w = tau * bp_f / self.sr;
        self.mud_bp.0 += w * (n2 - self.mud_bp.0 - self.mud_bp.1 * 0.5);
        self.mud_bp.1 += w * self.mud_bp.0;
        let mud_target = (self.mud_s * (0.25 + self.slip_s * 0.2 + self.speed_s * 0.06)).min(1.2);
        self.mud_env += (mud_target * (0.5 + self.mud_lfo) - self.mud_env) * (20.0 / self.sr);
        let mud = self.mud_bp.0 * self.mud_env * 0.5;

        // ---- water: bright hiss
        let n3 = self.rnd();
        self.water_lp += (n3 - self.water_lp) * 0.55;
        let hp = n3 - self.water_lp;
        self.water_hp += (hp - self.water_hp) * 0.4;
        let water = self.water_hp * self.water_s.min(1.5) * 0.3;

        // ---- rolling / wind noise
        let n4 = self.rnd();
        self.road_lp += (n4 - self.road_lp) * 0.035;
        self.wind_lp += (n4 - self.wind_lp) * 0.008;
        let road = self.road_lp * (self.speed_s * 0.035).min(0.5) * (1.0 - self.mud_s * 0.5) + self.wind_lp * (self.speed_s * 0.05).min(0.8);

        let mix = engine * 0.42 + mud + water + road * 0.6;
        // soft clip
        let out = (mix * 0.85).tanh();
        out * self.gain * 0.45
    }
}

impl Audio {
    pub fn new(enabled: bool) -> Audio {
        let shared = Arc::new(Mutex::new(AudioParams { rpm: 650.0, ..Default::default() }));
        #[cfg(feature = "audio")]
        {
            let stream = if enabled { Self::start(shared.clone()) } else { None };
            if enabled && stream.is_none() {
                eprintln!("audio: no usable output device, running silent");
            }
            Audio { shared, _stream: stream }
        }
        #[cfg(not(feature = "audio"))]
        {
            let _ = enabled;
            Audio { shared }
        }
    }

    #[cfg(feature = "audio")]
    fn start(shared: Arc<Mutex<AudioParams>>) -> Option<cpal::Stream> {
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
        let host = cpal::default_host();
        let device = host.default_output_device()?;
        let config = device.default_output_config().ok()?;
        if config.sample_format() != cpal::SampleFormat::F32 {
            return None;
        }
        let channels = config.channels() as usize;
        let sr = config.sample_rate() as f32;
        let mut synth = Synth::new(sr);
        let mut amb = Ambience::new(sr);
        let stream = device
            .build_output_stream(
                &config.into(),
                move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    if let Ok(p) = shared.try_lock() {
                        synth.p = *p;
                    }
                    for frame in data.chunks_mut(channels) {
                        let s = synth.sample() + amb.sample(&synth.p, synth.gain);
                        for ch in frame.iter_mut() {
                            *ch = s;
                        }
                    }
                },
                |e| eprintln!("audio error: {e}"),
                None,
            )
            .ok()?;
        stream.play().ok()?;
        Some(stream)
    }

    pub fn set(&self, p: AudioParams) {
        if let Ok(mut g) = self.shared.lock() {
            *g = p;
        }
    }
}

/// A mono recording played back with linear resampling.
struct Sample {
    data: Vec<f32>,
    sr: f32,
}

fn load_wav(bytes: &[u8]) -> Sample {
    // minimal RIFF/WAVE reader: 16-bit PCM mono
    let mut sr = 22050.0;
    let mut data = Vec::new();
    let mut i = 12;
    while i + 8 <= bytes.len() {
        let id = &bytes[i..i + 4];
        let len = u32::from_le_bytes([bytes[i + 4], bytes[i + 5], bytes[i + 6], bytes[i + 7]]) as usize;
        let body = &bytes[i + 8..(i + 8 + len).min(bytes.len())];
        if id == b"fmt " && body.len() >= 8 {
            sr = u32::from_le_bytes([body[4], body[5], body[6], body[7]]) as f32;
        } else if id == b"data" {
            data = body.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect();
        }
        i += 8 + len + (len & 1);
    }
    if data.is_empty() {
        data.push(0.0);
    }
    Sample { data, sr }
}

impl Sample {
    /// Read at fractional position `pos` (in source samples), wrapping around.
    #[inline]
    fn at(&self, pos: f64) -> f32 {
        let n = self.data.len();
        let i = pos as usize % n;
        let f = (pos - pos.floor()) as f32;
        self.data[i] * (1.0 - f) + self.data[(i + 1) % n] * f
    }
}

/// One impact sound: a few decaying resonances (what the object is made of), a burst of filtered
/// noise (the contact itself), an optional crackle (splintering, crumpling) and a low thump (weight).
#[derive(Clone, Copy, Default)]
struct Voice {
    on: bool,
    t: f32,
    dur: f32,
    gain: f32,
    nm: usize,
    ph: [f32; 8],
    w: [f32; 8],
    env: [f32; 8],
    dec: [f32; 8],
    n_env: f32,
    n_dec: f32,
    n_att: f32,
    lp: f32,
    lpb: f32,
    lp2: f32,
    lp_k: f32,
    hp_k: f32,
    crackle: f32,
    c_env: f32,
    c_dec: f32,
    sub_ph: f32,
    sub_f0: f32,
    sub_f1: f32,
    sub_env: f32,
    sub_dec: f32,
}

impl Voice {
    fn strike(kind: u8, gain: f32, sr: f32, r: [f32; 3], seeds: [f32; 8]) -> Voice {
        let tau = std::f32::consts::TAU;
        let dec = |t: f32| (-1.0 / (t * sr)).exp();
        let pole = |fc: f32| 1.0 - (-tau * fc / sr).exp();
        let mut v = Voice { on: true, gain, ..Default::default() };
        // every strike is pitched a little differently
        let pitch = 0.82 + 0.36 * r[0];
        let mut modes = |v: &mut Voice, f: &[f32], t0: f32, t1: f32, amp: f32| {
            v.nm = f.len().min(8);
            for k in 0..v.nm {
                v.w[k] = tau * f[k] * pitch * (0.97 + 0.06 * seeds[k]) / sr;
                v.dec[k] = dec(t0 + (t1 - t0) * seeds[(k + 3) % 8]);
                v.env[k] = amp * (0.5 + 0.5 * seeds[(k + 5) % 8]) / (1.0 + k as f32 * 0.35);
                v.ph[k] = seeds[k] * tau;
            }
        };
        match kind {
            HIT_METAL => {
                // a heavy chassis stopping: thump, crumpling sheet metal, a dull rattle of panels
                modes(&mut v, &[173.0, 311.0, 547.0, 811.0, 1230.0, 1873.0], 0.05, 0.16, 0.07 + 0.05 * gain);
                (v.n_env, v.n_dec, v.lp_k, v.hp_k) = (1.0, dec(0.06 + 0.05 * gain), pole(1700.0), pole(160.0));
                (v.crackle, v.c_env, v.c_dec) = (190.0 / sr, 0.7, dec(0.1 + 0.12 * gain));
                (v.sub_f0, v.sub_f1, v.sub_env, v.sub_dec) = (82.0, 36.0, 1.2, dec(0.12));
                v.dur = 1.0;
            }
            HIT_CRACK => {
                // dry timber letting go: a sharp snap and a spray of splinter noise
                modes(&mut v, &[240.0, 410.0, 690.0, 1120.0], 0.02, 0.05, 0.28);
                (v.n_env, v.n_dec, v.lp_k, v.hp_k) = (1.0, dec(0.014), pole(4200.0), pole(500.0));
                (v.crackle, v.c_env, v.c_dec) = (170.0 / sr, 0.9, dec(0.06 + 0.1 * r[1]));
                (v.sub_f0, v.sub_f1, v.sub_env, v.sub_dec) = (120.0, 70.0, 0.35, dec(0.03));
                v.dur = 0.6;
            }
            HIT_KNOCK => {
                modes(&mut v, &[190.0, 345.0, 520.0, 880.0], 0.03, 0.06, 0.5);
                (v.n_env, v.n_dec, v.lp_k, v.hp_k) = (0.45, dec(0.004), pole(3200.0), pole(300.0));
                v.dur = 0.35;
            }
            HIT_HOLLOW => {
                // thin steel round a volume of air: it rings
                modes(&mut v, &[96.0, 187.0, 263.0, 398.0, 571.0, 742.0, 1010.0], 0.18, 0.45, 0.22);
                (v.n_env, v.n_dec, v.lp_k, v.hp_k) = (0.5, dec(0.006), pole(4200.0), pole(400.0));
                (v.sub_f0, v.sub_f1, v.sub_env, v.sub_dec) = (88.0, 80.0, 0.3, dec(0.07));
                v.dur = 1.6;
            }
            HIT_THUD => {
                (v.n_env, v.n_dec, v.lp_k, v.hp_k) = (0.7, dec(0.07), pole(420.0), pole(40.0));
                (v.sub_f0, v.sub_f1, v.sub_env, v.sub_dec) = (74.0, 40.0, 1.0, dec(0.11));
                v.dur = 0.8;
            }
            HIT_GLASS => {
                let f: Vec<f32> = (0..8).map(|k| 2400.0 + 620.0 * k as f32 + 400.0 * seeds[k]).collect();
                modes(&mut v, &f, 0.06, 0.28, 0.1);
                (v.n_env, v.n_dec, v.lp_k, v.hp_k) = (0.8, dec(0.045), pole(9000.0), pole(2800.0));
                (v.crackle, v.c_env, v.c_dec) = (420.0 / sr, 0.8, dec(0.22));
                v.dur = 1.2;
            }
            HIT_SPLASH => {
                (v.n_env, v.n_dec, v.lp_k, v.hp_k) = (0.9, dec(0.2 + 0.15 * r[1]), pole(3400.0), pole(380.0));
                v.n_att = 0.02;
                (v.crackle, v.c_env, v.c_dec) = (220.0 / sr, 0.5, dec(0.3));
                (v.sub_f0, v.sub_f1, v.sub_env, v.sub_dec) = (95.0, 55.0, 0.35, dec(0.06));
                v.dur = 1.4;
            }
            _ => {
                // stone or concrete: a hard, short click
                modes(&mut v, &[420.0, 870.0, 1510.0, 2300.0], 0.008, 0.02, 0.4);
                (v.n_env, v.n_dec, v.lp_k, v.hp_k) = (0.8, dec(0.004), pole(6000.0), pole(700.0));
                v.dur = 0.25;
            }
        }
        v
    }

    fn sample(&mut self, dt: f32, noise: f32, chance: f32) -> f32 {
        let tau = std::f32::consts::TAU;
        self.t += dt;
        if self.t >= self.dur {
            self.on = false;
            return 0.0;
        }
        let mut o = 0.0;
        for k in 0..self.nm {
            self.ph[k] += self.w[k];
            if self.ph[k] > tau {
                self.ph[k] -= tau;
            }
            o += self.ph[k].sin() * self.env[k];
            self.env[k] *= self.dec[k];
        }
        // contact noise, with crackle impulses riding on it
        let mut n = noise * self.n_env;
        if self.n_att > 0.0 {
            n *= (self.t / self.n_att).min(1.0);
        }
        if self.c_env > 0.001 {
            if chance < self.crackle {
                n += (noise.signum()) * 5.0 * self.c_env * (0.3 + chance / self.crackle * 0.7);
            }
            self.c_env *= self.c_dec;
        }
        self.n_env *= self.n_dec;
        // two low-pass stages (a proper roll-off), then the lows are taken back out
        self.lp += (n - self.lp) * self.lp_k;
        self.lpb += (self.lp - self.lpb) * self.lp_k;
        self.lp2 += (self.lpb - self.lp2) * self.hp_k;
        o += (self.lpb - self.lp2) * 1.5;
        if self.sub_env > 0.001 {
            let f = self.sub_f1 + (self.sub_f0 - self.sub_f1) * (-self.t * 22.0).exp();
            self.sub_ph += tau * f * dt;
            o += self.sub_ph.sin() * self.sub_env;
            self.sub_env *= self.sub_dec;
        }
        // fade the tail so a stolen voice never clicks
        o * self.gain * (1.0 - (self.t / self.dur).powi(4))
    }
}

/// Everything that is not the truck: crashes, wind, and recorded forest and farmyard ambience.
struct Ambience {
    sr: f32,
    rng: u32,
    // impacts
    last_hit: u32,
    voices: [Voice; 14],
    // recordings
    forest: Sample,
    hens: Sample,
    rooster: Sample,
    forest_pos: f64,
    hens_pos: f64,
    rooster_pos: f64,
    rooster_on: bool,
    rooster_gap: f32,
    forest_gain: f32,
    hens_gain: f32,
    // wind
    wind_lp: f32,
    wind_lp2: f32,
    wind_lfo: f32,
    rain_lp: f32,
    rain_lp2: f32,
    rain_lp3: f32,
}

impl Ambience {
    fn new(sr: f32) -> Ambience {
        Ambience {
            sr,
            rng: 0x9E3779B9,
            last_hit: 0,
            voices: [Voice::default(); 14],
            forest: load_wav(include_bytes!("../assets/sounds/forest.wav")),
            hens: load_wav(include_bytes!("../assets/sounds/hens.wav")),
            rooster: load_wav(include_bytes!("../assets/sounds/rooster.wav")),
            forest_pos: 0.0,
            hens_pos: 0.0,
            rooster_pos: 0.0,
            rooster_on: false,
            rooster_gap: 12.0,
            forest_gain: 0.0,
            hens_gain: 0.0,
            wind_lp: 0.0,
            wind_lp2: 0.0,
            wind_lfo: 0.5,
            rain_lp: 0.0,
            rain_lp2: 0.0,
            rain_lp3: 0.0,
        }
    }
    #[inline]
    fn rnd(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / 16777216.0
    }
    fn sample(&mut self, p: &AudioParams, master: f32) -> f32 {
        let dt = 1.0 / self.sr;
        let _tau = std::f32::consts::TAU;
        let mut out = 0.0;
        // ---- impacts: every hit gets its own voice, shaped by what was struck
        while self.last_hit != p.hit_seq {
            // if more than a ring-full arrived at once, the oldest are gone
            if p.hit_seq.wrapping_sub(self.last_hit) > 8 {
                self.last_hit = p.hit_seq.wrapping_sub(8);
            }
            let h = p.hits[(self.last_hit % 8) as usize];
            self.last_hit = self.last_hit.wrapping_add(1);
            // take a free voice, or the one that has all but died away
            let mut k = 0;
            let mut best = f32::MAX;
            for (i, v) in self.voices.iter().enumerate() {
                let level = if v.on { v.gain * (1.0 - v.t / v.dur).max(0.0) } else { -1.0 };
                if level < best {
                    best = level;
                    k = i;
                }
            }
            let (r1, r2, r3) = (self.rnd(), self.rnd(), self.rnd());
            let mut seeds = [0.0f32; 8];
            for s in seeds.iter_mut() {
                *s = self.rnd();
            }
            self.voices[k] = Voice::strike(h.kind, h.gain, self.sr, [r1, r2, r3], seeds);
        }
        let mut hits = 0.0;
        for k in 0..self.voices.len() {
            if self.voices[k].on {
                let (n, c) = (self.rnd() * 2.0 - 1.0, self.rnd());
                hits += self.voices[k].sample(dt, n, c);
            }
        }
        // soft limit so a pile-up does not clip
        out += hits / (1.0 + hits.abs() * 0.6) * (1.0 - p.interior * 0.25);
        // ---- recorded birdsong by day, quieter from inside the cab and when the engine works hard
        let day = (1.0 - p.night) * (1.0 - p.interior * 0.55) * (1.0 - p.load * 0.35);
        self.forest_gain += (day * 0.5 - self.forest_gain) * (2.0 * dt);
        self.forest_pos += (self.forest.sr / self.sr) as f64;
        if self.forest_pos >= self.forest.data.len() as f64 {
            self.forest_pos -= self.forest.data.len() as f64;
        }
        out += self.forest.at(self.forest_pos) * self.forest_gain;
        // ---- hens near the listener
        self.hens_gain += ((p.cluck.min(1.2) * 0.5) * (1.0 - p.interior * 0.5) - self.hens_gain) * (3.0 * dt);
        if self.hens_gain > 0.002 {
            self.hens_pos += (self.hens.sr / self.sr) as f64;
            if self.hens_pos >= self.hens.data.len() as f64 {
                self.hens_pos -= self.hens.data.len() as f64;
            }
            out += self.hens.at(self.hens_pos) * self.hens_gain;
        }
        // ---- a rooster somewhere in the village now and then
        if self.rooster_on {
            self.rooster_pos += (self.rooster.sr / self.sr) as f64;
            if self.rooster_pos >= (self.rooster.data.len() - 1) as f64 {
                self.rooster_on = false;
            } else {
                out += self.rooster.at(self.rooster_pos) * p.village.min(1.0) * 0.3 * (1.0 - p.interior * 0.5);
            }
        } else {
            self.rooster_gap -= dt;
            if self.rooster_gap <= 0.0 {
                self.rooster_gap = 28.0 + self.rnd() * 50.0;
                if p.village > 0.15 && p.night < 0.5 {
                    self.rooster_on = true;
                    self.rooster_pos = 0.0;
                }
            }
        }
        // ---- wind in the crowns: soft, slowly breathing noise
        let n = self.rnd() * 2.0 - 1.0;
        self.wind_lfo += (self.rnd() - self.wind_lfo) * (0.3 * dt);
        self.wind_lp += (n - self.wind_lp) * 0.03;
        self.wind_lp2 += (self.wind_lp - self.wind_lp2) * 0.08;
        out += self.wind_lp2 * (0.06 + 0.2 * self.wind_lfo) * (1.0 - p.interior * 0.5);
        // ---- rain: a broad hiss with a softer patter underneath
        if p.rain > 0.01 {
            let n = self.rnd() * 2.0 - 1.0;
            self.rain_lp += (n - self.rain_lp) * 0.55;
            self.rain_lp2 += (self.rain_lp - self.rain_lp2) * 0.06;
            let patter = if self.rnd() < 0.004 { (self.rnd() - 0.5) * 3.0 } else { 0.0 };
            self.rain_lp3 += (patter - self.rain_lp3) * 0.2;
            out += ((self.rain_lp - self.rain_lp2) * 0.13 + self.rain_lp3 * 0.4) * p.rain * (1.0 - p.interior * 0.45);
        }
        out * master * 0.7
    }
}

/// Render the mix off-line (for checking levels without a sound device).
pub fn render_offline(p: AudioParams, secs: f32, sr: f32) -> Vec<f32> {
    let mut synth = Synth::new(sr);
    let mut amb = Ambience::new(sr);
    synth.p = p;
    // any queued impact is struck one second in, once the mix has faded up
    let mut quiet = p;
    quiet.hit_seq = 0;
    (0..(secs * sr) as usize).map(|i| synth.sample() + amb.sample(if (i as f32) < sr { &quiet } else { &p }, synth.gain)).collect()
}
