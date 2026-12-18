//! A whole session's times between presents, kept as a histogram (0.1 ms
//! steps up to one second, then one step for longer), so a run of hours
//! costs the same few kilobytes as a minute: average frame rate, percentiles,
//! 1% and 0.1% lows, and frames over a hitch threshold, said once at exit.

/// Steps of 100 microseconds up to one second; the last holds longer times.
const STEP_US: u32 = 100;
const STEPS: usize = 10_001;

/// The frames of a session.
#[derive(Clone)]
pub struct FrameStats {
    counts: Vec<u64>,
    frames: u64,
    total_us: u64,
    longest_us: u32,
    hitches: u64,
}

impl Default for FrameStats {
    fn default() -> Self {
        FrameStats { counts: vec![0; STEPS], frames: 0, total_us: 0, longest_us: 0, hitches: 0 }
    }
}

/// What a session's frames come to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Summary {
    pub frames: u64,
    pub seconds: f64,
    pub average_fps: f64,
    pub median_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub p999_ms: f64,
    /// The frame rate of the slowest 1% / 0.1% of frames (their average time).
    pub low_1_fps: f64,
    pub low_01_fps: f64,
    pub longest_ms: f64,
    pub hitches: u64,
}

impl FrameStats {
    /// Adds the times between presents (microseconds); `hitch_us` counts the
    /// ones at or over it (0: none counted).
    pub fn add(&mut self, times_us: &[u32], hitch_us: u32) {
        for &t in times_us {
            let step = (t / STEP_US) as usize;
            self.counts[step.min(STEPS - 1)] += 1;
            self.frames += 1;
            self.total_us += u64::from(t);
            self.longest_us = self.longest_us.max(t);
            if hitch_us != 0 && t >= hitch_us {
                self.hitches += 1;
            }
        }
    }

    /// The time (ms) below which `share` of the frames lie: the middle of
    /// its step, the longest time for the last step.
    fn percentile_ms(&self, share: f64) -> f64 {
        let wanted = ((self.frames as f64 * share).ceil() as u64).clamp(1, self.frames);
        let mut seen = 0;
        for (step, &count) in self.counts.iter().enumerate() {
            seen += count;
            if seen >= wanted {
                return self.step_ms(step);
            }
        }
        f64::from(self.longest_us) / 1e3
    }

    fn step_ms(&self, step: usize) -> f64 {
        if step == STEPS - 1 {
            f64::from(self.longest_us) / 1e3
        } else {
            (step as f64 + 0.5) * f64::from(STEP_US) / 1e3
        }
    }

    /// The frame rate of the slowest `share` of frames: their average time.
    fn low_fps(&self, share: f64) -> f64 {
        let wanted = ((self.frames as f64 * share).ceil() as u64).max(1);
        let (mut taken, mut ms) = (0u64, 0.0);
        for (step, &count) in self.counts.iter().enumerate().rev() {
            let take = count.min(wanted - taken);
            ms += take as f64 * self.step_ms(step);
            taken += take;
            if taken == wanted {
                break;
            }
        }
        if ms > 0.0 { 1e3 * taken as f64 / ms } else { 0.0 }
    }

    /// None before any frame.
    pub fn summary(&self) -> Option<Summary> {
        if self.frames == 0 || self.total_us == 0 {
            return None;
        }
        let seconds = self.total_us as f64 / 1e6;
        Some(Summary {
            frames: self.frames,
            seconds,
            average_fps: self.frames as f64 / seconds,
            median_ms: self.percentile_ms(0.5),
            p95_ms: self.percentile_ms(0.95),
            p99_ms: self.percentile_ms(0.99),
            p999_ms: self.percentile_ms(0.999),
            low_1_fps: self.low_fps(0.01),
            low_01_fps: self.low_fps(0.001),
            longest_ms: f64::from(self.longest_us) / 1e3,
            hitches: self.hitches,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_before_a_frame() {
        assert_eq!(FrameStats::default().summary(), None);
    }

    #[test]
    fn steady_sixty_with_a_few_long_frames() {
        let mut s = FrameStats::default();
        let mut times = vec![16_667u32; 990];
        times.extend([50_000; 9]);
        times.push(200_000);
        s.add(&times, 65_000);
        let r = s.summary().unwrap();
        assert_eq!(r.frames, 1000);
        assert_eq!(r.hitches, 1);
        assert!((r.median_ms - 16.65).abs() < 0.06, "{r:?}");
        // 990 of 1000 frames take 16.7 ms: the 99th percentile is still one of them.
        assert!((r.p99_ms - 16.65).abs() < 0.06, "{r:?}");
        assert!((r.p999_ms - 50.05).abs() < 0.06, "{r:?}");
        assert!((r.longest_ms - 200.0).abs() < 1e-9);
        // The slowest 10 frames: nine of 50 ms and one of 200 ms.
        let low_1 = 1e3 * 10.0 / (9.0 * 50.05 + 200.05);
        assert!((r.low_1_fps - low_1).abs() < 0.05, "{r:?}");
        // The slowest frame alone.
        assert!((r.low_01_fps - 1e3 / 200.05).abs() < 0.01, "{r:?}");
        let seconds = (990.0 * 16_667.0 + 9.0 * 50_000.0 + 200_000.0) / 1e6;
        assert!((r.average_fps - 1000.0 / seconds).abs() < 1e-6);
    }

    #[test]
    fn times_past_a_second_keep_their_longest() {
        let mut s = FrameStats::default();
        s.add(&[2_500_000, 10_000], 0);
        let r = s.summary().unwrap();
        assert_eq!(r.hitches, 0);
        assert!((r.longest_ms - 2500.0).abs() < 1e-9);
        assert!((r.p999_ms - 2500.0).abs() < 1e-9);
    }
}
