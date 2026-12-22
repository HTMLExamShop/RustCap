use std::sync::LazyLock;
use std::sync::atomic::{AtomicUsize, Ordering};
pub const CODES: [&str; 10] = ["zh", "en", "hi", "es", "ar", "fr", "bn", "pt", "id", "ur"];
static CURRENT: AtomicUsize = AtomicUsize::new(0);
static SYSTEM: LazyLock<usize> = LazyLock::new(|| {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
        fn LCIDToLocaleName(id: u32, buf: *mut u16, len: i32, flags: u32) -> i32;
    }
    let mut buf = [0; 85];
    let n = unsafe { LCIDToLocaleName(GetUserDefaultUILanguage() as u32, buf.as_mut_ptr(), 85, 0) };
    index(&String::from_utf16_lossy(
        &buf[..n.saturating_sub(1).max(0) as usize],
    ))
});
fn index(tag: &str) -> usize {
    let primary = tag.split(['-', '_']).next().unwrap_or("");
    CODES
        .iter()
        .position(|c| c.eq_ignore_ascii_case(primary))
        .unwrap_or(1)
}
pub fn apply(code: &str) {
    CURRENT.store(
        if code == "auto" { *SYSTEM } else { index(code) },
        Ordering::Relaxed,
    )
}
pub fn chinese() -> bool {
    CURRENT.load(Ordering::Relaxed) == 0
}
fn lookup(source: &'static str, key: &str, idx: usize) -> Option<&'static str> {
    source
        .lines()
        .find(|row| row.split('|').next() == Some(key))?
        .split('|')
        .nth(idx)
}
pub fn name(i: usize) -> &'static str {
    lookup(include_str!("display.txt"), "繁體中文", i).unwrap()
}
pub fn tr(key: &str) -> &str {
    let i = CURRENT.load(Ordering::Relaxed);
    if i == 0 {
        return key;
    }
    lookup(include_str!("display.txt"), key, i).unwrap_or(key)
}
pub fn native(key: &str) -> &str {
    lookup(
        include_str!("languages.txt"),
        key,
        CURRENT.load(Ordering::Relaxed),
    )
    .unwrap_or(key)
}
pub fn decode(bytes: &[u8]) -> Option<(serde_json::Value, String)> {
    let mut v: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    let code = v
        .get("language")
        .and_then(|s| s.as_str())
        .filter(|s| CODES.contains(s))
        .unwrap_or("auto")
        .to_owned();
    if v.is_object() {
        v = v.get_mut("options")?.take();
    }
    Some((v, code))
}
#[test]
fn locale_mapping() {
    for (i, c) in CODES.iter().enumerate() {
        assert_eq!(index(&format!("{c}-XX")), i);
    }
    assert_eq!(index("zh-Hant-TW"), 0);
    assert_eq!(index("pt_BR"), 7);
    assert_eq!(index("ja-JP"), 1);
}
#[test]
fn migration() {
    let old = serde_json::json!([
        "D:/Capture",
        [9, 10, 11, 12],
        30,
        720,
        20,
        true,
        true,
        false,
        true
    ]);
    assert_eq!(
        decode(old.to_string().as_bytes()),
        Some((old.clone(), "auto".into()))
    );
    for lang in CODES {
        let new = serde_json::json!({"options":old,"language":lang});
        assert_eq!(
            decode(new.to_string().as_bytes()),
            Some((old.clone(), lang.into()))
        )
    }
}
#[test]
fn languages_complete() {
    let raw = include_str!("languages.txt");
    let display = include_str!("display.txt");
    assert_eq!(raw.lines().count(), display.lines().count());
    for (a, b) in raw.lines().zip(display.lines()) {
        assert_eq!(a.split('|').next(), b.split('|').next());
        for line in [a, b] {
            assert_eq!(line.split('|').filter(|v| !v.is_empty()).count(), 10);
        }
    }
}
