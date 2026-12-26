use crate::capture::*;
use crate::lang::tr;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::{
    collections::VecDeque,
    ffi::{CString, c_void},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc::Receiver},
    time::{Duration, Instant},
};
type Handle = *mut c_void;
unsafe extern "C" {
    fn begin_mp4(
        path: *const i8,
        w: i32,
        h: i32,
        ow: i32,
        oh: i32,
        fps: i32,
        q: i32,
        gpu: i32,
        audio: i32,
        audio_only: i32,
    ) -> Handle;
    fn video(m: Handle, data: *const u8, pts: i64) -> i32;
    fn sound(m: Handle, data: *const f32, pts: i64) -> i32;
    fn end_mp4(m: Handle) -> i32;
}
#[derive(Clone)]
pub struct Options {
    pub a: Area,
    pub cursor: bool,
    pub system: bool,
    pub mic: bool,
    pub fps: i32,
    pub q: i32,
    pub height: i32,
    pub gpu: bool,
    pub root: PathBuf,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            a: full(),
            cursor: true,
            system: true,
            mic: false,
            fps: 30,
            q: 20,
            height: 0,
            gpu: true,
            root: videos(),
        }
    }
}
impl Options {
    pub fn output(&self) -> (i32, i32) {
        let a = self.a;
        let factor = if self.height == 0 {
            1.0
        } else {
            (self.height as f64 / a.h as f64)
                .min(self.height as f64 * 16. / 9. / a.w as f64)
                .min(1.)
        };
        let even = |n| ((n as f64 * factor) as i32 & !1).max(2);
        (even(a.w), even(a.h))
    }
    fn path(&self, folder: &str, ext: &str) -> Result<PathBuf, String> {
        let dir = self.root.join(folder);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

        let stem = chrono::Local::now().format("%Y%m%d_%H%M%S").to_string();
        for i in 0..1000 {
            let suffix = if i == 0 {
                String::new()
            } else {
                format!("_{i}")
            };
            let p = dir.join(format!("{stem}{suffix}.{ext}"));
            if !p.exists() {
                return Ok(p);
            }
        }
        Err("無法產生檔名".into())
    }
    pub fn snap(&self) -> Result<(PathBuf, bool), String> {
        let (p, pixels) = self.png_file()?;
        let w = self.a.w as u32;
        let h = self.a.h as u32;
        let copied = arboard::Clipboard::new()
            .and_then(|mut c| {
                c.set_image(arboard::ImageData {
                    width: w as _,
                    height: h as _,
                    bytes: pixels.into(),
                })
            })
            .is_ok();
        Ok((p, copied))
    }
    pub fn png_file(&self) -> Result<(PathBuf, Vec<u8>), String> {
        let mut g = Grab::new(self.a)?;
        let mut pixels = g.frame(self.cursor)?.to_vec();
        for px in pixels.as_chunks_mut::<4>().0 {
            px.swap(0, 2);
            px[3] = 255
        }
        let p = self.path("截圖", "png")?;
        let w = self.a.w as u32;
        let h = self.a.h as u32;
        let file = std::fs::File::create_new(&p).map_err(|e| e.to_string())?;
        let mut enc = png::Encoder::new(file, w, h);
        enc.set_color(png::ColorType::Rgba);
        let mut writer = enc.write_header().map_err(|e| e.to_string())?;
        writer
            .write_image_data(&pixels)
            .map_err(|e| e.to_string())?;
        writer.finish().map_err(|e| e.to_string())?;
        Ok((p, pixels))
    }
}
#[derive(Default)]
struct Queue {
    data: VecDeque<[f32; 2]>,
    error: bool,
}
type Audio = Arc<Mutex<Queue>>;
fn source(mic: bool) -> Result<(cpal::Stream, Audio), String> {
    let host = cpal::default_host();
    let d = if mic {
        host.default_input_device()
    } else {
        host.default_output_device()
    }
    .ok_or("找不到音訊裝置")?;
    let cfg = if mic {
        d.default_input_config()
    } else {
        d.default_output_config()
    }
    .map_err(|e| e.to_string())?;
    if cfg.sample_format() != cpal::SampleFormat::F32 {
        return Err("音訊裝置不支援浮點格式".into());
    }
    let channels = cfg.channels() as usize;
    let rate = cfg.sample_rate().0;
    let q = Audio::default();
    let q1 = q.clone();
    let q2 = q.clone();
    let mut phase = 0;
    let s = d
        .build_input_stream(
            &cfg.into(),
            move |data: &[f32], _| {
                let mut q = q1.lock().unwrap();
                for v in data.chunks_exact(channels) {
                    phase += 48000;
                    while phase >= rate {
                        phase -= rate;
                        if q.data.len() >= 24000 {
                            q.data.pop_front();
                        }
                        q.data.push_back([v[0], v[1.min(channels - 1)]])
                    }
                }
            },
            move |_| q2.lock().unwrap().error = true,
            None,
        )
        .map_err(|e| e.to_string())?;
    s.play().map_err(|e| e.to_string())?;
    Ok((s, q))
}
struct Encoder(Handle);
impl Encoder {
    fn new(o: &Options, p: &Path, audio_only: bool) -> Result<Self, String> {
        let path = CString::new(p.to_string_lossy().as_bytes()).unwrap();
        let (w, h) = if audio_only { (0, 0) } else { o.output() };
        let m = unsafe {
            begin_mp4(
                path.as_ptr(),
                o.a.w,
                o.a.h,
                w,
                h,
                o.fps,
                o.q,
                o.gpu as i32,
                (o.mic || o.system) as i32,
                audio_only as i32,
            )
        };
        if m.is_null() {
            Err(if audio_only {
                "無法建立錄音檔"
            } else {
                "無法開啟 MP4 編碼器或輸出檔案"
            }
            .into())
        } else {
            Ok(Self(m))
        }
    }
    fn close(mut self) -> Result<(), String> {
        let m = std::mem::replace(&mut self.0, std::ptr::null_mut());
        if unsafe { end_mp4(m) } < 0 {
            Err("MP4 寫入失敗，請檢查磁碟空間".into())
        } else {
            Ok(())
        }
    }
}
impl Drop for Encoder {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                end_mp4(self.0);
            }
        }
    }
}
pub enum Cmd {
    Pause(bool),
    Stop,
}
pub fn record(
    o: Options,
    audio_only: bool,
    rx: Receiver<Cmd>,
    ready: std::sync::mpsc::Sender<()>,
) -> Result<PathBuf, String> {
    if audio_only && !o.system && !o.mic {
        return Err("請開啟系統音或麥克風".into());
    }
    let mut sources = vec![];
    if o.system {
        sources.push(source(false).map_err(|e| format!("{}: {}", tr("系統音"), tr(&e)))?)
    }
    if o.mic {
        sources.push(source(true).map_err(|e| format!("{}: {}", tr("麥克風"), tr(&e)))?)
    }
    let queues: Vec<_> = sources.iter().map(|(_, q)| q.clone()).collect();
    write_recording(o, audio_only, rx, ready, &queues)
}
fn write_recording(
    o: Options,
    audio_only: bool,
    rx: Receiver<Cmd>,
    ready: std::sync::mpsc::Sender<()>,
    sources: &[Audio],
) -> Result<PathBuf, String> {
    let mut grab = if audio_only {
        None
    } else {
        Some(Grab::new(o.a)?)
    };
    let ext = if audio_only { "m4a" } else { "mp4" };
    let p = o.path(if audio_only { "錄音" } else { "錄影" }, ext)?;
    let partial = p.with_extension(format!("{}.partial.{ext}", std::process::id()));
    std::fs::File::create_new(&partial).map_err(|e| e.to_string())?;
    let enc = match Encoder::new(&o, &partial, audio_only) {
        Ok(e) => e,
        Err(err) => {
            let _ = std::fs::remove_file(&partial);
            return Err(err);
        }
    };
    for q in sources {
        q.lock().unwrap().data.clear()
    }
    let mut samples = 0;
    let mut elapsed = Duration::ZERO;
    let mut last = Instant::now();
    let mut paused = false;
    let mut first = true;
    let step = if audio_only {
        Duration::from_millis(10)
    } else {
        Duration::from_secs_f64(1. / o.fps as f64)
    };
    loop {
        let now = Instant::now();
        if !paused {
            elapsed += now - last
        }
        last = now;
        let mut stop = false;
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                Cmd::Stop => stop = true,
                Cmd::Pause(v) => {
                    paused = v;
                    for q in sources {
                        q.lock().unwrap().data.clear()
                    }
                }
            }
        }
        if stop && !first && !audio_only {
            break;
        }
        if paused && !first && !stop {
            std::thread::sleep(Duration::from_millis(15));
            continue;
        }
        if let Some(g) = grab.as_mut() {
            let pixel = match g.frame(o.cursor) {
                Ok(frame) => frame,
                Err(err) => {
                    enc.close()?;
                    if first {
                        let _ = std::fs::remove_file(&partial);
                        return Err(err);
                    }
                    return Err(format!(
                        "{} · {}: {}",
                        tr(&err),
                        tr("已保留錄影片段"),
                        partial.display()
                    ));
                }
            };
            if unsafe {
                video(
                    enc.0,
                    pixel.as_ptr(),
                    (elapsed.as_secs_f64() * 90000.) as i64,
                )
            } < 0
            {
                return Err("寫入影片失敗".into());
            }
        }
        if first {
            let _ = ready.send(());
            first = false;
        }
        if !sources.is_empty() {
            let target = (elapsed.as_secs_f64() * 48000.) as i64;
            while samples + 1024 <= target
                || (audio_only && stop && (samples == 0 || samples < target))
            {
                let mut mix = [0f32; 2048];
                for q in sources {
                    let mut q = q.lock().unwrap();
                    if q.error {
                        return Err("錄音裝置中斷".into());
                    }
                    for pair in mix.as_chunks_mut::<2>().0 {
                        if let Some(x) = q.data.pop_front() {
                            for i in 0..2 {
                                pair[i] = (pair[i] + x[i]).clamp(-1., 1.)
                            }
                        }
                    }
                }
                if unsafe { sound(enc.0, mix.as_ptr(), samples) } < 0 {
                    return Err("寫入聲音失敗".into());
                }
                samples += 1024;
            }
        }
        if stop {
            break;
        }
        std::thread::sleep(step.saturating_sub(now.elapsed()));
    }
    enc.close()?;
    if p.exists() {
        return Err(format!(
            "{} {}",
            tr("檔名已存在，影片暫存於"),
            partial.display()
        ));
    }
    std::fs::rename(&partial, &p).map_err(|e| format!("{}：{}", partial.display(), e))?;
    Ok(p)
}
pub fn verify(p: PathBuf, gpu: bool) -> Result<(), String> {
    let o = Options {
        a: Area {
            w: 640,
            h: 360,
            ..Default::default()
        },
        gpu,
        ..Default::default()
    };
    let e = Encoder::new(&o, &p, false)?;
    let mut pix = vec![0u8; 640 * 360 * 4];
    let mut samples = 0;
    for f in 0..60 {
        for (j, v) in pix.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            v[0] = ((j % 640 + f * 4) % 256) as u8;
            v[1] = (j / 640 % 256) as u8;
            v[2] = 110
        }
        assert_eq!(unsafe { video(e.0, pix.as_ptr(), f as i64 * 3000) }, 0);
        while samples < (f + 1) * 1600 {
            let mut buf = [0f32; 2048];
            for (j, v) in buf.iter_mut().enumerate() {
                *v = 0.08 * ((samples + j / 2) as f32 * 0.057596).sin()
            }
            assert_eq!(unsafe { sound(e.0, buf.as_ptr(), samples as i64) }, 0);
            samples += 1024;
        }
    }
    e.close()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn audio_only_requires_a_source() {
        let o = Options {
            system: false,
            mic: false,
            ..Default::default()
        };
        let (_, rx) = std::sync::mpsc::channel();
        let (tx, _) = std::sync::mpsc::channel();
        assert_eq!(record(o, true, rx, tx).unwrap_err(), "請開啟系統音或麥克風");
    }
    #[test]
    fn audio_only_has_no_video() {
        let root = std::env::temp_dir().join(format!(
            "RustCap-audio-{}-{}",
            std::process::id(),
            chrono::Local::now().timestamp_micros()
        ));
        let o = Options {
            root: root.clone(),
            a: Area::default(),
            mic: true,
            system: true,
            ..Default::default()
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let (ready, started) = std::sync::mpsc::channel();
        let queues = [Audio::default(), Audio::default()];
        let input = queues.clone();
        let job = std::thread::spawn(move || write_recording(o, true, rx, ready, &queues));
        started.recv_timeout(Duration::from_secs(5)).unwrap();
        for q in &input {
            q.lock()
                .unwrap()
                .data
                .extend((0..9600).map(|i| [(i as f32 * 0.058).sin() * 0.1; 2]));
        }
        std::thread::sleep(Duration::from_millis(140));
        tx.send(Cmd::Pause(true)).unwrap();
        std::thread::sleep(Duration::from_millis(60));
        tx.send(Cmd::Pause(false)).unwrap();
        std::thread::sleep(Duration::from_millis(60));
        tx.send(Cmd::Stop).unwrap();
        let p = job.join().unwrap().unwrap();
        assert_eq!(p.parent().unwrap(), root.join("錄音"));
        assert_eq!(p.extension().unwrap(), "m4a");
        let b = std::fs::read(&p).unwrap();
        assert!(b.len() > 1500);
        assert_eq!(b.windows(4).filter(|w| *w == b"trak").count(), 1);
        assert!(b.windows(4).any(|w| w == b"mp4a"));
        assert!(b.windows(4).any(|w| w == b"soun"));
        assert!(!b.windows(4).any(|w| w == b"vide"));
        std::fs::remove_file(&p).unwrap();
        std::fs::remove_dir(p.parent().unwrap()).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn sizes() {
        let mut o = Options {
            a: Area {
                w: 1717,
                h: 1187,
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(o.output(), (1716, 1186));
        o.height = 720;
        assert_eq!(o.output(), (1040, 720));
        o.a.w = 1280;
        o.a.h = 720;
        o.height = 1080;
        assert_eq!(o.output(), (1280, 720));
        o.a.w = 3840;
        o.a.h = 2160;
        assert_eq!(o.output(), (1920, 1080))
    }
    #[test]
    fn synthetic_av() {
        let p = std::env::temp_dir().join(format!(
            "RustCap測試-{}-{}.mp4",
            std::process::id(),
            chrono::Local::now().timestamp_micros()
        ));
        verify(p.clone(), false).unwrap();
        let b = std::fs::read(&p).unwrap();
        assert!(b.windows(4).any(|w| w == b"moov"));
        assert!(b.windows(4).any(|w| w == b"avc1"));
        assert!(b.windows(4).any(|w| w == b"mp4a"));
        std::fs::remove_file(p).unwrap()
    }
}
