use crate::date::{DateError, DateTime};
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gen7Profile {
    pub tick: u32,
    pub offset_ms: u32,
}

impl Default for Gen7Profile {
    fn default() -> Self {
        // 3DSTimeFinder v1.1.0's default Profile7.
        Self { tick: 0x041D9CB9, offset_ms: 55 }
    }
}

impl Gen7Profile {
    pub fn calendar_ms(self, start: DateTime) -> Result<u64, DateError> {
        Ok(start.to_epoch_ms()? as u64 + u64::from(self.offset_ms))
    }

    pub fn initial_seed(self, start: DateTime) -> Result<u32, DateError> {
        let mut input = [0; 16];
        // 3DSTimeFinder supplies the low tick word and a zero high word.
        input[..4].copy_from_slice(&self.tick.to_le_bytes());
        input[8..].copy_from_slice(&self.calendar_ms(start)?.to_le_bytes());
        let digest = Sha256::digest(input);
        Ok(u32::from_le_bytes(digest[..4].try_into().unwrap()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_time_finder_hash_and_zero_high_tick() {
        let start = DateTime::parse("2000-01-10T12:25:40.000").unwrap();
        let profile = Gen7Profile { tick: 0x0038EAC2, offset_ms: 55 };
        assert_eq!(profile.calendar_ms(start), Ok(822_340_055));
        assert_eq!(profile.initial_seed(start), Ok(0x4FBB8D0C));
        assert_ne!(Gen7Profile { offset_ms: 56, ..profile }.initial_seed(start), profile.initial_seed(start));
    }

    #[test]
    fn profile_offset_crosses_midnight() {
        let start = DateTime::parse("2024-02-29T23:59:59.950").unwrap();
        let expected = DateTime::parse("2024-03-01T00:00:00.005").unwrap().to_epoch_ms().unwrap();
        assert_eq!(Gen7Profile::default().calendar_ms(start), Ok(expected as u64));
    }
}
