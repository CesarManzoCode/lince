# lince

Motor de búsqueda de texto completo escrito desde cero en Rust: índice invertido, puntuación BM25, consultas booleanas, de frase y de los k mejores resultados. Se integra como `engines/lince` al tablero [search-benchmark-game](https://github.com/quickwit-oss/search-benchmark-game), indexa su corpus completo (Wikipedia en inglés) y se mide contra Tantivy 0.26 y Lucene 10.4.0 en la misma máquina y en la misma corrida.

Qué debe hacer el sistema y por qué está hecho así: [`vault/CONTRACT.md`](vault/CONTRACT.md). Fuentes con revisión fijada: [`vault/RESEARCH.md`](vault/RESEARCH.md). Lo que el proyecto no demuestra: [`LIMITATIONS.md`](LIMITATIONS.md).

## Estado

| Fase | Contenido | Estado |
|---|---|---|
| K0 | Fundación: contrato, investigación, CI y comando de chequeo | hecho |
| K1 | Motor correcto sobre un subconjunto de 100 000 artículos, con los mismos conteos que Tantivy y Lucene | Cerrada |
| K2 | Corpus completo, rendimiento, tabla comparativa y métricas | Cerrada |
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
python3 tools/bench.py table --corpus full           # tabla de latencia por comando y etiqueta
python3 tools/bench.py metrics --corpus full         # tiempo, tamaño y memoria del indexado y del servicio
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

### K2: corpus completo y rendimiento

Corpus completo del tablero, las 962 consultas de `queries.txt` y los siete comandos, con Tantivy 0.26 y Lucene 10.4.0 en la misma máquina (AMD Ryzen 5 5600G, 14 GiB) y en la misma corrida de `make bench`, con `WARMUP_TIME=60` y `NUM_ITER=10`, cierre del 2026-12-06:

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
| Pico de RSS del indexado | ≤ 6 GiB (el registro solo guarda que pasa el umbral) |
| Pico de RSS de `lince-serve` durante `make bench` | ≤ 8 GiB (el registro solo guarda que pasa el umbral) |
| Corrida en frío | no se hizo (requiere sudo) |

Razón de latencia media (lince / referencia; media de todas las duraciones de `results.json` del comando, umbral ≤ 3.0):

| Comando | lince / tantivy-0.26 | lince / lucene-10.4.0 |
|---|---:|---:|
| COUNT | 1.50 | 1.47 |
| TOP_10 | 1.87 | 2.10 |
| TOP_100 | 1.99 | 1.92 |
| TOP_1000 | 1.92 | 1.83 |
| TOP_10_COUNT, TOP_100_COUNT, TOP_1000_COUNT | ≤ 3.0 (el registro solo guarda que pasa el umbral) | ≤ 3.0 (el registro solo guarda que pasa el umbral) |

Una razón mayor que 1 significa que lince tardó más que la referencia. Con conteos iguales, COUNT y `*_COUNT` son equivalentes y la diferencia es real para esta máquina y esta corrida; `TOP_10`, `TOP_100` y `TOP_1000` son comparables y la diferencia es un costo. Es una sola corrida: no es una afirmación general de velocidad (ver [`LIMITATIONS.md`](LIMITATIONS.md)).

## Licencia

MIT, ver [`LICENSE`](LICENSE).
