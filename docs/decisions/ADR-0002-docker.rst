ADR-0002 — Ejecución y desarrollo con Docker
============================================

.. adr:: Docker como entorno de desarrollo, ejecución y CI
   :id: ADR-0002
   :status: aceptada

**Contexto.** El sistema combina componentes que solo corren en Linux (HDTN,
Zephyr ``native_sim``, Redpanda) con servicios de tierra (PostgreSQL,
Open MCT, HAPI FHIR).

**Decisión.** Todo el sistema se construye y ejecuta en contenedores Docker
orquestados con Docker Compose. Un lanzador ``orv`` envuelve los comandos.
El mismo entorno se usa en CI (GitHub Actions).

**Alternativas.** Windows nativo (obliga a sustituir HDTN y Redpanda);
WSL2 sin contenedores (menos reproducible entre máquinas).

**Consecuencias.** Requiere virtualización habilitada en el host. Se conserva
el stack original. Las pruebas de tiempo real estricto (PREEMPT_RT) se
ejecutan en CI sobre Linux.
