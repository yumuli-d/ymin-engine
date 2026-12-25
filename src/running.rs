use super::*;
use std::collections::HashSet;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Threading::*;
thread_local! {static ACTIVE:std::cell::RefCell<HashSet<String>>=Default::default();}
thread_local! {static TARGETS:std::cell::RefCell<Vec<(String,Option<String>)>>=Default::default();}
pub fn active(target: &str) -> bool {
    ACTIVE.with_borrow(|a| a.contains(target))
}
unsafe extern "system" fn collect(h: HWND, l: LPARAM) -> windows::core::BOOL {
    if IsWindowVisible(h).as_bool()
        && GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 == 0
    {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        (*(l.0 as *mut HashSet<u32>)).insert(pid);
    }
    true.into()
}
unsafe fn resolve(target: &str) -> Option<String> {
    use windows::Win32::{
        System::Com::{IPersistFile, STGM_READ},
        UI::Shell::{IShellLinkW, ShellLink},
    };
    let path = if target.to_lowercase().ends_with(".lnk") {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        link.cast::<IPersistFile>()
            .ok()?
            .Load(PCWSTR(wide(target).as_ptr()), STGM_READ)
            .ok()?;
        let mut buf = [0u16; 1024];
        link.GetPath(&mut buf, std::ptr::null_mut(), 0).ok()?;
        String::from_utf16_lossy(&buf[..buf.iter().position(|&v| v == 0)?])
    } else {
        target.to_string()
    };
    let path = path.to_lowercase();
    path.ends_with(".exe").then_some(path)
}
pub unsafe fn refresh(items: &[DockItem]) -> bool {
    let mut pids = HashSet::<u32>::new();
    let _ = EnumWindows(
        Some(collect),
        LPARAM((&mut pids as *mut HashSet<u32>) as isize),
    );
    let mut paths = HashSet::new();
    for pid in pids {
        if let Ok(proc) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut buf = [0u16; 1024];
            let mut len = 1024;
            if QueryFullProcessImageNameW(
                proc,
                PROCESS_NAME_FORMAT(0),
                windows::core::PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
            .is_ok()
            {
                let path = String::from_utf16_lossy(&buf[..len as usize]).to_lowercase();
                if let Some(name) = path.rsplit('\\').next() {
                    paths.insert(name.to_owned());
                }
                paths.insert(path);
            }
            let _ = CloseHandle(proc);
        }
    }
    if TARGETS.with_borrow(|v| !v.iter().map(|t| &t.0).eq(items.iter().map(|i| &i.target))) {
        TARGETS.replace(
            items
                .iter()
                .map(|i| (i.target.clone(), resolve(&i.target)))
                .collect(),
        );
    }
    let next = TARGETS.with_borrow(|v| {
        v.iter()
            .filter(|(_, p)| p.as_ref().is_some_and(|path| paths.contains(path)))
            .map(|(target, _)| target.clone())
            .collect::<HashSet<_>>()
    });
    ACTIVE.with_borrow_mut(|a| {
        if *a == next {
            false
        } else {
            *a = next;
            true
        }
    })
}
