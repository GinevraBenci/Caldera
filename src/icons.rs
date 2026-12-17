use crate::{model::Entry, shell::Apartment};
use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    mem::size_of,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, SyncSender},
};
use windows::{
    Win32::{
        Graphics::Gdi::*,
        Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::HSTRING,
};

fn pixels(path: &Path) -> Option<ColorImage> {
    read_icon(path).or_else(|| {
        std::thread::sleep(std::time::Duration::from_millis(20));
        read_icon(path)
    })
}

fn read_icon(path: &Path) -> Option<ColorImage> {
    const SIDE: i32 = 32;
    unsafe {
        let mut info = SHFILEINFOW::default();
        if SHGetFileInfoW(
            &HSTRING::from(path.as_os_str()),
            Default::default(),
            Some(&mut info),
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        ) == 0
            || info.hIcon.is_invalid()
        {
            let dir = path.is_dir();
            let name = if dir {
                std::ffi::OsString::from("folder")
            } else {
                path.file_name().unwrap_or(path.as_os_str()).to_os_string()
            };
            let attributes = if dir {
                FILE_ATTRIBUTE_DIRECTORY
            } else {
                FILE_ATTRIBUTE_NORMAL
            };
            if SHGetFileInfoW(
                &HSTRING::from(name.as_os_str()),
                attributes,
                Some(&mut info),
                size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_LARGEICON | SHGFI_USEFILEATTRIBUTES,
            ) == 0
                || info.hIcon.is_invalid()
            {
                return None;
            }
        }
        let dc = CreateCompatibleDC(None);
        let mut bits = std::ptr::null_mut();
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: SIDE,
                biHeight: -SIDE,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let image = if let Ok(bitmap) =
            CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
        {
            let old = SelectObject(dc, bitmap.into());
            let mut image = None;
            if !bits.is_null() && !dc.is_invalid() && !old.is_invalid() {
                let len = (SIDE * SIDE * 4) as usize;
                std::ptr::write_bytes(bits.cast::<u8>(), 0, len);
                if DrawIconEx(dc, 0, 0, info.hIcon, SIDE, SIDE, 0, None, DI_NORMAL).is_ok() {
                    let _ = GdiFlush();
                    let mut data = std::slice::from_raw_parts(bits.cast::<u8>(), len).to_vec();
                    let legacy = data.as_chunks::<4>().0.iter().all(|p| p[3] == 0);
                    if legacy {
                        std::ptr::write_bytes(bits.cast::<u8>(), 255, len);
                        let _ = DrawIconEx(dc, 0, 0, info.hIcon, SIDE, SIDE, 0, None, DI_NORMAL);
                        let _ = GdiFlush();
                        let mask = std::slice::from_raw_parts(bits.cast::<u8>(), len);
                        for (p, m) in data
                            .as_chunks_mut::<4>()
                            .0
                            .iter_mut()
                            .zip(mask.as_chunks::<4>().0.iter())
                        {
                            if p[..3] == m[..3] {
                                p[3] = 255;
                            }
                        }
                    }
                    for pixel in data.as_chunks_mut::<4>().0.iter_mut() {
                        pixel.swap(0, 2);
                    }
                    image = Some(ColorImage::from_rgba_premultiplied(
                        [SIDE as usize; 2],
                        &data,
                    ));
                }
            }
            SelectObject(dc, old);
            let _ = DeleteObject(bitmap.into());
            image
        } else {
            None
        };
        let _ = DeleteDC(dc);
        let _ = DestroyIcon(info.hIcon);
        image
    }
}

type Work = (String, PathBuf);

pub struct Icons {
    request: SyncSender<Work>,
    ready: Receiver<(String, Option<ColorImage>)>,
    waiting: HashSet<String>,
    map: HashMap<String, Option<TextureHandle>>,
    queue: VecDeque<String>,
}

impl Icons {
    pub fn new(ctx: Context) -> Self {
        let (request, inbox) = mpsc::sync_channel::<Work>(72);
        let (tx, ready) = mpsc::channel();
        let _ = std::thread::Builder::new()
            .name("shell-icons".into())
            .spawn(move || {
                let _com = Apartment::init();
                for (key, path) in inbox {
                    let icon = pixels(&path);
                    if tx.send((key, icon)).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
            });
        Self {
            request,
            ready,
            waiting: HashSet::new(),
            map: HashMap::new(),
            queue: VecDeque::new(),
        }
    }

    pub fn collect(&mut self, ctx: &Context) {
        for (key, pixels) in self.ready.try_iter().take(24) {
            self.waiting.remove(&key);
            let texture = pixels.map(|img| ctx.load_texture("shell", img, TextureOptions::LINEAR));
            self.map.insert(key.clone(), texture);
            self.queue.push_back(key);
            if self.queue.len() > 512
                && let Some(old) = self.queue.pop_front()
            {
                self.map.remove(&old);
            }
        }
        if !self.waiting.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(35));
        }
    }

    pub fn get(&mut self, e: &Entry) -> Option<eframe::egui::TextureId> {
        let ext = e.extension();
        let key = if e.dir
            || matches!(
                ext,
                "exe" | "lnk" | "url" | "ico" | "cur" | "scr" | "msc" | "appref-ms"
            ) {
            e.path.to_string_lossy().into_owned()
        } else {
            format!(".{ext}")
        };
        if let Some(handle) = self.map.get(&key) {
            return handle.as_ref().map(TextureHandle::id);
        }
        if !self.waiting.contains(&key)
            && self.request.try_send((key.clone(), e.path.clone())).is_ok()
        {
            self.waiting.insert(key);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_windows_icon() {
        let _com = Apartment::init();
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let icon = pixels(&path).expect("shell icon");
        assert!(icon.pixels.iter().any(|c| c.a() > 0));
    }
}
