Requisitos funcionales
======================

.. req:: Detección de arritmias letales
   :id: ORV-FR-001
   :status: draft
   :verification: T
   :sw_class: B
   :source: NASA-STD-3001 Vol. 1 (Level of Care V)

   El OHN detectará FV/TV sostenida y asistolia con sensibilidad ≥ 99 % y
   latencia ≤ 5 s desde el inicio del evento.

.. req:: Cálculo de SpO₂
   :id: ORV-FR-002
   :status: draft
   :verification: T
   :sw_class: B

   El OHN calculará SpO₂ cada 1 s con error ≤ ±2 % en el rango 70–100 %
   cuando el SQI supere el umbral configurado.

.. req:: Autonomía ante emergencias
   :id: ORV-FR-003
   :status: draft
   :verification: D
   :sw_class: B
   :source: NASA EIMO / ExMC CDS

   El OHN emitirá toda alerta de nivel EMERGENCIA sin intervención ni
   conexión con tierra.

.. req:: Alertas explicables
   :id: ORV-FR-004
   :status: draft
   :verification: I
   :sw_class: B

   Cada alerta incluirá regla disparadora, datos de entrada, versión del
   modelo y nivel de confianza.

.. req:: Eventos ambientales comunes
   :id: ORV-FR-005
   :status: draft
   :verification: T
   :sw_class: B

   El sistema distinguirá eventos individuales de eventos ambientales comunes
   a dos o más tripulantes.

.. req:: Búfer del vestible
   :id: ORV-FR-006
   :status: draft
   :verification: T
   :sw_class: C

   El vestible almacenará al menos 8 h de datos ante pérdida de enlace con el
   OHN.

.. req:: Entrega priorizada tras LOS
   :id: ORV-FR-007
   :status: draft
   :verification: T
   :sw_class: C

   La pasarela DTN entregará los paquetes en orden de prioridad
   (EMERGENCIA > resúmenes > ondas crudas) tras un LOS de hasta 72 h.

.. req:: Antigüedad de los datos en tierra
   :id: ORV-FR-008
   :status: draft
   :verification: D
   :sw_class: C

   La consola de tierra mostrará el estado de cada tripulante junto con la
   antigüedad de cada dato.
