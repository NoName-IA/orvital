//! Nodo de salud a bordo (OHN) de ORVITAL.
//!
//! Versión F1: reproduce un registro ECG real de PhysioNet a través de la
//! cadena del núcleo (`orv-dsp` → `orv-detect`), muestra las alertas en
//! tiempo de misión y, si hay anotaciones de referencia, mide la calidad del
//! detector según ANSI/AAMI EC57 (sensibilidad y valor predictivo positivo).

use std::path::PathBuf;
use std::process::ExitCode;
use std::thread;
use std::time::{Duration, Instant};

use orv_core::{AlertLevel, CrewId};
use orv_detect::{Alert, RhythmMonitor, RhythmThresholds};
use orv_dsp::QrsDetector;
use orv_replay::{Record, match_beats, read_annotations};

const USAGE: &str = "\
ORVITAL — Nodo de salud a bordo (OHN)

Uso:
  orv-ohn replay <registro> [opciones]

  <registro>  Ruta del registro WFDB sin extensión (p. ej. data/mitdb/100)

Opciones:
  --crew <1-6>       Tripulante al que se asigna la señal (por defecto 1)
  --channel <n>      Canal ECG a usar (por defecto 0)
  --realtime         Reproducir a velocidad real (por defecto: lo más rápido posible)
  --eval             Comparar con las anotaciones <registro>.atr (EC57)
  --min-se <0-1>     Con --eval: fallar si la sensibilidad es menor
  --min-ppv <0-1>    Con --eval: fallar si el +P es menor
  --status <s>       Intervalo del resumen de estado, en s de señal (por defecto 60)
";

struct Options {
    record: PathBuf,
    crew: CrewId,
    channel: usize,
    realtime: bool,
    eval: bool,
    min_se: Option<f64>,
    min_ppv: Option<f64>,
    status_every_s: f32,
}

fn parse_args() -> Result<Options, String> {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("replay") => {}
        Some("-h" | "--help") | None => return Err(String::new()),
        Some(other) => return Err(format!("comando desconocido: {other}")),
    }
    let record = args.next().ok_or("falta <registro>")?;
    let mut o = Options {
        record: PathBuf::from(record),
        crew: CrewId::new(1).map_err(|_| "crew")?,
        channel: 0,
        realtime: false,
        eval: false,
        min_se: None,
        min_ppv: None,
        status_every_s: 60.0,
    };
    while let Some(a) = args.next() {
        let mut value = |name: &str| args.next().ok_or(format!("falta valor para {name}"));
        match a.as_str() {
            "--crew" => {
                let n: u8 = value("--crew")?.parse().map_err(|_| "--crew inválido")?;
                o.crew = CrewId::new(n).map_err(|_| "--crew debe estar entre 1 y 6")?;
            }
            "--channel" => o.channel = value("--channel")?.parse().map_err(|_| "--channel")?,
            "--realtime" => o.realtime = true,
            "--eval" => o.eval = true,
            "--min-se" => o.min_se = Some(value("--min-se")?.parse().map_err(|_| "--min-se")?),
            "--min-ppv" => o.min_ppv = Some(value("--min-ppv")?.parse().map_err(|_| "--min-ppv")?),
            "--status" => o.status_every_s = value("--status")?.parse().map_err(|_| "--status")?,
            other => return Err(format!("opción desconocida: {other}")),
        }
    }
    Ok(o)
}

/// Formatea segundos de misión como `T+hh:mm:ss.s`.
fn met(secs: f64) -> String {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "s ≥ 0"
    )]
    let total = secs as u64;
    let frac = (secs.fract() * 10.0).floor();
    format!(
        "T+{:02}:{:02}:{:02}.{frac}",
        total / 3600,
        total / 60 % 60,
        total % 60
    )
}

fn level_tag(level: AlertLevel) -> &'static str {
    match level {
        AlertLevel::Emergency => "EMERGENCIA ",
        AlertLevel::Warning => "ADVERTENCIA",
        AlertLevel::Caution => "PRECAUCIÓN ",
        AlertLevel::Info => "INFO       ",
    }
}

fn print_alert(crew: CrewId, fs: f64, a: &Alert) {
    #[allow(clippy::cast_precision_loss, reason = "índice de muestra")]
    let t = a.at_sample as f64 / fs;
    let detail = match a.rule {
        "HR-ASYS" => format!("sin latidos durante {:.1} s", a.value),
        _ => format!("FC {:.0} lpm", a.value),
    };
    println!(
        "{}  {crew}  [{}]  {:<9}  {detail}  → estado {:?}",
        met(t),
        level_tag(a.level),
        a.rule,
        a.state
    );
}

#[allow(
    clippy::too_many_lines,
    reason = "flujo principal lineal de la reproducción"
)]
fn run(o: &Options) -> Result<bool, String> {
    let rec = Record::open(&o.record).map_err(|e| e.to_string())?;
    let fs = rec.header.fs;
    let fs64 = f64::from(fs);
    let spec = rec
        .header
        .signals
        .get(o.channel)
        .ok_or_else(|| format!("el registro no tiene canal {}", o.channel))?;
    let samples = rec.samples.get(o.channel).ok_or("canal sin datos")?;
    #[allow(clippy::cast_precision_loss, reason = "duración informativa")]
    let dur_s = samples.len() as f64 / fs64;

    println!("ORVITAL OHN — reproducción de registro");
    println!(
        "  Registro: {}  ·  canal {} ({})  ·  {fs} Hz  ·  {}  ·  tripulante {}",
        rec.header.name,
        o.channel,
        spec.description,
        met(dur_s),
        o.crew
    );
    println!(
        "  Modo: {}",
        if o.realtime {
            "tiempo real"
        } else {
            "máxima velocidad"
        }
    );
    println!();

    let mut det = QrsDetector::new(fs).map_err(|e| format!("{e:?}"))?;
    let mut mon = RhythmMonitor::new(fs, RhythmThresholds::default());
    let mut beats: Vec<u64> = Vec::new();
    let mut alerts = [0_u32; 4];

    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "s > 0"
    )]
    let status_every = (o.status_every_s.max(1.0) * fs) as u64;
    let tick = Duration::from_secs_f64(1.0 / fs64);
    let started = Instant::now();

    for (n, &adc) in (0_u64..).zip(samples.iter()) {
        let mv = rec.to_physical(o.channel, adc).unwrap_or(0.0);
        if let Some(r) = det.push(mv) {
            beats.push(r);
            if let Some(a) = mon.on_beat(r) {
                print_alert(o.crew, fs64, &a);
                bump(&mut alerts, a.level);
            }
        }
        if let Some(a) = mon.on_tick(n) {
            print_alert(o.crew, fs64, &a);
            bump(&mut alerts, a.level);
        }
        if n > 0 && n % status_every == 0 {
            #[allow(clippy::cast_precision_loss, reason = "índice de muestra")]
            let t = n as f64 / fs64;
            let hr = mon
                .heart_rate()
                .map_or_else(|| "—".to_owned(), |h| format!("{h:.0} lpm"));
            println!(
                "{}  {}  estado {:?}  ·  FC {hr}  ·  latidos {}",
                met(t),
                o.crew,
                mon.state(),
                beats.len()
            );
        }
        if o.realtime {
            #[allow(clippy::cast_possible_truncation, reason = "índices de muestra < 2^32")]
            let target = tick * (n as u32 + 1);
            if let Some(wait) = target.checked_sub(started.elapsed()) {
                thread::sleep(wait);
            }
        }
    }

    let elapsed = started.elapsed().as_secs_f64();
    println!();
    println!("Resumen");
    println!("  Latidos detectados: {}", beats.len());
    println!(
        "  Alertas: {} emergencia · {} advertencia · {} precaución · {} info",
        alerts[3], alerts[2], alerts[1], alerts[0]
    );
    println!(
        "  Procesado en {elapsed:.2} s  ({:.0}× tiempo real)",
        dur_s / elapsed.max(1e-9)
    );

    if !o.eval {
        return Ok(true);
    }
    let atr = o.record.with_extension("atr");
    let reference: Vec<u64> = read_annotations(&atr)
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|a| a.is_beat())
        .map(|a| a.sample)
        .collect();
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "150 ms"
    )]
    let tol = (0.150 * fs64).round() as u64;
    let m = match_beats(&reference, &beats, tol);
    println!();
    println!(
        "Evaluación EC57 (tolerancia 150 ms) contra {}",
        atr.display()
    );
    println!("  Latidos de referencia: {}", reference.len());
    println!("  VP {}  ·  FN {}  ·  FP {}", m.tp, m.fn_, m.fp);
    println!("  Sensibilidad (Se): {:.2} %", m.sensitivity() * 100.0);
    println!("  Valor predictivo positivo (+P): {:.2} %", m.ppv() * 100.0);

    let mut ok = true;
    if let Some(min) = o.min_se
        && m.sensitivity() < min
    {
        println!("  ✗ Se por debajo del mínimo ({:.2} %)", min * 100.0);
        ok = false;
    }
    if let Some(min) = o.min_ppv
        && m.ppv() < min
    {
        println!("  ✗ +P por debajo del mínimo ({:.2} %)", min * 100.0);
        ok = false;
    }
    Ok(ok)
}

fn bump(counts: &mut [u32; 4], level: AlertLevel) {
    let i = match level {
        AlertLevel::Info => 0,
        AlertLevel::Caution => 1,
        AlertLevel::Warning => 2,
        AlertLevel::Emergency => 3,
    };
    if let Some(c) = counts.get_mut(i) {
        *c += 1;
    }
}

fn main() -> ExitCode {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(msg) => {
            if msg.is_empty() {
                print!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            eprintln!("error: {msg}\n");
            eprint!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run(&opts) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}
