# lince

Motor de búsqueda de texto completo escrito desde cero en Rust: índice invertido, puntuación BM25, consultas booleanas, de frase y de los k mejores resultados. Se integra como `engines/lince` al tablero [search-benchmark-game](https://github.com/quickwit-oss/search-benchmark-game), indexa su corpus completo (Wikipedia en inglés) y se mide contra Tantivy 0.26 y Lucene 10.4.0 en la misma máquina y en la misma corrida.

Qué debe hacer el sistema y por qué está hecho así: [`vault/CONTRACT.md`](vault/CONTRACT.md). Fuentes con revisión fijada: [`vault/RESEARCH.md`](vault/RESEARCH.md). Lo que el proyecto no demuestra: [`LIMITATIONS.md`](LIMITATIONS.md).

## Estado

| Fase | Contenido | Estado |
|---|---|---|
| K0 | Fundación: contrato, investigación, CI y comando de chequeo | hecho |
| K1 | Motor correcto sobre un subconjunto de 100 000 artículos, con los mismos conteos que Tantivy y Lucene | Cerrada |
| K2 | Corpus completo, rendimiento, tabla comparativa y métricas | pendiente |
| K3 | Resultados publicados y pull request al tablero | pendiente |

## Uso

```sh
make check                      # formato y pruebas
make -C engines/lince compile   # binarios del motor
CORPUS=/ruta/a/corpus.json make -C engines/lince index
make -C engines/lince --no-print-directory serve   # protocolo del tablero por stdin/stdout
python3 tools/bench.py setup --corpus dev           # tablero, JDK portable y referencias en .work/
python3 tools/bench.py index --corpus dev           # indexa lince en el clon con /usr/bin/time -v
python3 tools/bench.py bench --corpus dev           # make bench con los siete comandos
python3 tools/bench.py topk --corpus dev            # 10 mejores de lince y de Tantivy
```

## Resultados

### K1: corrección sobre el subconjunto de desarrollo

Corpus `dev` (primeras 100 000 líneas del corpus del tablero), las 962 consultas de `queries.txt` y los siete comandos, con Tantivy 0.26 y Lucene 10.4.0 en la misma máquina (AMD Ryzen 5 5600G, 14 GiB) y en la misma corrida de `make bench`, cierre del 2026-12-06:

| Medida | Resultado |
|---|---|
| Respuestas `UNSUPPORTED` | 0 en los siete comandos |
| Etiquetas con respuesta entera | 7/7 |
| Diferencias de conteo con Tantivy 0.26 (COUNT y `*_COUNT`) | 0 |
| Diferencias de conteo con Lucene 10.4.0 (COUNT y `*_COUNT`) | 0 |
| Consultas excluidas por diferencias documentadas | 0 (umbral ≤ 3) |
| Solapamiento medio de top-10 con Tantivy | ≥ 0.95 (el registro solo guarda que pasa el umbral) |
| Consultas de negación y de frase | negación: conteo igual al de Tantivy y no mayor que sin los negados; frase: conteo no mayor que la intersección de sus términos |
| Dos indexados desde cero | listas de COUNT idénticas |
| Servicio sin red (`unshare -rn`) | responde todas las consultas de COUNT |

Estos resultados son de corrección. Las latencias y la memoria se miden y comparan en K2, sobre el corpus completo.

## Licencia

MIT, ver [`LICENSE`](LICENSE).
