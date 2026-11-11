Requisitos no funcionales
=========================

.. req:: Capacidad de procesamiento
   :id: ORV-NF-001
   :status: draft
   :verification: T
   :sw_class: B

   El OHN procesará 6 tripulantes con todas las señales a frecuencia nominal
   sin pérdida de datos y con uso de CPU < 50 % en la plataforma de
   referencia emulada.

.. req:: Aislamiento de fallos
   :id: ORV-NF-002
   :status: draft
   :verification: A
   :sw_class: B

   Ningún fallo de un componente no crítico (ML, consola, DTN) detendrá la
   detección de EMERGENCIA.

.. req:: Confidencialidad médica
   :id: ORV-NF-003
   :status: draft
   :verification: I
   :sw_class: C

   Los datos médicos estarán cifrados en reposo y en tránsito, con acceso
   solo para roles autorizados.

.. req:: Configuración firmada
   :id: ORV-NF-004
   :status: draft
   :verification: T
   :sw_class: B

   Toda configuración, regla y modelo a bordo irá firmada y versionada; lo
   que no esté firmado se rechazará.

.. req:: Sin memoria dinámica en el núcleo
   :id: ORV-NF-005
   :status: draft
   :verification: A
   :sw_class: B

   El núcleo de detección no usará asignación dinámica de memoria después del
   arranque.
