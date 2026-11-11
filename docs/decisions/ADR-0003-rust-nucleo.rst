ADR-0003 — Rust para el nodo de salud a bordo
=============================================

.. adr:: Rust con núcleo no_std y sin memoria dinámica
   :id: ADR-0003
   :status: aceptada

**Contexto.** El núcleo de detección es software crítico para la seguridad
(NPR 7150.2 Clase B, IEC 62304 Clase C). Los errores de memoria son la
principal fuente de vulnerabilidades en software de C/C++.

**Decisión.** El nodo de salud a bordo (OHN) se escribe en Rust. Los crates
del núcleo (``orv-core``, ``orv-dsp``, ``orv-detect``) son ``no_std``, sin
asignación dinámica, sin ``unsafe`` y sin ``panic``. Se verifican con Kani,
Miri, fuzzing y cobertura MC/DC.

**Alternativas.** C++ con MISRA/AUTOSAR (más herencia de vuelo, más riesgo
de errores de memoria); Ada/SPARK (excelente verificación, ecosistema pequeño).

**Consecuencias.** La integración con F´ (C++) y cFS (C) se hace a través de
una frontera FFI delimitada en ``fsw-adapters/``.
