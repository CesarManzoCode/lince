# lince

Motor de búsqueda de texto completo escrito desde cero en Rust: índice invertido, puntuación BM25, consultas booleanas, de frase y de los k mejores resultados. Se integra como `engines/lince` al tablero [search-benchmark-game](https://github.com/quickwit-oss/search-benchmark-game), indexa su corpus completo (Wikipedia en inglés) y se mide contra Tantivy 0.26 y Lucene 10.4.0 en la misma máquina y en la misma corrida.

Qué debe hacer el sistema y por qué está hecho así: [`vault/CONTRACT.md`](vault/CONTRACT.md). Fuentes con revisión fijada: [`vault/RESEARCH.md`](vault/RESEARCH.md). Lo que el proyecto no demuestra: [`LIMITATIONS.md`](LIMITATIONS.md).

## Estado

| Fase | Contenido | Estado |
|---|---|---|
| K0 | Fundación: contrato, investigación, CI y comando de chequeo | hecho |
| K1 | Motor correcto sobre un subconjunto de 100 000 artículos, con los mismos conteos que Tantivy y Lucene | pendiente |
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

Todavía no hay mediciones. Se publicarán aquí con la máquina, la corrida y la conclusión permitida de cada comparación.

## Licencia

MIT, ver [`LICENSE`](LICENSE).
