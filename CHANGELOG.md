# Changelog

Formato: una sección por versión, con los cambios y las decisiones que afectan al producto.

## 0.1.0 (2026-12-06)

Primera versión publicada de lince: un motor de búsqueda de texto completo que se integra como `engines/lince` a search-benchmark-game e indexa y responde su corpus completo.

### Agregado

- Indexado del corpus completo del tablero (5 032 104 artículos de Wikipedia en inglés) en un índice de un solo segmento, con memoria acotada y resultado determinista.
- Respuesta a los siete comandos del tablero (`COUNT`, `TOP_10`, `TOP_100`, `TOP_1000` y sus variantes `_COUNT`) sobre términos, frases, intersecciones, uniones y exclusiones, con puntuación BM25 y los mismos conteos que Tantivy 0.26 y Lucene 10.4.0.
- Resultados publicados de la corrida completa en `bench/results/`: latencia media por comando y etiqueta frente a Tantivy 0.26 y Lucene 10.4.0, y documentos, tiempo, tamaño y memoria del indexado y del servicio.

### Publicado

- Repositorio público en https://github.com/CesarManzoCode/lince y [pull request #101](https://github.com/quickwit-oss/search-benchmark-game/pull/101) a quickwit-oss/search-benchmark-game, que agrega solo `engines/lince/` y declara que el código se escribió con asistencia de IA. Está abierto; su aceptación depende de los mantenedores del tablero.

### Resultado

- En una corrida en un AMD Ryzen 5 5600G con 14 GiB: conteos iguales a las dos referencias en las 962 consultas y los siete comandos, sin diferencias documentadas; solapamiento medio de top-10 con Tantivy 0.26 de 0.9936; razón de latencia por comando entre 0.69 y 2.10 frente a las referencias, dentro del umbral de 3.0; indexado en 135.79 s con un pico de 1.15 GiB y servicio con un pico de 0.64 GiB. Es una sola corrida en una sola máquina, no una afirmación general de velocidad.

## K3 — Publicación (2026-12-06)

### Agregado

- Resultados de la corrida completa en `bench/results/` y en el README: documentos, tiempo, tamaño y memoria del indexado y del servicio, conteos, solapamiento de top-10 y latencia por comando frente a Tantivy 0.26 y Lucene 10.4.0, con la conclusión permitida de cada grupo de comandos.
- Sección «Results» en el README del motor, en inglés, con la corrida, la máquina y las razones de latencia por comando.

### Publicado

- Repositorio público y pull request #101 a quickwit-oss/search-benchmark-game con `engines/lince` tal como está en este repositorio.

### Resultado

- Los archivos publicados son idénticos a los de la corrida completa medida; no hubo corrida nueva, así que las cifras son las de una sola corrida en una sola máquina. La corrida en frío no se hizo por falta de sudo.

## K2 — Corpus completo y rendimiento (2026-12-06)

### Agregado

- Indexado en paralelo con hasta 6 hilos y un presupuesto total de memoria de 2 GiB; el índice resultante es idéntico byte a byte con cualquier número de hilos y cualquier presupuesto.
- Poda de `TOP_10`, `TOP_100` y `TOP_1000` con Block-Max WAND en uniones y block-max AND en intersecciones, con los mismos resultados que la evaluación exhaustiva.
- `COUNT` por ventanas de 4 096 documentos como bitsets en uniones e intersección por saltos sin decodificar frecuencias; `TOP_k_COUNT` puntúa y cuenta en una sola pasada.
- `tools/bench.py table` y `tools/bench.py metrics`: tabla de latencia media por comando y etiqueta frente a Tantivy 0.26 y Lucene 10.4.0, y archivo con documentos, tiempo, tamaño y memoria del indexado y del servicio.

### Cambiado

- Las frecuencias y posiciones de cada bloque se decodifican solo cuando una consulta las pide, y el desempaquetado de bits tiene una versión por ancho. El formato del índice no cambia.

### Resultado

- Sobre el corpus completo del tablero y las 962 consultas: 0 respuestas `UNSUPPORTED` y conteos iguales a Tantivy 0.26 y Lucene 10.4.0 en todos los comandos de conteo, sin consultas excluidas; solapamiento medio de top-10 con Tantivy de al menos 0.95; indexado determinista.
- Razón de latencia media frente a Tantivy 0.26 y Lucene 10.4.0 de a lo sumo 3.0 en los siete comandos, en una corrida en la misma máquina (por ejemplo, `TOP_10`: 1.87 y 2.10; `COUNT`: 1.50 y 1.47). La primera corrida completa superó el umbral en `TOP_10` y `TOP_100`; el cambio de decodificación lo corrigió.
- Pico de memoria del indexado por debajo de 6 GiB y del servicio por debajo de 8 GiB.

## K1 — Motor correcto en el subconjunto de desarrollo (2026-12-06)

### Agregado

- Motor `engines/lince` en Rust que se integra al tablero: `make compile`, `make index` y `make serve` construyen, indexan y responden el protocolo con los siete comandos (`COUNT`, `TOP_10`, `TOP_100`, `TOP_1000` y sus variantes `_COUNT`).
- Consultas de término, frase, intersección (`+`), unión y exclusión (`-`), con puntuación BM25 (`k1 = 1.2`, `b = 0.75`) y los k mejores resultados; la sintaxis fuera de esa gramática responde `UNSUPPORTED`.
- Índice en disco de un solo segmento (posteos y posiciones comprimidos en bloques de 128 con cotas block-max), construido por segmentos con memoria acotada y leído por mmap.
- `lince-debug` y `tools/tantivy-topk` para comparar los 10 mejores de lince con los de Tantivy 0.26.0.
- `tools/bench.py` para preparar el tablero, indexar, correr `make bench` y extraer los 10 mejores, sin sudo y con todo bajo `.work/`.
- README del motor en inglés con tokenización, puntuación, diferencias con Lucene y diferencias de conteo documentadas (ninguna).

### Resultado

- Sobre las primeras 100 000 líneas del corpus y las 962 consultas del tablero: 0 respuestas `UNSUPPORTED` y conteos iguales a Tantivy 0.26 y Lucene 10.4.0 en todos los comandos de conteo, sin consultas excluidas; solapamiento medio de top-10 con Tantivy de al menos 0.95; indexado determinista.

## K0 — Fundación

### Agregado

- Contrato del motor (`vault/CONTRACT.md`): protocolo del tablero, gramática de consulta, BM25 con `k1 = 1.2` y `b = 0.75`, formato de índice, herramientas de medición y umbrales fijados antes de medir.
- Investigación con revisiones fijadas del tablero, Tantivy 0.26.0 y Lucene 10.4.0 (`vault/RESEARCH.md`).
- Comando único de chequeo (`make check`), CI que lo corre y licencia MIT.
