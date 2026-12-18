//! What this PC is, said once at start (plan item 45): Windows' build, the
//! processor, memory and the commit limit, the main card and its driver, and
//! the main display's mode. A log from another PC then needs no questions.

use windows::Win32::Graphics::Dxgi::*;
use windows::core::Interface;

/// The lines, in the order they are said.
pub fn lines() -> Vec<String> {
    let mut lines = vec![windows_build(), processor(), memory()];
    lines.extend(card_line().map(|card| format!("system: {card}")));
    lines.extend(display());
    lines
}

/// A string value of the registry under HKEY_LOCAL_MACHINE.
fn machine_text(key: &str, value: &str) -> Option<String> {
    use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (key, value) = (wide(key), wide(value));
    let mut buffer = [0u16; 256];
    let mut size = (buffer.len() * 2) as u32;
    // SAFETY: NUL-terminated names; the buffer and its size in bytes.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut size,
        )
    };
    (status == 0).then(|| String::from_utf16_lossy(&buffer[..(size as usize / 2)]).trim_end_matches('\0').trim().to_string())
}

/// A number value (REG_DWORD) of the registry under HKEY_LOCAL_MACHINE.
fn machine_number(key: &str, value: &str) -> Option<u32> {
    use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (key, value) = (wide(key), wide(value));
    let mut number = 0u32;
    let mut size = 4u32;
    // SAFETY: NUL-terminated names; a u32 and its size.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&raw mut number).cast(),
            &mut size,
        )
    };
    (status == 0).then_some(number)
}

fn windows_build() -> String {
    const KEY: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let build = machine_text(KEY, "CurrentBuild").unwrap_or_else(|| "?".into());
    let name = machine_text(KEY, "ProductName").unwrap_or_else(|| "Windows".into());
    // Windows 11 still names itself Windows 10 there; its builds start at 22000.
    let name = if build.parse::<u32>().is_ok_and(|b| b >= 22_000) { name.replacen("Windows 10", "Windows 11", 1) } else { name };
    let release = machine_text(KEY, "DisplayVersion").unwrap_or_default();
    let update = machine_number(KEY, "UBR").map_or(String::new(), |u| format!(".{u}"));
    let wine = if crate::host::on_wine() { ", under Wine" } else { "" };
    format!("system: {name} {release} build {build}{update}{wine}")
}

fn processor() -> String {
    let name = machine_text(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString")
        .unwrap_or_else(|| "unknown processor".into());
    let threads = std::thread::available_parallelism().map_or(0, std::num::NonZero::get);
    format!("system: {name}, {threads} logical processors")
}

/// The commit limit (physical memory plus page files), in bytes.
pub fn commit_limit() -> Option<u64> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: a plain-data structure, its length set before the call.
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: as above.
    (unsafe { GlobalMemoryStatusEx(&mut m) } != 0).then_some(m.ullTotalPageFile)
}

/// Under this commit limit the title's reservations can end the game for
/// want of memory (32 GiB: RAM and page file together).
pub const LOW_COMMIT_LIMIT: u64 = 32 << 30;

fn memory() -> String {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: a plain-data structure, its length set before the call.
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: as above.
    if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 {
        return "system: memory unknown".into();
    }
    let gib = |b: u64| b as f64 / f64::from(1u32 << 30);
    format!(
        "system: memory {:.1} GiB, {:.1} free; commit limit {:.1} GiB, {:.1} free",
        gib(m.ullTotalPhys),
        gib(m.ullAvailPhys),
        gib(m.ullTotalPageFile),
        gib(m.ullAvailPageFile)
    )
}

/// The first hardware adapter in Windows' high-performance order, with its
/// driver's version (the user-mode driver's, as the driver's own tools give
/// it: a.b.c.d; NVIDIA's is also said as NVIDIA numbers it).
pub fn card_line() -> Option<String> {
    // SAFETY: plain DXGI enumeration; each descriptor is of a live adapter.
    unsafe {
        let factory = CreateDXGIFactory2::<IDXGIFactory6>(DXGI_CREATE_FACTORY_FLAGS(0)).ok()?;
        let (adapter, desc) = (0..)
            .map_while(|index| factory.EnumAdapterByGpuPreference::<IDXGIAdapter1>(index, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE).ok())
            .filter_map(|adapter| adapter.GetDesc1().ok().map(|desc| (adapter, desc)))
            .find(|(_, desc)| desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0)?;
        let name = String::from_utf16_lossy(&desc.Description).trim_end_matches('\0').to_string();
        let driver = adapter.CheckInterfaceSupport(&IDXGIDevice::IID).ok().map_or_else(
            || "driver version unknown".to_string(),
            |umd| {
                let umd = umd as u64;
                let parts = [umd >> 48, (umd >> 32) & 0xffff, (umd >> 16) & 0xffff, umd & 0xffff];
                let nvidia = (desc.VendorId == 0x10de)
                    .then(|| {
                        // 32.0.16.2147 is NVIDIA's 621.47: the third part's last digit and the fourth.
                        let v = (parts[2] % 10) * 10_000 + parts[3];
                        format!(" (NVIDIA {}.{:02})", v / 100, v % 100)
                    })
                    .unwrap_or_default();
                format!("driver {}.{}.{}.{}{nvidia}", parts[0], parts[1], parts[2], parts[3])
            },
        );
        Some(format!("card {name}, {} MiB of its own, {driver}", desc.DedicatedVideoMemory >> 20))
    }
}

/// The main display's mode as Windows has it now.
fn display() -> Option<String> {
    use windows::Win32::Graphics::Gdi::{DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW};
    let mut mode = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
    // SAFETY: the main display (no name), into a structure of the size it says.
    unsafe { EnumDisplaySettingsW(None, ENUM_CURRENT_SETTINGS, &mut mode) }.as_bool().then(|| {
        format!("system: display {}x{} at {} Hz", mode.dmPelsWidth, mode.dmPelsHeight, mode.dmDisplayFrequency)
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_lines_say_windows_processor_and_memory() {
        let lines = super::lines();
        eprintln!("{lines:#?}");
        assert!(lines.len() >= 3, "{lines:?}");
        assert!(lines.iter().all(|l| l.starts_with("system: ")), "{lines:?}");
        assert!(lines[1].contains("logical processors"), "{lines:?}");
        assert!(lines[2].contains("commit limit"), "{lines:?}");
    }
}
