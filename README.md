# Langlish — 个人词库 × AI 混合语言阅读

在与 AI agent 对话中渐进学英语：AI 的回复基于英文底稿生成，**你认识的词保留英文、生词译成中文、每轮随机保留 1~3 个生词（加粗）**。读完把内容粘贴到标注程序，点击认识的单词入词库，下一轮它们就变成"认识词"保留英文 —— 词库逐日增长，文本逐日偏英文，最终过渡到纯英文阅读。

```
vocabulary.json ◄──── 点击标注 ──── annotator.html（你）
      │
      ▼ 读取
langlish skill（AI 回复时转换）
      │
      ▼ 混合文本
你阅读 → 学会的词点击入库 → 闭环增长
```

## 文件清单

| 文件 | 作用 |
|---|---|
| `LanglishAnnotator.exe` | 标注程序（Rust + Tauri 2 桌面版），双击即用，点击自动写盘 |
| `vocabulary.json` | 你的词库（唯一数据源，skill 与标注程序共用） |
| `desktop/` | 标注程序源码：`ui/index.html`（前端）+ `src-tauri/`（Rust IO 层） |
| `wordlists/` | 种子词表原始数据（Dolch / Fry，下载来源，勿改） |
| `tools/build_vocab.py` | 由种子词表重建 vocabulary.json（**会覆盖现有词库**） |
| `tools/test_core.mjs` | 标注程序核心逻辑测试 |
| `~/.agents/skills/langlish/SKILL.md` | 翻译 skill（用户级，所有项目可用） |

## 标注程序怎么用

双击 `LanglishAnnotator.exe`：

- 原生桌面应用（Tauri 2 + WebView2），首次启动自动连接 `vocabulary.json`（路径记忆在 `%APPDATA%/langlish-annotator/config.json`）。
- 点击标注 → 800ms 防抖后自动原子写回词库文件，无任何授权弹窗。
- 「选择词库文件」弹原生对话框，选一次永久记住；支持导入词表 / 导出备份 / 搜索 / 手动增删 / Ctrl+Z 撤销。

界面交互：粘贴 AI 回复 → 英文词可点击 → **绿色 = 认识；点一下生词即标注** → 下一轮 AI 回复该词保留英文。**右键单词 = 复制该单词**（方便查词典等）；框选文本后 Ctrl+C 复制整段照常可用。**悬停词库面板里的词（或标注区的绿色词）→ 英文词典释义**（音标 + 词性 + 释义 + 例句，数据源 dictionaryapi.dev 免费接口，本地缓存 400 条离线可用；AI 随推送传入的语境中文释义优先显示）。

**全局热键**：应用运行期间，任意界面按 `Alt + W` 开关标注窗口 —— 不在前台时恢复/置前/聚焦（即使最小化或被遮挡），已在前台时隐藏到后台（**任务栏图标同步消失**）。若热键被其他应用占用，启动时终端会提示注册失败（应用本身照常运行）。

**关闭行为**：点右上角 × 会弹出应用内风格化的确认框 —— 「隐藏到后台」（窗口隐藏、进程保留，Alt+W 唤回）或「直接退出」；点遮罩或按 Esc 取消。

## CLI 接口（供 agent / 脚本调用）

应用运行时在 `127.0.0.1:8735` 开一个**仅本机可访问**的 HTTP 接口：

```bash
# 探测应用是否在运行
curl http://127.0.0.1:8735/ping

# 把文本送入标注区（等效于复制到标注程序里粘贴；窗口隐藏时静默送达）
curl -X POST http://127.0.0.1:8735/push --data-binary "要标注的文本"

# 右下角弹出 Windows 桌面级提醒卡片（独立小窗，主窗口隐藏/最小化都不影响；
# 相同内容未点击前不会重复弹，点击卡片后才会再次提醒）
curl -X POST http://127.0.0.1:8735/notify --data-binary "提醒内容"
```

- 文本 UTF-8 发送最稳；GBK 编码（中文控制台）服务端也能自动识别
- **推送闸门**：有未点击的提醒卡片时，`/push` 会被拒绝（HTTP 409）—— 用户点击卡片处理后恢复。这是刻意设计：agent 不能在用户没消化上一条内容时堆新推送
- 接口仅监听 127.0.0.1，局域网内其他机器无法访问
- 端口被占用时应用照常运行，只是 CLI 接口不可用

**短语支持**：词库分 `words` + `phrases` 双数组。输入含空格的条目（如 `look forward to`）自动按短语入库；文本中命中短语时整段高亮（点线蓝色下划线），点击短语中任意词 = 标注/取消整个短语。短语匹配要求相邻词间为单个空格、精确形式（屈折变体由 skill 端 AI 语义判断兜底：gave up→give up）。

演示模式（不碰磁盘与存储）：`annotator.html?demo=1`。

> 需要自动化测试降级路径时可用 `annotator.html?nofsa=1`（强制浏览器存储模式）。

## langlish skill 怎么用

在任何 ZCode 会话中：

- 显式调用：`/skill langlish <你的问题>`
- 自然语言也会触发：说"用 langlish 回复我"、"中英混合"等，skill 会按描述自动生效。

skill 每次回复前读取 `vocabulary.json`，按规则转换英文底稿后输出混合文本。标注完新词后说一句"我更新了词库"，让 AI 重读文件。

## 种子词表（美国小学分级标准）

初始词库 **1044 词**，来源为美国小学阅读教学的标准词表：

- **Dolch Sight Words**（220 词）：幼儿园 ~ 小学三年级识字标准
- **Dolch Nouns**（95 词条）：配套名词表
- **Fry First 1000 Instant Words**：K~5 年级高频词，覆盖小学阅读材料约 90% 用词

两个独立的 Fry 词表复现（[mysticcoders/words-with-toddlers](https://github.com/mysticcoders/words-with-toddlers) 与 [scholarly/words](https://github.com/scholarly/words)）互相验证：各 1000 词，真实分歧仅 2 个词（bread/its vs oil/sit，均属不同版次的合法词条），已全取并集。

想换起点：标注程序里「清空词库」后「导入」你自己的词表；想恢复种子词表：重跑 `python3 -I tools/build_vocab.py`（**会覆盖当前词库，先导出备份**）。想升级到初中水平，可再导入 Fry 第二级 1000 词。

## 开发与测试

```bash
node tools/test_core.mjs              # 核心逻辑断言（分词/屈折匹配/序列化/导入解析 + 网页/桌面 CORE 一致性）
python3 -I tools/build_vocab.py       # 重建 vocabulary.json（覆盖！）
cd desktop && npx tauri build         # 构建桌面版（首次约 5~15 分钟，产物 src-tauri/target/release/）
```

桌面版改前端后重跑 `npx tauri build` 即可；改 Rust 命令后同理。核心函数区在两个前端文件中必须逐字一致，test_core.mjs 会强制校验。

## 已知边界

- **词库路径**：默认 `C:\home\code\langlish\vocabulary.json`，移动项目后在应用内「选择词库文件」重新指一次即可（自动记住）。
- **屈折匹配是启发式**：标注程序做常见的复数/时态/ing/所有格候选匹配（databases→database、running→run），不规则变化（went→go）由 skill 端的 LLM 语义判断兜底。短语匹配为精确形式（含空格、无标点），短语屈折变体同样由 skill 端兜底；最长支持 6 词短语。
- 点击的是屈折形式时，入库的是点击原形（小写），skill 端能正确理解。
- skill 依赖绝对路径 `C:/home/code/langlish/vocabulary.json`，移动项目需同步改 SKILL.md 里的路径。
- 新建/修改 skill 后，可能需新开会话才会被发现。
