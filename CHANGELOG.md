# Changelog

Formato: una sección por versión, con los cambios y las decisiones que afectan al producto.

## [Sin publicar]

### Agregado

- Contrato del motor (`vault/CONTRACT.md`): protocolo del tablero, gramática de consulta, BM25 con `k1 = 1.2` y `b = 0.75`, formato de índice, herramientas de medición y umbrales fijados antes de medir.
- Investigación con revisiones fijadas del tablero, Tantivy 0.26.0 y Lucene 10.4.0 (`vault/RESEARCH.md`).
- Comando único de chequeo (`make check`), CI que lo corre y licencia MIT.
- Paquete Rust `engines/lince` con su Makefile, tokenizador (§4.1), parser de consultas (§4.2) y los binarios `lince-index`, `lince-serve` y `lince-debug` (aún mínimos).
- Formato de índice (§5, D44), codificación FOR y VByte, normas `SmallFloat` y BM25 en `f32` (módulo `scoring`), indexador por segmentos con mezcla en flujo y cotas block-max (D45), lector por mmap con cursor de posteo; `lince-index` construye el índice desde el JSONL del corpus.
- Evaluación de consultas (D46): término, frase en dos fases, conjunción con saltos, disyunción, MUST con SHOULD y exclusión; recolectores de conteo, top-k con montículo (desempate D43) y top-k más conteo. `lince-serve` responde el protocolo de §3.2 y `lince-debug` escribe los 10 mejores de §3.3.
- `tools/bench.py` con los subcomandos `setup`, `index`, `bench` y `topk` (§6, D48), con sus pruebas en `tests/`; `tools/tantivy-topk` imprime los 10 mejores de Tantivy 0.26.0 en el formato de §3.3 (D17); README en inglés y `details.json` de `engines/lince`.
