# Contrato de lince

Fuente única de lo que el sistema debe hacer y de las decisiones de diseño cerradas. Las fuentes con revisión fijada están en `vault/RESEARCH.md`; los límites, solo en `LIMITATIONS.md`.

Convención: **[hecho]** verificado en fuente o en esta máquina; **[diseño]** decisión aceptada; **[hipótesis]** pendiente de medir.

## 1. Qué es

lince es un motor de búsqueda de texto completo escrito desde cero (índice invertido, BM25, consultas booleanas, de frase y top-k) que se integra como `engines/lince` al tablero [search-benchmark-game](https://github.com/quickwit-oss/search-benchmark-game), indexa su corpus completo (Wikipedia en inglés), responde su protocolo sin `UNSUPPORTED`, da los mismos conteos que Tantivy 0.26 y Lucene 10.4.0 medidos en la misma máquina, y se propone al tablero con un pull request.

No envuelve ni reutiliza el núcleo de Tantivy, Lucene, PISA ni otro motor. Tantivy solo aparece en `tools/tantivy-topk/`, una herramienta de medición que lee el índice de Tantivy para comparar los 10 mejores; no forma parte del motor.

## 2. Disposición del repositorio [diseño]

```
engines/lince/            carpeta autocontenida que se copia tal cual al tablero
  Makefile                objetivos compile, index, serve, clean
  README.md               en inglés (ver D38): Tokenization, Scoring, Differences from Lucene,
                          Documented count differences
  details.json            lista JSON de frases, como los demás motores del tablero
  Cargo.toml, Cargo.lock  paquete Rust "lince"
  src/lib.rs, src/...     motor
  src/bin/lince-index.rs  construye el índice
  src/bin/lince-serve.rs  protocolo del tablero
  src/bin/lince-debug.rs  salida de depuración de los 10 mejores
tools/bench.py            orquestación local del tablero y reportes (solo biblioteca estándar de Python)
tools/tantivy-topk/       paquete Rust que imprime los 10 mejores de Tantivy 0.26.0
tests/                    pruebas de Python (unittest) de tools/
bench/results/            resultados publicados de la corrida completa
Makefile                  objetivo único `check`
.work/                    área de trabajo local, ignorada por git (clones, corpus, JDK, salidas)
```

Las pruebas de Rust viven junto al código (`#[cfg(test)]` y `engines/lince/tests/`).

## 3. Integración con el tablero [hecho salvo donde se indica]

Revisión fijada del tablero: `4c3b748649d7d18bcc53aff1d8f350f4fa11779f`.

- El cliente (`src/client.py`) lanza `make --no-print-directory serve` en `engines/<motor>/`, envía `<COMANDO>\t<consulta>\n` y lee una línea por consulta: un entero o `UNSUPPORTED` (que guarda como `count: -1`). Cualquier otra línea rompe la corrida (`int(recv)`).
- `results.json` = `{"details": {...}, "results": {COMANDO: {motor: [{"query", "tags", "count", "duration": [µs ordenados]}]}}}`.
- El Makefile raíz exporta `CORPUS := $(shell pwd)/corpus.json` y admite por línea de comandos `ENGINES`, `COMMANDS`, `WARMUP_TIME` (60) y `NUM_ITER` (10). `COMMANDS` por defecto no trae `TOP_10_COUNT` ni `TOP_1000_COUNT`; lince siempre corre con los siete (ver §7).
- Los adaptadores de Tantivy 0.26 y Lucene 10.4.0 imprimen `1` para `TOP_10`, `TOP_100` y `TOP_1000`, y el conteo total para `COUNT` y `TOP_k_COUNT`.
- `corpus.json`: una línea JSON `{"id": url, "text": ..., "sort_field": entero}` por artículo; `text` está en minúsculas y toda racha de no letras ASCII se reemplazó por un espacio, así que solo contiene `[a-z ]`.
- `queries.txt`: 962 consultas; solo usan `a-z`, espacio, `"`, `+` y `-`.

### 3.1 Makefile de `engines/lince` [diseño]

| Objetivo | Efecto |
|---|---|
| `compile` | `RUSTFLAGS='-C target-cpu=native' cargo build --release` de los tres binarios en `target/release/` |
| `index` | si no existe `idx/`: construye en `idx.tmp/` con `target/release/lince-index idx.tmp < $(CORPUS)` y renombra a `idx/` |
| `serve` | `@target/release/lince-serve idx`; no escribe nada más en stdout |
| `clean` | borra `idx/`, `idx.tmp/` y `target/` |

`CORPUS` lo exporta el Makefile del tablero; fuera de él se pasa en el entorno.

### 3.2 Protocolo de `lince-serve` [diseño]

- Por cada línea de stdin escribe exactamente una línea en stdout y hace flush.
- `COUNT` → número de documentos que casan. `TOP_10`, `TOP_100`, `TOP_1000` → calcula los k mejores y escribe `1`. `TOP_10_COUNT`, `TOP_100_COUNT`, `TOP_1000_COUNT` → calcula los k mejores y escribe el número total de documentos que casan.
- Comando desconocido, línea sin tabulador o consulta fuera de la gramática (§4.2) → `UNSUPPORTED`.

### 3.3 Salida de depuración [diseño]

`target/release/lince-debug idx < queries.txt` y `tools/tantivy-topk/target/release/tantivy-topk <idx de tantivy> < queries.txt` leen las líneas JSON de `queries.txt` y escriben, por cada una y en el mismo orden, una línea JSON:

```
{"query": "<consulta>", "hits": [{"id": "<url>", "score": <float>}, ...]}
```

con los 10 mejores en orden de puntuación descendente (empates: id interno ascendente). `id` es el campo `id` del corpus, de modo que se comparan documentos entre motores aunque sus ids internos difieran.

## 4. Semántica de búsqueda

### 4.1 Tokenización [diseño]

Un token es una secuencia máxima de caracteres alfanuméricos Unicode, pasada a minúsculas; un token de más de 255 caracteres se parte en trozos de 255 (es lo que hace el StandardTokenizer de Lucene con su `maxTokenLength` por defecto [hecho]). Sin stemming ni palabras vacías. Las posiciones son consecutivas desde 0 por documento. Sobre el corpus del tablero (`[a-z ]`) equivale a partir por espacios.

Diferencia conocida: Tantivy (`default`) descarta tokens de 40 bytes o más [hecho]; lince los conserva como Lucene. Se documenta en el README del motor.

### 4.2 Gramática de consulta [diseño]

```
consulta := cláusula (espacio+ cláusula)*
cláusula := ("+" | "-")? (término | "\"" término (espacio+ término)* "\"")
```

- Cada término se analiza con la tokenización de §4.1. Una frase de un solo token es una consulta de término. Un término sin comillas que produce cero o varios tokens, o una frase sin tokens, → `UNSUPPORTED` (no ocurre en `queries.txt`).
- Sin prefijo: SHOULD. `+`: MUST. `-`: MUST_NOT.
- Si hay al menos una cláusula MUST, los documentos que casan son los que casan con todas las MUST y con ninguna MUST_NOT; las SHOULD solo suman puntuación. Si no hay MUST, casan los que casan con al menos una SHOULD y con ninguna MUST_NOT. Solo MUST_NOT: no casa nada (como Lucene).
- Frase: los términos aparecen en posiciones consecutivas, slop 0.
- Cualquier otra sintaxis de Lucene (paréntesis, `campo:`, `~`, `^`, comodines, `AND`/`OR`/`NOT`) → `UNSUPPORTED`.

### 4.3 Puntuación BM25 [diseño, fórmula verificada en Tantivy 0.26.0 y Lucene 10.4.0]

En `f32`, con `k1 = 1.2`, `b = 0.75`:

- `idf(t) = ln(1 + (N - df + 0.5) / (df + 0.5))`, con `N` = número total de documentos del índice.
- `avgdl = total_tokens / N`.
- `dl` = longitud del documento codificada en un byte con `SmallFloat.intToByte4` de Lucene y decodificada con `byte4ToInt` (tabla idéntica a `FIELD_NORMS_TABLE` de Tantivy [hecho]).
- Término: `idf · (k1 + 1) · tf / (tf + k1 · (1 - b + b · dl / avgdl))`.
- Frase: igual, con `tf` = número de apariciones de la frase y `idf` = suma de los idf de sus términos.
- Booleana: suma de las puntuaciones de las cláusulas MUST y SHOULD que casan; MUST_NOT no puntúa.

Es la fórmula de Tantivy 0.26 y de `BM25Similarity()` de Lucene (que omite el factor constante `k1 + 1`, sin efecto en el orden). El adaptador de Lucene del tablero usa `BM25Similarity(0.9, 0.4)` [hecho]; por eso el top-k se compara con Tantivy y la diferencia se documenta.

## 5. Índice en disco [diseño]

Un directorio `idx/` con un solo segmento final, enteros little-endian:

- `meta.bin`: magia `LINCEIDX`, versión de formato, `N`, `total_tokens`, número de términos.
- Diccionario: bytes de términos concatenados más una tabla de registros de tamaño fijo ordenada por bytes del término (búsqueda binaria sobre mmap). Cada registro: posición y largo del término, `df`, desplazamiento de su lista de posteo y de posiciones, y la cota máxima de puntuación del término.
- Posteos: bloques de 128 documentos. Cada bloque guarda deltas de doc id y frecuencias empaquetados en bits (FOR, ancho por bloque) y una cabecera de salto: último doc id del bloque, largo en bytes, desplazamiento de sus posiciones y cota block-max (`f32`, la puntuación máxima real del bloque calculada con la fórmula de §4.3 y las estadísticas finales). El último bloque incompleto va en VByte.
- Posiciones: deltas por documento, empaquetados en bits en bloques de 128 valores, cola en VByte.
- `norms`: un byte por documento.
- Ids de documento: urls concatenadas más tabla de desplazamientos.

Doc id interno = número de línea (desde 0) del documento en el corpus leído. Todo el índice se abre con mmap de solo lectura.

## 6. Herramientas de medición (`tools/bench.py`) [diseño]

Todo vive bajo `.work/`. `<C>` es `dev` (primeras 100 000 líneas de `corpus.json`) o `full` (corpus completo).

| Subcomando | Efecto (idempotente) |
|---|---|
| `setup --corpus C` | clona el tablero en `.work/C/search-benchmark-game` en la revisión fijada (sin submódulos); copia los archivos versionados de `engines/lince` a su `engines/lince`, conservando `idx/` y `target/`; instala el JDK portable en `.work/jdk` (Temurin 21.0.8+9, sha256 verificado); para `full` corre `make corpus` del tablero si falta `corpus.json`; para `dev` toma las primeras 100 000 líneas del `corpus.json` de `full`; compila `tantivy-0.26`, `lucene-10.4.0`, `lince` y `tools/tantivy-topk`; indexa Tantivy y Lucene si falta la marca `.work/C/refs-indexed` y la escribe al terminar |
| `index --corpus C` | borra `engines/lince/idx` del clon y corre `/usr/bin/time -v -o .work/C/out/time-index-lince.txt make -C engines/lince index` con `CORPUS` del clon |
| `bench --corpus C [--warmup S] [--iter N]` | corre en el clon `make bench ENGINES="tantivy-0.26 lucene-10.4.0 lince"` con los siete comandos, `WARMUP_TIME=S` (60) y `NUM_ITER=N` (10); copia `results.json` a `.work/C/out/results.json` y escribe en `.work/C/out/serve-rss.txt` el máximo `VmHWM` (kB) leído de `/proc` del proceso `lince-serve` |
| `topk --corpus C` | escribe `.work/C/out/topk-lince.jsonl` y `.work/C/out/topk-tantivy.jsonl` (§3.3) |
| `table --corpus C` | escribe `.work/C/out/latency-table.md` (§7.2) |
| `metrics --corpus C` | escribe `.work/C/out/metrics.json` (§7.3) |

`setup` y `bench` ponen `JAVA_HOME=.work/jdk` y su `bin/` al frente de `PATH`. Ningún subcomando instala paquetes del sistema ni usa sudo.

## 7. Medición, umbrales y conclusiones

### 7.1 Umbrales [diseño, fijados antes de medir]

| Medida | Umbral |
|---|---|
| Consultas excluidas por estar en «Documented count differences» | ≤ 3 |
| Solapamiento medio de top-10 frente a Tantivy en `TOP_10` | ≥ 0.95 |
| Razón de latencia lince / tantivy-0.26, por comando | ≤ 3.0 |
| Razón de latencia lince / lucene-10.4.0, por comando | ≤ 3.0 |
| Pico de RSS de `make -C engines/lince index` (`/usr/bin/time -v`) | ≤ 6 291 456 kB (6 GiB) |
| Pico de RSS (`VmHWM`) de `lince-serve` durante `make bench` | ≤ 8 388 608 kB (8 GiB) |

- Solapamiento de una consulta: `|ids_lince ∩ ids_tantivy| / max(|ids_lince|, |ids_tantivy|)`, y 1 si ambos están vacíos. Se promedia sobre las 962 consultas.
- Latencia de un motor en un comando: media aritmética de todas las duraciones de `results.json` de ese comando (todas las consultas, todas las iteraciones).

### 7.2 Tabla comparativa

Markdown con una fila por (comando, etiqueta principal) — siete comandos × `term`, `intersection`, `union`, `phrase`, `intersection_union`, `negated`, `two-phase-critic` — y columnas `command`, `tag`, `lince`, `tantivy-0.26`, `lucene-10.4.0` (latencia media en µs) más las dos razones. Ninguna celda vacía.

### 7.3 Métricas

`metrics.json`: `num_docs`, `index_seconds` (tiempo de pared de `time -v`), `index_bytes` (suma de tamaños de `idx/`, como `du -sb`), `index_rss_kb`, `serve_rss_kb`, todos números positivos.

### 7.4 Conclusión permitida por medición

- `COUNT` y `*_COUNT`, con conteos iguales: **equivalente** (mismo contrato); la diferencia de latencia es real para esta máquina y esta corrida.
- `TOP_10`, `TOP_100`, `TOP_1000`: **comparable** (misma pregunta; el top-k puede diferir y Lucene puntúa con otros parámetros); la diferencia es un costo, nunca un «más rápido».
- Ninguna conclusión de una sola corrida se presenta como ventaja general (regla del README del tablero). Las cifras del tablero en AWS no se usan como referencia.

## 8. Fases del producto

1. **K1 — Motor correcto en subconjunto**: índice, consulta, BM25, protocolo y herramientas de medición; conteos iguales a las referencias sobre `dev`.
2. **K2 — Corpus completo y rendimiento**: indexado paralelo con memoria acotada, poda block-max, conteo con bitsets; corrida completa de `make bench`, tabla y métricas.
3. **K3 — Publicación**: resultados en el README, repositorio público y pull request al tablero.

## 9. Decisiones cerradas

**D01. Lenguaje y toolchain.**
Rust estable, edición 2024 (rustc 1.98.1 en la máquina; el runner de CI trae 1.100.1); el motor solo depende de `serde_json` 1 y `memmap2` 0.9, con `Cargo.lock` versionado.
Razón: el tablero ya compila Rust con Cargo para Tantivy, no requiere sudo, da control de memoria y SIMD por autovectorización; las dos crates no son motores de búsqueda.

**D02. Formato del índice en disco.**
Segmento único con diccionario ordenado de registros fijos, posteos y posiciones en bloques de 128, normas de un byte e ids de documento (§5).
Razón: la búsqueda binaria sobre mmap evita cargar el vocabulario de millones de términos y el índice es de solo lectura.

**D03. Compresión de posteos y posiciones.**
FOR (empaquetado de bits con ancho por bloque) en bloques de 128 para deltas de doc id, frecuencias y deltas de posición; cola en VByte; sin bitsets en disco.
Razón: es el esquema de Tantivy (FOR-delta, bloques de 128), decodifica rápido con autovectorización y es simple de verificar; los bitsets se construyen en consulta (D06).

**D04. Saltos y tamaño de bloque.**
Un nivel de saltos, una cabecera por bloque de 128 documentos con último doc id, largo, desplazamiento de posiciones y cota block-max `f32` exacta.
Razón: Tantivy usa un nivel cada 128; Lucene bajó a dos niveles y ganó velocidad; un nivel basta para un solo campo y cada cabecera sirve a la vez para saltar y para podar.

**D05. Estrategia top-k.**
Block-Max WAND para disyunciones, block-max AND para conjunciones (MUST) con las SHOULD sumadas por avance, salto por bloques para un término; las consultas de solo palabras vacías no tienen caso especial.
Razón: es lo que usa Tantivy, la referencia del top-k; la única consulta de solo palabras vacías del tablero es `the`, de un término, donde la poda por bloque basta.

**D06. COUNT y TOP_k_COUNT.**
COUNT de disyunciones con ventanas de 4 096 documentos como bitset y popcount; de conjunciones, intersección con saltos sin decodificar frecuencias; TOP_k_COUNT con evaluación exhaustiva puntuada y montículo de k.
Razón: popcount por ventanas es lo que da ventaja a Tantivy y Lucene en COUNT; TOP_k_COUNT necesita visitar todos los documentos, así que la poda no aplica.

**D07. Frases y frases dentro de intersecciones (two-phase-critic).**
Evaluación en dos fases: aproximación por intersección de los documentos de todos los términos (empezando por el de menor df) y verificación por intersección de arreglos de posiciones desplazados; en `+"a b" +c` la verificación de frase corre solo cuando el documento ya casó con todas las demás cláusulas MUST.
Razón: verificar posiciones es lo caro; así se verifica el mínimo de documentos, como Tantivy y Lucene.

**D08. Reordenamiento de documentos.**
No se reordena: doc id = orden de línea del corpus.
Razón: el protocolo solo transmite conteos, la comparación se hace contra Tantivy y Lucene sin `-bp`, y el orden fijo da determinismo y ahorra el costo de la bisección recursiva.

**D09. Segmentos y mezcla.**
Segmentos temporales por rangos contiguos de documentos con presupuesto total de 2 GiB en memoria; mezcla final en flujo, término por término y bloque a bloque, a un único segmento; los temporales se borran.
Razón: como los rangos son contiguos, la mezcla es concatenación con desplazamiento y no necesita cargar ninguna lista entera; deja margen bajo el umbral de 6 GiB.

**D10. mmap y caché.**
Todo el índice se lee con mmap de solo lectura (`memmap2`), sin caché propia, sin `madvise` ni páginas grandes.
Razón: el tablero mide en caliente con los datos en la caché de páginas; Tantivy y Lucene también leen por mmap.

**D11. Paralelismo en el indexado.**
Hasta 6 hilos construyen segmentos en paralelo (uno por núcleo físico del Ryzen 5 5600G); un hilo lee stdin; la consulta es de un hilo.
Razón: 6 núcleos físicos; el tablero mide consulta de un hilo.

**D12. SIMD.**
Compilación con `-C target-cpu=native` (AVX2, BMI2, POPCNT presentes; AVX-512 ausente [hecho, `/proc/cpuinfo`]) y autovectorización de LLVM; sin intrínsecos escritos a mano.
Razón: es lo que hace Tantivy y mantiene el código portable y verificable.

**D13. Parser de consultas.**
Parser propio de la gramática de §4.2; lo demás responde `UNSUPPORTED`.
Razón: cubre el 100 % de `queries.txt` (solo `a-z`, espacio, `"`, `+`, `-`) sin implementar todo el lenguaje de Lucene.

**D14. Subconjunto de desarrollo.**
Las primeras 100 000 líneas de `corpus.json` (`.work/dev`).
Razón: indexa en minutos para los tres motores, conserva el formato real y permite comparar conteos y top-10 antes del corpus completo.

**D15. Orden de fases.**
K1 corrección sobre `dev`, K2 corpus completo y rendimiento, K3 publicación (§8).
Razón: un error de semántica cuesta poco de encontrar en `dev`; el rendimiento solo se mide con el corpus completo; publicar exige tener resultados.

**D16. Umbrales numéricos.**
Los de §7.1.
Razón: las referencias dan 0 diferencias de conteo entre sí, así que 3 exclusiones solo cubren casos raros; con la misma fórmula y normas que Tantivy el top-10 solo debería diferir por empates y redondeo; 3.0 pone a lince en el mismo orden de magnitud sin exigir paridad con motores de años; los picos de RSS dejan memoria para el sistema y la caché de páginas en 14 GiB.

**D17. Salida de depuración y referencia de Tantivy.**
`lince-debug` y `tools/tantivy-topk` con el formato de §3.3; `tantivy-topk` usa `tantivy = "=0.26.0"` con un `Cargo.lock` partido del del adaptador del tablero y el mismo `QueryParser` sobre el campo `text` con `TokenizerManager::default()`; toma los 10 mejores con `TopDocs::with_limit(10).order_by_score()` y los reordena por puntuación descendente y `DocAddress` ascendente; una consulta que el parser rechaza sale sin resultados.
Razón: el protocolo solo transmite conteos y el adaptador de Tantivy no imprime ids; comparar por url evita depender de los ids internos.

**D18. Instalación de Java, CMake y compiladores.**
Sin sudo: Rust y Cargo ya están en la máquina; JDK Temurin 21.0.8+9 portable en `.work/jdk` (la versión del `RUNNING.md` del tablero), verificado por sha256; CMake no se instala.
Razón: Lucene 10.4.0 exige Java 21 y la máquina tiene 17; CMake solo lo usaría PISA (D19).

**D19. PISA como tercera referencia.**
No se incluye.
Razón: los criterios piden Tantivy y Lucene, PISA requiere CMake (no instalado) y alarga cada corrida.

**D20. Licencia.**
MIT.
Razón: es la licencia del tablero, así que la carpeta `engines/lince` entra sin conflicto, y es OSI.

**D21. Contenido y momento del pull request.**
En K3, después de la corrida completa: un fork de `quickwit-oss/search-benchmark-game` con una rama que solo agrega `engines/lince/` (sin `idx/` ni `target/`), con título «Add lince engine» y un cuerpo que describe el motor, la máquina, las razones de latencia con su conclusión permitida (§7.4) y que el código se escribió con asistencia de IA. Las respuestas a la revisión de los mantenedores quedan fuera del plan y las decide César.
Razón: el PR solo tiene sentido con resultados medidos; declarar la autoría asistida evita un conflicto con una política no documentada.

**D22. Hueco: revisión, plazos, CLA, edad y política de IA del tablero.**
Se tratan como no documentados [hecho: ni CONTRIBUTE.md ni el README los mencionan]; el criterio es un PR abierto, no aceptado, y el PR declara la asistencia de IA.
Razón: no hay fuente que los fije y la aceptación depende de terceros.

**D23. Hueco: latencias actuales del tablero.**
Obtenidas del `results.json` del tablero en la revisión fijada: media de medianas en COUNT de 769 µs (tantivy-0.26) y 722 µs (lucene-10.4.0) sobre 962 consultas, en AWS; no se usan como referencia.
Razón: la comparación vale solo en la misma máquina y la misma corrida.

**D24. Hueco: tamaño del corpus y número de documentos.**
El archivo comprimido mide 2 515 058 275 bytes [hecho, `Content-Length`]; el número exacto de documentos se toma de `metrics.json` (`num_docs`) tras el primer indexado completo.
Razón: solo se conoce tras descargar y transformar.

**D25. Hueco: tamaño de los índices de referencia y si caben en caché.**
Se mide con `du -sb` en K2; `make bench` corre motor por motor, así que basta que cada índice quepa por separado.
Razón: no hay fuente con la cifra.

**D26. Hueco: consultas por etiqueta.**
962 consultas: union 301, intersection 300, phrase 300, intersection_union 40, negated 19, term 1, two-phase-critic 1 [hecho].
Razón: contado en `queries.txt` de la revisión fijada.

**D27. Hueco: apóstrofos y conteos entre referencias.**
No aplica: corpus y consultas solo tienen `[a-z ]` y signos de consulta; el `results.json` publicado da 0 diferencias de COUNT entre tantivy-0.26 y lucene-10.4.0 [hecho]. Las diferencias locales se miden en cada corrida.
Razón: `corpus_transform.py` elimina toda no letra.

**D28. Hueco: ruido de medición sin aislamiento de CPU.**
No se aísla CPU ni se fija el gobernador (requiere root); se usan `WARMUP_TIME=60` y `NUM_ITER=10` del tablero y la conclusión se limita a una corrida.
Razón: el umbral 3.0 es holgado frente al ruido y no se hacen afirmaciones finas de velocidad.

**D29. Hueco: aceptación de motores nuevos.**
No se puede asegurar; el objetivo verificable es el PR abierto.
Razón: lo deciden los mantenedores.

**D30. Parámetros de BM25.**
`k1 = 1.2`, `b = 0.75`, con el factor `(k1 + 1)` (§4.3).
Razón: son los de Tantivy 0.26 y los de `BM25Similarity()` por defecto de Lucene; el adaptador de Lucene del tablero usa 0.9/0.4, que se documenta como diferencia.

**D31. Normas y estadísticas.**
`SmallFloat.intToByte4` para la longitud, `avgdl = total_tokens / N`, `N` = todos los documentos.
Razón: la tabla es idéntica a la de Tantivy (verificado) y así las puntuaciones coinciden con la referencia del top-k.

**D32. Tokenización.**
La de §4.1.
Razón: replica el StandardTokenizer de Lucene en el texto del tablero y documenta la única diferencia con Tantivy (tokens largos).

**D33. Respuesta de TOP_k.**
`1`.
Razón: es lo que imprimen los adaptadores de Tantivy y Lucene.

**D34. Carpeta del motor autocontenida.**
`engines/lince/` contiene todo lo que necesita el tablero y se copia tal cual al clon y al PR.
Razón: el mismo árbol se mide localmente y se propone, sin diferencias entre lo medido y lo enviado.

**D35. Área de trabajo y clones.**
`.work/dev` y `.work/full`, cada uno con su clon del tablero en la revisión fijada, su `corpus.json` y sus índices.
Razón: los índices de cada corpus conviven sin reindexar las referencias al cambiar de corpus.

**D36. Estadística de latencia.**
Media aritmética de todas las duraciones por comando (§7.1).
Razón: es la «media de las duraciones» que pide la idea y se calcula igual para los tres motores.

**D37. Lista de diferencias documentadas.**
Sección `## Documented count differences` del README del motor, un elemento por consulta con la forma ``- `<consulta>`: <motivo>``; sin elementos si no hay diferencias.
Razón: la lista se lee mecánicamente para excluir esas consultas y contarlas contra el umbral.

**D38. Idioma del README del motor.**
Inglés.
Razón: va en el PR a un repositorio en inglés; el resto de la documentación es en español (contradicción resuelta, ver §10).

**D39. Repositorio remoto.**
`github.com/CesarManzoCode/lince`, privado hasta K3 y público en K3.
Razón: la idea fija el nombre y el usuario; publicar el historial antes de tener resultados no aporta.

**D40. CI.**
`.github/workflows/ci.yml` en `ubuntu-24.04` con `actions/checkout@v7` y `make check`.
Razón: el runner trae Rust, rustfmt, Python 3 y make; el CI corre el mismo comando que el chequeo local.

**D41. Comando único de chequeo.**
`make check`: `cargo fmt --check` y `cargo test` de `engines/lince` y `tools/tantivy-topk` si existen, y `python3 -m unittest discover -s tests -t .` si existe `tests/`.
Razón: formato y pruebas en una entrada; sale con 0 cuando todavía no hay producto.

**D42. Conclusiones permitidas.**
Las de §7.4.
Razón: el README del tablero pide comunicación razonable y el método exige declararlas antes de medir.

**D43. Desempate del top-k.**
A igual puntuación gana el id interno menor.
Razón: es determinista y no cambia conteos; el solapamiento compara conjuntos.

**D44. Disposición de bytes del índice.**
Archivos `meta.bin`, `terms.bin`, `dict.bin` (registros de 40 bytes: desplazamiento `u64` y largo `u32` del término, `df` `u32`, desplazamientos `u64` de posteos y posiciones, cota del término `f32`, `u32` reservado), `postings.bin`, `positions.bin`, `norms.bin`, `urls.bin` y `urls.off` (`N + 1` desplazamientos `u64`). Cada bloque de posteo es una cabecera de 20 bytes (último doc id `u32`, largo de datos `u32`, desplazamiento absoluto de posiciones `u64`, cota block-max `f32`) seguida de los deltas de doc id (el primero respecto del último doc id del bloque anterior, o de 0) y de `tf - 1`; ambos en FOR si el bloque tiene 128 documentos y en VByte si es el último incompleto. Las posiciones de cada bloque de posteo forman su propio flujo (bloques FOR de 128 valores y cola VByte), de modo que la cabecera apunta al inicio de un flujo decodificable sin estado previo. El detalle vive en `engines/lince/src/index/mod.rs`.
Razón: §5 fija el contenido pero no los anchos ni el orden; cabeceras intercaladas con los datos permiten saltar bloque a bloque leyendo solo 20 bytes, y flujos de posiciones por bloque evitan un segundo índice de saltos para posiciones.

**D45. Segmentos temporales y mezcla.**
El presupuesto de memoria se estima con la capacidad de los vectores de posteo y un costo fijo por término; al superarlo, tras el documento en curso, los términos se ordenan por bytes y se vuelcan a un segmento temporal `.tmp` (VByte: término, `df`, delta de doc id, `tf`, deltas de posición). La mezcla corre siempre, incluso con un solo segmento, y los temporales se borran al final; `meta.bin` se escribe al último. Las normas (un byte por documento) quedan en memoria durante la mezcla; la longitud y la url de cada documento pasan por un archivo temporal de su rango (D49) y se copian en flujo a `norms.bin`, `urls.bin` y `urls.off`.
Razón: con el mismo camino de escritura el índice final no depende del presupuesto (es idéntico byte a byte con uno o muchos segmentos), y la cota block-max necesita `N`, `avgdl` y `df` finales, que solo se conocen tras leer todo el corpus.

**D46. Evaluación de consultas en K1.**
Cada nodo es un iterador con `doc`, `next`, `advance`, `matches`, `score` y `cost` (`engines/lince/src/search/`): término, frase (aproximación por intersección de sus términos de menor a mayor `df` y verificación de posiciones), conjunción (salto por `advance` en orden de costo y después las verificaciones de dos fases), disyunción exacta, MUST con SHOULD que solo suman y exclusión. Una hoja con un término ausente del diccionario no casa: si es MUST vacía la consulta; si es SHOULD o MUST_NOT se descarta. `COUNT` omite las SHOULD cuando hay MUST. La puntuación es la suma en `f32` de las MUST en orden de cláusula más la suma de las SHOULD que casan en orden de cláusula; en K1 los recolectores son exhaustivos.
Razón: el orden de suma fijo hace reproducibles las puntuaciones exactas en la prueba de fuerza bruta; un orden de suma distinto al de Tantivy no cambia conteos y solo puede cambiar el último bit de una puntuación [hipótesis: su efecto en el top-10 se mide con el solapamiento de §7.1]; la poda block-max y los bitsets de K2 entran como otros iteradores y recolectores sobre la misma interfaz.

**D47. Lectura de líneas en `lince-serve`.**
Se lee por bytes hasta `\n` y se quita un `\r` final; una línea que no es UTF-8 responde `UNSUPPORTED`; un índice que no abre termina con error en stderr sin escribir en stdout.
Razón: el protocolo exige una línea por línea de entrada (§3.2) y una línea mal codificada no debe cortar la corrida.

**D48. Detalles de `tools/bench.py`.**
El clon se hace con `git clone` y `git checkout` de la revisión fijada, sin submódulos. `setup --corpus dev` asegura antes el clon y el `corpus.json` de `full` (`make corpus` con `CORPUS` apuntando a un temporal que se renombra al terminar) y copia sus primeras 100 000 líneas. La copia del motor usa `git ls-files engines/lince`, borra lo demás del destino y conserva `idx/` y `target/`. El JDK se descarga en `.work/downloads/`, se verifica su sha256, se extrae en `.work/jdk-21.0.8+9` y `.work/jdk` es un enlace simbólico a ese directorio. Sin la marca `refs-indexed` se borra `idx/` de `tantivy-0.26` y `lucene-10.4.0` antes de indexarlos. `bench` pasa por línea de comandos `COMMANDS="COUNT TOP_10 TOP_100 TOP_1000 TOP_10_COUNT TOP_100_COUNT TOP_1000_COUNT"` y muestrea cada 0.2 s `VmHWM` de `/proc/<pid>/status` de los procesos con `comm` igual a `lince-serve`; `serve-rss.txt` contiene el máximo en kB. Cada paso fallido termina con código 1 y su nombre en stderr.
Razón: el objetivo `idx` de Tantivy no reindexa si el directorio existe; un `corpus.json` a medio descargar no debe pasar por completo; el muestreo periódico basta porque `VmHWM` es monótono y el error es a lo sumo el crecimiento del último intervalo [hipótesis: despreciable frente al umbral de 8 GiB].

**D49. Indexado paralelo.**
El hilo que llama a `index_jsonl` lee stdin y arma lotes de líneas consecutivas; cada lote es un rango contiguo de doc ids que un solo hilo trabajador (hasta `MAX_INDEX_THREADS = 6`, sin pasar de `available_parallelism`) convierte en uno o más segmentos temporales y un archivo de documentos (longitud y url por documento). Al terminar, los rangos se ordenan por número de lote y la mezcla recorre sus segmentos en ese orden. El presupuesto total `B` (2 GiB por defecto) se reparte así: `B/4` para texto leído (el lote que el lector llena, a lo sumo dos veces `B/(8(T+1))` contando la holgura de capacidad, más los lotes enviados y aún no indexados, acotados por una compuerta de bytes que siempre deja pasar un lote si no hay ninguno retenido) y `3B/(4T)` de posteos por trabajador, con `T` el número de hilos. La mezcla usa un montículo por (término, segmento) y lee a lo sumo 64 segmentos a la vez; si hay más, los agrupa consecutivos en segmentos intermedios con el mismo formato. Un error de corpus informa la primera línea inválida: tras un fallo los trabajadores solo saltan rangos posteriores al menor rango fallido.
Razón: con rangos contiguos la mezcla sigue siendo concatenación con desplazamiento, así que el índice final es idéntico byte a byte con cualquier número de hilos y cualquier presupuesto (lo comprueba `engines/lince/tests/parallel.rs`); analizar JSON y tokenizar en los trabajadores deja al lector solo la lectura de bytes; el límite de 64 segmentos evita agotar descriptores de archivo con presupuestos pequeños. Que el pico de RSS con el corpus completo quede holgadamente bajo 6 GiB es [hipótesis]: la estimación de memoria no cuenta la fragmentación del asignador ni la tabla del `HashMap` más allá de un costo fijo por término, y se mide con `bench.py index --corpus full` (§7.1).

**D50. Poda del top-k.**
`TOP_10`, `TOP_100` y `TOP_1000` podan con el umbral del montículo (`engines/lince/src/search/pruning.rs`); `TOP_k_COUNT` es exhaustivo (D51) y las pruebas conservan la evaluación exhaustiva de D46 como referencia. Sin MUST: Block-Max WAND sobre las SHOULD (con una sola cláusula se reduce a saltar los bloques cuya cota no supera el umbral). Con MUST: block-max AND; las MUST conducen y saltan los rangos donde la suma de las cotas de bloque de todas las cláusulas, MUST y SHOULD, no supera el umbral; en un candidato las SHOULD aportan su cota de bloque hasta evaluarse. Las MUST_NOT se comprueban solo en los candidatos que sobreviven a las cotas. La cota de bloque de un término es la de la cabecera (D04), leída por un lector de cabeceras propio que no decodifica; si el lector ya pasó del documento pedido se usa la cota del término. La frase no tiene cotas de bloque: su cota es `idf · (k1 + 1)` con el idf sumado, válida en `f32` porque `tf / (tf + k1 · (…))` redondeado no pasa de 1. Como los documentos se visitan en orden creciente y el id menor gana el empate (D43), un documento entra solo si su puntuación supera estrictamente el umbral, así que un rango cuya cota es igual al umbral se descarta. Con una sola cláusula la cota es exacta; con `n` cláusulas la suma de cotas se multiplica por `1 + (n + 8) · 2^-20` antes de comparar.
Razón: es lo que usa Tantivy, la referencia del top-k (D05). La cota de bloque es el máximo exacto de las puntuaciones `f32` (misma `Bm25` al indexar y al consultar) y el redondeo es monótono, pero la puntuación y la suma de cotas se suman en órdenes distintos, con hasta `n - 1` redondeos de error relativo `2^-24` cada una; su cociente queda bajo `1 + n · 2^-22`, muy por debajo del margen, y así ningún documento que entraría al montículo se descarta: ids, puntuaciones y orden son los de la evaluación exhaustiva (lo comprueba `engines/lince/tests/pruning.rs`). Acotar la frase por las cotas de bloque de sus términos exigiría alinear bloques de varias listas; la cota constante es la más simple correcta y deja la frase sin poda propia. Que la poda baste para los umbrales de latencia de §7.1 es [hipótesis] hasta la corrida completa.

**D51. Rutas rápidas de COUNT y TOP_k_COUNT.**
Viven en `engines/lince/src/search/counting.rs`, con hojas propias (término o frase) sin despacho dinámico y las mismas reglas de D46 para términos ausentes. Un término de `COUNT` usa un cursor que decodifica solo los doc ids de cada bloque (`Index::doc_postings`); las frases siempre decodifican frecuencias y posiciones. `COUNT` sin MUST: ventanas alineadas de 4 096 documentos (64 `u64`) que empiezan en la del menor documento pendiente, así que las ventanas sin documentos no se recorren; cada SHOULD hace OR de sus documentos de la ventana, las MUST_NOT llenan otro bitset en la misma ventana (una frase MUST_NOT verifica posiciones solo en los documentos aún marcados) y se resta con AND NOT antes del `count_ones`. `COUNT` con MUST: leapfrog con `advance` sobre las cabeceras de salto en orden de `df` ascendente (desempate por orden de cláusula), las frases entran con su aproximación; en cada documento alineado se comprueban primero las MUST_NOT exactas, después las frases MUST por costo y al final las MUST_NOT de frase; las SHOULD no se construyen. Un solo término sin MUST_NOT da su `df` sin recorrer la lista. `TOP_k_COUNT` sin MUST usa las mismas ventanas con un arreglo de 4 096 puntuaciones `f32` que cada SHOULD acumula en orden de cláusula, partiendo de `0.0`; con MUST, el mismo leapfrog puntúa cada documento que casa con las MUST en orden de cláusula más `0.0` y las SHOULD que casan en orden de cláusula. Un documento se ofrece al montículo solo si su puntuación supera el umbral (D43), y el conteo sale de la misma pasada. Las únicas asignaciones son por consulta (cursores, el arreglo de puntuaciones). Los bucles sobre ventanas completas (`fill`, AND NOT, `count_ones`) tienen límites fijos y sin saltos para que LLVM los vectorice con `-C target-cpu=native` (D12).
Razón: D06 y D07; sumar en el mismo orden que el árbol de iteradores da puntuaciones idénticas bit a bit, así que el top-k y el conteo son los de la evaluación exhaustiva (lo comprueba `engines/lince/tests/counting.rs` sobre cientos de consultas aleatorias con listas densas, dispersas y agrupadas). Que estas rutas basten para la razón de latencia ≤ 3.0 de §7.1 en `COUNT` y `TOP_k_COUNT` es [hipótesis] hasta la corrida completa; la vectorización no se ha verificado en el ensamblador.

**D52. Tabla y métricas de `tools/bench.py`.**
Una consulta entra en la fila de una etiqueta si esa etiqueta está en su lista `tags` (las etiquetas secundarias como `global` o `union:num_tokens_2` se ignoran); la celda es la media de §7.1 sobre todas las duraciones de esas consultas. Latencias en µs con un decimal y razones con dos. `table` falla si falta un comando o un motor, si una celda no tiene duraciones o si la media de una referencia es 0. `metrics` lee `N` de los bytes 12 a 20 de `meta.bin` (D44), suma con `lstat` el tamaño aparente de `idx/` y de cada entrada bajo él (lo que cuenta `du -sb`), convierte el tiempo de pared de `time -v` desde `m:ss.ss` o `h:mm:ss`, y falla si falta un dato o alguno no es positivo.
Razón: §7.2 y §7.3 fijan columnas y campos pero no la pertenencia por etiqueta, el redondeo ni el tratamiento de datos ausentes; fallar evita una celda vacía o una razón indefinida.

**D53. Decodificación perezosa de posteos y desempaquetado especializado.**
`PostingCursor` decodifica al moverse solo los doc ids del bloque; las frecuencias se decodifican con el primer `freq()` o `positions()` del bloque, y `positions()` decodifica solo los trozos de 128 valores del flujo de posiciones del bloque (o su cola VByte) que contienen al documento actual, saltando los anteriores por su byte de ancho (D44). `codec::unpack` copia los bytes empaquetados a un búfer con relleno de ceros y lee cada valor con una carga de 8 bytes, desplazamiento y máscara, en una especialización por ancho (1 a 32). El formato en disco no cambia.
Razón: la primera corrida completa de K2 dio razones de latencia de 3.17 (`TOP_10`) y 3.12 (`TOP_100`) frente a tantivy-0.26 y 3.62 (`TOP_10`) frente a lucene-10.4.0 [hecho, `check_k2`], por encima del umbral de §7.1; las frases y `+"the who" +uk` decodificaban las posiciones de los 128 documentos del bloque de un término frecuente para verificar uno solo, y el desempaquetado leía byte a byte con ancho variable. Las salidas del protocolo y de `lince-debug` sobre el corpus completo son idénticas byte a byte antes y después del cambio [hecho]; que las razones queden bajo 3.0 lo decide la corrida completa de `make bench` [hipótesis hasta entonces].

## 10. Contradicciones resueltas

- Idioma: la documentación del proyecto va en español, pero el README de `engines/lince` va en inglés porque es parte del PR al tablero (D38).
- BM25 «lo más cercano posible al de Lucene» frente a top-k igual a Tantivy: el adaptador de Lucene del tablero usa `k1 = 0.9, b = 0.4` y Tantivy `1.2, 0.75`; lince usa la fórmula de Lucene con los parámetros por defecto de Lucene, que son los de Tantivy (D30).
- La idea dice «en la máquina de César con 14 GiB de RAM» y el entorno dice 16 GB: `free` reporta 14 GiB totales [hecho]; los umbrales usan 14 GiB.
