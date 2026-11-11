# ORVITAL — Sistema de monitorización de salud de tripulación para misiones espaciales

> **Documento:** Plan de proyecto y arquitectura de referencia · v0.1 (borrador)
> **Fecha:** 2026-11-11
> **Estado:** F0 completada; F1 en curso (núcleo a bordo funcionando con ECG real). Ver README.md.

---

## 0. Resumen ejecutivo

ORVITAL es un sistema **de extremo a extremo** para vigilar la salud de los astronautas en misiones de larga duración (Gateway, superficie lunar Artemis, tránsito a Marte). Abarca:

1. **Sensores vestibles** que captan señales fisiológicas (ECG, SpO₂, respiración, temperatura, actividad, sueño, dosis de radiación).
2. **Un nodo de salud a bordo** que procesa las señales en tiempo real, detecta anomalías y da **soporte a decisiones clínicas sin depender de la Tierra**.
3. **Un enlace tolerante a retrasos** (DTN) hacia tierra.
4. **Una consola de cirujano de vuelo** en el centro de control, con historia clínica de cada tripulante.

El principio rector viene de la propia NASA: en Marte no hay evacuación posible y la latencia llega a **~22 min por trayecto**. Por eso el sistema tiene que funcionar **Earth-independent**: la Tierra supervisa y la nave decide. Esto encaja con el nivel de atención médica **Level of Care V** de NASA-STD-3001 y con el trabajo de *Earth-Independent Medical Operations* (EIMO) y *Clinical Decision Support* (CDS) del programa ExMC.

### Qué lo hace "real" y no un demo

| Demo típico | ORVITAL |
|---|---|
| Dashboard web con datos aleatorios | Cadena completa sensor → a bordo → DTN → tierra, con datos fisiológicos reales (PhysioNet) y simulados (Pulse Physiology Engine) |
| Umbrales fijos ("FC > 100 = alarma") | Línea base personal por tripulante + detección multivariable + motor de reglas clínicas trazable |
| Siempre conectado | Opera con pérdida de señal (LOS) de horas y retraso de 4 a 44 min ida y vuelta |
| Sin requisitos | Requisitos trazables a NASA-STD-3001, NPR 7150.2 e IEC 62304, con análisis de riesgos ISO 14971 |
| Sin pruebas serias | SIL con firmware emulado, fuzzing, verificación formal de partes críticas y cobertura MC/DC en el núcleo |

> **Alcance: 100 % software.** No requiere comprar hardware. Los vestibles, los sensores y la computadora del hábitat se **emulan** (Zephyr `native_sim`, Renode, contenedores) y se alimentan con datos fisiológicos reales (PhysioNet) y simulados (Pulse). Las interfaces se diseñan para que, si algún día hay hardware, se conecte sin cambiar el software.

---

## 1. Contexto y estado del arte (2025-2026)

- **Artemis II (2026):** NASA monitorizó a los 4 tripulantes con muñequeras actigráficas (estudio **ARCHeR**): sueño, estrés, rendimiento cognitivo y trabajo en equipo, con datos en tiempo real para tripulación y control de misión.
- **Bio-Monitor (Axiom-1, ISS):** prenda con sensores que vigila corazón, pulmones y circulación con transmisión en tiempo real. Sus desarrolladores la proponen como base para monitorización autónoma en Artemis.
- **DLR SpacePatch:** parche vestible con analítica de IA que funciona **sin internet ni nube** y está diseñado para soportar radiación.
- **NASA ExMC / CDS / EIMO:** NASA está definiendo un *Clinical Decision Support System* autónomo para misiones Level of Care V, con requisitos trazados a NASA-STD-3001 Vol. 1 y 2.
- **Software de vuelo:** F´ (F Prime, JPL) v4.0.0 (ago-2025); cFS "Draco" (finales de 2025); **Space ROS** adoptado en 2026 para robótica de vuelo de NASA (misión FFR). Rust en vuelo: evaluado por ESA (N7 Space) y en uso en startups (Umbra, AstroForge), pero aún madurando.

**Hueco que cubre ORVITAL:** las soluciones actuales son experimentos aislados (un sensor + un estudio). Falta un **sistema integrado y autónomo** que fusione todas las señales, razone clínicamente a bordo y sincronice con tierra de forma tolerante a retrasos.

---

## 2. Objetivos

### 2.1 Objetivos de misión (qué debe lograr)
- **OBJ-1:** Detectar eventos médicos agudos (arritmias, hipoxia, hipercapnia, hipertermia, síncope) a bordo, sin depender de tierra.
- **OBJ-2:** Seguir tendencias crónicas de vuelo largo: desacondicionamiento cardiovascular, pérdida ósea y muscular (de forma indirecta, por actividad y carga), deuda de sueño, carga cognitiva, **dosis acumulada de radiación**, SANS (síndrome neuro-ocular).
- **OBJ-3:** Dar a la tripulación **guía clínica explicable** (qué pasa, por qué, qué hacer) usable por un CMO (*Crew Medical Officer*) que no es médico.
- **OBJ-4:** Mantener en tierra una historia clínica completa y sincronizada para los cirujanos de vuelo, aun con retraso y LOS.
- **OBJ-5:** Proteger la confidencialidad médica de la tripulación (los datos médicos son privados incluso dentro del control de misión).

### 2.2 No-objetivos (v1)
- No diagnostica ni prescribe de forma autónoma: **sugiere**, y un humano decide.
- No controla soporte vital (ECLSS); solo **lee** sus sensores ambientales (CO₂, O₂, presión, temperatura).
- No incluye hardware: v1 es software con **calidad y procesos de vuelo**, validado de punta a punta en entorno emulado (SIL).

---

## 3. Arquitectura del sistema

```
┌─────────────────────────── VEHÍCULO / HÁBITAT ───────────────────────────┐
│                                                                          │
│  [Vestibles por tripulante]         [Sensores ambientales (ECLSS)]       │
│   ECG · PPG/SpO₂ · Resp · Temp       CO₂ · O₂ · ppO₂ · Temp · Humedad    │
│   IMU/actigrafía · Dosímetro         Radiación de cabina                 │
│        │ BLE 5.x / cable (EVA)              │ bus del vehículo           │
│        ▼                                    ▼                            │
│  ┌───────────────────── NODO DE SALUD A BORDO (OHN) ──────────────────┐  │
│  │ Ingesta → Procesamiento de señal → Fusión → Detección anomalías    │  │
│  │      → Motor de reglas clínicas (CDS) → Alertas → Registro         │  │
│  │ Almacén local (semanas) · Línea base por tripulante · Auditoría    │  │
│  └──────┬────────────────────────────┬───────────────────────┬────────┘  │
│         │                            │                       │           │
│   [Consola de tripulación]   [Adaptador FSW: F´/cFS]   [Pasarela DTN]    │
│    Qt 6 (pantalla táctil)     telemetría/comandos       BPv7 + CFDP      │
└──────────────────────────────────────────────────────────────┼───────────┘
                                                               │ retraso 2–22 min, LOS
                                                               ▼
┌───────────────────────────── SEGMENTO TIERRA ────────────────────────────┐
│  [Pasarela DTN] → [Bus de eventos] → [Servicios] → [Base de datos]       │
│                                         │                                │
│     Consola de cirujano de vuelo (Open MCT) · Historia clínica (FHIR)    │
│     Analítica poblacional · Reentrenamiento de modelos · Auditoría       │
└──────────────────────────────────────────────────────────────────────────┘
```

### 3.1 Segmentos y responsabilidades

| Segmento | Responsabilidad | Criticidad |
|---|---|---|
| **Vestible (WRB)** | Adquirir señal, marcar el tiempo, cifrar y enviar; búfer si se pierde el enlace | Media |
| **Nodo de salud a bordo (OHN)** | Todo el razonamiento médico en tiempo real; **debe funcionar sin tierra** | **Alta** (núcleo) |
| **Consola de tripulación (CRW)** | Alertas, guía clínica paso a paso, registro de síntomas | Alta |
| **Adaptador FSW** | Publicar estado resumido en la telemetría del vehículo; recibir comandos | Media |
| **Pasarela DTN** | Store-and-forward con prioridades (alarmas primero, ondas crudas al final) | Media |
| **Segmento tierra (GND)** | Visualización, historia clínica, análisis, actualizar modelos | Media (no es tiempo real) |
| **Simulador (SIM)** | Generar tripulantes virtuales, emergencias y condiciones de enlace | Herramienta de V&V |

---

## 4. Selección de tecnologías

Criterios, en orden: **(1) determinismo y seguridad de memoria, (2) herencia en vuelo / uso por NASA, (3) código abierto y auditable, (4) madurez de herramientas de verificación, (5) productividad.**

### 4.1 Firmware del vestible
| Elección | Por qué | Alternativa descartada |
|---|---|---|
| **Zephyr RTOS** (LTS) | RTOS de Linux Foundation, certificable, con soporte enorme de MCUs y BLE propio; mencionado por SwRI en vuelo | FreeRTOS (menos subsistemas integrados); RTEMS (excelente en vuelo, pero BLE pobre) |
| **C con MISRA C:2023** | Herramientas de certificación maduras; lo que pide cualquier auditor | Rust en el MCU: prometedor, pero las HAL de sensores médicos y BLE aún no están maduras |
| **Zephyr `native_sim`** | El firmware real compila y corre como proceso en el PC; desarrollo y pruebas rápidas | — |
| **Renode** emulando **nRF52840** (Cortex-M4F, BLE) | Ejecuta el mismo binario que iría al MCU, ciclo a ciclo, en CI | QEMU (peor soporte de periféricos nRF) |
| **Sensores emulados** con la interfaz de los reales (AD8232, MAX30102, MLX90632, BMI270) | Los drivers se escriben contra el registro/bus real; el emulador inyecta muestras de PhysioNet/Pulse | Generar datos directo en el nodo (no probaría el firmware) |

### 4.2 Nodo de salud a bordo (el núcleo)
| Elección | Por qué |
|---|---|
| **Rust (edición 2024), `no_std`-friendly en el núcleo** | Seguridad de memoria sin recolector de basura y latencia predecible. La memoria segura es justo el argumento del paper de Rust en sistemas críticos espaciales. Verificable con **Kani** (model checking) y **Miri** |
| Linux con **PREEMPT_RT**, ejecutado en contenedor/VM con recursos limitados (CPU y RAM acotadas como una computadora de vuelo) | Las computadoras de hábitat de Gateway/HLS corren Linux. PREEMPT_RT ya es parte del kernel principal |
| Arquitectura **por componentes con puertos tipados** (inspirada en F´) | Permite integrarlo como componente F´ o app cFS sin reescribir |
| **Almacén local:** SQLite (WAL) para eventos y estado + **Apache Arrow/Parquet** para series temporales en bloques | Sin servidor, robusto ante cortes, formato columnar listo para bajar a tierra |
| **Inferencia ML:** **ONNX Runtime** (CPU) o `tract` (Rust puro) | Modelos pequeños y deterministas, versionados y firmados |
| **Serialización:** **CCSDS Space Packet** para telemetría + **Protocol Buffers** para mensajes internos | CCSDS es el estándar de NASA/ESA; protobuf da esquemas evolutivos |

### 4.3 Integración con el software de vuelo
| Elección | Por qué |
|---|---|
| **F´ (F Prime) v4** como marco de referencia de integración | Herencia de vuelo de JPL (helicóptero Ingenuity) y código abierto; trae GDS propio para pruebas |
| Adaptador alternativo como **app cFS (Draco)** | Es la otra plataforma estándar de NASA (GSFC); la usan Gateway y muchos otros programas |

### 4.4 Comunicaciones espacio-tierra
| Elección | Por qué |
|---|---|
| **DTN Bundle Protocol v7 (RFC 9171)** con **NASA HDTN** (High-rate DTN, Glenn) o **ION** (JPL) | Es *el* estándar de NASA para redes con retraso e interrupción (LunaNet, ISS) |
| **CFDP (CCSDS 727)** para archivos (ondas crudas, logs) | Transferencia fiable de archivos con acuse diferido |
| **Seguridad:** BPSec (RFC 9172) + firmas Ed25519 para modelos y configuraciones | Integridad de extremo a extremo y confidencialidad médica |
| **Emulación de enlace:** `tc netem` + guiones de ventanas LOS | Probar retrasos de 1,3 s (Luna) a 22 min (Marte) |

### 4.5 Consola de tripulación
| Elección | Por qué |
|---|---|
| **Qt 6 / QML** (C++ con núcleo en Rust vía `cxx-qt`) | Estándar en cabinas y HMI aeroespaciales; funciona sin navegador ni red; táctil |
| Diseño guiado por **NASA-STD-3001 Vol. 2** (factores humanos) y protocolos de procedimientos de la ISS | Alertas legibles con guantes, alto contraste y un flujo paso a paso |

### 4.6 Segmento tierra
| Elección | Por qué |
|---|---|
| **Open MCT** (NASA Ames) como consola del cirujano de vuelo, con plugins propios en TypeScript | Lo usa NASA en control de misión; código abierto; hecho para telemetría en tiempo real |
| **Yamcs** (opcional) como servidor de misión CCSDS | Procesa paquetes, comandos y archivos; se integra con Open MCT |
| Servicios en **Rust (axum + tokio)** | Mismo lenguaje y los mismos tipos que a bordo, así no hay que duplicar la lógica de decodificación |
| **Redpanda** (compatible con Kafka) como bus de eventos | Ingesta de telemetría en ráfagas cuando se recupera el enlace |
| **PostgreSQL 17 + TimescaleDB** | Series temporales con SQL; compresión; retención por niveles |
| **HL7 FHIR R5** (servidor **HAPI FHIR**) para la historia clínica | Estándar médico interoperable: Observation, Condition, Device, DiagnosticReport |
| **Keycloak** (OIDC) + control de acceso por rol (cirujano de vuelo ≠ controlador de vuelo) | Confidencialidad médica de la tripulación |
| **OpenTelemetry + Grafana** | Observabilidad del propio sistema |

### 4.7 Ciencia de datos y modelos (solo en tierra; nada de Python a bordo)
| Elección | Uso |
|---|---|
| **Python 3.13, NumPy, SciPy, NeuroKit2, scikit-learn, PyTorch** | Investigar y entrenar modelos |
| **PhysioNet:** MIT-BIH Arrhythmia, MIMIC-IV Waveform, Sleep-EDF, PTB-XL | Datos clínicos reales para entrenar y validar |
| **Pulse Physiology Engine** (Kitware, código abierto) | Simular tripulantes virtuales: hemorragia, hipoxia, hipercapnia, shock, fármacos |
| **Exportar a ONNX** + tarjeta del modelo (*model card*) firmada | Llevar el modelo a bordo de forma trazable |

### 4.8 Calidad, verificación y cumplimiento
| Herramienta | Para qué |
|---|---|
| **Sphinx + sphinx-needs** | Requisitos, diseño y pruebas con **trazabilidad bidireccional** (requisito ↔ código ↔ prueba) |
| **Kani** (Rust) + **TLA+** | Verificación formal: el motor de alarmas nunca pierde un evento crítico; el protocolo de sincronización converge |
| **cargo-fuzz / libFuzzer**, **proptest** | Fuzzing de decodificadores CCSDS/BLE y pruebas por propiedades de los algoritmos |
| **cargo-llvm-cov** con MC/DC (soportado en LLVM ≥ 18) | Cobertura estructural del núcleo |
| **clippy (pedantic), cppcheck + MISRA, CodeQL** | Análisis estático |
| **cargo-deny, cargo-vet, SBOM CycloneDX** | Cadena de suministro y licencias |
| **GitHub Actions** + **Renode** (emulación de MCU) | CI con firmware ejecutado en emulador |

---

## 5. Funcionalidad clínica

### 5.1 Señales y frecuencias de muestreo
| Señal | Sensor | Frecuencia | Derivados |
|---|---|---|---|
| ECG (1–3 derivaciones) | AFE biopotencial | 250–500 Hz | FC, HRV (RMSSD, SDNN, LF/HF), QRS, QTc, detección de arritmias |
| PPG | óptico rojo/IR | 100 Hz | SpO₂, FC de respaldo, índice de perfusión, PTT (proxy de presión arterial) |
| Respiración | impedancia torácica / derivada de ECG (EDR) | 25 Hz | FR, apneas |
| Temperatura | piel + *core* estimada (doble sensor) | 1 Hz | Fiebre, hipertermia en EVA |
| IMU 6 ejes | acelerómetro + giroscopio | 50 Hz | Actividad, ejercicio (ARED/CEVIS), postura, caídas en superficie, sueño |
| Dosimetría | dosímetro personal + cabina | 1/min | Dosis acumulada, alertas de tormenta solar (SPE) |
| Ambiente | ECLSS | 0,1–1 Hz | ppCO₂ (clave: dolores de cabeza en la ISS), ppO₂, temperatura |
| Subjetivas | consola | a demanda | Síntomas, escalas de sueño y estado de ánimo, pruebas cognitivas (tipo PVT) |

### 5.2 Algoritmos (por capas, de lo más determinista a lo más estadístico)
1. **Calidad de señal (SQI):** descartar artefactos de movimiento antes de cualquier decisión. *(Sin esto, cualquier sistema da falsas alarmas.)*
2. **Procesamiento clásico verificable:** detector de QRS Pan-Tompkins, HRV, SpO₂ por ratio-of-ratios, filtros FIR/IIR con coeficientes fijos.
3. **Línea base personal:** modelo bayesiano por tripulante, construido antes del vuelo y adaptado en misión. *"Normal" es lo normal para esa persona en microgravedad, no la media de la población.*
4. **Detección de anomalías multivariable:** puntuación tipo **NEWS2** adaptada al espacio + modelos ligeros (*isolation forest*, autoencoder pequeño) con umbral calibrado.
5. **Motor de reglas clínicas (CDS):** reglas declarativas versionadas y revisables por médicos (p. ej. "SpO₂ < 90 % sostenida 60 s **y** SQI bueno **y** ppCO₂ normal → posible hipoxia → protocolo P-07"). Cada alerta dice **qué regla la disparó y con qué datos**.
6. **Fusión con el ambiente:** distinguir causa individual (un tripulante) de causa ambiental (todos a la vez, p. ej. CO₂ alto).

### 5.3 Niveles de alerta
| Nivel | Ejemplo | Acción |
|---|---|---|
| **EMERGENCIA** | Fibrilación ventricular, asistolia, SpO₂ < 85 % | Alarma sonora y visual en todo el vehículo; protocolo inmediato; prioridad máxima en DTN |
| **ADVERTENCIA** | FA nueva, fiebre > 38,5 °C, ppCO₂ alta con síntomas | Aviso al CMO y al tripulante; guía clínica |
| **PRECAUCIÓN** | Deuda de sueño de 3 días, tendencia de HRV a la baja | Resumen diario; recomendación |
| **INFORMATIVO** | Ejercicio completado, dosis diaria | Registro |

Gestión de alarmas siguiendo **IEC 60601-1-8** (alarmas de equipos médicos): reconocimiento, escalado y supresión de falsas alarmas. La fatiga por alarmas es un riesgo de seguridad.

---

## 6. Requisitos (extracto inicial)

> Formato: `ID — enunciado (verificación: T=prueba, A=análisis, I=inspección, D=demostración)`

### Funcionales
- **ORV-FR-001** — El OHN detectará FV/TV sostenida y asistolia con sensibilidad ≥ 99 % y latencia ≤ 5 s desde el inicio del evento. *(T, con MIT-BIH y AHA DB)*
- **ORV-FR-002** — El OHN calculará SpO₂ cada 1 s con error ≤ ±2 % (rango 70–100 %) cuando SQI ≥ umbral. *(T)*
- **ORV-FR-003** — El OHN emitirá toda alerta de nivel EMERGENCIA sin intervención ni conexión con tierra. *(D)*
- **ORV-FR-004** — Cada alerta incluirá regla disparadora, datos de entrada, versión del modelo y nivel de confianza. *(I)*
- **ORV-FR-005** — El sistema distinguirá eventos individuales de eventos ambientales comunes a ≥ 2 tripulantes. *(T)*
- **ORV-FR-006** — El vestible almacenará ≥ 8 h de datos ante pérdida de enlace con el OHN (EVA, cambio de módulo). *(T)*
- **ORV-FR-007** — La pasarela DTN entregará los paquetes en orden de prioridad (EMERGENCIA > resúmenes > ondas crudas) tras un LOS de hasta 72 h. *(T)*
- **ORV-FR-008** — La consola de tierra mostrará el estado de cada tripulante con la antigüedad de cada dato (por el retraso). *(D)*

### No funcionales
- **ORV-NF-001** — El OHN no tendrá pérdidas de datos con 6 tripulantes × todas las señales a frecuencia nominal en el hardware de referencia, usando < 50 % de CPU. *(T)*
- **ORV-NF-002** — Ningún fallo de un componente no crítico (ML, consola, DTN) detendrá la detección de EMERGENCIA. *(A, con FMEA + inyección de fallos)*
- **ORV-NF-003** — Datos médicos cifrados en reposo y en tránsito; acceso solo para roles autorizados. *(I, T)*
- **ORV-NF-004** — Toda configuración, regla y modelo a bordo irá firmada y versionada; se rechazará lo que no esté firmado. *(T)*
- **ORV-NF-005** — El núcleo de detección no usará asignación dinámica de memoria después del arranque. *(A, I)*

### Clasificación del software (propuesta, a validar con Software Assurance)
- **NPR 7150.2D:** núcleo de detección del OHN → **Clase B, crítico para la seguridad**; consola de tierra → Clase C; herramientas de análisis → Clase D/E.
- **IEC 62304:** núcleo → **Clase C** (puede contribuir a lesión grave); resto → Clase B.
- **Riesgo:** proceso **ISO 14971** + **FMEA/FTA** del sistema.

---

## 7. Estructura del repositorio (monorepo)

```
orvital/
├── PLAN.md                     ← este documento
├── docs/                       Sphinx + sphinx-needs: requisitos, diseño, V&V, riesgos
│   ├── requirements/
│   ├── architecture/           ICDs (documentos de control de interfaz)
│   ├── hazards/                ISO 14971, FMEA, FTA
│   └── decisions/              ADRs (registro de decisiones de arquitectura)
├── firmware/
│   └── wearable/               Zephyr (C, MISRA): drivers, BLE GATT, búfer
├── onboard/                    Rust workspace
│   ├── orv-core/               tipos, unidades, tiempo (no_std)
│   ├── orv-dsp/                procesamiento de señal (no_std, sin alloc)
│   ├── orv-detect/             SQI, línea base, anomalías, motor de reglas
│   ├── orv-store/              SQLite + Parquet
│   ├── orv-ccsds/              paquetes CCSDS, codificación de telemetría
│   ├── orv-dtn/                cliente BPv7 (sobre HDTN/ION)
│   └── orv-ohn/                binario del nodo de salud
├── fsw-adapters/
│   ├── fprime/                 componente F´ (C++)
│   └── cfs/                    app cFS (C)
├── crew-console/               Qt 6 / QML + cxx-qt
├── ground/
│   ├── gateway/                Rust: DTN → Redpanda
│   ├── services/               Rust (axum): API, FHIR, alertas
│   ├── openmct-plugins/        TypeScript
│   └── deploy/                 docker compose / Helm
├── sim/
│   ├── crew-sim/               Pulse Physiology Engine + escenarios
│   ├── replay/                 reproducción de PhysioNet
│   └── link-emu/               netem + horarios de LOS
├── ml/                         Python: entrenamiento, evaluación, exportar ONNX
├── rules/                      reglas clínicas declarativas (YAML/DSL) + pruebas
└── tests/
    ├── sil/                    software-in-the-loop
    ├── emu/                    firmware en Renode + sensores emulados
    └── scenarios/              misiones completas (p. ej. "SPE día 47 + FA")
```

---

## 8. Plan por fases

| Fase | Entregable | Criterio de salida |
|---|---|---|
| **F0 — Fundaciones** (2–3 sem) | Repo, CI, sphinx-needs, ADRs, requisitos v0.2, análisis preliminar de peligros | CI verde; requisitos trazados; revisión tipo **SRR** |
| **F1 — Cadena mínima de punta a punta** (4–6 sem) | Reproductor PhysioNet → `orv-dsp` (FC, QRS) → `orv-ohn` → consola mínima → Open MCT local | ECG real reproducido y mostrado en tierra con alerta de taquicardia; FR-001 en banco de pruebas |
| **F2 — Vestible emulado** (4 sem) | Firmware Zephyr con drivers de AD8232/MAX30102/MLX90632/BMI270; sensores emulados en Renode; BLE simulado | Firmware en Renode envía ECG/SpO₂ al OHN; ≥ 8 h de búfer ante corte de enlace |
| **F3 — Inteligencia clínica** (6–8 sem) | SQI, línea base bayesiana, motor de reglas, NEWS2 espacial, fusión ambiental | Sensibilidad/especificidad medidas en datasets; tasa de falsas alarmas documentada |
| **F4 — Espacio profundo** (4–6 sem) | DTN (HDTN), CFDP, prioridades, emulación de LOS/retraso, BPSec | Escenario Marte: 22 min de retraso + 48 h de LOS sin perder ninguna EMERGENCIA |
| **F5 — Integración de vuelo** (4 sem) | Componente F´ + app cFS; FHIR en tierra; RBAC | Telemetría de ORVITAL en el GDS de F´; historia clínica FHIR válida |
| **F6 — V&V y robustez** (continuo, cierre 4 sem) | Kani/TLA+, fuzzing, MC/DC, inyección de fallos, FMEA | Revisión tipo **CDR**; informe de V&V |
| **F7 — Campaña de misión simulada** | 30 días simulados, 4 tripulantes virtuales (Pulse + PhysioNet) | Informe final y demo |

> **Primer hito visible (F1):** un ECG real de PhysioNet "viaja" por el sistema y aparece en una consola Open MCT con detección de arritmias.

---

## 9. Riesgos principales

| Riesgo | Impacto | Mitigación |
|---|---|---|
| Falsas alarmas por artefactos de movimiento | La tripulación ignora el sistema | SQI obligatorio; supresión según IEC 60601-1-8; métricas de falsas alarmas como requisito |
| Microgravedad cambia los "valores normales" | Detección errónea | Línea base personal y adaptativa; datos de análogos (HERA, camas en inclinación) |
| Modelos ML no explicables / deriva | Rechazo clínico y por certificación | ML solo como **segunda capa**; reglas deterministas primero; *model cards*; firma y versión |
| Complejidad de DTN | Retraso del proyecto | Usar HDTN/ION existentes; empezar con un emulador sencillo y luego el real |
| Alcance enorme | No terminar | Fases con criterio de salida; F1 de punta a punta antes de profundizar |
| Recursos limitados de la estación de desarrollo | Emulación y entrenamiento lentos | WSL2/Docker con límites; entrenamiento de ML en la nube; emulación pesada solo en CI |
| Datos emulados no reflejan todo el ruido de un sensor real | Algoritmos optimistas | Modelos de ruido y artefactos (movimiento, mal contacto de electrodos) inyectados en el emulador; datasets reales con artefactos |
| Privacidad médica | Problemas éticos y legales | Cifrado, RBAC, auditoría, minimizar datos desde el diseño |

---

## 10. Decisiones abiertas (para decidir antes de F1)

1. **Escenario de misión de referencia:** ¿Gateway (retraso ~1,3 s), superficie lunar o tránsito a Marte (22 min)? → *Propuesta: diseñar para Marte y probar con los tres perfiles.*
2. **Marco de vuelo principal:** ¿F´ o cFS? → *Propuesta: F´ primero (más moderno, GDS incluido); cFS después.*
3. **Consola de tripulación:** ¿Qt 6 nativo o Open MCT también a bordo? → *Propuesta: Qt 6 (sin navegador, más cerca de una HMI de vuelo).*
4. **Emulación del vestible:** ¿solo `native_sim` o también Renode desde F2? → *Propuesta: `native_sim` para desarrollo diario y Renode en CI.*
5. **Nombre de producto y licencia:** ¿código abierto (Apache-2.0, como F´ y Open MCT) o privado?

---

### 10.1 Decisiones tomadas

| Decisión | Resultado | Registro |
|---|---|---|
| Alcance | 100 % software, componentes emulados | ADR-0001 |
| Entorno de ejecución | Docker + Docker Compose, lanzador `./orv`; CI en GitHub Actions | ADR-0002 |
| Lenguaje del núcleo a bordo | Rust, `no_std`, sin memoria dinámica | ADR-0003 |
| Repositorio | https://github.com/NoName-IA/orvital | — |

---

### 10.2 Ejecución

```sh
./orv data              # descarga los ECG de PhysioNet
./orv build             # construye las imágenes Docker
./orv replay 100 --eval # reproduce un registro y mide el detector (EC57)
./orv mission           # misión de demostración en tiempo real
./orv eval              # prueba de aceptación en todo el conjunto
./orv test              # fmt + clippy + pruebas
./orv docs              # documentación con trazabilidad
```

A medida que avancen las fases, `./orv mission` irá levantando más servicios: simulador de tripulación, pasarela DTN, segmento tierra y Open MCT.

---

## 11. Glosario

- **CMO:** *Crew Medical Officer*, tripulante con formación médica básica.
- **CDS / CDSS:** soporte a decisiones clínicas.
- **DTN / BPv7:** red tolerante a retrasos / Bundle Protocol versión 7.
- **CFDP:** protocolo de transferencia de archivos del CCSDS.
- **ECLSS:** sistema de control ambiental y soporte vital.
- **EIMO:** operaciones médicas independientes de la Tierra.
- **SIL:** software en el lazo (todo el sistema probado con componentes emulados).
- **LOS:** pérdida de señal.
- **MC/DC:** cobertura de condición/decisión modificada.
- **SANS:** síndrome neuro-ocular asociado al vuelo espacial.
- **SPE:** evento de partículas solares (tormenta de radiación).
- **SQI:** índice de calidad de señal.
- **SRR / PDR / CDR:** revisiones de requisitos / diseño preliminar / diseño crítico.

---

## 12. Referencias

- F´ (F Prime), JPL — https://fprime.jpl.nasa.gov/news · https://cdn.jsdelivr.net/gh/nasa/fprime@devel/README.md
- core Flight System (cFS), GSFC — https://etd.gsfc.nasa.gov/capabilities/core-flight-system/ · https://github.com/nasa/cfs
- Space ROS adoptado por NASA (2026) — https://www.opensourceforu.com/2026/02/nasa-standardises-on-open-source-space-ros-for-flight-robotics-with-motiv-and-picknik-partnership/
- Rust en sistemas críticos espaciales — https://arxiv.org/html/2405.18135v1
- Bio-Monitor (Axiom-1) — https://axiomspace.com/research/biomonitor
- Monitorización en Artemis II — https://trialx.com/what-artemis-ii-measured-human-health-monitoring-in-deep-space/
- DLR SpacePatch — https://event.dlr.de/en/ila2026/spacepatch-ila2026/
- NASA ExMC — CDS, ruta a requisitos — https://ntrs.nasa.gov/api/citations/20210025824/downloads/IWS2022_CDS_PathtoRequirements_03Dec2021_FINAL.pdf
- NASA EIMO (AsMA 2023) — https://ntrs.nasa.gov/api/citations/20230007863/downloads/EIMO.AsMA2023.Lemery.final.pdf
- NTRS (ExMC, otros) — https://ntrs.nasa.gov/citations/20220017869 · https://ntrs.nasa.gov/citations/20250000009
- Estándares a consultar: NASA-STD-3001 Vol. 1 y 2 · NPR 7150.2D · NASA-STD-8739.8 · IEC 62304 · ISO 14971 · IEC 60601-1-8 · CCSDS 133.0-B (Space Packet) · CCSDS 727.0-B (CFDP) · RFC 9171 (BPv7) · RFC 9172 (BPSec) · HL7 FHIR R5
