// 离线词典（ECDICT 精简 TSV：word/phonetic/translation/definition/exchange）
// 后台线程加载进内存；未就绪时查询返回 loading，前端会自动重试。
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

#[derive(Clone)]
pub struct Entry {
    pub phonetic: String,
    pub translation: String,   // 中文释义（多义以「；」分隔）
    pub definition: String,    // 英文释义（多义以「 / 」分隔）
    pub exchange: String,      // 词形变化（时态/复数等）
}

static MAP: OnceLock<HashMap<String, Entry>> = OnceLock::new();
static LOADING: AtomicBool = AtomicBool::new(false);
static READY: AtomicBool = AtomicBool::new(false);

pub fn is_ready() -> bool {
    READY.load(Ordering::Relaxed)
}

pub fn is_loading() -> bool {
    LOADING.load(Ordering::Relaxed) && !is_ready()
}

pub fn entry_count() -> usize {
    MAP.get().map(|m| m.len()).unwrap_or(0)
}

/// 在后台线程加载词典数据（主线程 setup 调一次即可，不阻塞启动）
pub fn start_loading() {
    if LOADING.swap(true, Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(|| {
        let mut candidates: Vec<std::path::PathBuf> = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(d) = exe.parent() {
                candidates.push(d.join("dictionary/ecdict-lite.tsv"));
                candidates.push(d.join("../dictionary/ecdict-lite.tsv"));
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            candidates.push(cwd.join("dictionary/ecdict-lite.tsv"));
        }
        let Some(path) = candidates.into_iter().find(|p| p.exists()) else {
            // 没有词典文件：标记就绪（查询走在线回退），不阻塞前端
            READY.store(true, Ordering::Relaxed);
            eprintln!("dict: 未找到 ecdict-lite.tsv，英文释义走在线查询");
            return;
        };
        let content = match std::fs::read_to_string(&path) {
            Ok(c) => c,
            Err(e) => {
                READY.store(true, Ordering::Relaxed);
                eprintln!("dict: 读取失败 {path:?}: {e}");
                return;
            }
        };
        let mut map = HashMap::with_capacity(400_000);
        for line in content.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() < 5 || parts[0].is_empty() {
                continue;
            }
            map.insert(
                parts[0].to_string(),
                Entry {
                    phonetic: parts[1].to_string(),
                    translation: parts[2].to_string(),
                    definition: parts[3].to_string(),
                    exchange: parts[4].to_string(),
                },
            );
        }
        let n = map.len();
        MAP.set(map).ok();
        READY.store(true, Ordering::Relaxed);
        eprintln!("dict: loaded {n} entries from {path:?}");
    });
}

pub fn get(word: &str) -> Option<&'static Entry> {
    if !is_ready() {
        return None;
    }
    MAP.get().and_then(|m| m.get(word))
}
