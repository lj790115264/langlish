// Langlish annotator 核心逻辑冒烟测试。
// 从 desktop/ui/index.html 的 /*__CORE_START__*/ … /*__CORE_END__*/ 提取纯函数区，
// 在 Node 中求值跑断言（不涉及 DOM / Tauri invoke）。
import { readFileSync } from "node:fs";
import assert from "node:assert/strict";

const desktopHtml = readFileSync(new URL("../desktop/ui/index.html", import.meta.url), "utf8");
const m = desktopHtml.match(/\/\*__CORE_START__[\s\S]*?\*\/([\s\S]*?)\/\*__CORE_END__\*\//);
if (!m) throw new Error("desktop/ui/index.html: 找不到 CORE 函数区");
const core = m[1];
const api = new Function(core + `
  return { normalizeWord, normalizePhrase, isValidPhrase, displayCandidates, isKnownWord,
           tokenizeText, matchPhrases, mergeWordList, mergePhraseList,
           serializeVocab, parseImportedVocab };`)();
const { normalizeWord, normalizePhrase, isValidPhrase, isKnownWord, tokenizeText,
        matchPhrases, mergeWordList, mergePhraseList, serializeVocab, parseImportedVocab } = api;

// --- normalizeWord ---
assert.equal(normalizeWord("  Hello! "), "hello");
assert.equal(normalizeWord("don\u2019t"), "don't");
assert.equal(normalizeWord("Database,"), "database");
assert.equal(normalizeWord("WELL-KNOWN"), "well-known");
assert.equal(normalizeWord("123"), "");

// --- normalizePhrase / isValidPhrase ---
assert.equal(normalizePhrase("  Give   UP! "), "give up");
assert.equal(normalizePhrase("Look\u2019s forward"), "look's forward");
assert.equal(isValidPhrase("give up"), true);
assert.equal(isValidPhrase("look forward to"), true);
assert.equal(isValidPhrase("database"), false, "单词不是短语");
assert.equal(isValidPhrase("数据库 schema"), false, "非英文字元非法");

// --- tokenizeText ---
const toks = tokenizeText("Hello, world! don\u2019t stop_well-known.");
assert.deepEqual(toks.filter(t => t.type === "word").map(t => t.text),
                 ["Hello", "world", "don't", "stop", "well-known"]);
const cn = tokenizeText("先对 数据库 schema 做一次 refactor");
assert.deepEqual(cn.filter(t => t.type === "word").map(t => t.text), ["schema", "refactor"]);

// --- matchPhrases ---
const PH = new Set(["look forward to", "database schema"]);
const t1 = tokenizeText("I look forward to the database schema!");
const r1 = matchPhrases(t1, PH);
assert.deepEqual([...r1.hit].sort(), ["database schema", "look forward to"], "双短语命中");
const coveredWords = [...r1.covered.keys()].filter(k => t1[k].type === "word");
assert.equal(coveredWords.length, 5, "5 个词元被短语覆盖（look/forward/to/database/schema）");
const t2 = tokenizeText("look, forward to");   // 逗号断开 → 不命中
assert.equal(matchPhrases(t2, PH).hit.size, 0);
const t3 = tokenizeText("looks forward to");   // 词形变化 → 精确匹配不命中（skill 端语义兜底）
assert.equal(matchPhrases(t3, PH).hit.size, 0);
const t4 = tokenizeText("double  space");      // 连续空格 → 不命中
assert.equal(matchPhrases(t4, new Set(["double space"])).hit.size, 0);
assert.equal(matchPhrases(t1, new Set()).hit.size, 0, "空短语集");

// --- isKnownWord：屈折 / 所有格 / 缩写 / 连字符 候选匹配 ---
const V = new Set(["database", "run", "box", "movie", "dog", "don", "well", "design"]);
assert.equal(isKnownWord("Databases", V), true,  "复数 s");
assert.equal(isKnownWord("running", V),   true,  "ing 去重 run");
assert.equal(isKnownWord("boxes", V),     true,  "es 结尾");
assert.equal(isKnownWord("movies", V),    true,  "ies 结尾");
assert.equal(isKnownWord("dog's", V),     true,  "所有格");
assert.equal(isKnownWord("don't", V),     true,  "缩写");
assert.equal(isKnownWord("well-known", V), true, "连字符");
assert.equal(isKnownWord("designed", V),  true,  "ed 结尾");
assert.equal(isKnownWord("went", V),      false, "不规则动词不做映射（由 skill 端处理）");
assert.equal(isKnownWord("banana", V),    false, "词库外");
assert.equal(isKnownWord("Was", V),       false, "短词不做 s 剥离（was≠wa）");

// --- mergeWordList / mergePhraseList ---
const S = new Set(["a"]);
assert.equal(mergeWordList(S, ["B", "b", " c ", "d!", "", "e f"]), 3); // b c d（"e f" 归短语，跳过）
assert.deepEqual([...S].sort(), ["a", "b", "c", "d"]);
assert.equal(mergeWordList(S, ["a", "b"]), 0, "全部重复");
const P = new Set();
assert.equal(mergePhraseList(P, ["Give  UP", "give up", "x", "run!", "look forward to"]), 2);
// "Give UP"/"give up" 归一化重复只算一次；"x"/"run!" 单词非法
assert.deepEqual([...P].sort(), ["give up", "look forward to"]);
assert.equal(mergePhraseList(P, ["give up"]), 0, "短语全部重复");

// --- serializeVocab / parseImportedVocab 往返 ---
const doc = JSON.parse(serializeVocab(new Set(["zebra", "apple", "Apple"]), new Set(["Give  Up", "give up", "x"])));
assert.equal(doc.version, 1);
assert.deepEqual(doc.words, ["apple", "zebra"]);
assert.deepEqual(doc.phrases, ["give up"], "非法单词短语被剔除");

assert.deepEqual(parseImportedVocab('["dog","cat"]', "x.json"), {words: ["dog", "cat"], phrases: []});
assert.deepEqual(parseImportedVocab('{"version":1,"words":["dog"]}', "vocabulary.json"),
                 {words: ["dog"], phrases: []});
assert.deepEqual(parseImportedVocab('{"words":["dog"],"phrases":["give up","bad, phrase"]}', "vocabulary.json"),
                 {words: ["dog"], phrases: ["give up", "bad, phrase"]});
assert.deepEqual(parseImportedVocab("alpha\nbeta, gamma; delta", "words.txt"),
                 {words: ["alpha", "beta", "gamma", "delta"], phrases: []});
assert.deepEqual(parseImportedVocab("give up\nlook forward to\nsingle", "words.txt"),
                 {words: ["single"], phrases: ["give up", "look forward to"]}, "含空格的行归短语");

// --- 与真实种子词库的集成检查 ---
const vocab = JSON.parse(readFileSync(new URL("../vocabulary.json", import.meta.url), "utf8"));
const set = new Set(vocab.words);
assert.ok(vocab.words.length > 1000, `种子词库应有 1000+ 词，实际 ${vocab.words.length}`);
for (const w of ["the", "oil", "sit", "its", "bread", "apple", "santa", "america", "going"])
  assert.ok(set.has(w), `词库应含 "${w}"`);
assert.ok(!set.has("database"), "database 不在小学词表内，应作为生词由用户标注");
assert.ok(!set.has("goingw"), "Dolch 源文件的 goingw 拼写错误已修复");
assert.ok(Array.isArray(vocab.phrases), "vocabulary.json 应含 phrases 数组");
assert.equal(new Set(vocab.words).size, vocab.words.length, "词库无重复");
assert.deepEqual([...vocab.words], [...vocab.words].sort(), "词库已排序");

console.log(`PASS: annotator 核心逻辑全部断言通过（词库 ${vocab.words.length} 词 + ${(vocab.phrases || []).length} 短语）`);
