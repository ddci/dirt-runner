//! Time of day, sun, sky colours, fog and wind.
use crate::util::*;
use glam::Vec3;

#[derive(Clone, Copy, Debug)]
pub struct Env {
    pub hour: f32,
    pub sun_dir: Vec3,
    pub sun_color: Vec3,
    pub sun_disc: f32,
    pub amb_sky: Vec3,
    pub amb_horizon: Vec3,
    pub amb_ground: Vec3,
    pub fog_color: Vec3,
    pub fog_density: f32,
    pub fog_falloff: f32,
    pub fog_base: f32,
    pub sun_scatter: f32,
    pub exposure: f32,
    pub cloudiness: f32,
    pub wind_dir: [f32; 2],
    pub wind_strength: f32,
    pub night: f32,
}

fn grad(stops: &[(f32, Vec3)], x: f32) -> Vec3 {
    if x <= stops[0].0 {
        return stops[0].1;
    }
    for w in stops.windows(2) {
        if x <= w[1].0 {
            let t = (x - w[0].0) / (w[1].0 - w[0].0);
            return w[0].1.lerp(w[1].1, t);
        }
    }
    stops[stops.len() - 1].1
}

impl Env {
    pub fn from_hour(hour: f32) -> Env {
        let h = hour.rem_euclid(24.0);
        // Summer day at ~58 N: sunrise 5:00, sunset 21:00.
        let day_t = (h - 5.0) / 16.0;
        let elev_deg = if (0.0..=1.0).contains(&day_t) { 50.0 * (day_t * std::f32::consts::PI).sin() } else { -12.0 * (((h + 3.0).rem_euclid(24.0)) / 8.0 * std::f32::consts::PI).sin().abs() - 1.0 };
        let e = elev_deg.to_radians();
        let phi = (h - 12.0) / 12.0 * std::f32::consts::PI;
        let mut sun_dir = Vec3::new(-phi.sin() * e.cos(), e.sin(), phi.cos() * e.cos()).normalize();
        let night = 1.0 - smoothstep(-6.0, 1.0, elev_deg);
        let v = Vec3::new;
        let sun_color = grad(
            &[
                (-2.0, v(0.0, 0.0, 0.0)),
                (0.5, v(1.0, 0.36, 0.12) * 1.4),
                (4.0, v(1.0, 0.52, 0.24) * 4.0),
                (10.0, v(1.0, 0.66, 0.38) * 7.0),
                (22.0, v(1.0, 0.80, 0.58) * 9.5),
                (40.0, v(1.0, 0.93, 0.82) * 11.0),
            ],
            elev_deg,
        );
        let amb_sky = grad(
            &[
                (-10.0, v(0.0075, 0.013, 0.025)),
                (-2.0, v(0.03, 0.045, 0.10)),
                (3.0, v(0.10, 0.16, 0.34)),
                (12.0, v(0.16, 0.30, 0.62)),
                (30.0, v(0.17, 0.36, 0.80)),
                (50.0, v(0.16, 0.38, 0.88)),
            ],
            elev_deg,
        ) * 1.25;
        let amb_horizon = grad(
            &[
                (-10.0, v(0.014, 0.02, 0.034)),
                (-2.0, v(0.16, 0.11, 0.10)),
                (2.0, v(0.85, 0.46, 0.24)),
                (10.0, v(0.95, 0.72, 0.52)),
                (25.0, v(0.80, 0.86, 0.95)),
                (50.0, v(0.72, 0.84, 1.0)),
            ],
            elev_deg,
        ) * 1.15;
        let day_amt = smoothstep(-3.0, 12.0, elev_deg);
        let amb_ground = (v(0.055, 0.06, 0.035) * (amb_sky.length() + amb_horizon.length()) * 0.9 + sun_color * v(0.012, 0.014, 0.008)) * 1.0;
        // Morning / evening mist is thicker.
        let mist = 1.0 - smoothstep(8.0, 34.0, elev_deg);
        // (even at noon the air between the trees is never quite clear: it is what gives a forest its depth)
        let fog_density = lerp(0.0026, 0.0086, mist) * lerp(1.0, 0.75, night);
        let fog_color = (amb_sky * 0.55 + amb_horizon * 0.55) * 0.5 + sun_color * 0.006;
        let exposure = lerp(2.1, 0.66, day_amt) * lerp(1.0, 1.25, night);
        if sun_dir.y < 0.02 {
            // keep the shadow direction sane at night: moonlight from a fixed direction
            sun_dir = Vec3::new(0.45, 0.55, 0.6).normalize();
        }
        let sun_color = if night > 0.99 { v(0.035, 0.05, 0.085) } else { sun_color + v(0.035, 0.05, 0.085) * night };
        Env {
            hour: h,
            sun_dir,
            sun_color,
            sun_disc: 1.0 - night,
            amb_sky,
            amb_horizon,
            amb_ground,
            fog_color,
            fog_density,
            fog_falloff: 0.085,
            fog_base: 2.0,
            sun_scatter: lerp(0.34, 0.85, mist),
            exposure,
            cloudiness: 0.45,
            wind_dir: [0.8, 0.6],
            wind_strength: 1.0,
            night,
        }
    }
}
