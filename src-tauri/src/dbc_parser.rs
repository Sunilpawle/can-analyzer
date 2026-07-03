// src-tauri/src/dbc_parser.rs

#[derive(Debug, Clone)]
pub struct DbcSignal {
    pub name:          String,
    pub start_bit:     u32,
    pub bit_length:    u32,
    pub little_endian: bool,
    pub is_signed:     bool,
    pub factor:        f64,
    pub offset:        f64,
    pub min_val:       f64,
    pub max_val:       f64,
    pub unit:          String,
}

#[derive(Debug, Clone)]
pub struct DbcMessage {
    pub id:      u32,
    pub name:    String,
    pub dlc:     u8,
    pub signals: Vec<DbcSignal>,
}

#[derive(Debug, Default)]
pub struct DbcParser {
    pub messages: std::collections::HashMap<u32, DbcMessage>,
}

impl DbcParser {
    pub fn new() -> Self {
        Self::default()
    }

    // DBC file load karo
    pub fn load_file(&mut self, path: &str) -> Result<(), String> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| format!("File read error: {}", e))?;

        self.messages.clear();
        let mut current_id: Option<u32> = None;

        for line in content.lines() {
            let trimmed = line.trim();

            // Message line: BO_ 291 EngineData: 8 ECU
            if trimmed.starts_with("BO_") {
                if let Some(msg) = self.parse_message_line(trimmed) {
                    current_id = Some(msg.id);
                    self.messages.insert(msg.id, msg);
                }
            }
            // Signal line: SG_ RPM : 0|16@1+ (0.25,0) [0|16383] "rpm"
            else if trimmed.starts_with("SG_") {
                if let Some(id) = current_id {
                    if let Some(sig) = self.parse_signal_line(trimmed) {
                        if let Some(msg) = self.messages.get_mut(&id) {
                            msg.signals.push(sig);
                        }
                    }
                }
            }
        }

        Ok(())
    }

    // "BO_ 291 EngineData: 8 ECU" parse karo
    fn parse_message_line(&self, line: &str) -> Option<DbcMessage> {
        // BO_ <id> <name>: <dlc> <sender>
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 4 { return None; }

        let id  = parts[1].parse::<u32>().ok()?;
        let name = parts[2].trim_end_matches(':').to_string();
        let dlc  = parts[3].parse::<u8>().ok()?;

        Some(DbcMessage { id, name, dlc, signals: vec![] })
    }

    // "SG_ RPM : 0|16@1+ (0.25,0) [0|16383] "rpm"" parse karo
    fn parse_signal_line(&self, line: &str) -> Option<DbcSignal> {
        // Parts: SG_ <name> : <start>|<len>@<order><sign> (<factor>,<offset>) [<min>|<max>] "<unit>"
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 7 { return None; }

        let name = parts[1].to_string();
        // parts[2] = ":"
        let bit_info = parts[3]; // "0|16@1+"

        // bit_info parse karo
        let at_pos   = bit_info.find('@')?;
        let pipe_pos = bit_info.find('|')?;

        let start_bit  = bit_info[..pipe_pos].parse::<u32>().ok()?;
        let bit_length = bit_info[pipe_pos+1..at_pos].parse::<u32>().ok()?;

        let order_sign  = &bit_info[at_pos+1..];
        let little_endian = order_sign.starts_with('1');
        let is_signed     = order_sign.ends_with('-');

        // Factor aur offset: "(0.25,0)"
        let factor_str = parts[4]
            .trim_start_matches('(')
            .trim_end_matches(')');
        let (factor, offset) = if let Some(comma) = factor_str.find(',') {
            let f = factor_str[..comma].parse::<f64>().unwrap_or(1.0);
            let o = factor_str[comma+1..].parse::<f64>().unwrap_or(0.0);
            (f, o)
        } else {
            (1.0, 0.0)
        };

        // Min/Max: "[0|16383]"
        let range_str = parts[5]
            .trim_start_matches('[')
            .trim_end_matches(']');
        let (min_val, max_val) = if let Some(p) = range_str.find('|') {
            let mn = range_str[..p].parse::<f64>().unwrap_or(0.0);
            let mx = range_str[p+1..].parse::<f64>().unwrap_or(0.0);
            (mn, mx)
        } else {
            (0.0, 0.0)
        };

        // Unit: "rpm"
        let unit = if parts.len() > 6 {
            parts[6].trim_matches('"').to_string()
        } else {
            String::new()
        };

        Some(DbcSignal {
            name, start_bit, bit_length,
            little_endian, is_signed,
            factor, offset, min_val, max_val, unit,
        })
    }

    // Raw bytes se signal value nikalo
    pub fn extract_signal(&self, data: &[u8], sig: &DbcSignal) -> f64 {
        let mut raw: u64 = 0;

        if sig.little_endian {
            // Intel byte order (LSB first)
            for i in 0..sig.bit_length {
                let bit_pos  = sig.start_bit + i;
                let byte_idx = (bit_pos / 8) as usize;
                let bit_idx  =  bit_pos % 8;
                if byte_idx < data.len() {
                    if (data[byte_idx] >> bit_idx) & 1 == 1 {
                        raw |= 1u64 << i;
                    }
                }
            }
        } else {
            // Motorola byte order (MSB first)
            for i in 0..sig.bit_length {
                let bit_pos  = sig.start_bit as i32 - i as i32;
                if bit_pos < 0 { break; }
                let byte_idx = (bit_pos / 8) as usize;
                let bit_idx  = (bit_pos % 8) as u32;
                if byte_idx < data.len() {
                    if (data[byte_idx] >> bit_idx) & 1 == 1 {
                        raw |= 1u64 << (sig.bit_length - 1 - i);
                    }
                }
            }
        }

        // Signed extension
        let raw_val = if sig.is_signed && sig.bit_length > 0 {
            let sign_bit = 1u64 << (sig.bit_length - 1);
            if raw & sign_bit != 0 {
                (raw | !((1u64 << sig.bit_length) - 1)) as i64 as f64
            } else {
                raw as f64
            }
        } else {
            raw as f64
        };

        // Physical value = raw * factor + offset
        raw_val * sig.factor + sig.offset
    }

    // Ek frame ke saare signals decode karo
    pub fn decode_frame(
        &self,
        id: u32,
        data: &[u8],
    ) -> Option<(String, std::collections::HashMap<String, f64>)> {
        let msg = self.messages.get(&id)?;
        let mut signals = std::collections::HashMap::new();

        for sig in &msg.signals {
            let value = self.extract_signal(data, sig);
            signals.insert(
                format!("{} ({})", sig.name, sig.unit),
                value
            );
        }

        Some((msg.name.clone(), signals))
    }
}