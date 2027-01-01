//! All limits refer to private resident bytes in the whole browser tree.
pub const MIB: usize = 1 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Budget {
    Automatic,
    Fixed(usize),
    Off,
}

#[derive(Clone, Copy, Debug)]
pub struct Physical {
    pub total: u64,
    pub available: u64,
}

impl Budget {
    pub fn parse(value: &str) -> Self {
        if value == "auto" {
            return Self::Automatic;
        }
        value
            .parse::<usize>()
            .ok()
            .filter(|&mib| mib > 0)
            .and_then(|mib| mib.checked_mul(MIB))
            .map_or(Self::Off, Self::Fixed)
    }

    pub fn target(self, physical: Option<Physical>) -> Option<usize> {
        match self {
            Self::Off => None,
            Self::Fixed(bytes) => Some(bytes),
            Self::Automatic => {
                let Physical { total, available } = physical?;
                if total == 0 || available > total {
                    return None;
                }
                // Round down to 64 MiB steps so small fluctuations don't move the cap.
                let share = (total / 8).min(available / 4) / MIB as u64;
                let mib = share.clamp(256, 4096) as usize;
                Some((mib / 64) * 64 * MIB)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_budget_tracks_total_and_available_memory_in_steps() {
        let target = |total: u64, available: u64| {
            Budget::Automatic
                .target(Some(Physical {
                    total: total * MIB as u64,
                    available: available * MIB as u64,
                }))
                .map(|bytes| bytes / MIB)
        };
        assert_eq!(target(8192, 6144), Some(1024));
        assert_eq!(target(16384, 12288), Some(2048));
        assert_eq!(target(16384, 3199), Some(768));
        assert_eq!(target(16384, 3072), Some(768));
        assert_eq!(target(8192, 0), Some(256));
        assert_eq!(target(65536, 48000), Some(4096));
        assert_eq!(target(0, 0), None);
        assert_eq!(target(1024, 1025), None);
        assert_eq!(Budget::Automatic.target(None), None);
    }

    #[test]
    fn presets_and_arbitrary_mib_are_independent_of_system_readings() {
        for mib in [512, 1024, 2048, 4096, 733] {
            assert_eq!(
                Budget::parse(&mib.to_string()).target(None),
                Some(mib * MIB)
            );
        }
        assert_eq!(Budget::parse("auto"), Budget::Automatic);
        for invalid in ["off", "0", "", "18446744073709551615", "-1", "1.2"] {
            assert_eq!(Budget::parse(invalid).target(None), None);
        }
    }
}
