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

fn config_path(app: &tauri::AppHandle) -> PathBuf {
    let dir = app.path().app_data_dir().expect("app data dir unavailable");
    let _ = fs::create_dir_all(&dir);
    dir.join("config.json")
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

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    // Alt+W：开关式唤起 —— 无焦点时恢复+置前+聚焦；已聚焦时最小化收到后台
                    if event.state() == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        if let Some(w) = app.get_webview_window("main") {
                            if w.is_focused().unwrap_or(false) {
                                let _ = w.minimize();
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
            // 点右上角 × 时询问：隐藏到后台（Alt+W 可唤回）还是直接退出
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let window = window.clone();
                std::thread::spawn(move || {
                    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
                    let hide = window
                        .dialog()
                        .message("隐藏到后台（Alt+W 随时唤回），还是直接退出应用？")
                        .title("Langlish 词库标注")
                        .buttons(MessageDialogButtons::OkCancelCustom(
                            "隐藏到后台".into(),
                            "直接退出".into(),
                        ))
                        .blocking_show();
                    if hide {
                        let _ = window.hide();
                    } else {
                        window.app_handle().exit(0);
                    }
                });
            }
        })
        .invoke_handler(tauri::generate_handler![
            load_vocab,
            save_vocab,
            choose_vocab_path,
            import_words_file,
            export_vocab_file
        ])
        .run(tauri::generate_context!())
        .expect("error while running langlish annotator");
}
