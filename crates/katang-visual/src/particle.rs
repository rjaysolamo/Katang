//! Deterministic, bounded 2D particle simulation primitives.

use katang_interpolate::Point2;

/// Configuration for a deterministic particle emitter.
///
/// Coordinates, velocities, and gravity use caller-defined units. Emission
/// rate is particles per second and lifetime is seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParticleEmitterConfig {
    capacity: usize,
    emission_rate: f64,
    lifetime_seconds: f64,
    origin: Point2,
    velocity_min: Point2,
    velocity_max: Point2,
    gravity: Point2,
}

/// Errors returned by particle configuration and simulation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParticleError {
    /// Particle capacity must be greater than zero.
    ZeroCapacity,
    /// Emission rate must be finite and non-negative.
    InvalidEmissionRate,
    /// Particle lifetime must be finite and greater than zero.
    InvalidLifetime,
    /// Origin or gravity contains a non-finite component.
    InvalidVector,
    /// Velocity bounds must be finite, ordered, and have finite ranges.
    InvalidVelocityRange,
    /// Update delta must be finite and non-negative.
    InvalidDelta,
    /// Simulation arithmetic produced a non-finite value.
    NumericalOverflow,
    /// The configured particle capacity could not be reserved.
    AllocationFailed,
}

impl std::fmt::Display for ParticleError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ZeroCapacity => {
                formatter.write_str("particle capacity must be greater than zero")
            }
            Self::InvalidEmissionRate => {
                formatter.write_str("particle emission rate must be finite and non-negative")
            }
            Self::InvalidLifetime => {
                formatter.write_str("particle lifetime must be finite and greater than zero")
            }
            Self::InvalidVector => formatter.write_str("particle vector components must be finite"),
            Self::InvalidVelocityRange => {
                formatter.write_str("particle velocity bounds must be finite and ordered")
            }
            Self::InvalidDelta => {
                formatter.write_str("particle update delta must be finite and non-negative")
            }
            Self::NumericalOverflow => {
                formatter.write_str("particle simulation arithmetic overflowed")
            }
            Self::AllocationFailed => {
                formatter.write_str("particle capacity could not be allocated")
            }
        }
    }
}

impl std::error::Error for ParticleError {}

impl ParticleEmitterConfig {
    /// Creates a validated emitter configuration.
    ///
    /// Velocity is sampled independently on each axis between the configured
    /// bounds using a deterministic generator.
    pub fn new(
        capacity: usize,
        emission_rate: f64,
        lifetime_seconds: f64,
        origin: Point2,
        velocity_min: Point2,
        velocity_max: Point2,
        gravity: Point2,
    ) -> Result<Self, ParticleError> {
        if capacity == 0 {
            return Err(ParticleError::ZeroCapacity);
        }
        if !emission_rate.is_finite() || emission_rate < 0.0 {
            return Err(ParticleError::InvalidEmissionRate);
        }
        if !lifetime_seconds.is_finite() || lifetime_seconds <= 0.0 {
            return Err(ParticleError::InvalidLifetime);
        }
        if !is_finite(origin) || !is_finite(gravity) {
            return Err(ParticleError::InvalidVector);
        }
        if !is_finite(velocity_min)
            || !is_finite(velocity_max)
            || velocity_min.x > velocity_max.x
            || velocity_min.y > velocity_max.y
            || !(velocity_max.x - velocity_min.x).is_finite()
            || !(velocity_max.y - velocity_min.y).is_finite()
        {
            return Err(ParticleError::InvalidVelocityRange);
        }

        Ok(Self {
            capacity,
            emission_rate,
            lifetime_seconds,
            origin,
            velocity_min,
            velocity_max,
            gravity,
        })
    }

    /// Returns the maximum number of live particles.
    #[must_use]
    pub const fn capacity(self) -> usize {
        self.capacity
    }
}

/// A single particle's current kinematic state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Particle {
    position: Point2,
    velocity: Point2,
    age_seconds: f64,
    lifetime_seconds: f64,
}

impl Particle {
    /// Returns the particle's current position.
    #[must_use]
    pub const fn position(self) -> Point2 {
        self.position
    }

    /// Returns the particle's current velocity.
    #[must_use]
    pub const fn velocity(self) -> Point2 {
        self.velocity
    }

    /// Returns the particle's age in seconds.
    #[must_use]
    pub const fn age_seconds(self) -> f64 {
        self.age_seconds
    }

    /// Returns the particle's configured lifetime in seconds.
    #[must_use]
    pub const fn lifetime_seconds(self) -> f64 {
        self.lifetime_seconds
    }

    /// Returns normalized lifetime progress in the inclusive range 0..=1.
    #[must_use]
    pub fn normalized_age(self) -> f64 {
        (self.age_seconds / self.lifetime_seconds).clamp(0.0, 1.0)
    }
}

/// A deterministic particle simulation with a fixed storage capacity.
///
/// Each update first advances existing particles using semi-implicit Euler
/// integration (velocity, then position), removes expired particles, and then
/// emits new particles. New particles therefore begin at age zero at the end
/// of the update interval. When full, newly scheduled particles are dropped.
#[derive(Debug, Clone)]
pub struct ParticleSystem {
    config: ParticleEmitterConfig,
    particles: Vec<Particle>,
    random: DeterministicRandom,
    emission_remainder: f64,
}

impl ParticleSystem {
    /// Creates a particle system with a deterministic seed.
    pub fn new(config: ParticleEmitterConfig, seed: u64) -> Result<Self, ParticleError> {
        let mut particles = Vec::new();
        particles
            .try_reserve_exact(config.capacity)
            .map_err(|_| ParticleError::AllocationFailed)?;
        Ok(Self {
            config,
            particles,
            random: DeterministicRandom::new(seed),
            emission_remainder: 0.0,
        })
    }

    /// Advances the simulation by a caller-supplied delta in seconds.
    ///
    /// The operation rejects invalid deltas and non-finite calculations.
    /// Particle count and per-update particle work never exceed capacity.
    pub fn update(&mut self, delta_seconds: f64) -> Result<(), ParticleError> {
        if !delta_seconds.is_finite() || delta_seconds < 0.0 {
            return Err(ParticleError::InvalidDelta);
        }

        let emitted_total = self.emission_remainder + self.config.emission_rate * delta_seconds;
        if !emitted_total.is_finite() {
            return Err(ParticleError::NumericalOverflow);
        }

        for particle in &self.particles {
            let next_age = particle.age_seconds + delta_seconds;
            if next_age >= particle.lifetime_seconds {
                continue;
            }
            let next_velocity = Point2 {
                x: particle.velocity.x + self.config.gravity.x * delta_seconds,
                y: particle.velocity.y + self.config.gravity.y * delta_seconds,
            };
            let next_position = Point2 {
                x: particle.position.x + next_velocity.x * delta_seconds,
                y: particle.position.y + next_velocity.y * delta_seconds,
            };
            if !next_age.is_finite() || !is_finite(next_velocity) || !is_finite(next_position) {
                return Err(ParticleError::NumericalOverflow);
            }
        }

        for particle in &mut self.particles {
            particle.age_seconds += delta_seconds;
            if particle.age_seconds < particle.lifetime_seconds {
                particle.velocity.x += self.config.gravity.x * delta_seconds;
                particle.velocity.y += self.config.gravity.y * delta_seconds;
                particle.position.x += particle.velocity.x * delta_seconds;
                particle.position.y += particle.velocity.y * delta_seconds;
            }
        }
        self.particles
            .retain(|particle| particle.age_seconds < particle.lifetime_seconds);

        let scheduled = emitted_total.floor() as usize;
        self.emission_remainder = emitted_total.fract();
        let available = self.config.capacity - self.particles.len();
        let accepted = scheduled.min(available);
        for _ in 0..accepted {
            self.particles.push(Particle {
                position: self.config.origin,
                velocity: Point2 {
                    x: self
                        .random
                        .range(self.config.velocity_min.x, self.config.velocity_max.x),
                    y: self
                        .random
                        .range(self.config.velocity_min.y, self.config.velocity_max.y),
                },
                age_seconds: 0.0,
                lifetime_seconds: self.config.lifetime_seconds,
            });
        }
        Ok(())
    }

    /// Returns the currently live particles in deterministic spawn order.
    #[must_use]
    pub fn particles(&self) -> &[Particle] {
        &self.particles
    }

    /// Returns the configured maximum particle count.
    #[must_use]
    pub const fn capacity(&self) -> usize {
        self.config.capacity
    }

    /// Removes all live particles and clears the pending emission fraction.
    ///
    /// The random generator state is retained, so subsequent emissions remain
    /// deterministic relative to the system's previous update history.
    pub fn clear(&mut self) {
        self.particles.clear();
        self.emission_remainder = 0.0;
    }
}

fn is_finite(point: Point2) -> bool {
    point.x.is_finite() && point.y.is_finite()
}

#[derive(Debug, Clone, Copy)]
struct DeterministicRandom {
    state: u64,
}

impl DeterministicRandom {
    const ZERO_SEED: u64 = 0x9E37_79B9_7F4A_7C15;

    const fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { Self::ZERO_SEED } else { seed },
        }
    }

    fn next_unit(&mut self) -> f64 {
        let mut value = self.state;
        value ^= value >> 12;
        value ^= value << 25;
        value ^= value >> 27;
        self.state = value;
        let output = value.wrapping_mul(0x2545_F491_4F6C_DD1D);
        (output >> 11) as f64 * (1.0 / ((1_u64 << 53) as f64))
    }

    fn range(&mut self, minimum: f64, maximum: f64) -> f64 {
        minimum + (maximum - minimum) * self.next_unit()
    }
}

#[cfg(test)]
mod tests {
    use super::{ParticleEmitterConfig, ParticleError, ParticleSystem};
    use katang_interpolate::Point2;

    fn config(capacity: usize, rate: f64, lifetime: f64) -> ParticleEmitterConfig {
        ParticleEmitterConfig::new(
            capacity,
            rate,
            lifetime,
            Point2 { x: 2.0, y: 3.0 },
            Point2 { x: -1.0, y: 1.0 },
            Point2 { x: 1.0, y: 2.0 },
            Point2 { x: 0.0, y: 2.0 },
        )
        .unwrap_or_else(|error| panic!("test configuration is valid: {error}"))
    }

    #[test]
    fn same_seed_and_updates_produce_identical_particles() {
        let mut first = ParticleSystem::new(config(8, 4.0, 5.0), 42)
            .unwrap_or_else(|error| panic!("system creation succeeds: {error}"));
        let mut second = ParticleSystem::new(config(8, 4.0, 5.0), 42)
            .unwrap_or_else(|error| panic!("system creation succeeds: {error}"));
        for delta in [0.25, 0.5, 0.125, 0.75] {
            assert_eq!(first.update(delta), Ok(()));
            assert_eq!(second.update(delta), Ok(()));
            assert_eq!(first.particles(), second.particles());
        }
    }

    #[test]
    fn expires_particles_at_their_lifetime() {
        let mut system = ParticleSystem::new(config(4, 2.0, 1.0), 7)
            .unwrap_or_else(|error| panic!("system creation succeeds: {error}"));
        assert_eq!(system.update(0.5), Ok(()));
        assert_eq!(system.particles().len(), 1);
        assert_eq!(system.particles()[0].age_seconds(), 0.0);
        assert_eq!(system.update(1.0), Ok(()));
        assert_eq!(system.particles().len(), 2);
        assert!(
            system
                .particles()
                .iter()
                .all(|particle| particle.age_seconds() == 0.0)
        );
    }

    #[test]
    fn particle_count_never_exceeds_capacity_and_overflow_is_dropped() {
        let mut system = ParticleSystem::new(config(3, 100.0, 10.0), 9)
            .unwrap_or_else(|error| panic!("system creation succeeds: {error}"));
        assert_eq!(system.update(1.0), Ok(()));
        assert_eq!(system.particles().len(), 3);
        assert_eq!(system.update(1.0), Ok(()));
        assert_eq!(system.particles().len(), 3);
    }

    #[test]
    fn gravity_uses_semi_implicit_euler_integration() {
        let fixed_velocity = ParticleEmitterConfig::new(
            2,
            1.0,
            10.0,
            Point2 { x: 2.0, y: 3.0 },
            Point2::default(),
            Point2::default(),
            Point2 { x: 0.0, y: 2.0 },
        )
        .unwrap_or_else(|error| panic!("test configuration is valid: {error}"));
        let mut system = ParticleSystem::new(fixed_velocity, 11)
            .unwrap_or_else(|error| panic!("system creation succeeds: {error}"));
        assert_eq!(system.update(1.0), Ok(()));
        assert_eq!(system.update(1.0), Ok(()));
        let particle = system.particles()[0];
        assert_eq!(particle.velocity(), Point2 { x: 0.0, y: 2.0 });
        assert_eq!(particle.position(), Point2 { x: 2.0, y: 5.0 });
    }

    #[test]
    fn rejects_invalid_configuration_and_delta() {
        assert_eq!(
            ParticleEmitterConfig::new(
                0,
                1.0,
                1.0,
                Point2::default(),
                Point2::default(),
                Point2::default(),
                Point2::default(),
            ),
            Err(ParticleError::ZeroCapacity)
        );
        let mut system = ParticleSystem::new(config(2, 1.0, 1.0), 1)
            .unwrap_or_else(|error| panic!("system creation succeeds: {error}"));
        assert_eq!(system.update(f64::NAN), Err(ParticleError::InvalidDelta));
        assert_eq!(system.update(-0.1), Err(ParticleError::InvalidDelta));
    }

    #[test]
    fn failed_update_does_not_mutate_existing_particles() {
        let configuration = ParticleEmitterConfig::new(
            2,
            1.0,
            10.0,
            Point2::default(),
            Point2::default(),
            Point2::default(),
            Point2 {
                x: f64::MAX,
                y: 0.0,
            },
        )
        .unwrap_or_else(|error| panic!("test configuration is valid: {error}"));
        let mut system = ParticleSystem::new(configuration, 3)
            .unwrap_or_else(|error| panic!("system creation succeeds: {error}"));
        assert_eq!(system.update(1.0), Ok(()));
        let before = system.particles().to_vec();
        assert_eq!(system.update(2.0), Err(ParticleError::NumericalOverflow));
        assert_eq!(system.particles(), before);
    }
}
