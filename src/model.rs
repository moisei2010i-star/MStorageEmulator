use serde::{Deserialize, Serialize};
use std::{f64::consts::TAU, time::Instant};
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub capacity: u64,
    pub sector: u64,
    pub diameter: f64,
    pub inner: f64,
    pub pitch: f64,
    pub density: f64,
    pub rpm: f64,
    pub motor_accel: f64,
    pub motor_brake: f64,
    pub speed: f64,
    pub accel: f64,
    pub brake: f64,
    pub settle: f64,
    pub head_rate: f64,
    pub queue: usize,
    pub cache: usize,
    pub heads: u8,
    pub wear_enabled: bool,
    pub wear_limit: u32,
    pub wear_spread: u8,
    pub weak_start: u8,
    pub weak_retries: u8,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            capacity: 64 * 1024 * 1024,
            sector: 512,
            diameter: 95.,
            inner: 15.,
            pitch: 0.085,
            density: 8000.,
            rpm: 7200.,
            motor_accel: 14400.,
            motor_brake: 14400.,
            speed: 1200.,
            accel: 18000.,
            brake: 18000.,
            settle: 0.0003,
            head_rate: 300e6,
            queue: 64,
            cache: 0,
            heads: 1,
            wear_enabled: false,
            wear_limit: 10000,
            wear_spread: 20,
            weak_start: 70,
            weak_retries: 1,
        }
    }
}
#[derive(Clone)]
pub struct Geometry {
    pub starts: Vec<u64>,
    pub counts: Vec<u64>,
    pub radii: Vec<f64>,
    pub sectors: u64,
}
impl Geometry {
    pub fn new(c: &Config) -> Result<Self, String> {
        if ![512, 4096].contains(&c.sector)
            || c.capacity % c.sector != 0
            || c.capacity < 8 * 1024 * 1024
            || c.capacity > 1024u64.pow(4)
        {
            return Err(
                "Ёмкость: от 8 MiB до 1 TiB, кратная размеру сектора 512 или 4096 байт".into(),
            );
        }
        for (name, value) in [
            ("Диаметр", c.diameter),
            ("Внутренний радиус", c.inner),
            ("Шаг дорожки", c.pitch),
            ("Плотность", c.density),
            ("RPM", c.rpm),
            ("Разгон двигателя", c.motor_accel),
            ("Торможение двигателя", c.motor_brake),
            ("Скорость каретки", c.speed),
            ("Разгон каретки", c.accel),
            ("Торможение каретки", c.brake),
            ("Стабилизация", c.settle),
            ("Предел головки", c.head_rate),
        ] {
            if !value.is_finite() {
                return Err(format!("{name}: введите конечное число"));
            }
        }
        if !(20. ..=1000.).contains(&c.diameter) {
            return Err("Диаметр пластины должен быть от 20 до 1000 мм".into());
        }
        if c.inner < 1. || c.inner >= c.diameter / 2. {
            return Err(
                "Внутренний радиус должен быть не меньше 1 мм и меньше половины диаметра".into(),
            );
        }
        if c.pitch < 0.0001 {
            return Err("Шаг дорожки должен быть не меньше 0,0001 мм".into());
        }
        if c.density < 1. {
            return Err("Плотность записи должна быть не меньше 1 бит/мм".into());
        }
        if !(1. ..=100000.).contains(&c.rpm) {
            return Err("RPM должен быть от 1 до 100000 оборотов в минуту".into());
        }
        for (name, value) in [
            ("Разгон двигателя", c.motor_accel),
            ("Торможение двигателя", c.motor_brake),
            ("Скорость каретки", c.speed),
            ("Разгон каретки", c.accel),
            ("Торможение каретки", c.brake),
        ] {
            if value <= 0. {
                return Err(format!("{name}: значение должно быть больше нуля"));
            }
        }
        if !(0. ..=1.).contains(&c.settle) {
            return Err("Время стабилизации должно быть от 0 до 1000 мс".into());
        }
        if c.head_rate < 1. {
            return Err("Предел обработки головки должен быть не меньше 1 байт/с".into());
        }
        if !(1..=1024).contains(&c.queue) {
            return Err("Размер очереди должен быть от 1 до 1024 запросов".into());
        }
        if c.cache > 256 * 1024 * 1024 {
            return Err("Кэш чтения должен быть от 0 до 256 MiB".into());
        }
        if !(1..=8).contains(&c.heads) {
            return Err("Число головок: от 1 до 8".into());
        }
        if c.wear_limit == 0
            || c.wear_spread > 90
            || !(1..=99).contains(&c.weak_start)
            || c.weak_retries > 8
        {
            return Err(
                "Износ: ресурс больше 0, разброс 0–90%, начало слабых секторов 1–99%, повторы 0–8"
                    .into(),
            );
        }
        let tracks = ((c.diameter / 2. - c.inner) / c.pitch).floor() as usize;
        if tracks > 1000000 {
            return Err("Слишком много дорожек: максимум 1 000 000".into());
        }
        let mut g = Self {
            starts: vec![],
            counts: vec![],
            radii: vec![],
            sectors: c.capacity / c.sector,
        };
        let mut l = 0;
        for i in 0..tracks {
            let r = c.diameter / 2. - (i as f64 + 0.5) * c.pitch;
            let n = ((TAU * r * c.density) / (c.sector * 8) as f64).floor() as u64;
            if n == 0 {
                continue;
            }
            let n = n.min(g.sectors - l);
            g.starts.push(l);
            g.counts.push(n);
            g.radii.push(r);
            l += n;
            if l == g.sectors {
                break;
            }
        }
        if l < g.sectors {
            return Err(format!(
                "Геометрия вмещает только {:.2} MiB. Увеличьте плотность или уменьшите шаг дорожки / ёмкость",
                l as f64 * c.sector as f64 / 1048576.
            ));
        }
        Ok(g)
    }
    pub fn locate(&self, lba: u64) -> (usize, u64, f64) {
        let t = self.starts.partition_point(|v| *v <= lba).saturating_sub(1);
        let s = lba - self.starts[t];
        (t, s, TAU * s as f64 / self.counts[t] as f64)
    }
}
#[derive(Clone)]
pub struct Spin {
    pub epoch: Instant,
    pub angle: f64,
    pub from: f64,
    pub target: f64,
    pub accel: f64,
}
impl Spin {
    pub fn new(c: &Config) -> Self {
        Self {
            epoch: Instant::now(),
            angle: 0.,
            from: 0.,
            target: c.rpm / 60. * TAU,
            accel: c.motor_accel / 60. * TAU,
        }
    }
    pub fn at(&self, now: Instant) -> (f64, f64) {
        let t = now.duration_since(self.epoch).as_secs_f64();
        let sign = (self.target - self.from).signum();
        let ramp = ((self.target - self.from) / self.accel).abs();
        let a = t.min(ramp);
        (
            (self.angle + self.from * a + sign * self.accel * a * a / 2. + self.target * (t - a))
                .rem_euclid(TAU),
            self.from + sign * self.accel * a,
        )
    }
    pub fn change(&mut self, c: &Config) {
        let now = Instant::now();
        let (a, v) = self.at(now);
        *self = Self {
            epoch: now,
            angle: a,
            from: v,
            target: c.rpm / 60. * TAU,
            accel: if c.rpm / 60. * TAU < v {
                c.motor_brake
            } else {
                c.motor_accel
            } / 60.
                * TAU,
        }
    }
}
#[derive(Clone)]
pub struct Move {
    pub start: Instant,
    pub from: f64,
    pub to: f64,
    pub a: f64,
    pub b: f64,
    pub peak: f64,
    pub ta: f64,
    pub tc: f64,
    pub duration: f64,
}
impl Move {
    pub fn new(from: f64, to: f64, c: &Config) -> Self {
        let d = (to - from).abs();
        let peak = c.speed.min((2. * d / (1. / c.accel + 1. / c.brake)).sqrt());
        let ta = peak / c.accel;
        let tb = peak / c.brake;
        let tc = if peak > 0. {
            ((d - peak * (ta + tb) / 2.) / peak).max(0.)
        } else {
            0.
        };
        Self {
            start: Instant::now(),
            from,
            to,
            a: c.accel,
            b: c.brake,
            peak,
            ta,
            tc,
            duration: ta + tc + tb,
        }
    }
    pub fn at(&self, now: Instant) -> f64 {
        let t = now.saturating_duration_since(self.start).as_secs_f64();
        let x = if t < self.ta {
            self.a * t * t / 2.
        } else if t < self.ta + self.tc {
            self.peak * self.ta / 2. + self.peak * (t - self.ta)
        } else if t < self.duration {
            let left = self.duration - t;
            (self.to - self.from).abs() - self.b * left * left / 2.
        } else {
            return self.to;
        };
        self.from + (self.to - self.from).signum() * x
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mapping() {
        for sector in [512, 4096] {
            let c = Config {
                sector,
                ..Config::default()
            };
            let g = Geometry::new(&c).unwrap();
            for l in [0, 1, 1000, g.sectors - 1] {
                let (t, s, a) = g.locate(l);
                assert_eq!(g.starts[t] + s, l);
                assert!(s < g.counts[t]);
                assert!(a >= 0. && a < TAU)
            }
            assert_eq!(
                g.starts.last().unwrap() + g.counts.last().unwrap(),
                g.sectors
            );
            for t in 0..g.starts.len() {
                assert_eq!(g.locate(g.starts[t]).0, t);
                assert_eq!(g.locate(g.starts[t] + g.counts[t] - 1).0, t);
            }
        }
        let c = Config {
            capacity: 1024 * 1024 * 1024,
            density: 200000.,
            ..Config::default()
        };
        let g = Geometry::new(&c).unwrap();
        assert_eq!(g.sectors, 2097152);
    }
    #[test]
    fn motion() {
        let c = Config::default();
        let m = Move::new(40., 16., &c);
        assert_eq!(m.at(m.start), 40.);
        assert!(
            (m.at(m.start + std::time::Duration::from_secs_f64(m.duration / 2.)) - 28.).abs()
                < 0.01
        );
        assert_eq!(
            m.at(m.start + std::time::Duration::from_secs_f64(m.duration + 1.)),
            16.
        );
        let s = Spin::new(&c);
        let (_, v) = s.at(s.epoch + std::time::Duration::from_secs(2));
        assert!((v - c.rpm / 60. * TAU).abs() < 1e-8)
    }
}
