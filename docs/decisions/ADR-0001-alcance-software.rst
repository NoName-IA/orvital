ADR-0001 — Alcance 100 % software
=================================

.. adr:: Alcance 100 % software con componentes emulados
   :id: ADR-0001
   :status: aceptada

**Contexto.** El proyecto debe poder desarrollarse y validarse por completo
sin adquirir hardware.

**Decisión.** Vestibles, sensores y computadora del hábitat se emulan
(Zephyr ``native_sim``, Renode, contenedores con recursos acotados). Los datos
provienen de PhysioNet (reales) y de Pulse Physiology Engine (simulados).

**Alternativas.** Prototipo con microcontrolador y sensores comerciales
(descartado por alcance).

**Consecuencias.** Las interfaces de los drivers se escriben contra los
registros y buses de los sensores reales, para que un hardware futuro se
conecte sin cambiar el software. Los modelos de ruido y artefactos del
emulador son críticos para que los algoritmos no resulten optimistas.
