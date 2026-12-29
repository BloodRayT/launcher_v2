//! Уведомления для всех платформ: на Windows — собственные balloon-уведомления
//! трея (временная иконка на несколько секунд, без сторонних библиотек),
//! на Linux и macOS — системные уведомления через `tauri-plugin-notification`.

#[cfg(windows)]
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(windows)]
static BUSY: AtomicBool = AtomicBool::new(false);
#[cfg(windows)]
const SHOW_MILLIS: u64 = 6_000;

#[cfg(windows)]
mod imp {
    use super::*;

    const NIM_ADD: u32 = 0;
    const NIM_DELETE: u32 = 2;
    const NIF_ICON: u32 = 0x02;
    const NIF_TIP: u32 = 0x04;
    const NIF_INFO: u32 = 0x10;
    const NIIF_INFO: u32 = 0x01;
    const IMAGE_ICON: u32 = 1;
    const LR_LOADFROMFILE: u32 = 0x10;
    const LR_DEFAULTSIZE: u32 = 0x40;
    const IDI_APPLICATION: usize = 32512;

    #[repr(C)]
    struct NotifyIconDataW {
        cb_size: u32,
        hwnd: isize,
        u_id: u32,
        u_flags: u32,
        u_callback_message: u32,
        h_icon: isize,
        sz_tip: [u16; 128],
        dw_state: u32,
        dw_state_mask: u32,
        sz_info: [u16; 256],
        u_version: u32,
        sz_info_title: [u16; 64],
        dw_info_flags: u32,
        guid_item: [u8; 16],
        h_balloon_icon: isize,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn CreateWindowExW(
            ex_style: u32,
            class_name: *const u16,
            window_name: *const u16,
            style: u32,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            parent: isize,
            menu: isize,
            instance: isize,
            param: *const core::ffi::c_void,
        ) -> isize;
        fn DestroyWindow(hwnd: isize) -> i32;
        fn LoadImageW(
            instance: isize,
            name: *const u16,
            image_type: u32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> isize;
        fn LoadIconW(instance: isize, name: *const u16) -> isize;
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn Shell_NotifyIconW(message: u32, data: *const NotifyIconDataW) -> i32;
    }

    fn wide(text: &str, capacity: usize) -> Vec<u16> {
        let mut out: Vec<u16> = text.encode_utf16().take(capacity - 1).collect();
        out.resize(capacity, 0);
        out
    }

    fn show_blocking(title: &str, text: &str, icon: Option<&str>) {
        let class = wide("STATIC", 16);
        let window_title = wide(title, 64);
        unsafe {
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                window_title.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                std::ptr::null(),
            );
            if hwnd == 0 {
                return;
            }
            let icon_handle = icon
                .filter(|path| !path.trim().is_empty())
                .and_then(|path| {
                    let wide_path = wide(path, 260);
                    let handle = LoadImageW(
                        0,
                        wide_path.as_ptr(),
                        IMAGE_ICON,
                        0,
                        0,
                        LR_LOADFROMFILE | LR_DEFAULTSIZE,
                    );
                    if handle != 0 { Some(handle) } else { None }
                })
                .unwrap_or_else(|| LoadIconW(0, IDI_APPLICATION as *const u16));

            let tip = wide(title, 128);
            let info = wide(text, 256);
            let info_title = wide(title, 64);
            let mut data = NotifyIconDataW {
                cb_size: std::mem::size_of::<NotifyIconDataW>() as u32,
                hwnd,
                u_id: 1,
                u_flags: NIF_ICON | NIF_TIP | NIF_INFO,
                u_callback_message: 0,
                h_icon: icon_handle,
                sz_tip: [0; 128],
                dw_state: 0,
                dw_state_mask: 0,
                sz_info: [0; 256],
                u_version: 0,
                sz_info_title: [0; 64],
                dw_info_flags: NIIF_INFO,
                guid_item: [0; 16],
                h_balloon_icon: 0,
            };
            data.sz_tip.copy_from_slice(&tip);
            data.sz_info.copy_from_slice(&info);
            data.sz_info_title.copy_from_slice(&info_title);
            if Shell_NotifyIconW(NIM_ADD, &data) != 0 {
                std::thread::sleep(std::time::Duration::from_millis(SHOW_MILLIS));
                Shell_NotifyIconW(NIM_DELETE, &data);
            }
            DestroyWindow(hwnd);
        }
    }

    pub fn show(title: &str, text: &str, icon: Option<&str>) {
        let title = title.trim().to_string();
        let text = text.trim().to_string();
        let icon = icon.map(str::to_string);
        std::thread::spawn(move || {
            show_blocking(&title, &text, icon.as_deref());
            BUSY.store(false, Ordering::SeqCst);
        });
    }
}

#[cfg(not(windows))]
mod imp {
    use tauri::AppHandle;
    use tauri_plugin_notification::NotificationExt;

    pub fn show(app: &AppHandle, title: &str, text: &str, _icon: Option<&str>) {
        // Иконку на Linux/macOS рисует система; ошибки (например, не выдано
        // разрешение на уведомления) намеренно игнорируем — уведомление
        // не критично для работы лаунчера.
        let _ = app
            .notification()
            .builder()
            .title(title)
            .body(text)
            .show();
    }
}

/// Показать уведомление, если предыдущее уже закрыто (не спамим треем).
/// Троттлинг нужен только Windows-трею.
#[cfg(windows)]
pub fn show(title: &str, text: &str, icon: Option<&str>) {
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    imp::show(title, text, icon);
}

/// На Linux/macOS уведомление требует `AppHandle` — используйте `show_on`.
#[cfg(not(windows))]
pub fn show(_title: &str, _text: &str, _icon: Option<&str>) {}

/// Показать уведомление способом, подходящим текущей платформе: Windows — треем,
/// Linux/macOS — системным уведомлением через плагин (ему нужен `AppHandle`).
pub fn show_on(app: &tauri::AppHandle, title: &str, text: &str, icon: Option<&str>) {
    let title = if title.trim().is_empty() {
        "FenixCraft"
    } else {
        title.trim()
    };
    #[cfg(windows)]
    {
        let _ = app;
        show(title, text, icon);
    }
    #[cfg(not(windows))]
    {
        imp::show(app, title, text, icon);
    }
}

/// Команда для фронтенда: показать системное уведомление.
#[tauri::command]
pub fn notify(app: tauri::AppHandle, title: String, text: String, icon: Option<String>) {
    show_on(&app, &title, &text, icon.as_deref());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notify_command_is_callable() {
        // Не показываем реальное уведомление в тестах без GUI-сессии.
        let _ = format!("{:?}", show as fn(&str, &str, Option<&str>));
    }
}
