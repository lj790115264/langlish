// Langlish 词库标注 —— Tauri 桌面端（Rust 薄 IO 层）。
// 词库文件是唯一数据源：默认 C:\home\code\langlish\vocabulary.json，
// 路径记忆在 %APPDATA%/langlish-annotator/config.json，可随时用原生对话框更换。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::Manager;

const DEFAULT_VOCAB: &str = r"C:\home\code\langlish\vocabulary.json";

#[derive(Serialize, Deserialize, Clone)]
struct VocabDoc {
    #[serde(default = "one")]
    version: u32,
    words: Vec<String>,
    #[serde(default)]
    phrases: Vec<String>,
}

fn one() -> u32 {
    1
}

#[derive(Serialize)]
struct VocabResponse {
    path: String,
    version: u32,
    words: Vec<String>,
    phrases: Vec<String>,
}

#[derive(Serialize)]
struct SaveInfo {
    path: String,
    count: usize,
}

#[derive(Serialize)]
struct ImportedFile {
    name: String,
    content: String,
}

#[derive(Serialize, Deserialize)]
struct Config {
    vocab_path: String,
}

struct AppState {
    vocab_path: Mutex<String>,
}

// toast 卡片闸门：有未点击的卡片时拒绝新的 /push；同时记录上一条提醒文本用于去重
struct PendingToasts {
    count: Mutex<usize>,
    last_text: Mutex<String>,
}

// 当前推送文本的词语语境释义（AI 随 /push 一起传入，悬停浮窗用；每次推送整体替换）
struct Glosses(Mutex<std::collections::HashMap<String, String>>);

// CLI 接口 → toast 小窗 的提醒队列：toast 页面每 400ms 拉取一次（拉取模型，不依赖事件系统）
struct ToastQueue(Mutex<std::collections::VecDeque<serde_json::Value>>);

// CLI 接口 → 主窗口 的应用事件队列（push 文本 / 词库重载）：主窗口同样 400ms 轮询拉取
// （事件系统对多 webview 投递不可靠，跨窗口通知一律走队列轮询）
struct AppEvents(Mutex<std::collections::VecDeque<serde_json::Value>>);

fn config_path(app: &tauri::AppHandle) -> PathBuf {
    let dir = app.path().app_data_dir().expect("app data dir unavailable");
    let _ = fs::create_dir_all(&dir);
    dir.join("config.json")
}

// 最近一次 /push 的持久化（text + glosses）：应用重启后自动恢复到标注区
fn last_push_path(app: &tauri::AppHandle) -> PathBuf {
    let dir = app.path().app_data_dir().expect("app data dir unavailable");
    let _ = fs::create_dir_all(&dir);
    dir.join("last-push.json")
}

fn load_config(app: &tauri::AppHandle) -> Option<Config> {
    let text = fs::read_to_string(config_path(app)).ok()?;
    serde_json::from_str(&text).ok()
}

fn save_config(app: &tauri::AppHandle, cfg: &Config) -> Result<(), String> {
    let text = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    fs::write(config_path(app), text + "\n").map_err(|e| format!("写配置失败: {e}"))
}

fn is_valid_word(t: &str) -> bool {
    let mut chars = t.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() => {}
        _ => return false,
    }
    t.chars().all(|c| c.is_ascii_lowercase() || c == '\'' || c == '-')
}

// 与前端 serializeVocab 同语义的双保险：小写、去重、排序、剔除非法词条
fn normalize_words(words: Vec<String>) -> Vec<String> {
    let mut set = BTreeSet::new();
    for w in words {
        let t = w.trim().to_lowercase().replace('\u{2019}', "'");
        let t = t.trim_matches(|c: char| !(c.is_ascii_lowercase() || c == '\'' || c == '-'));
        if is_valid_word(t) {
            set.insert(t.to_string());
        }
    }
    set.into_iter().collect()
}

// 短语归一化：小写、按空白切词、逐词清洗后重组；合法短语 = 至少两个词元
fn normalize_phrases(phrases: Vec<String>) -> Vec<String> {
    let mut set = BTreeSet::new();
    for p in phrases {
        let t = p.trim().to_lowercase().replace('\u{2019}', "'");
        let cleaned: Vec<String> = t
            .split_whitespace()
            .map(|w| {
                w.trim_matches(|c: char| !(c.is_ascii_lowercase() || c == '\'' || c == '-'))
            })
            .filter(|w| is_valid_word(w))
            .map(|w| w.to_string())
            .collect();
        if cleaned.len() >= 2 {
            set.insert(cleaned.join(" "));
        }
    }
    set.into_iter().collect()
}

fn parse_doc(text: &str) -> Result<VocabDoc, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("解析 JSON 失败: {e}"))?;
    let words = match &v {
        Value::Array(a) => a
            .iter()
            .map(|x| x.as_str().unwrap_or_default().to_string())
            .collect(),
        Value::Object(o) => match o.get("words") {
            Some(w) => serde_json::from_value::<Vec<String>>(w.clone()).map_err(|e| e.to_string())?,
            None => return Err("JSON 中没有 words 字段".into()),
        },
        _ => return Err("词库文件格式不对：需要数组或 {\"words\":[...]}".into()),
    };
    let phrases = match &v {
        Value::Object(o) => match o.get("phrases") {
            Some(p) => serde_json::from_value::<Vec<String>>(p.clone()).map_err(|e| e.to_string())?,
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };
    Ok(VocabDoc { version: 1, words, phrases })
}

fn serialize_doc(words: Vec<String>, phrases: Vec<String>) -> Result<String, String> {
    let words = normalize_words(words);
    let phrases = normalize_phrases(phrases);
    let out = serde_json::to_string_pretty(&VocabDoc { version: 1, words, phrases })
        .map_err(|e| e.to_string())?;
    Ok(out + "\n")
}

fn atomic_write(path: &str, content: &str) -> Result<(), String> {
    let tmp = PathBuf::from(format!("{path}.tmp"));
    fs::write(&tmp, content).map_err(|e| format!("写入失败: {e}"))?;
    if fs::rename(&tmp, path).is_err() {
        // Windows 上 rename 覆盖已有文件偶尔失败：删除后重试
        let _ = fs::remove_file(path);
        fs::rename(&tmp, path).map_err(|e| format!("替换失败: {e}"))?;
    }
    Ok(())
}

fn vocab_file_path(state: &tauri::State<AppState>) -> Result<String, String> {
    let path = state.vocab_path.lock().unwrap().clone();
    if path.is_empty() {
        Err("尚未选择词库文件 —— 点「选择词库文件」选择 vocabulary.json".into())
    } else {
        Ok(path)
    }
}

// 真前台判断：GetForegroundWindow 是系统真值，不受启动初期焦点事件未派发影响
#[cfg(windows)]
fn is_foreground(window: &tauri::WebviewWindow) -> bool {
    match window.hwnd() {
        Ok(hwnd) => unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() == hwnd.0
        },
        Err(_) => false,
    }
}

#[tauri::command]
fn hide_window(window: tauri::Window) {
    let _ = window.hide();
}

#[tauri::command]
fn exit_app(app: tauri::AppHandle) {
    app.exit(0);
}

#[tauri::command]
fn show_window(window: tauri::Window) {
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
}

#[tauri::command]
fn hide_toast_window(app: tauri::AppHandle) {
    // 卡片清空后整窗隐藏：不留白条残影，恢复点击穿透；下次提醒自动 show
    if let Some(w) = app.get_webview_window("toast") {
        let _ = w.set_ignore_cursor_events(true);
        let _ = w.hide();
    }
}

// ---------- CLI 接口（仅监听 127.0.0.1，供本机 agent / 脚本调用） ----------
// GET  /ping   → 探测应用是否在运行
// GET  /vocab  → 当前词库 words+phrases（供 agent 会话中直接查看标注状态）
// POST /push   → 文本送入主窗口标注区（等效粘贴）+ 桌面 toast 确认
// POST /words  → 单词/短语并入词库（agent 代用户标注），前端自动重载
// POST /words/remove → 从词库移除单词/短语（标错反悔），前端自动重载
// POST /notify → Windows 桌面右下角 toast 提醒（独立小窗，主窗口状态无关）
// body 解码：UTF-8 优先，失败回退 GBK（中文 Windows 控制台常见）

fn decode_body(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.trim().to_string(),
        Err(_) => {
            let (cow, _, _) = encoding_rs::GBK.decode(bytes);
            cow.trim().to_string()
        }
    }
}

fn json_err(msg: &str) -> String {
    serde_json::json!({ "ok": false, "error": msg }).to_string()
}

// /words body 解析：JSON {"words":[...],"phrases":[...]} 优先；
// 纯文本则按空白切词（短语请走 JSON 的 phrases 字段）
fn parse_annotate_body(body: &str) -> (Vec<String>, Vec<String>) {
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(body) {
        if v.is_object() {
            let get_list = |key: &str| -> Vec<String> {
                v.get(key)
                    .and_then(|x| x.as_array())
                    .map(|a| {
                        a.iter()
                            .map(|i| i.as_str().unwrap_or_default().to_string())
                            .collect()
                    })
                    .unwrap_or_default()
            };
            return (get_list("words"), get_list("phrases"));
        }
    }
    (
        body.split_whitespace().map(|s| s.to_string()).collect(),
        Vec::new(),
    )
}

fn find_sub(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn content_length(headers: &[u8]) -> usize {
    let text = String::from_utf8_lossy(headers);
    for line in text.lines() {
        let lower = line.to_ascii_lowercase();
        if let Some(v) = lower.strip_prefix("content-length:") {
            return v.trim().parse().unwrap_or(0);
        }
    }
    0
}

fn bump_pending(app: &tauri::AppHandle, n: usize) {
    let st = app.state::<PendingToasts>();
    let Ok(mut c) = st.count.lock() else { return };
    *c += n;
}

fn set_last_notify(app: &tauri::AppHandle, text: &str) {
    let st = app.state::<PendingToasts>();
    let Ok(mut t) = st.last_text.lock() else { return };
    *t = text.to_string();
}

#[tauri::command]
fn toast_card_clicked(state: tauri::State<PendingToasts>) -> Result<(), String> {
    let mut n = state.count.lock().map_err(|e| e.to_string())?;
    *n = n.saturating_sub(1);
    Ok(())
}

#[derive(Serialize)]
struct TranslateItem {
    word: String,
    found: bool,
    phonetic: String,
    translation: String,
    definition: String,
}

// 逐词查询：文本中的英文词 → ECDICT 中文释义（去重保序，上限 24 词）
fn translate_items(text: &str) -> Vec<TranslateItem> {
    let lower = text.to_lowercase();
    let mut cur = String::new();
    let mut tokens: Vec<String> = Vec::new();
    for ch in lower.chars() {
        if ch.is_ascii_alphabetic() || ch == '\'' || ch == '-' {
            cur.push(ch);
        } else if !cur.is_empty() {
            tokens.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    let mut seen = std::collections::HashSet::new();
    let mut items = Vec::new();
    for t in tokens.into_iter().take(24) {
        if !seen.insert(t.clone()) {
            continue;
        }
        match dict::get(t.as_str()) {
            Some(e) => items.push(TranslateItem {
                word: t,
                found: true,
                phonetic: e.phonetic.clone(),
                translation: e.translation.clone(),
                definition: e.definition.clone(),
            }),
            None => items.push(TranslateItem {
                word: t,
                found: false,
                phonetic: String::new(),
                translation: String::new(),
                definition: String::new(),
            }),
        }
    }
    items
}

#[tauri::command]
fn translate_text(text: String) -> Result<serde_json::Value, String> {
    Ok(serde_json::json!({ "items": translate_items(&text) }))
}

fn handle_cli_client(app: &tauri::AppHandle, mut stream: std::net::TcpStream) {
    use std::io::{Read, Write};
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
    let mut buf: Vec<u8> = Vec::new();
    let mut tmp = [0u8; 8192];
    const HEADER_END: &[u8] = b"\r\n\r\n";
    loop {
        match stream.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&tmp[..n]);
                if let Some(pos) = find_sub(&buf, HEADER_END) {
                    let want = content_length(&buf[..pos]);
                    let body_start = pos + HEADER_END.len();
                    while buf.len() - body_start < want {
                        match stream.read(&mut tmp) {
                            Ok(0) => break,
                            Ok(n) => buf.extend_from_slice(&tmp[..n]),
                            Err(_) => break,
                        }
                    }
                    break;
                }
                if buf.len() > 1024 * 1024 {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let text = String::from_utf8_lossy(&buf).into_owned();
    let first = text.split("\r\n").next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path_full = parts.next().unwrap_or("").to_string();
    let path = path_full.split('?').next().unwrap_or("").to_string();
    let body_bytes: Vec<u8> = match find_sub(&buf, HEADER_END) {
        Some(pos) => buf[pos + HEADER_END.len()..].to_vec(),
        None => Vec::new(),
    };
    let (code, reason, body_json) = match (method.as_str(), path.as_str()) {
        ("GET", "/ping") => {
            (
                200,
                "OK",
                format!(
                    "{{\"ok\":true,\"service\":\"langlish-cli\",\"dict_ready\":{},\"dict_entries\":{}}}",
                    dict::is_ready(),
                    dict::entry_count()
                ),
            )
        }
        ("POST", "/push") => {
            let decoded = decode_body(&body_bytes);
            if decoded.is_empty() {
                (400, "Bad Request", "{\"ok\":false,\"error\":\"empty body\"}".to_string())
            } else {
                // JSON 模式：{"text": "...", "glosses": {"word": "语境中文义", ...}}；
                // 其余一律按纯文本处理（兼容旧用法，且会清掉上一批释义）
                let parsed = serde_json::from_str::<serde_json::Value>(&decoded)
                    .ok()
                    .filter(|v| v.get("text").and_then(|t| t.as_str()).is_some());
                let text = match &parsed {
                    Some(v) => v["text"].as_str().unwrap_or("").to_string(),
                    None => decoded.clone(),
                };
                if text.is_empty() {
                    (400, "Bad Request", "{\"ok\":false,\"error\":\"empty text\"}".to_string())
                } else {
                    // 闸门：有未点击的提醒卡片时拒绝新推送，让用户先处理
                    let pending = app
                        .state::<PendingToasts>()
                        .count
                        .lock()
                        .map(|c| *c)
                        .unwrap_or(0);
                    if pending >= 1 {
                        (
                            409,
                            "Conflict",
                            "{\"ok\":false,\"error\":\"有未点击的提醒卡片，请先点击处理后再推送\"}".to_string(),
                        )
                    } else {
                        let mut gloss_count = 0usize;
                        if let Some(v) = &parsed {
                            if let Some(g) = v.get("glosses").and_then(|g| g.as_object()) {
                                if let Ok(mut map) = app.state::<Glosses>().0.lock() {
                                    map.clear();
                                    for (k, val) in g {
                                        if let Some(s) = val.as_str() {
                                            map.insert(k.trim().to_lowercase(), s.trim().to_string());
                                        }
                                    }
                                    gloss_count = map.len();
                                }
                            }
                        }
                        // 持久化本次推送（重启后自动恢复到标注区）
                        let persist = serde_json::json!({"text": text, "glosses": parsed.as_ref().and_then(|v| v.get("glosses")).cloned().unwrap_or(serde_json::json!({}))});
                        let _ = fs::write(
                            last_push_path(app),
                            serde_json::to_string(&persist).unwrap_or_default().as_bytes(),
                        );
                        use tauri::Emitter;
                    if let Some(main) = app.get_webview_window("main") {
                        let _ = main.emit("push-text", text.clone());
                    }
                    if let Some(toast) = ensure_toast_window(app) {
                        let _ = toast.set_ignore_cursor_events(false);
                        if let Ok(mut q) = app.state::<ToastQueue>().0.lock() {
                            q.push_back(serde_json::json!({"kind": "push", "text": text}));
                        }
                        position_toast(app);
                        let _ = toast.show();
                    }
                    if let Ok(mut q) = app.state::<AppEvents>().0.lock() {
                        q.push_back(serde_json::json!({"type": "push-text", "text": text}));
                    }
                    bump_pending(app, 1);
                        (
                            200,
                            "OK",
                            format!("{{\"ok\":true,\"action\":\"pushed\",\"glosses\":{gloss_count}}}"),
                        )
                    }
                }
            }
        }
        ("POST", "/notify") => {
            let text = decode_body(&body_bytes);
            if text.is_empty() {
                (400, "Bad Request", "{\"ok\":false,\"error\":\"empty body\"}".to_string())
            } else {
                // 桌面右下角独立小窗，主窗口可见与否都不影响；
                // 相同文本未点击前直接去重（不弹卡也不计数）
                let (pending, last) = {
                    let st = app.state::<PendingToasts>();
                    let count = st.count.lock().map(|c| *c).unwrap_or(0);
                    let last = st
                        .last_text
                        .lock()
                        .map(|t| t.clone())
                        .unwrap_or_default();
                    (count, last)
                };
                if pending >= 1 && last == text {
                    (200, "OK", "{\"ok\":true,\"deduped\":true}".to_string())
                } else if let Some(toast) = ensure_toast_window(app) {
                    let _ = toast.set_ignore_cursor_events(false);
                    if let Ok(mut q) = app.state::<ToastQueue>().0.lock() {
                        q.push_back(serde_json::json!({"kind": "notify", "text": text}));
                    }
                    position_toast(app);
                    let _ = toast.show();
                    bump_pending(app, 1);
                    set_last_notify(app, &text);
                    (200, "OK", "{\"ok\":true,\"action\":\"notified\"}".to_string())
                } else {
                    (200, "OK", "{\"ok\":true,\"action\":\"notified\"}".to_string())
                }
            }
        }
        ("POST", "/translate") => {
            let text = decode_body(&body_bytes);
            if text.is_empty() {
                (400, "Bad Request", "{\"ok\":false,\"error\":\"empty body\"}".to_string())
            } else {
                (
                    200,
                    "OK",
                    serde_json::to_string(&serde_json::json!({
                        "ok": true,
                        "items": translate_items(&text)
                    }))
                    .unwrap_or_default(),
                )
            }
        }
        ("GET", "/vocab") => {
            // agent 在会话中直接查看当前词库（words + phrases）
            match vocab_file_path(&app.state::<AppState>()) {
                Err(e) => (400, "Bad Request", json_err(&e)),
                Ok(path) => match fs::read_to_string(&path) {
                    Err(e) => (
                        500,
                        "Internal Server Error",
                        json_err(&format!("读取 {path} 失败: {e}")),
                    ),
                    Ok(text) => match parse_doc(&text) {
                        Err(e) => (500, "Internal Server Error", json_err(&e)),
                        Ok(doc) => (
                            200,
                            "OK",
                            serde_json::json!({
                                "ok": true,
                                "path": path,
                                "count": {"words": doc.words.len(), "phrases": doc.phrases.len()},
                                "words": doc.words,
                                "phrases": doc.phrases
                            })
                            .to_string(),
                        ),
                    },
                },
            }
        }
        ("POST", "/words") => {
            // agent 代用户标注：单词/短语并入词库（等效点击学会），随后通知前端重载
            let body = decode_body(&body_bytes);
            if body.is_empty() {
                (400, "Bad Request", "{\"ok\":false,\"error\":\"empty body\"}".to_string())
            } else {
                match vocab_file_path(&app.state::<AppState>()) {
                    Err(e) => (400, "Bad Request", json_err(&e)),
                    Ok(path) => match fs::read_to_string(&path)
                        .map_err(|e| format!("读取 {path} 失败: {e}"))
                        .and_then(|t| parse_doc(&t))
                    {
                        Err(e) => (500, "Internal Server Error", json_err(&e)),
                        Ok(doc) => {
                            let (raw_words, raw_phrases) = parse_annotate_body(&body);
                            let input_count = raw_words.len() + raw_phrases.len();
                            let words = normalize_words(raw_words);
                            let phrases = normalize_phrases(raw_phrases);
                            let norm_count = words.len() + phrases.len();
                            let ex_w: std::collections::HashSet<String> =
                                normalize_words(doc.words.clone()).into_iter().collect();
                            let ex_p: std::collections::HashSet<String> =
                                normalize_phrases(doc.phrases.clone()).into_iter().collect();
                            let added_w: Vec<String> =
                                words.iter().filter(|w| !ex_w.contains(*w)).cloned().collect();
                            let added_p: Vec<String> =
                                phrases.iter().filter(|p| !ex_p.contains(*p)).cloned().collect();
                            let already =
                                (words.len() - added_w.len()) + (phrases.len() - added_p.len());
                            let invalid = input_count.saturating_sub(norm_count);
                            let mut doc = doc;
                            let total_w = doc.words.len() + added_w.len();
                            let total_p = doc.phrases.len() + added_p.len();
                            doc.words.extend(added_w.iter().cloned());
                            doc.phrases.extend(added_p.iter().cloned());
                            match serialize_doc(doc.words, doc.phrases) {
                                Err(e) => (500, "Internal Server Error", json_err(&e)),
                                Ok(out) => match atomic_write(&path, &out) {
                                    Err(e) => (500, "Internal Server Error", json_err(&e)),
                                    Ok(()) => {
                                        use tauri::Emitter;
                                        if let Some(main) = app.get_webview_window("main") {
                                            let _ =
                                                main.emit("vocab-changed", serde_json::json!({"from": "cli"}));
                                                if let Ok(mut q) = app.state::<AppEvents>().0.lock() {
                                                    q.push_back(serde_json::json!({"type": "vocab-changed"}));
                                                }
                                        }
                                        (
                                            200,
                                            "OK",
                                            serde_json::json!({
                                                "ok": true,
                                                "action": "annotated",
                                                "added": {"words": added_w, "phrases": added_p},
                                                "already": already,
                                                "invalid": invalid,
                                                "total": {"words": total_w, "phrases": total_p}
                                            })
                                            .to_string(),
                                        )
                                    }
                                },
                            }
                        }
                    },
                }
            }
        }
        ("POST", "/words/remove") => {
            // 反向操作：从词库移除单词/短语（标错反悔用），同样通知前端重载
            let body = decode_body(&body_bytes);
            if body.is_empty() {
                (400, "Bad Request", "{\"ok\":false,\"error\":\"empty body\"}".to_string())
            } else {
                match vocab_file_path(&app.state::<AppState>()) {
                    Err(e) => (400, "Bad Request", json_err(&e)),
                    Ok(path) => match fs::read_to_string(&path)
                        .map_err(|e| format!("读取 {path} 失败: {e}"))
                        .and_then(|t| parse_doc(&t))
                    {
                        Err(e) => (500, "Internal Server Error", json_err(&e)),
                        Ok(mut doc) => {
                            let (raw_words, raw_phrases) = parse_annotate_body(&body);
                            let wset: std::collections::HashSet<String> =
                                normalize_words(raw_words).into_iter().collect();
                            let pset: std::collections::HashSet<String> =
                                normalize_phrases(raw_phrases).into_iter().collect();
                            let before_w = doc.words.len();
                            let before_p = doc.phrases.len();
                            doc.words.retain(|w| !wset.contains(w));
                            doc.phrases.retain(|p| !pset.contains(p));
                            let removed_w = before_w - doc.words.len();
                            let removed_p = before_p - doc.phrases.len();
                            let total_w = doc.words.len();
                            let total_p = doc.phrases.len();
                            match serialize_doc(doc.words, doc.phrases) {
                                Err(e) => (500, "Internal Server Error", json_err(&e)),
                                Ok(out) => match atomic_write(&path, &out) {
                                    Err(e) => (500, "Internal Server Error", json_err(&e)),
                                    Ok(()) => {
                                        use tauri::Emitter;
                                        if let Some(main) = app.get_webview_window("main") {
                                            let _ =
                                                main.emit("vocab-changed", serde_json::json!({"from": "cli"}));
                                                if let Ok(mut q) = app.state::<AppEvents>().0.lock() {
                                                    q.push_back(serde_json::json!({"type": "vocab-changed"}));
                                                }
                                        }
                                        (
                                            200,
                                            "OK",
                                            serde_json::json!({
                                                "ok": true,
                                                "action": "removed",
                                                "removed": {"words": removed_w, "phrases": removed_p},
                                                "total": {"words": total_w, "phrases": total_p}
                                            })
                                            .to_string(),
                                        )
                                    }
                                },
                            }
                        }
                    },
                }
            }
        }
        _ => (
            404,
            "Not Found",
            "{\"ok\":false,\"error\":\"use GET /ping, GET /vocab, POST /push, POST /words or POST /notify\"}".to_string(),
        ),
    };
    let resp = format!(
        "HTTP/1.1 {code} {reason}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body_json}",
        body_json.len()
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.flush();
}

fn start_cli_server(app: tauri::AppHandle) {
    std::thread::spawn(move || match std::net::TcpListener::bind("127.0.0.1:8735") {
        Ok(listener) => {
            for stream in listener.incoming() {
                match stream {
                    Ok(s) => {
                        let app = app.clone();
                        std::thread::spawn(move || handle_cli_client(&app, s));
                    }
                    Err(_) => continue,
                }
            }
        }
        Err(e) => eprintln!("CLI 接口端口 8735 绑定失败（可能被其他程序占用）: {e}"),
    });
}

// ---------- 桌面 toast 小窗（Windows 右下角，独立于主窗口） ----------
// 注意：Windows 下 Tauri 窗口必须在主线程创建（setup 里预建隐藏），
// 从 HTTP 服务线程惰性创建会得到一个页面永远加载不出来的白板窗口。

fn ensure_toast_window(app: &tauri::AppHandle) -> Option<tauri::WebviewWindow> {
    app.get_webview_window("toast")
}

fn position_toast(app: &tauri::AppHandle) {
    if let Ok(Some(monitor)) = app.primary_monitor() {
        if let Some(win) = app.get_webview_window("toast") {
            let m = monitor.size();
            let mp = monitor.position();
            let s = win.outer_size().unwrap_or_default();
            // 右下角；纵向多留 64px 避开任务栏
            let x = mp.x + m.width as i32 - s.width as i32 - 16;
            let y = mp.y + m.height as i32 - s.height as i32 - 64;
            let _ = win.set_position(tauri::PhysicalPosition::new(x, y));
        }
    }
}

#[tauri::command]
fn resize_toast_window(app: tauri::AppHandle, width: f64, height: f64) {
    if let Some(w) = app.get_webview_window("toast") {
        use tauri::LogicalSize;
        let _ = w.set_size(LogicalSize::new(width, height));
        position_toast(&app);
    }
}

#[tauri::command]
fn set_toast_click_through(app: tauri::AppHandle, ignore: bool) {
    if let Some(w) = app.get_webview_window("toast") {
        let _ = w.set_ignore_cursor_events(ignore);
    }
}

// toast 页面轮询拉取待展示的提醒（事件系统对第二 webview 不可靠，改用拉取模型）
#[tauri::command]
fn drain_toasts(state: tauri::State<ToastQueue>) -> Result<Vec<serde_json::Value>, String> {
    let mut q = state.0.lock().map_err(|e| e.to_string())?;
    Ok(q.drain(..).collect())
}

// 主窗口轮询拉取应用事件（push 文本 / 词库重载）
#[tauri::command]
fn drain_app_events(state: tauri::State<AppEvents>) -> Result<Vec<serde_json::Value>, String> {
    let mut q = state.0.lock().map_err(|e| e.to_string())?;
    Ok(q.drain(..).collect())
}

// 词语查询：离线 ECDICT（中英双语）优先，未命中/未加载时返回 not-found（前端走在线回退）
#[tauri::command]
fn lookup_word(word: String) -> Result<serde_json::Value, String> {
    let key = word.trim().to_lowercase();
    if key.is_empty() {
        return Ok(serde_json::json!({"found": false}));
    }
    if dict::is_loading() {
        // 词典仍在后台加载（首次启动 ~2 秒），前端会自动重试
        return Ok(serde_json::json!({"found": false, "loading": true}));
    }
    match dict::get(&key) {
        Some(e) => Ok(serde_json::json!({
            "found": true,
            "phonetic": e.phonetic,
            "translation": e.translation,
            "definition": e.definition,
            "exchange": e.exchange,
        })),
        None => Ok(serde_json::json!({"found": false})),
    }
}

// 前端推送落地后拉取当前批次的词语语境释义（悬停浮窗数据源）
#[tauri::command]
fn get_glosses(state: tauri::State<Glosses>) -> Result<serde_json::Value, String> {
    let map = state.0.lock().map_err(|e| e.to_string())?;
    serde_json::to_value(&*map).map_err(|e| e.to_string())
}

#[tauri::command]
fn load_vocab(state: tauri::State<AppState>) -> Result<VocabResponse, String> {
    let path = vocab_file_path(&state)?;
    let text = fs::read_to_string(&path).map_err(|e| format!("读取 {path} 失败: {e}"))?;
    let doc = parse_doc(&text)?;
    Ok(VocabResponse {
        path,
        version: doc.version,
        words: doc.words,
        phrases: doc.phrases,
    })
}

#[tauri::command]
fn save_vocab(
    app: tauri::AppHandle,
    state: tauri::State<AppState>,
    doc: VocabDoc,
) -> Result<SaveInfo, String> {
    let path = vocab_file_path(&state)?;
    let words = normalize_words(doc.words);
    let phrases = normalize_phrases(doc.phrases);
    let count = words.len();
    let out = serde_json::to_string_pretty(&VocabDoc { version: 1, words, phrases })
        .map_err(|e| e.to_string())?;
    atomic_write(&path, &(out + "\n"))?;
    let _ = save_config(&app, &Config { vocab_path: path.clone() });
    Ok(SaveInfo { path, count })
}

#[tauri::command]
fn choose_vocab_path(
    app: tauri::AppHandle,
    state: tauri::State<AppState>,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let picked = app
        .dialog()
        .file()
        .add_filter("Langlish 词库 (JSON)", &["json"])
        .blocking_pick_file();
    let Some(p) = picked else {
        return Ok(None);
    };
    let pb = p.into_path().map_err(|e| e.to_string())?;
    let path = pb.to_string_lossy().to_string();
    *state.vocab_path.lock().unwrap() = path.clone();
    save_config(&app, &Config { vocab_path: path.clone() })?;
    Ok(Some(path))
}

#[tauri::command]
fn import_words_file(app: tauri::AppHandle) -> Result<Option<ImportedFile>, String> {
    use tauri_plugin_dialog::DialogExt;
    let picked = app
        .dialog()
        .file()
        .add_filter("词表 (txt/json/csv)", &["txt", "json", "csv"])
        .blocking_pick_file();
    let Some(p) = picked else {
        return Ok(None);
    };
    let pb = p.into_path().map_err(|e| e.to_string())?;
    let content = fs::read_to_string(&pb).map_err(|e| format!("读取失败: {e}"))?;
    let name = pb
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    Ok(Some(ImportedFile { name, content }))
}

#[tauri::command]
fn export_vocab_file(app: tauri::AppHandle, doc: VocabDoc) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let picked = app
        .dialog()
        .file()
        .add_filter("JSON", &["json"])
        .set_file_name("vocabulary-export.json")
        .blocking_save_file();
    let Some(p) = picked else {
        return Ok(None);
    };
    let pb = p.into_path().map_err(|e| e.to_string())?;
    let content = serialize_doc(doc.words, doc.phrases)?;
    fs::write(&pb, content).map_err(|e| format!("写入失败: {e}"))?;
    Ok(Some(pb.to_string_lossy().to_string()))
}

mod dict;

fn main() {
    tauri::Builder::default()
        // 单实例锁：重复双击时唤起已有窗口而不是再开一个（须最先注册）
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    // Alt+W：开关式 —— 非前台时恢复+置前+聚焦；前台时隐藏到后台（任务栏同步消失，Alt+W 唤回）
                    if event.state() == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        if let Some(w) = app.get_webview_window("main") {
                            if is_foreground(&w) {
                                let _ = w.hide();
                            } else {
                                let _ = w.unminimize();
                                let _ = w.show();
                                let _ = w.set_focus();
                            }
                        }
                    }
                })
                .build(),
        )
        .setup(|app| {
            let cfg = load_config(app.handle());
            let vocab_path = match cfg {
                Some(c) if std::path::Path::new(&c.vocab_path).exists() => c.vocab_path,
                _ => {
                    if std::path::Path::new(DEFAULT_VOCAB).exists() {
                        save_config(
                            app.handle(),
                            &Config {
                                vocab_path: DEFAULT_VOCAB.to_string(),
                            },
                        )
                        .ok();
                        DEFAULT_VOCAB.to_string()
                    } else {
                        String::new()
                    }
                }
            };
            app.manage(AppState {
                vocab_path: Mutex::new(vocab_path),
            });
            app.manage(PendingToasts {
                count: Mutex::new(0),
                last_text: Mutex::new(String::new()),
            });
            app.manage(ToastQueue(Mutex::new(std::collections::VecDeque::new())));
            app.manage(AppEvents(Mutex::new(std::collections::VecDeque::new())));
            app.manage(Glosses(Mutex::new(std::collections::HashMap::new())));
            // 恢复上一次推送内容（标注区是会话态；重启后由 CLI 持久化文件自动还原）
            let lp = last_push_path(app.handle());
            if let Ok(s) = fs::read_to_string(&lp) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&s) {
                    let text = v.get("text").and_then(|t| t.as_str()).unwrap_or("").to_string();
                    if !text.is_empty() {
                        if let Ok(mut map) = app.state::<Glosses>().0.lock() {
                            map.clear();
                            if let Some(g) = v.get("glosses").and_then(|g| g.as_object()) {
                                for (k, val) in g {
                                    if let Some(sv) = val.as_str() {
                                        map.insert(k.trim().to_lowercase(), sv.trim().to_string());
                                    }
                                }
                            }
                        }
                        if let Ok(mut q) = app.state::<AppEvents>().0.lock() {
                            q.push_back(serde_json::json!({"type": "push-text", "text": text}));
                        }
                    }
                }
            }
            // 主线程预建隐藏的桌面 toast 小窗（右下角提醒用），随应用常驻
            let _ = tauri::WebviewWindowBuilder::new(
                app,
                "toast",
                tauri::WebviewUrl::App("toast.html".into()),
            )
            .title("")
            .decorations(false)
            .transparent(true)
            .always_on_top(true)
            .skip_taskbar(true)
            .resizable(false)
            .focused(false)
            .visible(false)
            .inner_size(360.0, 60.0)
            .build();
            if let Some(w) = app.get_webview_window("toast") {
                let _ = w.set_ignore_cursor_events(true); // 空透明区不挡桌面点击
            }
            start_cli_server(app.handle().clone());
            // 后台加载离线词典（ECDICT 精简版，首次查询前就绪即可）
            dict::start_loading();
            // 全局热键：注册失败（如被占用）不阻断启动，仅在终端提示
            {
                use tauri_plugin_global_shortcut::GlobalShortcutExt;
                if let Err(e) = app.global_shortcut().register("alt+w") {
                    eprintln!("Alt+W 全局热键注册失败（可能被其他应用占用）: {e}");
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // 点右上角 × → 交给前端风格化弹窗决定 隐藏/退出
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                use tauri::Emitter;
                let _ = window.emit("close-requested", ());
            }
        })
        .invoke_handler(tauri::generate_handler![
            load_vocab,
            save_vocab,
            choose_vocab_path,
            import_words_file,
            export_vocab_file,
            hide_window,
            exit_app,
            show_window,
            hide_toast_window,
            resize_toast_window,
            set_toast_click_through,
            drain_toasts,
            drain_app_events,
            toast_card_clicked,
            get_glosses,
            lookup_word,
            translate_text
        ])
        .run(tauri::generate_context!())
        .expect("error while running langlish annotator");
}
