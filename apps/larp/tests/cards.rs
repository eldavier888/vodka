#[path = "../build_support/cards.rs"]
mod cards;

use cards::{intel_arc, optional_runtimes, without_mesh_shaders};

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|&name| name.to_owned()).collect()
}

#[test]
fn every_card_without_dlss_frame_generation_gets_fsr() {
    for card in [
        "NVIDIA GeForce GTX 1080",
        "NVIDIA GeForce GTX 1660 SUPER",
        "NVIDIA GeForce RTX 2060",
        "NVIDIA GeForce RTX 3070",
        "AMD Radeon RX 580 Series",
        "AMD Radeon RX 7900 XTX",
    ] {
        assert_eq!(optional_runtimes(&names(&[card])), ["FSR", "SDL3"], "{card}");
    }
    assert_eq!(optional_runtimes(&names(&["Intel(R) Arc(TM) B580 Graphics"])), ["FSR", "XeSS", "SDL3"]);
    // No adapter named (the query failed): what most cards can use.
    assert_eq!(optional_runtimes(&[]), ["FSR", "SDL3"]);
}

#[test]
fn rtx_40_and_50_keep_to_dlss_also_beside_an_integrated_adapter() {
    for card in ["NVIDIA GeForce RTX 4070 Ti", "NVIDIA GeForce RTX 5090 Laptop GPU"] {
        assert_eq!(optional_runtimes(&names(&[card])), ["SDL3"], "{card}");
        assert_eq!(optional_runtimes(&names(&["Intel(R) UHD Graphics 770", card])), ["SDL3"], "{card}");
    }
}

#[test]
fn an_arc_is_told_from_other_intel_graphics() {
    for card in ["Intel(R) Arc(TM) B580 Graphics", "Intel(R) Arc(TM) A770 Graphics", "Intel(R) Arc(TM) 140V GPU (16GB)"] {
        assert!(intel_arc(&names(&["NVIDIA GeForce RTX 4050 Laptop GPU", card])), "{card}");
    }
    for card in ["Intel(R) UHD Graphics 770", "NVIDIA GeForce RTX 4070", "AMD Radeon RX 7600"] {
        assert!(!intel_arc(&names(&[card])), "{card}");
    }
}

#[test]
fn only_families_without_mesh_shaders_take_the_patch() {
    for card in ["NVIDIA GeForce GTX 1080", "NVIDIA GeForce GTX 980 Ti", "NVIDIA TITAN Xp"] {
        assert!(without_mesh_shaders(&names(&["Intel(R) UHD Graphics 630", card])).is_some(), "{card}");
    }
    for card in ["NVIDIA GeForce GTX 1660 SUPER", "NVIDIA GeForce RTX 2060", "NVIDIA TITAN RTX", "AMD Radeon RX 580 Series"] {
        assert!(without_mesh_shaders(&names(&[card])).is_none(), "{card}");
    }
}
