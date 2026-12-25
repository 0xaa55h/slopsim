//! Chance that always turns out the same way.

/// Knuth's subtractive generator, with the constants .NET uses. Maps made by older versions of the
/// game had their tunnels from it, so it must give the same numbers for ever.
pub struct SeededRandom {
    seeds: [i32; 56],
    next: usize,
    next_behind: usize,
}

impl SeededRandom {
    pub fn new(seed: i32) -> Self {
        let mut seeds = [0; 56];
        let mut last = 161_803_398 - seed.checked_abs().unwrap_or(i32::MAX);
        seeds[55] = last;
        let mut next = 1;
        let mut at = 0;
        for _ in 1..55 {
            at += 21;
            if at >= 55 {
                at -= 55;
            }
            seeds[at] = next;
            next = last - next;
            if next < 0 {
                next += i32::MAX;
            }
            last = seeds[at];
        }
        for _ in 1..5 {
            for i in 1..56 {
                let mut other = i + 30;
                if other >= 55 {
                    other -= 55;
                }
                seeds[i] = seeds[i].wrapping_sub(seeds[1 + other]);
                if seeds[i] < 0 {
                    seeds[i] += i32::MAX;
                }
            }
        }
        Self { seeds, next: 0, next_behind: 21 }
    }

    /// From 0 to just below 1.
    pub fn sample(&mut self) -> f64 {
        let step = |at: usize| if at + 1 >= 56 { 1 } else { at + 1 };
        (self.next, self.next_behind) = (step(self.next), step(self.next_behind));
        let mut number = self.seeds[self.next].wrapping_sub(self.seeds[self.next_behind]);
        if number == i32::MAX {
            number -= 1;
        }
        if number < 0 {
            number += i32::MAX;
        }
        self.seeds[self.next] = number;
        f64::from(number) * (1.0 / f64::from(i32::MAX))
    }
}
