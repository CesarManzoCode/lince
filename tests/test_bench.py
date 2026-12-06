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


if __name__ == "__main__":
    unittest.main()
