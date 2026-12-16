/// Transparent soft-knee clipping guard.
/// Passes signals below `threshold` linearly and smoothly saturates peaks
/// asymptotically toward `ceiling` (< 1.0) so large EQ boosts never harsh-clip.
#[derive(Debug, Clone, Copy)]
pub struct SoftLimiter {
    threshold: f32,
    ceiling: f32,
}

impl Default for SoftLimiter {
    fn default() -> Self {
        Self {
            threshold: 0.88,
            ceiling: 0.992,
        }
    }
}

impl SoftLimiter {
    pub fn new(threshold: f32, ceiling: f32) -> Self {
        let ceiling = ceiling.clamp(0.5, 0.999);
        let threshold = threshold.clamp(0.2, ceiling - 0.02);
        Self { threshold, ceiling }
    }

    #[inline]
    pub fn process_sample(&self, x: f32) -> (f32, bool) {
        if !x.is_finite() {
            return (0.0, true);
        }
        let abs_x = x.abs();
        if abs_x <= self.threshold {
            return (x, false);
        }
        let headroom = self.ceiling - self.threshold;
        let excess = abs_x - self.threshold;
        let shaped = self.threshold + headroom * (excess / headroom).tanh();
        let clipped = abs_x >= 1.0;
        (shaped.copysign(x), clipped)
    }

    #[inline]
    pub fn process_frame(&self, left: f32, right: f32) -> (f32, f32, bool) {
        let (l, cl) = self.process_sample(left);
        let (r, cr) = self.process_sample(right);
        (l, r, cl || cr)
    }
}
