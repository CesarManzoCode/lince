#!/usr/bin/env python3
"""Local orchestration of search-benchmark-game for lince (contract §6).

Everything lives under `.work/<corpus>/`. Only the Python standard library is
used. Each subcommand is idempotent and exits non-zero naming the failed step.
"""

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tarfile
import urllib.request
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
WORK = REPO / ".work"

BOARD_URL = "https://github.com/quickwit-oss/search-benchmark-game.git"
BOARD_REV = "4c3b748649d7d18bcc53aff1d8f350f4fa11779f"

JDK_URL = (
    "https://github.com/adoptium/temurin21-binaries/releases/download/"
    "jdk-21.0.8%2B9/OpenJDK21U-jdk_x64_linux_hotspot_21.0.8_9.tar.gz"
)
JDK_SHA256 = "f2dc5418092c43003db8f9005c4a286e1c0104fea96ccdd49e8ebd037cac9219"
JDK_DIR_NAME = "jdk-21.0.8+9"

DEV_LINES = 100_000
REFERENCES = ["tantivy-0.26", "lucene-10.4.0"]
ENGINES = REFERENCES + ["lince"]
COMMANDS = [
    "COUNT",
    "TOP_10",
    "TOP_100",
    "TOP_1000",
    "TOP_10_COUNT",
    "TOP_100_COUNT",
    "TOP_1000_COUNT",
]
TAGS = [
    "term",
    "intersection",
    "union",
    "phrase",
    "intersection_union",
    "negated",
    "two-phase-critic",
]
SERVE_COMM = "lince-serve"
RSS_POLL_SECONDS = 0.2


class StepError(Exception):
    """A named step failed; `main` prints it and exits with status 1."""

    def __init__(self, step, detail):
        super().__init__(f"step failed: {step}: {detail}")
        self.step = step


def corpus_dir(corpus):
    return WORK / corpus


def clone_dir(corpus):
    return corpus_dir(corpus) / "search-benchmark-game"


def out_dir(corpus):
    return corpus_dir(corpus) / "out"


def jdk_env():
    """Environment with `JAVA_HOME=.work/jdk` and its `bin/` first in PATH."""
    env = dict(os.environ)
    jdk = WORK / "jdk"
    env["JAVA_HOME"] = str(jdk)
    env["PATH"] = str(jdk / "bin") + os.pathsep + env.get("PATH", "")
    return env


def run(step, cmd, cwd=None, env=None, stdin=None, stdout=None):
    print(f"[{step}] {' '.join(str(c) for c in cmd)}", flush=True)
    try:
        result = subprocess.run(cmd, cwd=cwd, env=env, stdin=stdin, stdout=stdout)
    except OSError as e:
        raise StepError(step, e) from e
    if result.returncode != 0:
        raise StepError(step, f"exit status {result.returncode}")


# Pure helpers (tested in tests/test_bench.py).


def parse_vmhwm(status_text):
    """Returns `VmHWM` in kB from a `/proc/<pid>/status` text, or None."""
    for line in status_text.splitlines():
        if line.startswith("VmHWM:"):
            fields = line.split()
            if len(fields) >= 2 and fields[1].isdigit():
                return int(fields[1])
    return None


def bench_command(warmup, iterations, engines=ENGINES, commands=COMMANDS):
    """`make bench` with the engines, the seven commands, warmup and iterations."""
    return [
        "make",
        "bench",
        "ENGINES=" + " ".join(engines),
        "COMMANDS=" + " ".join(commands),
        f"WARMUP_TIME={warmup}",
        f"NUM_ITER={iterations}",
    ]


def copy_head(src, dst, n):
    """Writes the first `n` lines of `src` to `dst` (via a temporary file)."""
    tmp = Path(str(dst) + ".tmp")
    with open(src, "rb") as fin, open(tmp, "wb") as fout:
        for i, line in enumerate(fin):
            if i >= n:
                break
            fout.write(line)
    os.replace(tmp, dst)


def sha256_file(path):
    digest = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def mean_latency(entries, tag):
    """Mean of every duration (µs) of the queries carrying `tag`, or None (§7.1)."""
    total = 0
    n = 0
    for entry in entries:
        if tag in entry.get("tags", []):
            total += sum(entry["duration"])
            n += len(entry["duration"])
    return total / n if n else None


def latency_rows(results, commands=COMMANDS, tags=TAGS):
    """One row per (command, tag) with each engine's mean latency and the ratios.

    Raises StepError if an engine has no duration for a cell, or if a reference
    mean is zero (the ratio would be undefined): §7.2 forbids empty cells.
    """
    step = "table"
    by_command = results.get("results", {})
    rows = []
    for command in commands:
        engines = by_command.get(command)
        if engines is None:
            raise StepError(step, f"no results for command {command}")
        for tag in tags:
            row = {"command": command, "tag": tag}
            for engine in ["lince"] + REFERENCES:
                if engine not in engines:
                    raise StepError(step, f"no results for {engine} in {command}")
                mean = mean_latency(engines[engine], tag)
                if mean is None:
                    raise StepError(step, f"no durations for {engine} in {command}/{tag}")
                row[engine] = mean
            for engine in REFERENCES:
                if row[engine] <= 0:
                    raise StepError(step, f"zero latency for {engine} in {command}/{tag}")
                row["lince/" + engine] = row["lince"] / row[engine]
            rows.append(row)
    return rows


TABLE_COLUMNS = ["command", "tag", "lince"] + REFERENCES + ["lince/" + e for e in REFERENCES]


def format_table(rows):
    """Markdown table: latencies in µs with one decimal, ratios with two."""
    lines = [
        "| " + " | ".join(TABLE_COLUMNS) + " |",
        "|" + "|".join(["---"] * 2 + ["---:"] * (len(TABLE_COLUMNS) - 2)) + "|",
    ]
    for row in rows:
        cells = [row["command"], row["tag"]]
        cells += [f"{row[e]:.1f}" for e in ["lince"] + REFERENCES]
        cells += [f"{row['lince/' + e]:.2f}" for e in REFERENCES]
        lines.append("| " + " | ".join(cells) + " |")
    return "\n".join(lines) + "\n"


def parse_elapsed(text):
    """Seconds from `/usr/bin/time -v` wall clock: `m:ss.ss` or `h:mm:ss`."""
    parts = text.strip().split(":")
    if len(parts) == 2:
        return int(parts[0]) * 60 + float(parts[1])
    if len(parts) == 3:
        return int(parts[0]) * 3600 + int(parts[1]) * 60 + float(parts[2])
    raise ValueError(f"bad elapsed time: {text!r}")


def parse_time_v(text):
    """(`index_seconds`, `index_rss_kb`) from a `/usr/bin/time -v` report."""
    seconds = None
    rss = None
    for line in text.splitlines():
        key, sep, value = line.strip().rpartition(": ")
        if not sep:
            continue
        if key.startswith("Elapsed (wall clock) time"):
            seconds = parse_elapsed(value)
        elif key == "Maximum resident set size (kbytes)":
            rss = int(value)
    if seconds is None or rss is None:
        raise ValueError("wall clock time or maximum RSS missing")
    return seconds, rss


def read_num_docs(meta_bytes):
    """`N` from `meta.bin`: magic `LINCEIDX`, version `u32`, `N` `u64` (§5)."""
    if len(meta_bytes) < 20 or meta_bytes[:8] != b"LINCEIDX":
        raise ValueError("bad meta.bin")
    return int.from_bytes(meta_bytes[12:20], "little")


def dir_bytes(path):
    """Apparent size of `path` and everything under it, like `du -sb`."""
    total = os.lstat(path).st_size
    for root, dirs, files in os.walk(path):
        for name in dirs + files:
            total += os.lstat(os.path.join(root, name)).st_size
    return total


# Steps.


def ensure_clone(corpus):
    clone = clone_dir(corpus)
    if not (clone / ".git").is_dir():
        clone.parent.mkdir(parents=True, exist_ok=True)
        run("clone", ["git", "clone", BOARD_URL, str(clone)])
    run("checkout", ["git", "-C", str(clone), "checkout", "--quiet", BOARD_REV])


def copy_engine(corpus):
    step = "copy-engine"
    listed = subprocess.run(
        ["git", "-C", str(REPO), "ls-files", "engines/lince"],
        capture_output=True,
        text=True,
    )
    if listed.returncode != 0 or not listed.stdout.strip():
        raise StepError(step, "git ls-files engines/lince returned nothing")
    dest = clone_dir(corpus) / "engines" / "lince"
    dest.mkdir(parents=True, exist_ok=True)
    keep = {"idx", "target"}
    for entry in dest.iterdir():
        if entry.name in keep:
            continue
        if entry.is_dir() and not entry.is_symlink():
            shutil.rmtree(entry)
        else:
            entry.unlink()
    prefix = Path("engines/lince")
    for rel in listed.stdout.splitlines():
        target = dest / Path(rel).relative_to(prefix)
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(REPO / rel, target)
    print(f"[{step}] copied {len(listed.stdout.splitlines())} files to {dest}")


def ensure_jdk():
    step = "jdk"
    link = WORK / "jdk"
    extracted = WORK / JDK_DIR_NAME
    if (link / "bin" / "java").exists():
        return
    WORK.mkdir(parents=True, exist_ok=True)
    archive = WORK / "downloads" / JDK_URL.rsplit("/", 1)[1]
    archive.parent.mkdir(parents=True, exist_ok=True)
    if not archive.exists() or sha256_file(archive) != JDK_SHA256:
        print(f"[{step}] downloading {JDK_URL}", flush=True)
        tmp = Path(str(archive) + ".tmp")
        try:
            with urllib.request.urlopen(JDK_URL) as resp, open(tmp, "wb") as f:
                shutil.copyfileobj(resp, f)
        except OSError as e:
            raise StepError(step, e) from e
        os.replace(tmp, archive)
    actual = sha256_file(archive)
    if actual != JDK_SHA256:
        raise StepError(step, f"sha256 mismatch: {actual} != {JDK_SHA256}")
    if extracted.exists():
        shutil.rmtree(extracted)
    unpack = WORK / "jdk-unpack"
    if unpack.exists():
        shutil.rmtree(unpack)
    unpack.mkdir()
    try:
        with tarfile.open(archive, "r:gz") as tar:
            tar.extractall(unpack, filter="data")
    except (OSError, tarfile.TarError) as e:
        raise StepError(step, e) from e
    os.replace(unpack / JDK_DIR_NAME, extracted)
    shutil.rmtree(unpack)
    if link.is_symlink() or link.exists():
        link.unlink()
    link.symlink_to(JDK_DIR_NAME)
    if not (link / "bin" / "java").exists():
        raise StepError(step, f"{link}/bin/java missing after extraction")


def ensure_full_corpus():
    step = "corpus-full"
    clone = clone_dir("full")
    corpus = clone / "corpus.json"
    if corpus.exists():
        return
    tmp = clone / "corpus.json.tmp"
    run(step, ["make", "corpus", f"CORPUS={tmp}"], cwd=clone)
    if not tmp.exists() or tmp.stat().st_size == 0:
        raise StepError(step, f"{tmp} is empty")
    os.replace(tmp, corpus)


def ensure_dev_corpus():
    ensure_clone("full")
    ensure_full_corpus()
    corpus = clone_dir("dev") / "corpus.json"
    if corpus.exists():
        return
    print(f"[corpus-dev] first {DEV_LINES} lines -> {corpus}", flush=True)
    try:
        copy_head(clone_dir("full") / "corpus.json", corpus, DEV_LINES)
    except OSError as e:
        raise StepError("corpus-dev", e) from e


def corpus_env(corpus, env=None):
    env = dict(env if env is not None else os.environ)
    env["CORPUS"] = str(clone_dir(corpus) / "corpus.json")
    return env


def compile_all(corpus):
    clone = clone_dir(corpus)
    env = corpus_env(corpus, jdk_env())
    for engine in ENGINES:
        run(f"compile-{engine}", ["make", "-C", str(clone / "engines" / engine), "compile"], env=env)
    manifest = REPO / "tools" / "tantivy-topk" / "Cargo.toml"
    run("compile-tantivy-topk", ["cargo", "build", "--release", "--manifest-path", str(manifest)])


def index_references(corpus):
    marker = corpus_dir(corpus) / "refs-indexed"
    if marker.exists():
        return
    clone = clone_dir(corpus)
    env = corpus_env(corpus, jdk_env())
    for engine in REFERENCES:
        engine_dir = clone / "engines" / engine
        shutil.rmtree(engine_dir / "idx", ignore_errors=True)
        run(f"index-{engine}", ["make", "-C", str(engine_dir), "index"], env=env)
    marker.write_text(BOARD_REV + "\n")


def cmd_setup(args):
    corpus = args.corpus
    ensure_clone(corpus)
    copy_engine(corpus)
    ensure_jdk()
    if corpus == "full":
        ensure_full_corpus()
    else:
        ensure_dev_corpus()
    compile_all(corpus)
    index_references(corpus)


def require_clone(corpus):
    if not (clone_dir(corpus) / "corpus.json").exists():
        raise StepError("precondition", f"run `setup --corpus {corpus}` first")


def cmd_index(args):
    corpus = args.corpus
    require_clone(corpus)
    clone = clone_dir(corpus)
    engine_dir = clone / "engines" / "lince"
    shutil.rmtree(engine_dir / "idx", ignore_errors=True)
    out = out_dir(corpus)
    out.mkdir(parents=True, exist_ok=True)
    run(
        "index-lince",
        [
            "/usr/bin/time",
            "-v",
            "-o",
            str(out / "time-index-lince.txt"),
            "make",
            "-C",
            str(engine_dir),
            "index",
        ],
        cwd=clone,
        env=corpus_env(corpus),
    )


def serve_pids():
    pids = []
    for entry in Path("/proc").iterdir():
        if not entry.name.isdigit():
            continue
        try:
            if (entry / "comm").read_text().strip() == SERVE_COMM:
                pids.append(entry.name)
        except OSError:
            continue
    return pids


def sample_serve_rss():
    peak = None
    for pid in serve_pids():
        try:
            kb = parse_vmhwm(Path("/proc", pid, "status").read_text())
        except OSError:
            continue
        if kb is not None and (peak is None or kb > peak):
            peak = kb
    return peak


def cmd_bench(args):
    step = "bench"
    corpus = args.corpus
    require_clone(corpus)
    clone = clone_dir(corpus)
    cmd = bench_command(args.warmup, args.iter)
    print(f"[{step}] {' '.join(cmd)}", flush=True)
    peak = None
    try:
        proc = subprocess.Popen(cmd, cwd=clone, env=jdk_env())
    except OSError as e:
        raise StepError(step, e) from e
    while True:
        sampled = sample_serve_rss()
        if sampled is not None and (peak is None or sampled > peak):
            peak = sampled
        try:
            status = proc.wait(timeout=RSS_POLL_SECONDS)
            break
        except subprocess.TimeoutExpired:
            continue
    if status != 0:
        raise StepError(step, f"exit status {status}")
    out = out_dir(corpus)
    out.mkdir(parents=True, exist_ok=True)
    try:
        shutil.copy2(clone / "results.json", out / "results.json")
    except OSError as e:
        raise StepError("copy-results", e) from e
    if peak is None:
        raise StepError("serve-rss", f"no {SERVE_COMM} process was sampled")
    (out / "serve-rss.txt").write_text(f"{peak}\n")


def cmd_topk(args):
    corpus = args.corpus
    require_clone(corpus)
    clone = clone_dir(corpus)
    out = out_dir(corpus)
    out.mkdir(parents=True, exist_ok=True)
    queries = clone / "queries.txt"
    lince = clone / "engines" / "lince"
    tantivy_topk = REPO / "tools" / "tantivy-topk" / "target" / "release" / "tantivy-topk"
    jobs = [
        (
            "topk-lince",
            [str(lince / "target" / "release" / "lince-debug"), str(lince / "idx")],
            out / "topk-lince.jsonl",
        ),
        (
            "topk-tantivy",
            [str(tantivy_topk), str(clone / "engines" / "tantivy-0.26" / "idx")],
            out / "topk-tantivy.jsonl",
        ),
    ]
    for step, cmd, dest in jobs:
        tmp = Path(str(dest) + ".tmp")
        try:
            with open(queries, "rb") as fin, open(tmp, "wb") as fout:
                run(step, cmd, stdin=fin, stdout=fout)
        except OSError as e:
            raise StepError(step, e) from e
        os.replace(tmp, dest)


def cmd_table(args):
    step = "table"
    out = out_dir(args.corpus)
    try:
        results = json.loads((out / "results.json").read_text())
    except (OSError, ValueError) as e:
        raise StepError(step, e) from e
    rows = latency_rows(results)
    table = format_table(rows)
    (out / "latency-table.md").write_text(table)
    print(table, end="")
    for engine in REFERENCES:
        worst = max(rows, key=lambda r: r["lince/" + engine])
        print(
            f"max lince/{engine}: {worst['lince/' + engine]:.2f} "
            f"({worst['command']}, {worst['tag']})"
        )


def cmd_metrics(args):
    step = "metrics"
    corpus = args.corpus
    out = out_dir(corpus)
    idx = clone_dir(corpus) / "engines" / "lince" / "idx"
    try:
        num_docs = read_num_docs((idx / "meta.bin").read_bytes())
        index_bytes = dir_bytes(idx)
        seconds, index_rss = parse_time_v((out / "time-index-lince.txt").read_text())
        serve_rss = int((out / "serve-rss.txt").read_text().strip())
    except (OSError, ValueError) as e:
        raise StepError(step, e) from e
    metrics = {
        "num_docs": num_docs,
        "index_seconds": seconds,
        "index_bytes": index_bytes,
        "index_rss_kb": index_rss,
        "serve_rss_kb": serve_rss,
    }
    for key, value in metrics.items():
        if value <= 0:
            raise StepError(step, f"{key} is not positive: {value}")
    (out / "metrics.json").write_text(json.dumps(metrics, indent=2) + "\n")
    for key, value in metrics.items():
        print(f"{key}: {value}")


def parse_args(argv):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(dest="subcommand", required=True)
    for name, func in [
        ("setup", cmd_setup),
        ("index", cmd_index),
        ("topk", cmd_topk),
        ("table", cmd_table),
        ("metrics", cmd_metrics),
    ]:
        p = sub.add_parser(name)
        p.add_argument("--corpus", choices=["dev", "full"], required=True)
        p.set_defaults(func=func)
    p = sub.add_parser("bench")
    p.add_argument("--corpus", choices=["dev", "full"], required=True)
    p.add_argument("--warmup", type=int, default=60)
    p.add_argument("--iter", type=int, default=10)
    p.set_defaults(func=cmd_bench)
    return parser.parse_args(argv)


def main(argv=None):
    args = parse_args(sys.argv[1:] if argv is None else argv)
    try:
        args.func(args)
    except StepError as e:
        print(f"bench.py {args.subcommand}: {e}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
