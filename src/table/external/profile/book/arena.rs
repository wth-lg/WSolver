//! One word for the common key. A long history keeps all four words.
//! The public sentinel reaches bit 243 at most, leaving bit 247 for
//! the long tag and the last byte for the acting hand class.
use super::History;
const LONG: u64 = 1 << 55;
const _: () = assert!(3 * crate::table::MAX_SEATS * (crate::table::MAX_RAISES + 1) < 247);

#[derive(Clone, Copy)]
pub(super) struct Key([u64; 4]);

impl Key {
    pub(super) fn new(h: History, class: u8) -> Self {
        let [a, b, c, d] = h.0;
        let top = u64::from(class) << 56;
        if b | c | d == 0 && a < LONG {
            Self([a | top, 0, 0, 0])
        } else {
            Self([d | top | LONG, a, b, c])
        }
    }

    fn hash(self) -> usize {
        let [a, b, c, d] = self.0;
        let x = a ^ (a >> 32) ^ b.rotate_left(22) ^ c.rotate_left(43) ^ d.rotate_left(35);
        let y = x.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        (y ^ (y >> 32)) as usize
    }

    fn words(&self) -> &[u64] {
        if self.0[0] & LONG == 0 {
            &self.0[..1]
        } else {
            &self.0
        }
    }
}

pub(super) struct Arena {
    slots: Vec<u32>,
    pub(super) data: Vec<u64>,
    pub(super) rows: usize,
    max_rows: usize,
    max_words: usize,
}

impl Arena {
    pub(super) fn layout(bytes: usize) -> Result<(usize, usize, usize), &'static str> {
        // Size the index for two-action rows. Longer entries run out of
        // words before the index reaches its two-thirds load limit.
        let rows = bytes / (7 * 8 + 3 * 4);
        if rows < 2 || bytes / 8 >= u32::MAX as usize {
            return Err("Choose a larger preflop memory budget.");
        }
        let count = (rows * 3).div_ceil(2).next_power_of_two();
        Ok((rows, count, bytes / 8 * 8))
    }
    pub(super) fn new(bytes: usize, keys: usize) -> Result<Self, &'static str> {
        let (cap, _, used) = Self::layout(bytes)?;
        let max_rows = cap.min(keys);
        let n = (max_rows * 3).div_ceil(2).next_power_of_two();
        let max_words = ((used - n * size_of::<u32>()) / size_of::<u64>())
            .min(max_rows * (6 + 2 * super::ACTIONS));
        let mut slots = Vec::new();
        slots
            .try_reserve_exact(n)
            .map_err(|_| "Cannot reserve the history index.")?;
        slots.resize(n, 0);
        let mut data = Vec::new();
        data.try_reserve_exact(max_words)
            .map_err(|_| "Cannot reserve the strategy rows.")?;
        Ok(Self {
            slots,
            data,
            rows: 0,
            max_rows,
            max_words,
        })
    }

    // Slots use one-based offsets to keys. Readers get the offset to
    // the counts directly after the key, or the empty index slot.
    #[inline]
    pub(super) fn find(&self, key: Key) -> Result<usize, usize> {
        let mask = self.slots.len() - 1;
        let mut s = key.hash() & mask;
        let words = key.words();
        loop {
            let id = self.slots[s];
            if id == 0 {
                return Err(s);
            }
            let i = id as usize - 1;
            if self.data[i] == words[0]
                && (words.len() == 1 || self.data[i + 1..i + 4] == words[1..])
            {
                return Ok(i + words.len());
            }
            s = (s + 1) & mask;
        }
    }

    pub(super) fn index(&mut self, key: Key, width: usize) -> Result<usize, &'static str> {
        let empty = match self.find(key) {
            Ok(i) => return Ok(i),
            Err(s) => s,
        };
        let words = key.words();
        let start = self.data.len();
        let first = start + words.len();
        let end = first + 2 + 2 * width;
        if self.rows == self.max_rows || end > self.max_words {
            return Err(
                "Preflop strategy memory is full. Reduce the menu, use fewer deals or allow more memory.",
            );
        }
        self.data.extend_from_slice(words);
        self.data.resize(end, 0);
        self.slots[empty] = (start + 1) as u32;
        self.rows += 1;
        Ok(first)
    }
}
