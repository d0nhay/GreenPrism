use std::env;
use std::fs;
use std::path::PathBuf;

const MASK: [u8; 32] = [
    0xA7, 0x3C, 0x91, 0x5E, 0xD2, 0x48, 0x19, 0xF4,
    0x6B, 0x83, 0x2F, 0xC6, 0x55, 0x0E, 0xBA, 0x71,
    0x44, 0xE9, 0x62, 0x1D, 0x8F, 0x35, 0xCB, 0x96,
    0x7A, 0x21, 0xDF, 0x50, 0xB8, 0x03, 0x6E, 0xF1,
];

fn generate_embedded_cf() {
    println!("cargo:rerun-if-changed=local_secrets.txt");
    println!("cargo:rerun-if-env-changed=GREENPRISM_CF_API_KEY");

    let mut raw_key = env::var("GREENPRISM_CF_API_KEY")
        .unwrap_or_default()
        .trim()
        .to_string();

    if raw_key.is_empty() {
        let secret_path = PathBuf::from("local_secrets.txt");
        if let Ok(contents) = fs::read_to_string(&secret_path) {
            raw_key = contents.trim().to_string();
        }
    }

    let encoded: Vec<u8> = raw_key
        .as_bytes()
        .iter()
        .enumerate()
        .map(|(i, &b)| {
            let k = MASK[i % MASK.len()] ^ ((i.wrapping_mul(31).wrapping_add(17)) as u8);
            b ^ k
        })
        .collect();

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let dst = out_dir.join("embedded_cf.rs");
    let mut code = String::new();
    code.push_str("const MASK: [u8; 32] = [\n");
    for chunk in MASK.chunks(8) {
        code.push_str("    ");
        for b in chunk {
            code.push_str(&format!("0x{:02X}, ", b));
        }
        code.push('\n');
    }
    code.push_str("];\n");
    code.push_str("const ENC: &[u8] = &[\n");
    for chunk in encoded.chunks(12) {
        code.push_str("    ");
        for b in chunk {
            code.push_str(&format!("0x{:02X}, ", b));
        }
        code.push('\n');
    }
    code.push_str("];\n");
    code.push_str(
        "pub fn embedded_cf_key() -> String {\n\
         \x20   let decoded: Vec<u8> = ENC\n\
         \x20       .iter()\n\
         \x20       .enumerate()\n\
         \x20       .map(|(i, &b)| {\n\
         \x20           let k = MASK[i % MASK.len()] ^ ((i.wrapping_mul(31).wrapping_add(17)) as u8);\n\
         \x20           b ^ k\n\
         \x20       })\n\
         \x20       .collect();\n\
         \x20   String::from_utf8(decoded).unwrap_or_default()\n\
         }\n",
    );
    fs::write(&dst, code).expect("failed to write embedded_cf.rs");
}

fn main() {
    generate_embedded_cf();
    tauri_build::build();
}
