#![deny(unsafe_code)]

//! Pure `u64` half-open `[lo, hi)` interval algebra preventing `u32` wraparound bugs in
//! Flash NOR, MMIO guard, bootloader region, and firmware binary boundary checks.

/// Immutable half-open address/offset span `[lo, hi)` in 64-bit address arithmetic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AddrSpan {
    lo: u64,
    hi: u64,
}

impl AddrSpan {
    /// Constructs a valid half-open span `[lo, hi)` when `lo <= hi`.
    #[must_use]
    pub const fn from_range(lo: u64, hi: u64) -> Option<Self> {
        if lo <= hi {
            Some(Self { lo, hi })
        } else {
            None
        }
    }

    /// Constructs `[start, start + len)` in `u64` without 32-bit overflow.
    #[must_use]
    pub const fn from_base_len_u32(base: u32, len: u32) -> Self {
        let lo = base as u64;
        Self {
            lo,
            hi: lo + (len as u64),
        }
    }

    /// Constructs `[start, end + 1)` from inclusive `u32` bounds when `start <= end`.
    #[must_use]
    pub const fn from_inclusive_u32(start: u32, end: u32) -> Option<Self> {
        if start <= end {
            Some(Self {
                lo: start as u64,
                hi: (end as u64) + 1,
            })
        } else {
            None
        }
    }

    /// Inclusive lower bound (`lo`).
    #[must_use]
    pub const fn lo(self) -> u64 {
        self.lo
    }

    /// Exclusive upper bound (`hi`).
    #[must_use]
    pub const fn hi(self) -> u64 {
        self.hi
    }

    /// Length (`hi - lo`) in bytes.
    #[must_use]
    pub const fn len_u64(self) -> u64 {
        self.hi - self.lo
    }

    /// Returns `true` when `lo == hi`.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.lo == self.hi
    }

    /// Returns `true` when `self.lo <= addr && addr < self.hi`.
    #[must_use]
    pub const fn contains_addr(self, addr: u64) -> bool {
        addr >= self.lo && addr < self.hi
    }

    /// Returns `true` when non-empty `other` lies completely inside `self` (`self.lo <= other.lo && other.hi <= self.hi`).
    #[must_use]
    pub const fn contains_span(self, other: Self) -> bool {
        !other.is_empty() && self.lo <= other.lo && other.hi <= self.hi
    }

    /// Returns `true` when two non-empty half-open spans share at least one address.
    #[must_use]
    pub const fn overlaps(self, other: Self) -> bool {
        !self.is_empty() && !other.is_empty() && self.lo < other.hi && other.lo < self.hi
    }
}
