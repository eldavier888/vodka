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

/// The name of the card the device will most likely be made on, as Windows
/// has it; none when DXGI names no hardware adapter. Makes no device.
pub fn main_card() -> Option<String> {
    crate::host::main_card_name()
}

/// Whether a card of this name has no mesh shaders (GTX 9 / 10, TITAN X / Xp /
/// V, GT 1030, Quadro M / P, MX 100-300): the cards the GTX 10 patch
/// (`d3d12.dll` + `meshemu\`) is for. The same families as
/// `apps/larp/build_support/cards.rs` `lacks_mesh_shaders`.
pub fn without_mesh_shaders(name: &str) -> bool {
    ["GTX 10", "GTX 9", "TITAN X", "TITAN V", "GT 10", "Quadro M", "Quadro P", "MX1", "MX2", "MX3"]
        .iter()
        .any(|family| name.contains(family))
}

/// Loads Windows' own `d3d12.dll` (System32) before anything loads the one
/// beside the program, so a GTX 10 patch left there is not used. To be called
/// after the Agility SDK version is chosen (Windows reads it at this load).
/// Whether Windows' own is now loaded.
pub fn load_system_d3d12() -> bool {
    use windows_sys::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
    let dll: Vec<u16> = "d3d12.dll".encode_utf16().chain([0]).collect();
    // SAFETY: a NUL-terminated name; System32 only. The module stays loaded.
    !unsafe { LoadLibraryExW(dll.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) }.is_null()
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

    #[test]
    fn only_cards_without_mesh_shaders_take_the_patch() {
        for name in ["NVIDIA GeForce GTX 1080", "NVIDIA GeForce GTX 1080 Ti", "NVIDIA GeForce GTX 970", "NVIDIA TITAN Xp"] {
            assert!(without_mesh_shaders(name), "{name}");
        }
        for name in ["NVIDIA GeForce RTX 4070 Ti", "NVIDIA GeForce GTX 1660 SUPER", "AMD Radeon RX 7900 XTX", "Intel(R) Arc(TM) B580 Graphics"] {
            assert!(!without_mesh_shaders(name), "{name}");
        }
    }
}
