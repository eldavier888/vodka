//! Which console the title runs on. Titles pick settings (resolution,
//! memory budgets) by it, so the user chooses; by the card's memory unless
//! told ([`for_this_card`]).

use std::sync::atomic::{AtomicBool, Ordering};

const GIB: usize = 1 << 30;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Console {
    #[default]
    SeriesX,
    SeriesS,
}

impl Console {
    /// Title memory in bytes: (GPU-optimal, standard). Series X in the
    /// advanced configuration; Series S has one range, counted as standard
    /// (7,776 MiB, the published console-mode figure).
    // shortcut: later system updates gave Series S titles more (amount not
    // published here); the title sizes nothing from this figure
    // (it goes by the device type), so update it if a title does.
    pub const fn title_memory(self) -> (usize, usize) {
        match self {
            Console::SeriesX => (10 * GIB, 7 * GIB / 2),
            Console::SeriesS => (0, 7_776 << 20),
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Console::SeriesX => "Xbox Series X",
            Console::SeriesS => "Xbox Series S",
        }
    }
}

/// The least memory of a card, in bytes, that runs as a Series X by
/// default. At Series X settings a 12 GB card held 9.0 to 9.9 GB of a 9.4 to
/// 10.2 GB budget (3440x1440, DLSS): a smaller card is past its budget and
/// the system pages. Under 12 GB, as a 12 GB card reports some less.
const SERIES_X_CARD: u64 = 23 << 29;

/// The console for a card with `memory` bytes of its own.
pub const fn for_card(memory: u64) -> Console {
    if memory < SERIES_X_CARD { Console::SeriesS } else { Console::SeriesX }
}

/// The console for this PC's card, with the card's own memory in bytes; none
/// when DXGI names no hardware adapter.
pub fn for_this_card() -> Option<(Console, u64)> {
    crate::host::card_memory().map(|memory| (for_card(memory), memory))
}

static SERIES_S: AtomicBool = AtomicBool::new(false);

/// Set before the title starts.
pub fn set(console: Console) {
    SERIES_S.store(console == Console::SeriesS, Ordering::Relaxed);
}

pub fn current() -> Console {
    if SERIES_S.load(Ordering::Relaxed) {
        Console::SeriesS
    } else {
        Console::SeriesX
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_under_twelve_gigabytes_run_as_a_series_s() {
        // As DXGI reports them, in MiB: GTX 1080, RTX 3080 10 GB, GTX 1080 Ti.
        for mib in [0, 512, 6_008, 8_081, 10_053, 11_127] {
            assert_eq!(for_card(mib << 20), Console::SeriesS, "{mib} MiB");
        }
        // RTX 4070 Ti, 16 GB and 24 GB cards.
        for mib in [11_994, 16_076, 24_142] {
            assert_eq!(for_card(mib << 20), Console::SeriesX, "{mib} MiB");
        }
    }
}
