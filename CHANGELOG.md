# Changelog

Formato: una sección por versión, con los cambios y las decisiones que afectan al producto.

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
