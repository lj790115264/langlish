# -*- coding: utf-8 -*-
"""Push next Alice Ch1 segment as langlish mix + glosses for every remaining EN unknown."""
import json
import random
import re
import sys
import urllib.request
from pathlib import Path

ROOT = Path(r"C:\home\code\langlish")
QUEUE = ROOT / "story_queue" / "alice_ch1_segments.json"
VOCAB_PATH = ROOT / "vocab_tmp.json"
PUSH_JSON = ROOT / "push.json"
USED_BOLDS = ROOT / "story_queue" / "used_bolds.json"

# Chinese for unknowns (context sense for Alice Ch1). Key = lowercase lemma/form as in text.
ZH = {
    "tired": "疲倦",
    "sitting": "坐着",
    "sister": "姐姐",
    "bank": "河岸",
    "nothing": "没事",
    "twice": "两次",
    "peeped": "偷看",
    "pictures": "图画",
    "conversations": "对话",
    "without": "没有",
    "considering": "考虑着",
    "mind": "脑子里",
    "sleepy": "困",
    "stupid": "昏沉",
    "whether": "是否",
    "pleasure": "乐趣",
    "daisy-chain": "雏菊花环",
    "worth": "值得",
    "trouble": "麻烦",
    "picking": "采",
    "daisies": "雏菊",
    "suddenly": "突然",
    "rabbit": "兔子",
    "pink": "粉红",
    "eyes": "眼睛",
    "ran": "跑过",
    "close": "近旁",
    "remarkable": "特别",
    "nor": "也不",
    "hear": "听见",
    "itself": "自言自语",
    "dear": "天哪",
    "shall": "就要",
    "late": "迟到",
    "actually": "竟然",
    "took": "掏出",
    "watch": "怀表",
    "waistcoat-pocket": "马甲口袋",
    "waistcoat": "马甲",
    "pocket": "口袋",
    "looked": "看了看",
    "hurried": "匆匆走了",
    "started": "猛地站起",
    "feet": "脚",
    "flashed": "闪过",
    "never": "从未",
    "before": "以前",
    "seen": "见过",
    "either": "要么",
    "burning": "强烈的",
    "curiosity": "好奇心",
    "field": "田野",
    "fortunately": "幸好",
    "pop": "钻进",
    "rabbit-hole": "兔子洞",
    "hedge": "树篱",
    "moment": "片刻",
    "considering": "考虑",
    "world": "究竟",
    "again": "再",
    "straight": "径直",
    "tunnel": "隧道",
    "dipped": "陡然下沉",
    "stopping": "停下",
    "herself": "她自己",
    "falling": "坠落",
    "deep": "深",
    "well": "井",
    "fell": "落下",
    "slowly": "慢慢地",
    "plenty": "充足的",
    "wonder": "想知道",
    "happen": "发生",
    "next": "接下来",
    "tried": "试着",
    "make": "弄清",
    "coming": "会落到什么地方",
    "dark": "太暗",
    "anything": "任何东西",
    "sides": "井壁",
    "noticed": "注意到",
    "filled": "布满",
    "cupboards": "小柜",
    "book-shelves": "书架",
    "shelves": "架子",
    "maps": "地图",
    "hung": "挂着",
    "upon": "在…上",
    "pegs": "挂钉",
    "jar": "罐子",
    "labelled": "贴着标签",
    "orange": "橙子",
    "marmalade": "橘子酱",
    "disappointment": "失望",
    "empty": "空的",
    "drop": "扔下",
    "fear": "唯恐",
    "killing": "砸到",
    "somebody": "下面的人",
    "underneath": "下方",
    "managed": "设法",
    "put": "放进",
    "past": "经过时",
    "tumbling": "滚落",
    "stairs": "楼梯",
    "brave": "勇敢",
    "home": "家里",
    "wouldn't": "不会",
    "top": "顶上",
    "house": "房子",
    "likely": "很可能",
    "true": "真的",
    "fall": "坠落",
    "end": "尽头",
    "miles": "英里",
    "fallen": "已经落下",
    "aloud": "出声地",
    "somewhere": "某个地方",
    "near": "接近",
    "centre": "中心",
    "earth": "地球",
    "presently": "接着",
    "began": "又开始",
    "right": "径直",
    "through": "穿过",
    "funny": "滑稽",
    "seem": "似乎",
    "among": "在…中间",
    "people": "人们",
    "walk": "走路",
    "heads": "头",
    "downward": "朝下",
    "antipathies": "对跖地（口误词）",
    "rather": "相当",
    "glad": "庆幸",
    "listening": "在听",
    "sound": "听起来",
    "word": "词",
    "ask": "问",
    "name": "名字",
    "country": "国家",
    "ma'am": "夫人",
    "else": "别的事",
    "soon": "很快",
    "talking": "说话",
    "miss": "想念",
    "to-night": "今晚",
    "tonight": "今晚",
    "cat": "猫",
    "hope": "希望",
    "remember": "记得",
    "saucer": "浅碟",
    "milk": "牛奶",
    "tea-time": "下午茶时",
    "wish": "但愿",
    "mice": "老鼠",
    "air": "空中",
    "afraid": "恐怕",
    "might": "也许能",
    "catch": "抓住",
    "bat": "蝙蝠",
    "bats": "蝙蝠",
    "mouse": "老鼠",
    "cats": "猫",
    "eat": "吃",
    "dreamy": "恍惚的",
    "sort": "一种",
    "sometimes": "有时",
    "felt": "觉得",
    "dozing": "打瞌睡",
    "dream": "做梦",
    "walking": "走着",
    "hand": "手",
    "thump": "砰",
    "heap": "一堆",
    "sticks": "枯枝",
    "dry": "干的",
    "leaves": "树叶",
    "over": "结束了",
    "bit": "一点儿",
    "hurt": "受伤",
    "jumped": "跳起",
    "overhead": "头顶",
    "passage": "通道",
    "sight": "视线里",
    "hurrying": "匆忙赶路",
    "lost": "耽误",
    "wind": "风",
    "turned": "拐过",
    "corner": "拐角",
    "ears": "耳朵",
    "whiskers": "胡须",
    "getting": "变得；起身（依语境）",
    "behind": "紧跟着",
    "longer": "再",
    "found": "发现自己到了",
    "low": "低矮的",
    "hall": "大厅",
    "lit": "照亮",
    "row": "一排",
    "lamps": "灯",
    "hanging": "悬挂着",
    "roof": "屋顶",
    "doors": "门",
    "round": "四周",
    "locked": "锁着",
    "side": "一侧",
    "sadly": "伤心地",
    "middle": "中间",
    "wondering": "纳闷",
    "ever": "究竟",
    "came": "碰到",
    "three-legged": "三条腿的",
    "table": "桌子",
    "solid": "结实的",
    "glass": "玻璃",
    "except": "除了",
    "tiny": "小小的",
    "golden": "金色的",
    "key": "钥匙",
    "thought": "念头",
    "belong": "属于",
    "alas": "可惜",
    "locks": "锁孔",
    "large": "太大",
    "small": "太小",
    "rate": "不管怎样",
    "open": "打开",
    "however": "然而",
    "second": "第二",
    "curtain": "帘子",
    "inches": "英寸",
    "high": "高",
    "lock": "锁",
    "delight": "欣喜",
    "fitted": "正好合适",
    "opened": "打开了",
    "led": "通向",
    "rat-hole": "老鼠洞",
    "knelt": "跪下",
    "along": "沿着",
    "loveliest": "最可爱的",
    "garden": "花园",
    "longed": "渴望",
    "wander": "漫步",
    "beds": "花坛",
    "bright": "鲜艳的",
    "flowers": "花",
    "cool": "清凉的",
    "fountains": "喷泉",
    "head": "头",
    "doorway": "门口",
    "waiting": "等待",
    "hoping": "希望着",
    "rules": "规则",
    "shutting": "收拢缩小",
    "telescopes": "望远镜",
    "telescope": "望远镜",
    "bottle": "瓶子",
    "neck": "瓶颈",
    "paper": "纸",
    "label": "标签",
    "beautifully": "漂亮地",
    "printed": "印着",
    "letters": "字母",
    "drink": "喝",
    "wise": "谨慎的",
    "hurry": "匆忙",
    "marked": "标着",
    "poison": "毒药",
    "histories": "故事",
    "children": "孩子们",
    "burnt": "烫伤",
    "eaten": "吃掉",
    "wild": "野生的",
    "beasts": "野兽",
    "unpleasant": "可怕的",
    "things": "事情",
    "because": "因为",
    "simple": "简单的",
    "friends": "朋友们",
    "taught": "教过",
    "ventured": "大胆尝了尝",
    "taste": "尝",
    "nice": "好喝",
    "fact": "事实上",
    "mixed": "混合的",
    "flavour": "味道",
    "cherry-tart": "樱桃馅饼",
    "custard": "蛋奶冻",
    "pine-apple": "菠萝",
    "roast": "烤的",
    "turkey": "火鸡",
    "toffee": "太妃糖",
    "buttered": "涂了黄油的",
    "toast": "吐司",
    "finished": "喝完了",
    "curious": "奇怪的",
    "feeling": "感觉",
    "indeed": "确实",
    "face": "脸",
    "brightened": "露出喜色",
    "size": "尺寸",
    "lovely": "可爱的",
    "while": "一会儿",
    "finding": "发现",
    "happened": "发生",
    "decided": "决定",
    "forgotten": "忘记了",
    "possibly": "怎么也",
    "reach": "够到",
    "plainly": "清楚地",
    "climb": "爬",
    "legs": "桌腿",
    "slippery": "太滑",
    "cried": "哭了起来",
    "crying": "哭",
    "sharply": "严厉地",
    "advise": "劝",
    "leave": "停止",
    "minute": "立刻",
    "generally": "通常",
    "gave": "给",
    "advice": "劝告",
    "seldom": "很少",
    "followed": "听从",
    "scolded": "责骂",
    "severely": "严厉地",
    "bring": "弄出",
    "tears": "眼泪",
    "eye": "目光",
    "box": "盒子",
    "lying": "放着",
    "cake": "蛋糕",
    "currants": "葡萄干",
    "grow": "变",
    "larger": "更大",
    "smaller": "更小",
    "creep": "钻过",
    "set": "开始",
    "work": "动手",
    "beginning": "开始",
    "just": "刚好；只是",
    "afterwards": "事后",
    "occurred": "想到；发生",
    "ought": "应该",
    "wondered": "感到奇怪",
    "natural": "自然的",
    "across": "穿过；掠过",
    "adventures": "奇遇",
    "wonderland": "奇境",
    "domain": "领域",
    "public": "公共",
    "use": "用处",
    "book": "书",
    "reading": "在读",
    "thought": "心想",
    "having": "有着",
    "do": "做",
    "once": "有一两次",
    "into": "往…里",
    "had": "有",
    "or": "或",
    "what": "什么",
    "is": "是",
    "of": "的",
    "a": "一本",
    "and": "并且",
    "out of the way": "不寻常",
    "in vain": "徒劳",
    "at last": "终于",
    "at any rate": "不管怎样",
    "in a hurry": "急匆匆地",
    "leave off": "打住",
    "set to work": "着手干起来",
    "dozing off": "打起瞌睡",
    "in sight": "看得见",
    "like the wind": "飞快地",
    "at once": "立刻",
    "make out": "辨认清楚",
    "tired herself out": "把自己累坏了",
}

# Proper nouns — keep English, no count as 生词 for bold quota
PROPER = {
    "alice", "alice's", "dinah", "dinah's", "dinah'll", "zealand", "australia",
    "lewis", "carroll", "gutenberg", "project", "chapter", "segment", "new",
}


def load_vocab():
    raw = json.loads(VOCAB_PATH.read_text(encoding="utf-8"))
    return set(raw["words"]), set(raw.get("phrases") or [])


def is_known(base: str, vocab: set) -> bool:
    if base.endswith("'s") or base.endswith("'ll"):
        base = re.sub(r"'(s|ll)$", "", base)
    if base in vocab:
        return True
    variants = []
    if base.endswith("ies") and len(base) > 4:
        variants.append(base[:-3] + "y")
    if base.endswith("es") and len(base) > 3:
        variants.append(base[:-2])
    if base.endswith("s") and len(base) > 3:
        variants.append(base[:-1])
    if base.endswith("ing") and not base.endswith("ning"):
        variants.extend([base[:-3], base[:-3] + "e"])
    if base.endswith("ed"):
        variants.extend([base[:-2], base[:-1]])
        if base.endswith("ied"):
            variants.append(base[:-3] + "y")
    if base.endswith("ly") and len(base) > 4:
        variants.append(base[:-2])
    return any(v and v in vocab for v in variants)


def tokenize(text: str):
    """Yield (kind, value) where kind is 'word' or 'other'."""
    parts = re.split(r"([A-Za-z][A-Za-z'-]*)", text)
    for p in parts:
        if not p:
            continue
        if re.fullmatch(r"[A-Za-z][A-Za-z'-]*", p):
            yield "word", p
        else:
            yield "other", p


def mix_langlish(text: str, vocab: set, used_bolds: set):
    """Translate unknowns to ZH; keep 1~3 as **bold** EN. Return mixed, bolds, remaining_en_unks."""
    # First pass: collect unknowns (content words only for bold candidates)
    unks = []
    seen = set()
    for kind, tok in tokenize(text):
        if kind != "word":
            continue
        low = tok.lower()
        if low in seen or low in PROPER:
            continue
        seen.add(low)
        if not is_known(low, vocab):
            unks.append(low)

    # Pick 1~3 bolds: prefer longer, not recently used
    candidates = [u for u in unks if u not in used_bolds and u in ZH]
    if not candidates:
        candidates = [u for u in unks if u in ZH]
    candidates = sorted(candidates, key=lambda w: (-len(w), w))
    n = min(3, len(candidates))
    if n == 0:
        bolds = []
    elif n == 1:
        bolds = candidates[:1]
    else:
        bolds = candidates[:n]
        # slight shuffle among top few for variety
        top = candidates[: min(6, len(candidates))]
        random.shuffle(top)
        bolds = top[:n]

    bold_set = set(bolds)
    remaining_en = []  # English unknowns left in output (need glosses)
    out = []

    for kind, tok in tokenize(text):
        if kind != "word":
            out.append(tok)
            continue
        low = tok.lower()
        if low in PROPER or is_known(low, vocab):
            out.append(tok)
            continue
        # unknown: bold-keep once, else translate to ZH
        if low in bold_set:
            out.append(f"**{tok}**")
            remaining_en.append(low)
            bold_set.discard(low)
            continue
        zh = ZH.get(low)
        if zh:
            out.append(zh)
        else:
            out.append(tok)
            if low not in remaining_en:
                remaining_en.append(low)

    # remaining_en should also include any bold kept (already added) and any untranslated
    # Deduplicate while preserving order
    seen_r, rem = set(), []
    for u in remaining_en:
        if u not in seen_r:
            seen_r.add(u)
            rem.append(u)

    # Also scan output for any leftover English unknowns (safety)
    plain = re.sub(r"\*+", "", "".join(out))
    for kind, tok in tokenize(plain):
        if kind != "word":
            continue
        low = tok.lower()
        if low in PROPER or is_known(low, vocab):
            continue
        if low not in seen_r:
            seen_r.add(low)
            rem.append(low)

    return "".join(out), bolds, rem


def build_glosses(remaining_en: list, full_text: str) -> dict:
    glosses = {}
    missing = []
    for u in remaining_en:
        if u in ZH:
            glosses[u] = ZH[u]
        else:
            missing.append(u)
    for phrase, g in [
        ("rabbit-hole", "兔子洞"),
        ("daisy-chain", "雏菊花环"),
        ("waistcoat-pocket", "马甲口袋"),
        ("out of the way", "不寻常"),
        ("public domain", "公有领域"),
        ("make out", "辨认清楚"),
        ("at any rate", "不管怎样"),
        ("in a hurry", "匆忙地"),
        ("leave off", "打住"),
        ("set to work", "着手干起来"),
        ("like the wind", "飞快地"),
        ("tea-time", "下午茶时"),
        ("book-shelves", "书架"),
        ("rat-hole", "老鼠洞"),
        ("three-legged", "三条腿的"),
        ("cherry-tart", "樱桃馅饼"),
        ("pine-apple", "菠萝"),
    ]:
        if phrase.replace("-", " ") in full_text.lower().replace("-", " ") or phrase in full_text.lower():
            glosses[phrase] = g
    return glosses, missing


def push_payload(payload: dict) -> dict:
    data = json.dumps(payload, ensure_ascii=False).encode("utf-8")
    req = urllib.request.Request(
        "http://127.0.0.1:8735/push",
        data=data,
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=10) as resp:
        return json.loads(resp.read().decode("utf-8"))


def main():
    if not VOCAB_PATH.exists():
        with urllib.request.urlopen("http://127.0.0.1:8735/vocab", timeout=10) as r:
            VOCAB_PATH.write_bytes(r.read())

    vocab, _phrases = load_vocab()
    queue = json.loads(QUEUE.read_text(encoding="utf-8"))
    idx = queue.get("current", 0)
    segs = queue["segments"]
    if idx >= len(segs):
        print(json.dumps({"ok": False, "error": "all done", "total": len(segs)}))
        return 1

    used = set()
    if USED_BOLDS.exists():
        used = set(json.loads(USED_BOLDS.read_text(encoding="utf-8")))

    raw = segs[idx]
    mixed, bolds, remaining = mix_langlish(raw, vocab, used)

    # Title: translate unknowns to ZH, no extra bolds (bolds only in body)
    title_mix, _, title_rem = mix_langlish(queue["title"], vocab, used | set(bolds) | set(ZH))
    # Force zero bolds in title by re-mixing with all unks marked as "already bolded" so none chosen
    # Simpler: strip markdown bold from title if any slipped in
    title_mix = re.sub(r"\*\*([^*]+)\*\*", r"\1", title_mix)
    # And ensure title unknowns became ZH (re-run translating all unks)
    title_parts = []
    for kind, tok in tokenize(queue["title"]):
        if kind != "word":
            title_parts.append(tok)
            continue
        low = tok.lower()
        if low in PROPER or is_known(low, vocab):
            title_parts.append(tok)
        elif low in ZH:
            title_parts.append(ZH[low])
        else:
            title_parts.append(tok)
            if low not in remaining:
                remaining.append(low)
    title_mix = "".join(title_parts)
    header = f"{title_mix}\n第 {idx + 1}/{len(segs)} 段\n\n"
    footer = f"\n\n— {queue['source']}"
    text = header + mixed + footer

    remaining = list(dict.fromkeys(remaining))
    plain = re.sub(r"\*+", "", text)
    still = []
    for u in remaining:
        if u in PROPER or is_known(u, vocab):
            continue
        if re.search(rf"\b{re.escape(u)}\b", plain, re.I):
            still.append(u)
    for kind, tok in tokenize(plain):
        if kind != "word":
            continue
        low = tok.lower()
        if low in PROPER or is_known(low, vocab):
            continue
        if low not in still:
            still.append(low)

    glosses, missing = build_glosses(still, text)
    if missing:
        print("MISSING_ZH_OR_GLOSS", missing)
        PUSH_JSON.write_text(
            json.dumps({"text": text, "glosses": glosses, "_missing": missing}, ensure_ascii=False, indent=2),
            encoding="utf-8",
        )
        return 2

    payload = {"text": text, "glosses": dict(sorted(glosses.items()))}
    PUSH_JSON.write_text(json.dumps(payload, ensure_ascii=False, indent=2), encoding="utf-8")

    try:
        result = push_payload(payload)
    except Exception as e:
        err = str(e)
        print(json.dumps({"ok": False, "error": err, "preview": mixed[:180], "bolds": bolds}))
        return 3

    if result.get("ok"):
        queue["current"] = idx + 1
        QUEUE.write_text(json.dumps(queue, ensure_ascii=False, indent=2), encoding="utf-8")
        used |= set(bolds)
        USED_BOLDS.write_text(json.dumps(sorted(used), ensure_ascii=False, indent=2), encoding="utf-8")

    print(json.dumps({
        "ok": result.get("ok"),
        "segment": idx + 1,
        "total": len(segs),
        "bolds": bolds,
        "glosses": result.get("glosses", len(glosses)),
        "remaining": max(0, len(segs) - (idx + 1)) if result.get("ok") else len(segs) - idx,
        "preview": mixed[:200],
        "error": result.get("error"),
    }, ensure_ascii=False))
    return 0 if result.get("ok") else 4


if __name__ == "__main__":
    random.seed()  # vary bolds across runs
    sys.exit(main())
