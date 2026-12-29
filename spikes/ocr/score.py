"""Tỉ lệ ký tự đúng = 1 - khoảng cách sửa / số ký tự gốc (NFC, gộp khoảng trắng)."""
import json, sys, unicodedata
from pathlib import Path


def clean(text):
    return " ".join(unicodedata.normalize("NFC", text).split())


def distance(a, b):
    previous = list(range(len(b) + 1))
    for i, ca in enumerate(a, 1):
        current = [i]
        for j, cb in enumerate(b, 1):
            current.append(min(previous[j] + 1, current[j - 1] + 1, previous[j - 1] + (ca != cb)))
        previous = current
    return previous[-1]


def main(truth_file, result_file):
    truth = json.loads(Path(truth_file).read_text())
    result = json.loads(Path(result_file).read_text())
    errors = total = 0
    worst = 100.0
    for name in sorted(truth):
        want, got = clean(truth[name]), clean(result.get(name, ""))
        wrong = distance(want, got)
        errors, total = errors + wrong, total + len(want)
        rate = max(0.0, 100 * (1 - wrong / len(want)))
        worst = min(worst, rate)
        print(f"{name:28} {rate:6.2f}%  ({wrong} lỗi / {len(want)} ký tự)")
    print(f"TỔNG {len(truth)} tệp: {100 * (1 - errors / total):.2f}%  thấp nhất {worst:.2f}%")


main(*sys.argv[1:])
