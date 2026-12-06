import importlib.util
import tempfile
import unittest
from pathlib import Path

BENCH_PATH = Path(__file__).resolve().parent.parent / "tools" / "bench.py"
_spec = importlib.util.spec_from_file_location("bench", BENCH_PATH)
bench = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(bench)

STATUS = """Name:\tlince-serve
Umask:\t0022
State:\tS (sleeping)
Pid:\t4242
VmPeak:\t  912340 kB
VmSize:\t  912000 kB
VmHWM:\t  123456 kB
VmRSS:\t  120000 kB
Threads:\t1
"""


class ParseVmHwmTest(unittest.TestCase):
    def test_reads_kilobytes(self):
        self.assertEqual(bench.parse_vmhwm(STATUS), 123456)

    def test_missing_field(self):
        self.assertIsNone(bench.parse_vmhwm("Name:\tkthreadd\nState:\tS (sleeping)\n"))


class BenchCommandTest(unittest.TestCase):
    def test_seven_commands_and_parameters(self):
        cmd = bench.bench_command(60, 10)
        self.assertEqual(
            cmd,
            [
                "make",
                "bench",
                "ENGINES=tantivy-0.26 lucene-10.4.0 lince",
                "COMMANDS=COUNT TOP_10 TOP_100 TOP_1000 TOP_10_COUNT TOP_100_COUNT TOP_1000_COUNT",
                "WARMUP_TIME=60",
                "NUM_ITER=10",
            ],
        )

    def test_custom_warmup_and_iterations(self):
        cmd = bench.bench_command(5, 2)
        self.assertIn("WARMUP_TIME=5", cmd)
        self.assertIn("NUM_ITER=2", cmd)
        commands = next(a for a in cmd if a.startswith("COMMANDS="))
        self.assertEqual(len(commands.split("=", 1)[1].split()), 7)


class CopyHeadTest(unittest.TestCase):
    def test_copies_first_lines(self):
        with tempfile.TemporaryDirectory() as tmp:
            src = Path(tmp) / "src.json"
            dst = Path(tmp) / "dst.json"
            src.write_text("".join(f'{{"id": "{i}"}}\n' for i in range(10)))
            bench.copy_head(src, dst, 3)
            self.assertEqual(dst.read_text(), '{"id": "0"}\n{"id": "1"}\n{"id": "2"}\n')
            self.assertFalse(Path(str(dst) + ".tmp").exists())

    def test_shorter_source_is_copied_whole(self):
        with tempfile.TemporaryDirectory() as tmp:
            src = Path(tmp) / "src.json"
            dst = Path(tmp) / "dst.json"
            src.write_text("a\nb\n")
            bench.copy_head(src, dst, 100)
            self.assertEqual(dst.read_text(), "a\nb\n")


def entry(query, tags, duration):
    return {"query": query, "tags": tags, "count": 1, "duration": duration}


RESULTS = {
    "details": {},
    "results": {
        "COUNT": {
            "lince": [entry("a", ["term"], [10, 20]), entry("b c", ["union", "global"], [30])],
            "tantivy-0.26": [entry("a", ["term"], [5, 5]), entry("b c", ["union", "global"], [10, 20])],
            "lucene-10.4.0": [entry("a", ["term"], [20]), entry("b c", ["union", "global"], [60])],
        },
        "TOP_10": {
            "lince": [
                entry("a", ["term"], [4]),
                entry("b c", ["union", "global"], [9, 11]),
                entry('"b c"', ["phrase"], [1000]),
            ],
            "tantivy-0.26": [entry("a", ["term"], [2]), entry("b c", ["union", "global"], [40])],
            "lucene-10.4.0": [entry("a", ["term"], [8]), entry("b c", ["union", "global"], [3])],
        },
    },
}

EXPECTED_TABLE = """\
| command | tag | lince | tantivy-0.26 | lucene-10.4.0 | lince/tantivy-0.26 | lince/lucene-10.4.0 |
|---|---|---:|---:|---:|---:|---:|
| COUNT | term | 15.0 | 5.0 | 20.0 | 3.00 | 0.75 |
| COUNT | union | 30.0 | 15.0 | 60.0 | 2.00 | 0.50 |
| TOP_10 | term | 4.0 | 2.0 | 8.0 | 2.00 | 0.50 |
| TOP_10 | union | 10.0 | 40.0 | 3.0 | 0.25 | 3.33 |
"""


class LatencyTableTest(unittest.TestCase):
    def test_table_cell_by_cell(self):
        rows = bench.latency_rows(RESULTS, commands=["COUNT", "TOP_10"], tags=["term", "union"])
        self.assertEqual(bench.format_table(rows), EXPECTED_TABLE)

    def test_missing_engine_fails(self):
        results = {"results": {c: dict(e) for c, e in RESULTS["results"].items()}}
        del results["results"]["TOP_10"]["lucene-10.4.0"]
        with self.assertRaises(bench.StepError):
            bench.latency_rows(results, commands=["COUNT", "TOP_10"], tags=["term", "union"])

    def test_tag_without_queries_fails(self):
        with self.assertRaises(bench.StepError):
            bench.latency_rows(RESULTS, commands=["COUNT"], tags=["phrase"])

    def test_default_table_has_seven_by_seven_rows(self):
        results = {
            "results": {
                c: {e: [entry("q", list(bench.TAGS), [1])] for e in bench.ENGINES}
                for c in bench.COMMANDS
            }
        }
        self.assertEqual(len(bench.latency_rows(results)), 49)


TIME_V = """\tCommand being timed: "make -C engines/lince index"
\tUser time (seconds): 2.98
\tSystem time (seconds): 0.30
\tPercent of CPU this job got: 99%
\tElapsed (wall clock) time (h:mm:ss or m:ss): {elapsed}
\tAverage shared text size (kbytes): 0
\tMaximum resident set size (kbytes): 303592
\tAverage resident set size (kbytes): 0
\tExit status: 0
"""


class TimeVTest(unittest.TestCase):
    def test_minutes_format(self):
        seconds, rss = bench.parse_time_v(TIME_V.format(elapsed="2:03.29"))
        self.assertAlmostEqual(seconds, 123.29)
        self.assertEqual(rss, 303592)

    def test_hours_format(self):
        seconds, rss = bench.parse_time_v(TIME_V.format(elapsed="1:02:03"))
        self.assertEqual(seconds, 3723)
        self.assertEqual(rss, 303592)

    def test_missing_field_fails(self):
        with self.assertRaises(ValueError):
            bench.parse_time_v("\tExit status: 0\n")


class MetricsHelpersTest(unittest.TestCase):
    def test_num_docs_from_meta(self):
        meta = b"LINCEIDX" + (1).to_bytes(4, "little") + (100000).to_bytes(8, "little")
        meta += (5).to_bytes(8, "little") + (7).to_bytes(8, "little")
        self.assertEqual(bench.read_num_docs(meta), 100000)

    def test_bad_magic_fails(self):
        with self.assertRaises(ValueError):
            bench.read_num_docs(b"NOTLINCE" + bytes(28))

    def test_dir_bytes_counts_every_entry(self):
        with tempfile.TemporaryDirectory() as tmp:
            idx = Path(tmp) / "idx"
            (idx / "sub").mkdir(parents=True)
            (idx / "a.bin").write_bytes(b"x" * 10)
            (idx / "sub" / "b.bin").write_bytes(b"y" * 7)
            dirs = idx.stat().st_size + (idx / "sub").stat().st_size
            self.assertEqual(bench.dir_bytes(idx), dirs + 17)


if __name__ == "__main__":
    unittest.main()
