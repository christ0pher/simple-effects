//! An emitter's live particles as structure-of-arrays with a stable order (spec
//! `simple_effects.md` SFX-009, SFX-013): particles keep their emission order for their whole
//! life; a dead one is removed by shifting the later ones down, never by swapping the last one in.

use glam::Vec3;

/// One particle as it is emitted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Particle {
    pub position: Vec3,
    pub velocity: Vec3,
    pub age: f32,
    pub lifetime: f32,
    pub rotation: f32,
    pub spin: f32,
    pub seed: u32,
    /// The perp facing's kept axis (SFX-145), across the velocity.
    pub axis: Vec3,
}

/// The live particles of one emitter, oldest first, at most `capacity`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParticlePool {
    capacity: usize,
    pub position: Vec<Vec3>,
    pub velocity: Vec<Vec3>,
    pub age: Vec<f32>,
    pub lifetime: Vec<f32>,
    pub rotation: Vec<f32>,
    pub spin: Vec<f32>,
    pub seed: Vec<u32>,
    /// The perp facing's kept axes (SFX-145).
    pub axis: Vec<Vec3>,
    /// Each particle's id (SFX-219): the count of particles pushed before it, so ids ascend in
    /// the pool's order and are never reused while the pool lives.
    pub id: Vec<u64>,
    /// The id the next pushed particle gets.
    next_id: u64,
}

impl ParticlePool {
    pub fn new(capacity: usize) -> Self {
        ParticlePool {
            capacity,
            position: Vec::with_capacity(capacity),
            velocity: Vec::with_capacity(capacity),
            age: Vec::with_capacity(capacity),
            lifetime: Vec::with_capacity(capacity),
            rotation: Vec::with_capacity(capacity),
            spin: Vec::with_capacity(capacity),
            seed: Vec::with_capacity(capacity),
            axis: Vec::with_capacity(capacity),
            id: Vec::with_capacity(capacity),
            next_id: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.age.len()
    }

    pub fn is_empty(&self) -> bool {
        self.age.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Free slots.
    pub fn room(&self) -> usize {
        self.capacity - self.len()
    }

    /// Appends a particle; `false` (and nothing changes) when the pool is full.
    pub fn push(&mut self, p: Particle) -> bool {
        if self.len() >= self.capacity {
            return false;
        }
        self.position.push(p.position);
        self.velocity.push(p.velocity);
        self.age.push(p.age);
        self.lifetime.push(p.lifetime);
        self.rotation.push(p.rotation);
        self.spin.push(p.spin);
        self.seed.push(p.seed);
        self.axis.push(p.axis);
        self.id.push(self.next_id);
        self.next_id += 1;
        true
    }

    /// The particle at `i`.
    pub fn get(&self, i: usize) -> Particle {
        Particle {
            position: self.position[i],
            velocity: self.velocity[i],
            age: self.age[i],
            lifetime: self.lifetime[i],
            rotation: self.rotation[i],
            spin: self.spin[i],
            seed: self.seed[i],
            axis: self.axis[i],
        }
    }

    /// Removes every particle with `age >= lifetime`, keeping the others' order.
    pub fn remove_dead(&mut self) {
        let mut write = 0;
        for read in 0..self.len() {
            if self.age[read] < self.lifetime[read] {
                if write != read {
                    self.position[write] = self.position[read];
                    self.velocity[write] = self.velocity[read];
                    self.age[write] = self.age[read];
                    self.lifetime[write] = self.lifetime[read];
                    self.rotation[write] = self.rotation[read];
                    self.spin[write] = self.spin[read];
                    self.seed[write] = self.seed[read];
                    self.axis[write] = self.axis[read];
                    self.id[write] = self.id[read];
                }
                write += 1;
            }
        }
        self.position.truncate(write);
        self.velocity.truncate(write);
        self.age.truncate(write);
        self.lifetime.truncate(write);
        self.rotation.truncate(write);
        self.spin.truncate(write);
        self.seed.truncate(write);
        self.axis.truncate(write);
        self.id.truncate(write);
    }

    pub fn clear(&mut self) {
        self.position.clear();
        self.velocity.clear();
        self.age.clear();
        self.lifetime.clear();
        self.rotation.clear();
        self.spin.clear();
        self.seed.clear();
        self.axis.clear();
        self.id.clear();
    }

    /// The pool [`Self::new`] makes of `capacity`, in this pool's memory (SFX-289): emptied, its
    /// ids counting from 0 again; its arrays keep what they hold room for.
    pub fn reset(&mut self, capacity: usize) {
        self.clear();
        self.capacity = capacity;
        self.next_id = 0;
        self.position.reserve_exact(capacity);
        self.velocity.reserve_exact(capacity);
        self.age.reserve_exact(capacity);
        self.lifetime.reserve_exact(capacity);
        self.rotation.reserve_exact(capacity);
        self.spin.reserve_exact(capacity);
        self.seed.reserve_exact(capacity);
        self.axis.reserve_exact(capacity);
        self.id.reserve_exact(capacity);
    }

    /// The index of the live particle with `id` (SFX-219), found by its ascending order.
    pub fn index_of(&self, id: u64) -> Option<usize> {
        self.id.binary_search(&id).ok()
    }
}
