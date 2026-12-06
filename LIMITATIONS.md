# Límites de lince

Fuente única de lo que el proyecto no demuestra.

- **Una sola máquina.** Las mediciones son de un AMD Ryzen 5 5600G con 14 GiB de RAM bajo Arch Linux. No se comparan con las cifras publicadas del tablero, que salen de AWS c7i.2xlarge con AVX-512.
- **Una corrida.** La latencia sale de una corrida de `make bench` sin aislamiento de CPU ni gobernador fijo (requieren root). No se mide la variación entre corridas, así que ninguna razón de latencia es una afirmación general de velocidad.
- **Top-k frente a Lucene.** El adaptador de Lucene del tablero puntúa con `k1 = 0.9, b = 0.4` y lince con `k1 = 1.2, b = 0.75`, como Tantivy; el top-k solo se compara con Tantivy.
- **Tokenización.** lince sigue al StandardTokenizer de Lucene sobre el texto del tablero, que solo tiene `[a-z ]`. Sobre texto arbitrario (dígitos, puntuación, otros alfabetos) la equivalencia con Lucene no está demostrada. Tantivy descarta tokens de 40 bytes o más y lince no.
- **Subconjunto del lenguaje de consultas.** Solo términos, frases y los prefijos `+` y `-`; lo demás responde `UNSUPPORTED`.
- **Medición en caliente.** Como el tablero, se mide con el índice en la caché de páginas. La corrida en frío solo se hace si hay sudo.
- **Corrección demostrada sobre el subconjunto `dev`.** Los conteos iguales a Tantivy 0.26 y Lucene 10.4.0, la negación, las frases y el determinismo se comprobaron en K1 sobre las primeras 100 000 líneas del corpus; sobre el corpus completo dependen de la verificación de K2.
- **Equivalencia limitada a las consultas del tablero.** La igualdad de conteos con las referencias se comprobó con las 962 consultas de `queries.txt`. El resto de la gramática (§4.2) solo se compara con un evaluador de fuerza bruta sobre un corpus sintético, no con Tantivy ni Lucene.
- **Top-10 igual en promedio, no por consulta.** El criterio es un solapamiento medio con Tantivy de al menos 0.95; una consulta concreta puede devolver un top-10 distinto. Las puntuaciones no se comparan numéricamente con las de Tantivy.
- **Aceptación en el tablero.** Abrir el pull request no garantiza que los mantenedores lo acepten; su proceso de revisión, plazos y política sobre código escrito con asistencia de IA no están documentados.
