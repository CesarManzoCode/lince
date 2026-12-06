# Límites de lince

Fuente única de lo que el proyecto no demuestra.

- **Una sola máquina.** Las mediciones son de un AMD Ryzen 5 5600G con 14 GiB de RAM bajo Arch Linux. No se comparan con las cifras publicadas del tablero, que salen de AWS c7i.2xlarge con AVX-512.
- **Una corrida.** La latencia sale de una corrida de `make bench` sin aislamiento de CPU ni gobernador fijo (requieren root). No se mide la variación entre corridas, así que ninguna razón de latencia es una afirmación general de velocidad.
- **Top-k frente a Lucene.** El adaptador de Lucene del tablero puntúa con `k1 = 0.9, b = 0.4` y lince con `k1 = 1.2, b = 0.75`, como Tantivy; el top-k solo se compara con Tantivy.
- **Tokenización.** lince sigue al StandardTokenizer de Lucene sobre el texto del tablero, que solo tiene `[a-z ]`. Sobre texto arbitrario (dígitos, puntuación, otros alfabetos) la equivalencia con Lucene no está demostrada. Tantivy descarta tokens de 40 bytes o más y lince no.
- **Subconjunto del lenguaje de consultas.** Solo términos, frases y los prefijos `+` y `-`; lo demás responde `UNSUPPORTED`.
- **Medición en caliente.** Como el tablero, se mide con el índice en la caché de páginas. La corrida en frío solo se hace si hay sudo.
- **Aceptación en el tablero.** Abrir el pull request no garantiza que los mantenedores lo acepten; su proceso de revisión, plazos y política sobre código escrito con asistencia de IA no están documentados.
