mod dbc_parser;
use dbc_parser::DbcParser;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tauri_plugin_dialog::DialogExt;
use serde::Serialize;

// ── Frame struct ──────────────────────────────────────────────────
#[derive(Serialize, Clone)]
struct CanFrameEvent {
    id:           u32,
    id_hex:       String,
    dlc:          u8,
    data_hex:     Vec<String>,
    timestamp_ms: u64,
    signals:      std::collections::HashMap<String, f64>,
}

// ── Simulator state ───────────────────────────────────────────────
struct SimulatorState {
    running: bool,
    dbc:     Option<DbcParser>, 
}

// ── Commands ──────────────────────────────────────────────────────

#[tauri::command]
fn cmd_start_can(
    iface: String,
    app:   AppHandle,
    state: tauri::State<Arc<Mutex<SimulatorState>>>,
) -> Result<String, String> {
    let mut s = state.lock().unwrap();
    if s.running { return Err("Already running".into()); }
    s.running = true;
    drop(s);

    let state_clone = state.inner().clone();
    let app_clone   = app.clone();

    std::thread::spawn(move || {
        let mut tick: u64 = 0;

        loop {
            {
                let s = state_clone.lock().unwrap();
                if !s.running { break; }
            }
            tick += 1;

            // Fake raw bytes generate karo
            let rpm     = 2400.0 + 1600.0 * (tick as f64 * 0.05).sin();
            let temp    = 82.0   + 12.0   * (tick as f64 * 0.01).sin();
            let speed   = 60.0   + 50.0   * (tick as f64 * 0.03).cos().abs();
            let voltage = 13.2   + 1.2    * (tick as f64 * 0.02).sin();

            // Frame 1 — 0x123 (ID=291 decimal)
            let raw_rpm  = (rpm  / 0.25) as u32;
            let raw_temp = (temp + 40.0)  as u8;
            let data1 = [
                (raw_rpm & 0xFF) as u8,
                ((raw_rpm >> 8) & 0xFF) as u8,
                raw_temp, 0, 0, 0, 0, 0
            ];

            // Frame 2 — 0x200 (ID=512 decimal)
            let raw_speed = (speed / 0.01) as u32;
            let data2 = [
                (raw_speed & 0xFF) as u8,
                ((raw_speed >> 8) & 0xFF) as u8,
                (raw_speed & 0xFF) as u8,
                ((raw_speed >> 8) & 0xFF) as u8,
                0, 0, 0, 0
            ];

            // Frame 3 — 0x300 (ID=768 decimal)
            let raw_volt = (voltage / 0.001) as u32;
            let data3 = [
                (raw_volt & 0xFF) as u8,
                ((raw_volt >> 8) & 0xFF) as u8,
                0, 0, 0, 0, 0, 0
            ];

            // DBC se decode karo agar loaded hai
            let frames = vec![
                (0x123u32, data1.to_vec(), "0x123"),
                (0x200u32, data2.to_vec(), "0x200"),
                (0x300u32, data3.to_vec(), "0x300"),
            ];

            for (id, data, id_hex) in frames {
                let signals = {
                    let s = state_clone.lock().unwrap();
                    if let Some(ref dbc) = s.dbc {
                        // DBC se real signals
                        dbc.decode_frame(id, &data)
                           .map(|(_, sigs)| sigs)
                           .unwrap_or_default()
                    } else {
                        // DBC nahi hai — default signals
                        let mut m = std::collections::HashMap::new();
                        match id {
                            0x123 => {
                                m.insert("RPM".into(), rpm);
                                m.insert("Temperature".into(), temp);
                            }
                            0x200 => {
                                m.insert("FrontLeft".into(),  speed);
                                m.insert("FrontRight".into(), speed + 0.5);
                            }
                            0x300 => {
                                m.insert("BattVoltage".into(), voltage);
                            }
                            _ => {}
                        }
                        m
                    }
                };

                let frame = CanFrameEvent {
                    id,
                    id_hex: id_hex.into(),
                    dlc: data.len() as u8,
                    data_hex: data.iter()
                        .map(|b| format!("{:02X}", b))
                        .collect(),
                    timestamp_ms: tick * 200,
                    signals,
                };

                let _ = app_clone.emit("can_frame", &frame);
            }

            std::thread::sleep(Duration::from_millis(200));
        }
    });

    Ok(format!("Simulator started on {}", iface))
}
#[tauri::command]
fn cmd_stop_can(
    state: tauri::State<Arc<Mutex<SimulatorState>>>,
) -> String {
    let mut s = state.lock().unwrap();
    s.running = false;
    "Simulator stopped".into()
}

#[tauri::command]
async fn cmd_load_dbc(app: AppHandle) -> Result<String, String> {
    let file = app
        .dialog()
        .file()
        .set_title("Select DBC File")
        .add_filter("DBC Database", &["dbc"])
        .blocking_pick_file();

    match file {
        Some(path) => {
            let path_str = path.to_string();
            match std::fs::read_to_string(&path_str) {
                Ok(content) => {
                    let msg_count = content.lines()
                        .filter(|l| l.starts_with("BO_")).count();
                    let sig_count = content.lines()
                        .filter(|l| l.trim().starts_with("SG_")).count();
                    Ok(format!("✅ {} messages, {} signals loaded!", msg_count, sig_count))
                }
                Err(e) => Err(format!("Read error: {}", e)),
            }
        }
        None => Err("cancelled".into()),
    }
}

pub fn run() {
    let sim_state = Arc::new(Mutex::new(SimulatorState {
        running: false,
        dbc:     None,      // ← add karo
    }));

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(sim_state)
        .invoke_handler(tauri::generate_handler![
            cmd_start_can,
            cmd_stop_can,
            cmd_load_dbc,
        ])
        .run(tauri::generate_context!())
        .expect("Tauri app error");
}