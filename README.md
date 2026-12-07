# lince

Motor de búsqueda de texto completo escrito desde cero en Rust: índice invertido, puntuación BM25, consultas booleanas, de frase y de los k mejores resultados. Se integra como `engines/lince` al tablero [search-benchmark-game](https://github.com/quickwit-oss/search-benchmark-game), indexa su corpus completo (Wikipedia en inglés) y se mide contra Tantivy 0.26 y Lucene 10.4.0 en la misma máquina y en la misma corrida.

Qué debe hacer el sistema y por qué está hecho así: [`vault/CONTRACT.md`](vault/CONTRACT.md). Fuentes con revisión fijada: [`vault/RESEARCH.md`](vault/RESEARCH.md). Lo que el proyecto no demuestra: [`LIMITATIONS.md`](LIMITATIONS.md).

## Estado

| Fase | Contenido | Estado |
|---|---|---|
| K0 | Fundación: contrato, investigación, CI y comando de chequeo | hecho |
| K1 | Motor correcto sobre un subconjunto de 100 000 artículos, con los mismos conteos que Tantivy y Lucene | hecho |
| K2 | Corpus completo, rendimiento, tabla comparativa y métricas | hecho |
| K3 | Resultados publicados y pull request al tablero | Cerrada |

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

Corrida completa del 2026-12-06 en un AMD Ryzen 5 5600G con 14 GiB de RAM bajo Arch Linux, sin aislamiento de CPU: corpus completo del tablero, las 962 consultas de `queries.txt` y los siete comandos, con Tantivy 0.26 y Lucene 10.4.0 en la misma máquina y en la misma corrida de `make bench`, con `WARMUP_TIME=60` y `NUM_ITER=10`. Las salidas publicadas están en [`bench/results/`](bench/results/): [`metrics.json`](bench/results/metrics.json) y [`latency-table.md`](bench/results/latency-table.md) (latencia por comando y etiqueta, 49 filas).

| Medida | Resultado |
|---|---|
| Documentos indexados | 5 032 104 |
| Tiempo de indexado (`make index`, pared) | 135.79 s |
| Tamaño del índice (`du -sb` de `idx/`) | 3 463 936 825 bytes (3.23 GiB) |
| Pico de RSS del indexado | 1 211 016 kB (1.15 GiB; umbral 6 GiB) |
| Pico de RSS de `lince-serve` durante `make bench` | 668 336 kB (0.64 GiB; umbral 8 GiB) |
| Respuestas `UNSUPPORTED` | 0 en los siete comandos |
| Diferencias de conteo con Tantivy 0.26 (962 consultas × 7 comandos) | 0 |
| Diferencias de conteo con Lucene 10.4.0 (962 consultas × 7 comandos) | 0 |
| Diferencias de conteo documentadas (consultas excluidas) | 0 (umbral ≤ 3) |
| Solapamiento medio de top-10 con Tantivy 0.26 | 0.9936 (umbral ≥ 0.95) |
| Dos indexados desde cero | listas de COUNT idénticas |
| Servicio sin red (`unshare -rn`) | responde todas las consultas de COUNT |
| Corrida en frío | no se hizo (requiere sudo) |

Latencia media por comando (µs; media aritmética de todas las duraciones de `results.json` del comando, todas las consultas y todas las iteraciones) y razón lince / referencia (umbral ≤ 3.0; mayor que 1 significa que lince tardó más):

| Comando | lince | tantivy-0.26 | lucene-10.4.0 | lince / tantivy-0.26 | lince / lucene-10.4.0 |
|---|---:|---:|---:|---:|---:|
| COUNT | 1404.9 | 936.4 | 955.7 | 1.50 | 1.47 |
| TOP_10 | 1997.4 | 1066.0 | 951.4 | 1.87 | 2.10 |
| TOP_100 | 2523.0 | 1268.4 | 1313.9 | 1.99 | 1.92 |
| TOP_1000 | 3442.7 | 1789.2 | 1879.0 | 1.92 | 1.83 |
| TOP_10_COUNT | 2330.0 | 1936.1 | 3291.0 | 1.20 | 0.71 |
| TOP_100_COUNT | 2366.2 | 1966.9 | 3451.2 | 1.20 | 0.69 |
| TOP_1000_COUNT | 2452.2 | 2058.5 | 3577.5 | 1.19 | 0.69 |

Conclusión permitida por grupo de comandos (§7.4 del contrato):

- **`COUNT`, `TOP_10_COUNT`, `TOP_100_COUNT`, `TOP_1000_COUNT`**: con los 962 conteos iguales a los de las dos referencias, lince es **equivalente** (mismo contrato). En esta máquina y esta corrida lince tardó 1.50 veces lo de Tantivy 0.26 y 1.47 veces lo de Lucene 10.4.0 en `COUNT`; en los `*_COUNT` tardó entre 1.19 y 1.20 veces lo de Tantivy 0.26 y entre 0.69 y 0.71 veces lo de Lucene 10.4.0. La diferencia es real para esta máquina y esta corrida, no fuera de ellas.
- **`TOP_10`, `TOP_100`, `TOP_1000`**: lince es **comparable** (misma pregunta; el top-k puede diferir y el adaptador de Lucene puntúa con `k1 = 0.9, b = 0.4`). La diferencia es un costo: lince tardó entre 1.87 y 1.99 veces lo de Tantivy 0.26 y entre 1.83 y 2.10 veces lo de Lucene 10.4.0.

Es una sola corrida en una sola máquina: ninguna cifra es una afirmación general de velocidad ni se compara con las del tablero en AWS. Las etiquetas donde lince queda más lejos de las referencias están en [`LIMITATIONS.md`](LIMITATIONS.md).

### K3: publicación

Cierre del 2026-12-06. No hay corrida nueva: se publican las cifras de la corrida completa de K2.

| Medida | Resultado |
|---|---|
| `bench/results/latency-table.md` y `bench/results/metrics.json` | idénticos a los de la corrida completa medida |
| Repositorio `CesarManzoCode/lince` | público |
| Pull request al tablero | [#101](https://github.com/quickwit-oss/search-benchmark-game/pull/101), «Add lince engine»: un commit sobre la revisión fijada `4c3b748` que agrega solo los 27 archivos de `engines/lince`, idénticos byte a byte a los de este repositorio al cierre |
| Corrida en frío | no se hizo (requiere sudo) |

La aceptación del pull request depende de los mantenedores del tablero.

## Licencia

MIT, ver [`LICENSE`](LICENSE).
