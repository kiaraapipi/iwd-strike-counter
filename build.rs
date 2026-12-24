mod build_mode;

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

fn env_value(name: &str) -> Option<String> {
    env::var(name)
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn local_branch() -> Option<String> {
    let head = fs::read_to_string(".git/HEAD").ok()?;
    let reference = head.trim().strip_prefix("ref: ")?;
    build_mode::branch_from_ref(reference).map(str::to_owned)
}

fn github_branch() -> Option<String> {
    if env_value("GITHUB_ACTIONS").as_deref() != Some("true") {
        return None;
    }
    let reference = env_value("GITHUB_REF")?;
    build_mode::branch_from_ref(&reference).map(str::to_owned)
}

fn development_base_allows_total_edit() -> bool {
    env_value("DEV_BASE_BRANCH").map_or(true, |branch| {
        build_mode::branch_allows_total_edit(&branch)
    })
}

fn total_edit_compiled() -> bool {
    let github_actions = env_value("GITHUB_ACTIONS").as_deref() == Some("true");
    let event = env_value("GITHUB_EVENT_NAME").unwrap_or_default();
    if github_actions && (event == "pull_request" || event == "pull_request_target") {
        // Une PR vers main ou release ne doit jamais activer le mode test,
        // même lorsque sa branche source est une feature.
        let head = env_value("GITHUB_HEAD_REF").unwrap_or_default();
        let base = env_value("GITHUB_BASE_REF").unwrap_or_default();
        return build_mode::branch_allows_total_edit(&head)
            && build_mode::branch_allows_total_edit(&base);
    }

    // Une branche locale réelle est prioritaire sur les variables d’ambiance.
    if let Some(branch) = local_branch() {
        return development_base_allows_total_edit()
            && build_mode::branch_allows_total_edit(&branch);
    }
    // Les checkouts GitHub sont généralement detached : la ref de l’événement
    // est alors la source de vérité, avant le fallback de packaging DEV_BRANCH.
    if let Some(branch) = github_branch() {
        return development_base_allows_total_edit()
            && build_mode::branch_allows_total_edit(&branch);
    }
    if let Some(branch) = env_value("DEV_BRANCH") {
        return development_base_allows_total_edit()
            && build_mode::branch_allows_total_edit(&branch);
    }
    false
}

fn emit_total_edit_cfg() {
    for name in [
        "DEV_BRANCH",
        "DEV_BASE_BRANCH",
        "GITHUB_ACTIONS",
        "GITHUB_EVENT_NAME",
        "GITHUB_REF",
        "GITHUB_HEAD_REF",
        "GITHUB_BASE_REF",
    ] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    println!("cargo:rerun-if-changed=.git/HEAD");
    println!("cargo:rerun-if-changed=build_mode.rs");
    // Émettre les deux valeurs évite qu’une variable externe puisse activer
    // le mode sur une branche interdite.
    let enabled = if total_edit_compiled() { "1" } else { "0" };
    println!("cargo:rustc-env=IWD_TOTAL_EDIT={enabled}");
}

fn main() {
    emit_total_edit_cfg();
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
