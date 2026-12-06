# Investigación de lince

Fuentes primarias con su revisión fijada, consultadas el 6 de diciembre de 2026. Lo que dice cada fuente y para qué decisión se usó está en `vault/CONTRACT.md`.

## Tablero search-benchmark-game

Repositorio `quickwit-oss/search-benchmark-game`, rama `master`, revisión fijada `4c3b748649d7d18bcc53aff1d8f350f4fa11779f` (24 de noviembre de 2026), licencia MIT.

| Archivo en la revisión fijada | Qué se tomó |
|---|---|
| `Makefile` | objetivos `corpus`, `compile`, `index`, `bench`; `CORPUS := $(shell pwd)/corpus.json`; `COMMANDS ?= TOP_10 TOP_100 TOP_1000 TOP_100_COUNT COUNT`; `WARMUP_TIME ?= 60`; `NUM_ITER ?= 10`; URL del corpus |
| `CONTRIBUTE.md` | objetivos `clean`, `index`, `serve`; comandos `COUNT`, `TOP_k`, `TOP_k_COUNT`; sin stemming; StandardTokenizer; BM25 de Lucene; `UNSUPPORTED`; README del motor con diferencias |
| `RUNNING.md` | JDK Temurin 21.0.8+9 portable; secuencia `make corpus/compile/index/bench` |
| `src/client.py` | protocolo `<COMANDO>\t<consulta>\n`, una línea de respuesta, `int(recv)`, `UNSUPPORTED` → `count: -1`, formato de `results.json`, duraciones en µs |
| `corpus_transform.py` | `text` = minúsculas con `[^a-zA-Z]+` → espacio; `id` = url; `sort_field` con semilla 42 |
| `queries.txt` | 962 consultas; reparto por etiqueta; alfabeto `a-z "+-` y espacio |
| `engines/tantivy-0.26/` | `Makefile`, `do_query.rs` (TOP_k imprime 1, `TopDocs::with_limit(k).order_by_score()`, `QueryParser` sobre `text`), `build_index.rs` (campo `id` STORED), `Cargo.lock` con tantivy 0.26.0 |
| `engines/lucene-10.4.0/` | `build.gradle` (`sourceCompatibility = 21`), wrapper Gradle 9.0, `StandardAnalyzer(CharArraySet.EMPTY_SET)`, `BM25Similarity(0.9f, 0.4f)`, `setQueryCache(null)`, `forceMerge(1)` |
| `results.json` | resultados publicados (AWS): 0 diferencias de COUNT entre tantivy-0.26 y lucene-10.4.0; medias de medianas de COUNT 769 µs y 722 µs |

URL del corpus: `https://www.dropbox.com/s/wwnfnu441w1ec9p/wiki-articles.json.bz2`, `Content-Length: 2515058275`, respuesta 200 el 6 de diciembre de 2026.

## Tantivy 0.26.0

Repositorio `quickwit-oss/tantivy`, etiqueta `0.26.0`, commit `9e63fc508153ef770f9ff980c8fa2f11e8e2e6db`.

- `src/query/bm25.rs`: `K1 = 1.2`, `B = 0.75`, `idf = ln(1 + (N - n + 0.5) / (n + 0.5))`, peso `idf · (1 + K1)`, `avgdl = total_num_tokens / total_num_docs`; frase con suma de idf.
- `src/fieldnorm/code.rs`: `FIELD_NORMS_TABLE`, idéntica a `SmallFloat.byte4ToInt` de Lucene para los 256 valores (comparado programáticamente).
- `src/tokenizer/tokenizer_manager.rs` y `remove_long.rs`: tokenizador `default` = `SimpleTokenizer` + `RemoveLongFilter::limit(40)` (conserva tokens de menos de 40 bytes) + `LowerCaser`.
- crates.io: versión estable más reciente 0.27.0; el tablero fija 0.26.0.

## Lucene 10.4.0

Repositorio `apache/lucene`, etiqueta `releases/lucene/10.4.0`, commit `9983b7ce7fdd04f4d357688fb85c14277c15ea8d`.

- `search/similarities/BM25Similarity.java`: por defecto `k1 = 1.2`, `b = 0.75`; `idf = log(1 + (docCount - docFreq + 0.5) / (docFreq + 0.5))`; `avgdl = sumTotalTermFreq / docCount`; normas decodificadas con `SmallFloat.byte4ToInt`.
- `util/SmallFloat.java`: `intToByte4`, `byte4ToInt`, `longToInt4`, `int4ToLong`.
- `analysis/standard/StandardTokenizer.java` y `StandardAnalyzer.java`: `DEFAULT_MAX_TOKEN_LENGTH = 255`; los tokens más largos «se cortan a esa longitud y se emiten como varios tokens».

## Herramientas externas

| Herramienta | Revisión o versión | Cómo se verificó |
|---|---|---|
| JDK Temurin 21.0.8+9 | `OpenJDK21U-jdk_x64_linux_hotspot_21.0.8_9.tar.gz`, sha256 `f2dc5418092c43003db8f9005c4a286e1c0104fea96ccdd49e8ebd037cac9219` | release `jdk-21.0.8+9` de `adoptium/temurin21-binaries` (HTTP 200 y archivo `.sha256.txt`) |
| Gradle (wrapper de Lucene) | 9.0 | `gradle-wrapper.properties` en la revisión fijada; distribución con HTTP 200 |
| `serde_json` | 1.0.156 (estable más reciente) | API de crates.io |
| `memmap2` | 0.9.12 (estable más reciente) | API de crates.io |
| `actions/checkout` | v7.0.1 (última release) | API de GitHub |
| Runner `ubuntu-24.04` | imagen 20261129.29.1; Rust 1.100.1, Rustfmt 1.11.0, Python 3.12.3, make 4.3 | `images/ubuntu/Ubuntu2404-Readme.md` de `actions/runner-images` en `237b61eac51a84fe74d93db2fa0b93a812d3803d` |
| `gh` | 2.104.0 | `--help` local: `repo create --private --source --remote --push`, `repo edit --visibility --accept-visibility-change-consequences`, `repo fork --clone --remote`, `pr create -R --head --title --body-file`, `pr list --author --state --search` |

## Máquina de César (medido el 6 de diciembre de 2026)

Arch Linux, kernel 7.3.4; AMD Ryzen 5 5600G (12 hilos; AVX2, BMI2, POPCNT, SSE4.2; sin AVX-512); `free` 14 GiB; 218 GB libres en `/home`. rustc y cargo 1.98.1, rustup 1.29.3, rustfmt 1.9.0, OpenJDK 17.0.21 (sin JDK 21), gcc 16.2.1, clang 23.1.5, Python 3.14.10, GNU Make 4.4.1, git 2.56.1, GNU time 1.10 (`Maximum resident set size (kbytes)`), `unshare -rn` permitido, bzip2 1.0.8, jq 1.8.2; CMake ausente; `sudo` pide contraseña.

## Fuentes secundarias (sin revisión fijable)

- jpountz, «Analysis of Search Benchmark, the Game» (12 de mayo de 2025): https://jpountz.github.io/2025/05/12/analysis-of-Search-Benchmark-the-Game.html — PISA con block-max WAND y bisección recursiva; Lucene con block-max MAXSCORE y bitsets densos; Tantivy con popcount en COUNT.
- jpountz, «Why is Tantivy faster than Lucene?» (12 de abril de 2025): https://jpountz.github.io/2025/04/12/why-is-Tantivy-faster-than-Lucene.html — niveles de salto, ventanas de bitsets, evaluación de frases.
- La investigación previa al proyecto lista el resto de fuentes consultadas (SereneDB, PISA, SeekStorm, artículos de compresión y poda).
