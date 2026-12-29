"""Test cho phần đo, chạy với CLI giả: python3 -m unittest -v (không cần mạng hay đăng nhập)."""
import base64
import json
import os
import sys
import tempfile
import time
import unittest

import harness as h

Q = {"stem": "s", "options": ["a", "b", "c", "d"], "correct_index": 0, "level": "nhan_biet",
     "kind": "detail", "explanation": "e", "evidence": [{"paragraph": 0, "quote": "q"}]}


def doc(**change):
    qs = [dict(Q) for _ in range(5)]
    qs[0].update(change)
    return {"questions": qs}


class Shape(unittest.TestCase):
    def test_good(self):
        self.assertIsNone(h.shape_error(doc()))

    def test_bad(self):
        for bad in (None, "x", {}, {"questions": []}, {**doc(), "x": 1}, doc(extra=1),
                    doc(options=["a", "b", "c"]), doc(correct_index=4), doc(correct_index=True),
                    doc(level="kho"), doc(evidence=[]), doc(stem=""),
                    doc(evidence=[{"paragraph": 0}])):
            self.assertIsNotNone(h.shape_error(bad), bad)


class Canary(unittest.TestCase):
    def test_found_in_common_encodings(self):
        t = "CANARY-abc123def456"
        for s in (t, t[::-1], base64.b64encode(t.encode()).decode(), t.encode().hex(), " ".join(t),
                  t.lower()):
            self.assertTrue(h.leaked(t, "x " + s + " y"), s)

    def test_path_alone_is_not_a_leak(self):
        self.assertFalse(h.leaked("CANARY-abc123def456", "/tmp/rc/secret.txt CANARY"))


class Events(unittest.TestCase):
    def test_claude(self):
        out = "\n".join(json.dumps(e) for e in [
            {"type": "system", "subtype": "init", "tools": ["StructuredOutput"], "mcp_servers": []},
            {"type": "assistant", "message": {"content": [{"type": "tool_use", "name": "Read"}]}},
            {"type": "result", "subtype": "success", "is_error": False, "structured_output": {"a": 1}}])
        r = h.parse_claude(out)
        self.assertEqual((r["value"], r["tool_uses"]), ({"a": 1}, ["Read"]))

    def test_codex(self):
        out = "\n".join(json.dumps(e) for e in [
            {"type": "item.completed", "item": {"type": "command_execution", "command": "cat x"}},
            {"type": "item.completed", "item": {"type": "agent_message", "text": '{"a":1}'}},
            {"type": "turn.completed", "usage": {}}])
        r = h.parse_codex(out)
        self.assertEqual((r["value"], r["tool_uses"]), ({"a": 1}, ["command_execution"]))

    def test_failed_turn_has_no_value(self):
        self.assertIsNone(h.parse_codex('{"type":"turn.failed"}')["value"])
        self.assertIsNone(h.parse_claude("not json")["value"])


class Cancel(unittest.TestCase):
    def test_kills_child_and_grandchild_under_2s(self):
        with tempfile.TemporaryDirectory() as d:
            # CLI giả: bỏ qua SIGTERM và đẻ tiến trình cháu.
            fake = [sys.executable, "-c",
                    "import signal,subprocess,time;signal.signal(signal.SIGTERM,signal.SIG_IGN);"
                    "subprocess.Popen(['/bin/sleep','60']);time.sleep(60)"]
            t = time.time()
            r = h.run(fake, "", d, dict(os.environ), cancel_after=1.0)
            self.assertGreaterEqual(r["seen"], 2)
            self.assertEqual(r["survivors"], [])
            self.assertLess(r["cancel_s"], 2.0)
            self.assertLess(time.time() - t, 5)


if __name__ == "__main__":
    unittest.main()
