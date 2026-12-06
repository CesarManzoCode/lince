# Changelog

Formato: una sección por versión, con los cambios y las decisiones que afectan al producto.

## [Sin publicar]

### Agregado

- Contrato del motor (`vault/CONTRACT.md`): protocolo del tablero, gramática de consulta, BM25 con `k1 = 1.2` y `b = 0.75`, formato de índice, herramientas de medición y umbrales fijados antes de medir.
- Investigación con revisiones fijadas del tablero, Tantivy 0.26.0 y Lucene 10.4.0 (`vault/RESEARCH.md`).
- Comando único de chequeo (`make check`), CI que lo corre y licencia MIT.
- Paquete Rust `engines/lince` con su Makefile, tokenizador (§4.1), parser de consultas (§4.2) y los binarios `lince-index`, `lince-serve` y `lince-debug` (aún mínimos).
