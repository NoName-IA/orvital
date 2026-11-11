# ORVITAL

**Sistema de monitorización de salud de tripulación para misiones espaciales de larga duración.**

ORVITAL vigila la salud de los astronautas desde los sensores vestibles hasta el control de misión. Está diseñado para el peor caso, el tránsito a Marte: sin evacuación posible y con hasta 22 min de retraso por trayecto. Por eso las emergencias se detectan y gestionan **a bordo**, sin depender de la Tierra.

- Diseño completo, tecnologías y fases: [`PLAN.md`](PLAN.md)
- Requisitos trazables y decisiones de arquitectura: [`docs/`](docs/)

## Estado

| Fase | Estado |
|---|---|
| F0 — Fundaciones (repo, CI, requisitos, ADRs) | ✅ |
| F1 — Cadena de punta a punta | 🟡 Núcleo a bordo funcionando con ECG real; faltan consola de tripulación y Open MCT |
| F2–F7 | Pendiente |

### Lo que ya funciona

El nodo de salud a bordo (`orv-ohn`) reproduce registros ECG reales de la **MIT-BIH Arrhythmia Database** muestra a muestra, como llegarían de un vestible:

1. **`orv-dsp`**: detector de QRS en flujo (Pan-Tompkins con discriminación de onda T y *searchback*). Es `no_std` y no usa memoria dinámica.
2. **`orv-detect`**: reglas clínicas de ritmo (asistolia → EMERGENCIA, bradicardia/taquicardia → ADVERTENCIA), con histéresis para evitar alarmas intermitentes.
3. **Evaluación ANSI/AAMI EC57** contra las anotaciones de cardiólogos (tolerancia de 150 ms).

Resultados actuales del conjunto de evaluación (`scripts/records.txt`):

| Registro | Características | Se | +P |
|---|---|---|---|
| 100 | Sinusal | 99,82 % | 99,96 % |
| 101 | Sinusal | 99,84 % | 99,68 % |
| 103 | Sinusal | 99,86 % | 100,00 % |
| 105 | Muy ruidoso | 99,84 % | 90,07 % |
| 106 | Extrasístoles ventriculares | 99,90 % | 99,70 % |
| 119 | Bigeminismo ventricular | 99,90 % | 100,00 % |
| 200 | Ectopia ventricular | 99,85 % | 99,08 % |
| 208 | Ectopia ventricular + ruido | 99,36 % | 96,80 % |
| 210 | Fibrilación auricular | 98,49 % | 99,32 % |
| 233 | Ectopia ventricular frecuente | 99,84 % | 96,79 % |

*Se = sensibilidad, +P = valor predictivo positivo.* El CI falla si algún registro baja de Se 98 % o +P 88 %.

**Limitación conocida:** el registro 208 genera una alarma de asistolia falsa durante un tramo con ruido. La corregirán el índice de calidad de señal y la confirmación por PPG (fase F3).

## Ejecución

### Con Docker (recomendado)

Requisitos: Docker Desktop (en Windows, con WSL2 y la virtualización activada en la BIOS).

```sh
./orv data              # descarga los ECG de PhysioNet a ./data
./orv build             # construye las imágenes
./orv replay 100 --eval # reproduce el registro 100 y mide el detector
./orv mission           # misión de demostración en tiempo real (registro 208)
./orv eval              # prueba de aceptación en todo el conjunto
./orv test              # fmt + clippy + pruebas unitarias
./orv docs              # documentación en docs/_build/html
```

En PowerShell: `.\orv.ps1 <comando>`.

### Sin Docker

Si no hay Docker pero sí Rust (≥ 1.88), `./orv` compila y ejecuta localmente con `cargo`.

## Estructura

```
onboard/          Nodo de salud a bordo (Rust)
  orv-core/       Tipos fundamentales: tiempo TAI, tripulantes, unidades, alertas (no_std)
  orv-dsp/        Filtros y detector de QRS (no_std, sin memoria dinámica)
  orv-detect/     Reglas clínicas (no_std)
  orv-replay/     Lectura de registros WFDB de PhysioNet
  orv-ohn/        Binario del nodo de salud
docs/             Requisitos (sphinx-needs), ADRs, trazabilidad
docker/           Imágenes del nodo y del entorno de desarrollo
scripts/          Descarga de datos y evaluación
firmware/ fsw-adapters/ crew-console/ ground/ sim/ ml/ rules/ tests/   (fases siguientes)
```

## Datos

Los registros ECG provienen de la [MIT-BIH Arrhythmia Database](https://physionet.org/content/mitdb/1.0.0/) (licencia ODC-By 1.0). No se incluyen en el repositorio: `./orv data` los descarga.

> Moody GB, Mark RG. *The impact of the MIT-BIH Arrhythmia Database.* IEEE Eng in Med and Biol 20(3):45-50 (2001).
> Goldberger A, et al. *PhysioBank, PhysioToolkit, and PhysioNet.* Circulation 101(23):e215–e220 (2000).

## Aviso

ORVITAL es un proyecto de ingeniería en desarrollo y **no es un dispositivo médico**. No debe usarse para diagnóstico ni para tomar decisiones clínicas.
