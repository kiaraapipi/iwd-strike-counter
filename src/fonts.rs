use eframe::egui::{
    self,
    text::{FontData, FontDefinitions, FontFamily},
    FontId, TextStyle,
};
use std::sync::Arc;

const REGULAR: &str = "Lato-Regular";
const BOLD: &str = "Lato-Bold";
const EXTRA_BOLD: &str = "Lato-ExtraBold";
const BLACK: &str = "Lato-Black";

const REGULAR_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/fonts/Lato-Regular.ttf"));
const BOLD_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/fonts/Lato-Bold.ttf"));
const EXTRA_BOLD_BYTES: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/fonts/Lato-ExtraBold.ttf"));
const BLACK_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/fonts/Lato-Black.ttf"));

/// Applique exactement le repli validé : 650→700, 750→800, 850→900 et 950→900.
pub const fn resolved_weight(weight: u16) -> u16 {
    match weight {
        0..=649 => 400,
        650..=749 => 700,
        750..=849 => 800,
        _ => 900,
    }
}

fn family_name(weight: u16) -> &'static str {
    match resolved_weight(weight) {
        400 => REGULAR,
        700 => BOLD,
        800 => EXTRA_BOLD,
        900 => BLACK,
        _ => unreachable!("graisse Lato inattendue"),
    }
}

pub fn family(weight: u16) -> FontFamily {
    FontFamily::Name(Arc::from(family_name(weight)))
}

pub fn font(size: f32, weight: u16) -> FontId {
    FontId::new(size, family(weight))
}

pub fn definitions() -> FontDefinitions {
    let mut definitions = FontDefinitions::empty();
    for (name, bytes) in [
        (REGULAR, REGULAR_BYTES),
        (BOLD, BOLD_BYTES),
        (EXTRA_BOLD, EXTRA_BOLD_BYTES),
        (BLACK, BLACK_BYTES),
    ] {
        definitions
            .font_data
            .insert(name.to_owned(), FontData::from_static(bytes));
    }

    // Tout texte non explicite reste en Lato Regular, y compris les anciens
    // appels Monospace. Les quatre graisses nommées sont utilisées par font().
    definitions
        .families
        .insert(FontFamily::Proportional, vec![REGULAR.to_owned()]);
    definitions
        .families
        .insert(FontFamily::Monospace, vec![REGULAR.to_owned()]);
    for weight in [400, 700, 800, 900] {
        definitions
            .families
            .insert(family(weight), vec![family_name(weight).to_owned()]);
    }
    definitions
}

pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(definitions());
    ctx.style_mut(|style| {
        for (text_style, size, weight) in [
            (TextStyle::Heading, 24.0, 700),
            (TextStyle::Body, 14.0, 400),
            (TextStyle::Monospace, 14.0, 400),
            (TextStyle::Button, 14.0, 700),
            (TextStyle::Small, 11.0, 400),
        ] {
            style.text_styles.insert(text_style, font(size, weight));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::text::Fonts;

    #[test]
    fn weight_fallback_matches_the_validated_css_mapping() {
        assert_eq!(resolved_weight(400), 400);
        assert_eq!(resolved_weight(649), 400);
        assert_eq!(resolved_weight(650), 700);
        assert_eq!(resolved_weight(700), 700);
        assert_eq!(resolved_weight(749), 700);
        assert_eq!(resolved_weight(750), 800);
        assert_eq!(resolved_weight(800), 800);
        assert_eq!(resolved_weight(849), 800);
        assert_eq!(resolved_weight(850), 900);
        assert_eq!(resolved_weight(900), 900);
        assert_eq!(resolved_weight(950), 900);
    }

    #[test]
    fn all_four_lato_weights_have_tabular_digits() {
        let fonts = Fonts::new(1.0, 1024, definitions());
        for weight in [400, 700, 800, 900] {
            let font = font(100.0, weight);
            let first = fonts.glyph_width(&font, '0');
            for digit in '1'..='9' {
                let width = fonts.glyph_width(&font, digit);
                assert!(
                    (width - first).abs() < 0.001,
                    "graisse {weight}, chiffre {digit}: {width} != {first}"
                );
            }
        }
    }

    #[test]
    fn lato_covers_the_interface_glyphs_without_a_fallback_font() {
        let fonts = Fonts::new(1.0, 1024, definitions());
        let sample = concat!(
            "iWD! iWD Strike Counter Paramètres Toujours au-dessus Mode d’affichage ",
            "Compact Normal Reset sécurisé Ouvre la protection avant d’accéder au bouton. ",
            "open here RESET SÉCURISÉ Confirmer le Reset Entrez votre nombre de clics ",
            "Nombre de clics La valeur actuelle exacte est requise. Valeur incorrecte. ",
            "Le compteur n’a pas changé. Annuler Confirmer CLICS Visuel Béret Counter Spell ",
            "Mode test : total de clics, dossier jetable Appliquer Chiffres uniquement ; ",
            "Entrée pour appliquer. Saisis un total avant d’appliquer. Chiffres ASCII uniquement, ",
            "sans espace ni signe. Total trop grand ; maximum : 18446744073709551615. ",
            "Sauvegarde dans le dossier de test… Total appliqué et sauvegardé dans le dossier de test. ",
            "Application impossible : Sauvegarde impossible : ",
            "entrer le nombre de clique actuel pour confirmer BACKSPACE CONFIRMER ",
            "Valeur incorrecte. Utilise BACKSPACE ou referme le couvercle. ",
            "20 chiffres maximum sur l’afficheur. Clic impossible : Reset impossible : ",
            "Pince de defuse Stubba Épée FAMAS Logo I Will Deny Patch iWD San Paro Delicia ",
            "0123456789  …ÉéÈèÀàÇçÙùÛûÔôÎîÂâËëÏïÜüœŒæÆ«»’"
        );
        for weight in [400, 700, 800, 900] {
            assert!(
                fonts.has_glyphs(&font(14.0, weight), sample),
                "glyphes absents dans la graisse {weight}"
            );
        }
    }
}
