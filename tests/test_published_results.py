import json
import unittest
from pathlib import Path

RESULTS = Path(__file__).resolve().parent.parent / "bench" / "results"
METRIC_FIELDS = ("num_docs", "index_seconds", "index_bytes", "index_rss_kb", "serve_rss_kb")


class PublishedMetricsTest(unittest.TestCase):
    def test_fields_are_positive_numbers(self):
        metrics = json.loads((RESULTS / "metrics.json").read_text())
        for field in METRIC_FIELDS:
            with self.subTest(field=field):
                value = metrics[field]
                self.assertIsInstance(value, (int, float))
                self.assertNotIsInstance(value, bool)
                self.assertGreater(value, 0)


class PublishedLatencyTableTest(unittest.TestCase):
    def test_has_49_full_rows(self):
        lines = (RESULTS / "latency-table.md").read_text().splitlines()
        rows = [line for line in lines if line.startswith("|")]
        header, separator, data = rows[0], rows[1], rows[2:]
        columns = len(header.strip("|").split("|"))
        self.assertEqual(columns, 7)
        self.assertTrue(set(separator) <= set("|-: "))
        self.assertEqual(len(data), 49)
        for row in data:
            cells = [cell.strip() for cell in row.strip().strip("|").split("|")]
            with self.subTest(row=row):
                self.assertEqual(len(cells), columns)
                self.assertTrue(all(cells))


if __name__ == "__main__":
    unittest.main()
