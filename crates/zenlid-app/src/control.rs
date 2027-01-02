//! The switches of Windows behind the Control Center page: Wi-Fi, Bluetooth, dark mode and
//! the brightness of the displays.
//!
//! It only works while that page is open.

use crate::mixer::key;
use std::{
    sync::mpsc::{self, RecvTimeoutError, Sender},
    thread,
    time::Duration,
};
use windows::{
    Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState},
    Win32::{
        Devices::Display::{
            DestroyPhysicalMonitor, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
            GetPhysicalMonitorsFromHMONITOR, PHYSICAL_MONITOR, SetMonitorBrightness,
        },
        Foundation::{HANDLE, LPARAM, RECT, WPARAM},
        Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR},
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, CoCreateInstance, CoSetProxyBlanket, EOAC_NONE,
                RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE,
            },
            Registry::{
                HKEY, HKEY_CURRENT_USER, REG_DWORD, RRF_RT_REG_DWORD, RegGetValueW, RegSetKeyValueW,
            },
            Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE},
            Variant::VARIANT,
            WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
            Wmi::{
                IWbemClassObject, IWbemLocator, IWbemServices, WBEM_FLAG_CONNECT_USE_MAX_WAIT,
                WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY, WbemLocator,
            },
        },
        UI::WindowsAndMessaging::{
            HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
        },
    },
    core::{BOOL, BSTR, PCWSTR, Result, w},
};

/// The taskbar and the keys of a laptop change the same things.
const EVERY: Duration = Duration::from_secs(1);
/// As many as the page has room for.
pub const SCREENS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    On,
    Off,
    /// A key of the PC turned it off, or Windows does not let apps change it.
    Blocked,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    /// Stays with the display while others come and go.
    pub key: u64,
    /// From 0 to 1.
    pub level: f32,
}

/// What the PC does not have is missing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Controls {
    pub wifi: Option<Power>,
    pub bluetooth: Option<Power>,
    pub dark: bool,
    /// Displays answer slowly, so the first report comes without them.
    pub screens: Option<Vec<Screen>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Turn {
    Wifi(bool),
    Bluetooth(bool),
    Dark(bool),
    Light(u64, f32),
}

/// A drag sends more brightness than a display can follow, so only the last one of each
/// display counts.
fn latest(wishes: Vec<Turn>) -> Vec<Turn> {
    let mut kept: Vec<Turn> = Vec::with_capacity(wishes.len());
    for wish in wishes {
        if let Turn::Light(key, _) = wish {
            kept.retain(|old| !matches!(old, Turn::Light(other, _) if *other == key));
        }
        kept.push(wish);
    }
    kept
}

/// Reports until the returned handle is dropped, and takes wishes.
pub fn watch(report: impl Fn(Controls) + Send + 'static) -> Sender<Turn> {
    let (handle, wishes) = mpsc::channel::<Turn>();
    let _ = thread::Builder::new()
        .name("zenlid-control".into())
        .spawn(move || {
            // SAFETY: This thread is new. The call is balanced below, after every COM object.
            if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
                return;
            }
            let mut panel = Panel::default();
            report(panel.read());
            panel.find_screens();
            let mut last = None;
            loop {
                let now = panel.read();
                if last.as_ref() != Some(&now) {
                    report(now.clone());
                    last = Some(now);
                }
                match wishes.recv_timeout(EVERY) {
                    Ok(first) => {
                        // A display or a radio takes its time, and a reading in between would
                        // set the page back to an older wish.
                        let mut next = Some(first);
                        while let Some(first) = next {
                            let all = std::iter::once(first).chain(wishes.try_iter()).collect();
                            latest(all).into_iter().for_each(|wish| panel.grant(wish));
                            next = wishes.try_recv().ok();
                        }
                        // The page already shows what it asked for, so it always hears back.
                        last = None;
                    }
                    Err(RecvTimeoutError::Timeout) => {
                        panel.monitors.iter_mut().flatten().for_each(Monitor::check);
                    }
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
            drop(panel);
            // SAFETY: Balances the call above on this thread.
            unsafe { RoUninitialize() };
        });
    handle
}

struct Panel {
    radios: Vec<(RadioKind, Radio)>,
    /// Windows said no to changes of radios.
    refused: bool,
    /// The display of a laptop, with its names and levels at the last reading.
    backlight: Option<Backlight>,
    inside: Vec<(String, f32)>,
    /// Nothing until they were looked for.
    monitors: Option<Vec<Monitor>>,
}

impl Default for Panel {
    // shortcut: a radio or display that is connected now shows up when the page opens again.
    fn default() -> Self {
        Self {
            radios: radios().unwrap_or_default(),
            refused: false,
            backlight: None,
            inside: Vec::new(),
            monitors: None,
        }
    }
}

impl Panel {
    fn find_screens(&mut self) {
        let backlight = Backlight::new().ok();
        self.backlight = backlight.filter(|backlight| !backlight.levels().is_empty());
        self.monitors = Some(monitors());
    }

    fn power(&self, kind: RadioKind) -> Option<Power> {
        let states = self.radios.iter().filter(|(own, _)| *own == kind);
        // One that is on decides, and one that can be turned on comes before a blocked one.
        states
            .map(|(_, radio)| match radio.State() {
                Ok(RadioState::On) if !self.refused => Power::On,
                Ok(RadioState::Off | RadioState::Unknown) if !self.refused => Power::Off,
                _ => Power::Blocked,
            })
            .min_by_key(|power| *power as u8)
    }

    fn turn(&mut self, kind: RadioKind, on: bool) -> Result<()> {
        if Radio::RequestAccessAsync()?.join()? != RadioAccessStatus::Allowed {
            self.refused = true;
            return Ok(());
        }
        let state = if on { RadioState::On } else { RadioState::Off };
        for (_, radio) in self.radios.iter().filter(|(own, _)| *own == kind) {
            radio.SetStateAsync(state)?.join()?;
        }
        Ok(())
    }

    fn read(&mut self) -> Controls {
        self.inside = self
            .backlight
            .as_ref()
            .map_or_else(Vec::new, Backlight::levels);
        let inside = self.inside.iter().map(|(name, level)| Screen {
            key: key(name),
            level: *level,
        });
        let screens = self.monitors.as_ref().map(|monitors| {
            let outside = monitors.iter().map(|monitor| Screen {
                key: monitor.key,
                level: monitor.level,
            });
            inside.chain(outside).take(SCREENS).collect()
        });
        Controls {
            wifi: self.power(RadioKind::WiFi),
            bluetooth: self.power(RadioKind::Bluetooth),
            dark: dark(HKEY_CURRENT_USER, THEMES),
            screens,
        }
    }

    /// The next reading tells what came of it.
    fn grant(&mut self, wish: Turn) {
        let _ = match wish {
            Turn::Wifi(on) => self.turn(RadioKind::WiFi, on),
            Turn::Bluetooth(on) => self.turn(RadioKind::Bluetooth, on),
            Turn::Dark(on) => darken(HKEY_CURRENT_USER, THEMES, on).inspect(|()| tell_themes()),
            Turn::Light(key, level) => self.light(key, level.clamp(0.0, 1.0)),
        };
    }

    /// A display that is gone by now is left out.
    fn light(&mut self, wanted: u64, level: f32) -> Result<()> {
        let inside = self.inside.iter().find(|(name, _)| key(name) == wanted);
        if let (Some(backlight), Some((name, _))) = (&self.backlight, inside) {
            return backlight.set(name, level);
        }
        let mut monitors = self.monitors.iter_mut().flatten();
        if let Some(monitor) = monitors.find(|monitor| monitor.key == wanted) {
            monitor.set(level);
        }
        Ok(())
    }
}

fn radios() -> Result<Vec<(RadioKind, Radio)>> {
    let all = Radio::GetRadiosAsync()?.join()?;
    let known = all.into_iter().filter_map(|radio| {
        let kind = radio.Kind().ok()?;
        matches!(kind, RadioKind::WiFi | RadioKind::Bluetooth).then_some((kind, radio))
    });
    Ok(known.collect())
}

const THEMES: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
const APPS: PCWSTR = w!("AppsUseLightTheme");

/// Windows is light until this value says otherwise.
fn dark(root: HKEY, path: PCWSTR) -> bool {
    let (mut light, mut size) = (1u32, 4u32);
    let data: *mut u32 = &raw mut light;
    // SAFETY: The value is a number of four bytes, and `light` has room for it.
    let read = unsafe {
        RegGetValueW(
            root,
            path,
            APPS,
            RRF_RT_REG_DWORD,
            None,
            Some(data.cast()),
            Some(&raw mut size),
        )
    };
    read.is_ok() && light == 0
}

/// The apps and the taskbar have a value each.
fn darken(root: HKEY, path: PCWSTR, on: bool) -> Result<()> {
    let light = u32::from(!on);
    for name in [APPS, w!("SystemUsesLightTheme")] {
        let data: *const u32 = &raw const light;
        // SAFETY: The data is a number of four bytes that outlives the call.
        unsafe { RegSetKeyValueW(root, path, name, REG_DWORD.0, Some(data.cast()), 4).ok()? };
    }
    Ok(())
}

/// Open programs look at the colors again after this message.
fn tell_themes() {
    let what = w!("ImmersiveColorSet");
    // SAFETY: The text is static. Programs that hang are left out after a moment, and this is
    // not the thread of a window.
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(what.as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            200,
            None,
        );
    }
}

/// A display that takes its brightness over the cable.
struct Monitor {
    key: u64,
    handle: HANDLE,
    range: [u32; 2],
    /// Asking takes long, and only its own buttons change it otherwise.
    level: f32,
    /// It was told a new level. Some displays say yes and stay as they are.
    unsure: bool,
}

/// The least, the current and the highest brightness in the numbers of the display.
fn brightness(handle: HANDLE) -> Option<[u32; 3]> {
    let [mut least, mut now, mut most] = [0; 3];
    // SAFETY: The handle is open, and the numbers outlive the call.
    let known = unsafe { GetMonitorBrightness(handle, &mut least, &mut now, &mut most) } != 0;
    (known && most > least).then_some([least, now.clamp(least, most), most])
}

impl Monitor {
    fn open(key: u64, handle: HANDLE) -> Option<Self> {
        // One that does not know its brightness is closed again right here.
        let mut monitor = Self {
            key,
            handle,
            range: [0; 2],
            level: 0.0,
            unsure: true,
        };
        monitor.check();
        (!monitor.unsure).then_some(monitor)
    }

    /// Reads what came of a new level.
    fn check(&mut self) {
        if self.unsure
            && let Some([least, now, most]) = brightness(self.handle)
        {
            self.range = [least, most];
            self.level = (now - least) as f32 / (most - least) as f32;
            self.unsure = false;
        }
    }

    fn set(&mut self, level: f32) {
        let [least, most] = self.range;
        let value = least + ((most - least) as f32 * level).round() as u32;
        // SAFETY: The handle is open until this display is dropped.
        if unsafe { SetMonitorBrightness(self.handle, value) } != 0 {
            (self.level, self.unsure) = (level, true);
        }
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        // SAFETY: This is the only owner of the handle.
        unsafe {
            let _ = DestroyPhysicalMonitor(self.handle);
        }
    }
}

/// The displays that take a brightness, from left to right as they stand on the desk.
fn monitors() -> Vec<Monitor> {
    unsafe extern "system" fn each(at: HMONITOR, _: HDC, area: *mut RECT, all: LPARAM) -> BOOL {
        // SAFETY: Windows passes the address of the list below, which waits for this call, and
        // the area of the display.
        let (all, area) = unsafe { (&mut *(all.0 as *mut Vec<(i32, i32, HMONITOR)>), *area) };
        all.push((area.left, area.top, at));
        true.into()
    }
    let mut screens: Vec<(i32, i32, HMONITOR)> = Vec::new();
    // SAFETY: The list outlives the call, which has ended every callback when it returns.
    unsafe {
        let all = LPARAM(&raw mut screens as isize);
        let _ = EnumDisplayMonitors(None, None, Some(each), all);
    }
    screens.sort_by_key(|&(left, top, _)| (left, top));
    let physical = |at| {
        let mut count = 0;
        // SAFETY: The list has as many places as Windows asked for.
        unsafe {
            GetNumberOfPhysicalMonitorsFromHMONITOR(at, &mut count)?;
            let mut own = vec![PHYSICAL_MONITOR::default(); count as usize];
            GetPhysicalMonitorsFromHMONITOR(at, &mut own)?;
            Result::Ok(own)
        }
    };
    let each = screens.into_iter().flat_map(|(.., at)| {
        let own = physical(at).unwrap_or_default().into_iter().enumerate();
        own.map(move |(index, one)| (key((at.0 as usize, index)), one.hPhysicalMonitor))
    });
    each.filter_map(|(key, handle)| Monitor::open(key, handle))
        .collect()
}

/// The display that is part of the PC. Windows only offers it through its management service.
struct Backlight {
    services: IWbemServices,
}

impl Backlight {
    fn new() -> Result<Self> {
        let none = BSTR::new();
        // SAFETY: COM is initialized on this thread. The connection may act as this user, which
        // the service needs to answer.
        unsafe {
            let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
            let services = locator.ConnectServer(
                &BSTR::from(r"root\wmi"),
                &none,
                &none,
                &none,
                WBEM_FLAG_CONNECT_USE_MAX_WAIT.0,
                &none,
                None,
            )?;
            CoSetProxyBlanket(
                &services,
                RPC_C_AUTHN_WINNT,
                RPC_C_AUTHZ_NONE,
                None,
                RPC_C_AUTHN_LEVEL_CALL,
                RPC_C_IMP_LEVEL_IMPERSONATE,
                None,
                EOAC_NONE,
            )?;
            Ok(Self { services })
        }
    }

    /// The name and the level of each. A desktop PC has none.
    fn levels(&self) -> Vec<(String, f32)> {
        let found = self.all("WmiMonitorBrightness", |screen| {
            let level = u32::try_from(&get(screen, w!("CurrentBrightness"))?)?;
            let name = BSTR::try_from(&get(screen, w!("InstanceName"))?)?;
            Ok((name.to_string(), (level as f32 / 100.0).min(1.0)))
        });
        found.unwrap_or_default()
    }

    fn all<T>(&self, class: &str, read: impl Fn(&IWbemClassObject) -> Result<T>) -> Result<Vec<T>> {
        let query = BSTR::from(format!("SELECT * FROM {class}"));
        let flags = WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY;
        let mut found = Vec::new();
        // SAFETY: The connection belongs to this thread, and every object is released here.
        unsafe {
            let answers = self
                .services
                .ExecQuery(&BSTR::from("WQL"), &query, flags, None)?;
            loop {
                let (mut next, mut count) = ([None], 0);
                // The answer comes at once. Waiting forever would hold up the whole page.
                answers.Next(3_000, &mut next, &mut count).ok()?;
                let [Some(object)] = next else {
                    return Ok(found);
                };
                found.push(read(&object)?);
            }
        }
    }

    fn set(&self, name: &str, level: f32) -> Result<()> {
        let (class, method) = ("WmiMonitorBrightnessMethods", "WmiSetBrightness");
        let wish = self.parameters(class, method)?;
        // A path doubles the backslashes of a name.
        let path = format!(r#"{class}.InstanceName="{}""#, name.replace('\\', r"\\"));
        let percent = (level * 100.0).round() as u8;
        // SAFETY: The values have the types of the class, and are copied.
        unsafe {
            wish.Put(w!("Timeout"), 0, &VARIANT::from(1i32), 0)?;
            wish.Put(w!("Brightness"), 0, &VARIANT::from(percent), 0)?;
            self.services.ExecMethod(
                &BSTR::from(path),
                &BSTR::from(method),
                Default::default(),
                None,
                &wish,
                None,
                None,
            )
        }
    }

    /// An empty form for the values that a method takes.
    fn parameters(&self, class: &str, method: &str) -> Result<IWbemClassObject> {
        let (mut about, mut form) = (None, None);
        // SAFETY: The places for the results outlive the calls.
        unsafe {
            self.services.GetObject(
                &BSTR::from(class),
                Default::default(),
                None,
                Some(&mut about),
                None,
            )?;
            let about: IWbemClassObject = about.ok_or_else(windows::core::Error::empty)?;
            about.GetMethod(&BSTR::from(method), 0, &mut form, std::ptr::null_mut())?;
            form.ok_or_else(windows::core::Error::empty)?
                .SpawnInstance(0)
        }
    }
}

fn get(object: &IWbemClassObject, name: PCWSTR) -> Result<VARIANT> {
    let mut value = VARIANT::default();
    // SAFETY: The place for the value outlives the call, and frees what it gets.
    unsafe { object.Get(name, 0, &mut value, None, None)? };
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Registry::{RegCreateKeyW, RegDeleteTreeW};

    #[test]
    fn a_drag_only_sends_its_last_brightness_to_each_display() {
        let wishes = vec![
            Turn::Light(0, 0.1),
            Turn::Dark(true),
            Turn::Light(1, 0.9),
            Turn::Light(0, 0.2),
            Turn::Light(0, 0.3),
        ];
        let left = [Turn::Dark(true), Turn::Light(1, 0.9), Turn::Light(0, 0.3)];
        assert_eq!(latest(wishes), left);
    }

    #[test]
    fn dark_mode_is_written_for_apps_and_taskbar() {
        let path = PCWSTR::from_raw(w!(r"Software\ZenlidTest\Personalize").as_ptr());
        let mut key = HKEY::default();
        // SAFETY: The key only belongs to this test, which removes it at the end.
        unsafe {
            RegCreateKeyW(HKEY_CURRENT_USER, path, &mut key)
                .ok()
                .unwrap()
        };
        assert!(!dark(HKEY_CURRENT_USER, path));
        for on in [true, false, true] {
            darken(HKEY_CURRENT_USER, path, on).unwrap();
            assert_eq!(dark(HKEY_CURRENT_USER, path), on);
        }
        // SAFETY: As above.
        unsafe {
            RegDeleteTreeW(HKEY_CURRENT_USER, w!(r"Software\ZenlidTest"))
                .ok()
                .unwrap();
        }
    }
}
