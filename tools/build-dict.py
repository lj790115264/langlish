# 从 ECDICT 原始 CSV 生成精简词典（TSV，供 Rust 桌面端加载）
# 用法：python3 tools/build-dict.py [csv路径]
#   csv 路径默认 desktop/resources-raw/ecdict.csv
#   若不存在会自动从 GitHub 下载（~63MB）
# 输出：dictionary/ecdict-lite.tsv（仅保留有中文翻译的常用词，~400K 条）
import csv
import os
import sys
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RAW = os.path.join(ROOT, "desktop", "resources-raw", "ecdict.csv")
OUT_DIR = os.path.join(ROOT, "dictionary")
OUT = os.path.join(OUT_DIR, "ecdict-lite.tsv")
URL = "https://raw.githubusercontent.com/skywind3000/ECDICT/master/ecdict.csv"

MAX_DEF_SENSES = 3      # 释义保留前 3 条
MAX_DEF_LEN = 220       # 单条释义截断
MAX_TRN_LEN = 160       # 中文翻译截断（\n 换行的多义合并为 "；" 分隔）


def ensure_raw():
    if os.path.exists(RAW) and os.path.getsize(RAW) > 1000:
        return
    os.makedirs(os.path.dirname(RAW), exist_ok=True)
    print("downloading", URL, "->", RAW)
    urllib.request.urlretrieve(URL, RAW)


def clean(s):
    return (s or "").strip()


def main():
    ensure_raw()
    os.makedirs(OUT_DIR, exist_ok=True)
    total = kept = 0
    with open(RAW, encoding="utf-8") as fin, open(OUT, "w", encoding="utf-8", newline="\n") as fout:
        header = fin.readline().rstrip("\n").split(",")
        idx = {name: i for i, name in enumerate(header)}
        for col in ("word", "phonetic", "definition", "translation", "exchange", "collins", "oxford", "frq"):
            if col not in idx:
                sys.exit("CSV 缺少列: " + col)
        gi = idx
        for row in csv.reader(fin):
            total += 1
            if len(row) <= gi["frq"]:
                continue
            word = clean(row[gi["word"]]).lower()
            trn = clean(row[gi["translation"]])
            if not word or not trn:          # 中文翻译是本功能的核心，没有就跳过
                continue
            # 只保留有真实使用频率或 Collins/Oxford 标注的词条（滤掉衍生变形垃圾）
            try:
                frq = int(row[gi["frq"]] or 0)
            except ValueError:
                frq = 0
            collins = int(row[gi["collins"]] or 0) if clean(row[gi["collins"]]) else 0
            oxford = int(row[gi["oxford"]] or 0) if clean(row[gi["oxford"]]) else 0
            if frq == 0 and collins == 0 and oxford == 0:
                continue
            phon = clean(row[gi["phonetic"]])
            definition = clean(row[gi["definition"]])
            exchange = clean(row[gi["exchange"]])
            # 压缩：多行合并、截断
            trn = "；".join(x for x in (x.strip() for x in trn.splitlines()) if x)[:MAX_TRN_LEN]
            def_senses = [x.strip() for x in definition.splitlines() if x.strip()][:MAX_DEF_SENSES]
            definition = " / ".join(def_senses)[:MAX_DEF_LEN]
            if not definition:
                definition = trn[:60]        # 无英英释义时用中文兜底
            fout.write("\t".join([word, phon, trn, definition, exchange]) + "\n")
            kept += 1
            if kept % 100000 == 0:
                print("progress", kept)
    size = os.path.getsize(OUT)
    print(f"total={total} kept={kept} out={OUT} size={size/1024/1024:.1f}MB")


if __name__ == "__main__":
    main()
