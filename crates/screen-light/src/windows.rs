use crate::{Ramp, median};
use std::ffi::c_void;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dxgi::Common::DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, IDXGIOutput6};
use windows::Win32::Graphics::Gdi::{
    BITMAPINFO, BITMAPINFOHEADER, COLORONCOLOR, CreateCompatibleBitmap, CreateCompatibleDC,
    CreateDCW, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, GetMonitorInfoW, HDC,
    MONITOR_DEFAULTTONEAREST, MONITORINFO, MONITORINFOEXW, MonitorFromWindow, ReleaseDC, SRCCOPY,
    SelectObject, SetStretchBltMode, StretchBlt,
};
use windows::Win32::UI::ColorSystem::{GetDeviceGammaRamp, SetDeviceGammaRamp};
use windows::core::{Interface, PCWSTR};

const COLUMNS: i32 = 64;
const ROWS: i32 = 36;

fn info(window: isize) -> Option<MONITORINFOEXW> {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: Windows checks the handle, and cbSize says how much it may write.
    unsafe {
        let monitor = MonitorFromWindow(HWND(window as *mut c_void), MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(monitor, (&raw mut info).cast::<MONITORINFO>()).as_bool()
    }
    .then_some(info)
}

/// The brightness, 0 to 1, of the monitor that `window` is on, leaving out the
/// edges, where the game shows its flasks and buttons.
pub fn brightness(window: isize) -> Option<f64> {
    let RECT {
        left,
        top,
        right,
        bottom,
    } = info(window)?.monitorInfo.rcMonitor;
    let (width, height) = (right - left, bottom - top);
    let from = (left + width / 5, top + height / 8);
    let size = (width * 3 / 5, height * 5 / 8);
    let mut pixels = vec![0u32; (COLUMNS * ROWS) as usize];
    let mut format = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: COLUMNS,
            biHeight: -ROWS,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: every handle made here is released here, and `pixels` holds
    // COLUMNS * ROWS values of 32 bits, as `format` says.
    let read = unsafe {
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        let picture = CreateCompatibleBitmap(screen, COLUMNS, ROWS);
        let before = SelectObject(memory, picture.into());
        // Takes single points instead of averaging the whole screen.
        SetStretchBltMode(memory, COLORONCOLOR);
        let copied = StretchBlt(
            memory,
            0,
            0,
            COLUMNS,
            ROWS,
            Some(screen),
            from.0,
            from.1,
            size.0,
            size.1,
            SRCCOPY,
        );
        // GetDIBits wants the picture not to be selected.
        SelectObject(memory, before);
        let rows = GetDIBits(
            screen,
            picture,
            0,
            ROWS as u32,
            Some(pixels.as_mut_ptr().cast()),
            &raw mut format,
            DIB_RGB_COLORS,
        );
        let _ = DeleteObject(picture.into());
        let _ = DeleteDC(memory);
        ReleaseDC(None, screen);
        copied.as_bool() && rows == ROWS
    };
    if !read {
        return None;
    }
    let light = |p: u32| {
        let [blue, green, red, _] = p.to_le_bytes().map(f64::from);
        (0.2126 * red + 0.7152 * green + 0.0722 * blue) / 255.0
    };
    median(pixels.into_iter().map(light).collect())
}

struct Device(HDC);

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: made by CreateDCW in `Monitor::device` and used nowhere else.
        let _ = unsafe { DeleteDC(self.0) };
    }
}

/// A monitor by the name Windows gives it, such as `\\.\DISPLAY1`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Monitor(String);

impl Monitor {
    pub fn of(window: isize) -> Option<Self> {
        Some(Self::named(text(&info(window)?.szDevice)))
    }

    pub fn named(name: String) -> Self {
        Self(name)
    }

    pub fn name(&self) -> &str {
        &self.0
    }

    fn device(&self) -> Option<Device> {
        let name: Vec<u16> = self.0.encode_utf16().chain([0]).collect();
        let name = PCWSTR(name.as_ptr());
        // SAFETY: `name` ends with a zero and lives until the call returns.
        let device = unsafe { CreateDCW(name, name, PCWSTR::null(), None) };
        (!device.is_invalid()).then_some(Device(device))
    }

    pub fn ramp(&self) -> Option<Ramp> {
        let device = self.device()?;
        let mut steps = vec![0u16; Ramp::LENGTH];
        // SAFETY: Windows writes 3 * 256 values of 16 bits, which is the length.
        let read = unsafe { GetDeviceGammaRamp(device.0, steps.as_mut_ptr().cast()) };
        read.as_bool().then(|| Ramp::new(steps)).flatten()
    }

    /// Windows can also refuse a ramp without saying so.
    pub fn set_ramp(&self, ramp: &Ramp) -> bool {
        let Some(device) = self.device() else {
            return false;
        };
        // SAFETY: a `Ramp` always holds the 3 * 256 values that Windows reads.
        unsafe { SetDeviceGammaRamp(device.0, ramp.steps().as_ptr().cast()) }.as_bool()
    }

    /// What a gamma ramp does in HDR is undefined, says Microsoft.
    pub fn is_hdr(&self) -> bool {
        // SAFETY: plain calls on objects that the `windows` crate counts.
        unsafe {
            let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else {
                return false;
            };
            (0..)
                .map_while(|i| factory.EnumAdapters1(i).ok())
                .flat_map(|adapter| (0..).map_while(move |i| adapter.EnumOutputs(i).ok()))
                .filter_map(|output| output.cast::<IDXGIOutput6>().ok()?.GetDesc1().ok())
                .any(|d| {
                    text(&d.DeviceName) == self.0
                        && d.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020
                })
        }
    }
}

fn text(name: &[u16]) -> String {
    let end = name.iter().position(|c| *c == 0).unwrap_or(name.len());
    String::from_utf16_lossy(&name[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// overlay-test runs this with a window of a known grey over the screen.
    #[test]
    #[ignore = "needs a screen with a known picture on it"]
    fn the_brightness_of_the_screen_is_read() {
        let expected: f64 = std::env::var("BRIGHTNESS").unwrap().parse().unwrap();
        let start = std::time::Instant::now();
        let seen = brightness(0).unwrap();
        println!("{seen} in {:?}", start.elapsed());
        assert!((seen - expected).abs() < 0.03, "{seen}");
    }
}
