# Langlish seed vocabulary builder.
# Sources (downloaded into wordlists/, treated as untrusted data - never executed):
#   - Dolch sight words (220, grades pre-primer..3) + Dolch nouns (95 entries)
#     from mysticcoders/words-with-toddlers/shared/word_lists/
#   - Fry First 1000 Instant Words: primary = 10 x 100 files (same repo);
#     cross-check = scholarly/words "fry's 1000 most frequent words.txt"
#     (two independent reproductions of the same standard list).
# Output: vocabulary.json  {"version":1, "words":[...sorted lowercase...]}
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
WL = ROOT / "wordlists"
WORD_RE = re.compile(r"^[a-z][a-z'-]*$")


def load_file_words(path, expect_lines):
    """One word per line; multi-word entries (e.g. 'Santa Claus') split and all kept."""
    lines = [l.strip() for l in path.read_text(encoding="utf-8-sig").splitlines() if l.strip()]
    if len(lines) != expect_lines:
        raise ValueError(f"{path.name}: {len(lines)} entries, expected {expect_lines}")
    words = []
    for line in lines:
        for tok in re.split(r"\s+", line):
            w = tok.strip().strip(".").replace("\u2019", "'").lower()
            if not WORD_RE.match(w):
                raise ValueError(f"{path.name}: unexpected token {tok!r}")
            words.append(w)
    return words


def load_fry_tsv(path):
    """Parse the scholarly TSV: skip section headers (they contain digits) and the
    tips line; keep every word-like token including capitalized ones ('I', 'America')."""
    words = []
    for line in path.read_text(encoding="utf-8-sig").splitlines():
        if re.search(r"\d", line):
            continue  # "List 1", "Second Hundred (Words 101 - 200)", "(901-1000)"...
        if re.search(r"See this|Teaching Sight", line):
            continue
        for tok in re.split(r"[\t ]+", line):
            w = tok.strip().strip(".,();")
            if not w:
                continue
            w = w.replace("\u2019", "'").lower()
            if re.fullmatch(r"[A-Za-z][A-Za-z']*", w):
                words.append(w)
    return words


def main():
    # --- Dolch (primary source, strict) ---
    dolch_set, seen = set(), set()
    for grade, expect in [
        ("dolch_pre_primer", 40), ("dolch_primer", 52), ("dolch_first", 41),
        ("dolch_second", 46), ("dolch_third", 41),
    ]:
        ws = load_file_words(WL / f"{grade}.txt", expect)
        dup = seen.intersection(ws)
        if dup:
            raise ValueError(f"{grade}: repeats earlier words {sorted(dup)}")
        seen.update(ws)
        dolch_set.update(ws)
    assert len(dolch_set) == 220, f"dolch sight union={len(dolch_set)}"
    nouns = load_file_words(WL / "dolch_nouns.txt", 95)  # 'Santa Claus' -> santa, claus
    assert len(nouns) == 96 and len(set(nouns)) == 96

    # --- Fry primary: by-hundred files (strict) ---
    fry_primary = []
    for i in range(10):
        start = 1 + i * 100
        p = WL / "fry-by-hundred" / f"fry_{start:03d}_{start+99}.txt"
        fry_primary.extend(load_file_words(p, 100))
    assert len(fry_primary) == 1000, f"fry primary={len(fry_primary)}"
    dup = sorted({w for w in fry_primary if fry_primary.count(w) > 1})
    assert not dup, f"fry primary duplicates: {dup}"
    fry_set = set(fry_primary)

    # --- Fry cross-check (scholarly reproduction) ---
    fry_alt = load_fry_tsv(WL / "fry-1000.txt")
    fry_alt_set = set(fry_alt)
    alt_dup = sorted({w for w in fry_alt if fry_alt.count(w) > 1})
    only_primary = fry_set - fry_alt_set
    only_alt = fry_alt_set - fry_set
    print(f"fry cross-check: primary={len(fry_set)} alt_unique={len(fry_alt_set)} "
          f"alt_tokens={len(fry_alt)}")
    print(f"  alt internal dups: {alt_dup}")
    print(f"  only-in-primary : {sorted(only_primary)}")
    print(f"  only-in-alt     : {sorted(only_alt)}")
    # True cross-edition disagreement is expected to be tiny. Words in only-in-alt
    # are Fry words from another edition of the same list; we accept them.
    accepted_alt = only_alt if len(only_alt) <= 10 and all(len(w) >= 2 for w in only_alt) else set()
    if len(only_primary) > 10:
        print("WARNING: primary reproduction deviates from alt by more than 10 words")

    # --- Union -> vocabulary.json ---
    union = dolch_set | set(nouns) | fry_set | accepted_alt
    doc = {"version": 1, "words": sorted(union), "phrases": []}
    out = ROOT / "vocabulary.json"
    out.write_text(json.dumps(doc, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"\nOK: dolch_sight=220 dolch_nouns=96 fry_primary={len(fry_set)} "
          f"alt_extra=+{len(accepted_alt)} union={len(union)}")
    print(f"wrote {out}")
    print("sample:", ", ".join(doc["words"][:15]), "...")


if __name__ == "__main__":
    main()
