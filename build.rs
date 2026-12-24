use std::{env, fs, path::PathBuf};

const FONTS: [(&str, usize, u16); 4] = [
    ("Lato-Regular.ttf", 656_568, 400),
    ("Lato-Bold.ttf", 656_544, 700),
    ("Lato-ExtraBold.ttf", 613_920, 800),
    ("Lato-Black.ttf", 664_748, 900),
];

fn base64_value(byte: u8) -> Result<u8, String> {
    match byte {
        b'A'..=b'Z' => Ok(byte - b'A'),
        b'a'..=b'z' => Ok(byte - b'a' + 26),
        b'0'..=b'9' => Ok(byte - b'0' + 52),
        b'+' => Ok(62),
        b'/' => Ok(63),
        _ => Err(format!("Caractère Base64 invalide : {:?}", byte as char)),
    }
}

fn decode_base64(input: &[u8]) -> Result<Vec<u8>, String> {
    let clean: Vec<u8> = input
        .iter()
        .copied()
        .filter(|byte| !byte.is_ascii_whitespace())
        .collect();
    if clean.is_empty() || clean.len() % 4 != 0 {
        return Err("Longueur Base64 invalide".into());
    }

    let mut output = Vec::with_capacity(clean.len() / 4 * 3);
    for (index, chunk) in clean.chunks_exact(4).enumerate() {
        let last = index + 1 == clean.len() / 4;
        if chunk[0] == b'=' || chunk[1] == b'=' || (!last && chunk[2..].contains(&b'=')) {
            return Err("Padding Base64 invalide".into());
        }
        let a = base64_value(chunk[0])? as u32;
        let b = base64_value(chunk[1])? as u32;
        let c = if chunk[2] == b'=' {
            0
        } else {
            base64_value(chunk[2])? as u32
        };
        let d = if chunk[3] == b'=' {
            0
        } else {
            base64_value(chunk[3])? as u32
        };
        if chunk[2] == b'=' && chunk[3] != b'=' {
            return Err("Padding Base64 invalide".into());
        }
        let value = (a << 18) | (b << 12) | (c << 6) | d;
        output.push((value >> 16) as u8);
        if chunk[2] != b'=' {
            output.push((value >> 8) as u8);
        }
        if chunk[3] != b'=' {
            output.push(value as u8);
        }
    }
    Ok(output)
}

fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, String> {
    let raw = bytes
        .get(offset..offset + 2)
        .ok_or_else(|| "Table TTF tronquée".to_string())?;
    Ok(u16::from_be_bytes([raw[0], raw[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, String> {
    let raw = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| "Table TTF tronquée".to_string())?;
    Ok(u32::from_be_bytes([raw[0], raw[1], raw[2], raw[3]]))
}

fn weight_class(bytes: &[u8]) -> Result<u16, String> {
    if bytes.get(0..4) != Some(&[0_u8, 1, 0, 0][..]) {
        return Err("Signature TrueType invalide".into());
    }
    let table_count = read_u16(bytes, 4)? as usize;
    for index in 0..table_count {
        let record = 12 + index * 16;
        if bytes.get(record..record + 4) == Some(&b"OS/2"[..]) {
            let offset = read_u32(bytes, record + 8)? as usize;
            return read_u16(bytes, offset + 4);
        }
    }
    Err("Table OS/2 absente".into())
}

fn main() {
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR absent"));
    let font_dir = out_dir.join("fonts");
    fs::create_dir_all(&font_dir).expect("Création du dossier de polices impossible");

    for (name, expected_len, expected_weight) in FONTS {
        let source = format!("assets/fonts/{name}.base64");
        println!("cargo:rerun-if-changed={source}");
        let encoded = fs::read(&source).unwrap_or_else(|error| {
            panic!("Lecture de {source} impossible : {error}");
        });
        let decoded = decode_base64(&encoded)
            .unwrap_or_else(|error| panic!("Décodage de {source} impossible : {error}"));
        assert_eq!(
            decoded.len(),
            expected_len,
            "Taille inattendue pour {name}; vérifier la provenance et le SHA-256 documenté"
        );
        assert_eq!(
            weight_class(&decoded)
                .unwrap_or_else(|error| panic!("Police {name} invalide : {error}")),
            expected_weight,
            "Graisse inattendue pour {name}"
        );
        fs::write(font_dir.join(name), decoded)
            .unwrap_or_else(|error| panic!("Écriture de {name} impossible : {error}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_decoder_handles_padding_and_whitespace() {
        assert_eq!(decode_base64(b" TQ==\n").unwrap(), b"M");
        assert_eq!(decode_base64(b"TWE=").unwrap(), b"Ma");
        assert_eq!(decode_base64(b"TWFu").unwrap(), b"Man");
        assert!(decode_base64(b"TQ=").is_err());
        assert!(decode_base64(b"T=== ").is_err());
    }
}
