//! Interrupt controller: per-vector pending bits shared by all peripherals.
//!
//! Vector numbers are 0-based: vector 0 is reset, vector 1 is INT0 (datasheet "Vector No." 2),
//! and vector `n` starts at word `n * vector_words`. Enable bits (xxIE, SREG.I) are the
//! peripheral's business: a peripheral only calls `raise` when its enable bit is set (and
//! `clear` when it is cleared or the flag is cleared by software).

#[derive(Debug, Default, Clone)]
pub struct IrqController {
    pending: u64,
}

impl IrqController {
    pub const MAX_VECTOR: u8 = 63;

    pub fn new() -> Self {
        Self::default()
    }
    fn bit(vector: u8) -> u64 {
        assert!(
            (1..=Self::MAX_VECTOR).contains(&vector),
            "interrupt vector {vector} out of range 1..=63"
        );
        1u64 << vector
    }
    pub fn raise(&mut self, vector: u8) {
        self.pending |= Self::bit(vector);
    }
    pub fn clear(&mut self, vector: u8) {
        self.pending &= !Self::bit(vector);
    }
    pub fn is_pending(&self, vector: u8) -> bool {
        self.pending & Self::bit(vector) != 0
    }
    /// Highest-priority (lowest-numbered) pending vector, without acknowledging it.
    pub fn pending_interrupt(&self) -> Option<u8> {
        (self.pending != 0).then(|| self.pending.trailing_zeros() as u8)
    }
    /// Take the highest-priority pending vector and clear its bit (hardware flag clear on entry).
    pub fn acknowledge(&mut self) -> Option<u8> {
        let v = self.pending_interrupt()?;
        self.clear(v);
        Some(v)
    }
    pub fn reset(&mut self) {
        self.pending = 0;
    }
}
