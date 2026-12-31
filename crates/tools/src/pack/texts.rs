//! The two texts that travel with the map: how to use it (`LEGGIMI.md`) and
//! whose data it is (`CREDITI.md`). In Italian, like the documents of the
//! project; the fixed part of the first is the file beside this one.

use rimini_scans::Set;

/// `LEGGIMI.md` as written by hand, with `{{names}}` where the facts go.
const README: &str = include_str!("LEGGIMI.md");
/// The credits of the whole project: whoever uses the map gets them all.
const PROJECT_CREDITS: &str = include_str!("../../../../docs/CREDITI.md");

/// Whose data the map is made of, in one line: what goes inside the files.
pub(crate) const COPYRIGHT: &str = "Mappa © OpenStreetMap contributors (ODbL 1.0) · rilievi aerei: Regione Emilia-Romagna (CC BY 4.0) · catasto: Agenzia delle Entrate (CC BY 4.0) · materiali fotografici: Poly Haven (CC0 1.0)";

/// Fills the names of a text with their facts. A name nobody gave a fact
/// for is an error: a text with a hole in it does not leave.
fn filled(text: &str, facts: &[(&str, String)]) -> Result<String, String> {
    let mut filled = text.to_owned();
    for (name, fact) in facts {
        filled = filled.replace(&format!("{{{{{name}}}}}"), fact);
    }
    match filled.find("{{") {
        Some(hole) => {
            let rest: String = filled[hole..].chars().take(40).collect();
            Err(format!("nothing to write in place of {rest}"))
        }
        None => Ok(filled),
    }
}

/// `LEGGIMI.md` with its facts.
pub(crate) fn readme(facts: &[(&str, String)]) -> Result<String, String> {
    filled(README, facts)
}

/// A whole number with a dot every three digits, as Italians write it.
pub(crate) fn thousands(number: usize) -> String {
    let digits = number.to_string();
    let mut written = String::new();
    for (place, digit) in digits.chars().enumerate() {
        if place > 0 && (digits.len() - place).is_multiple_of(3) {
            written.push('.');
        }
        written.push(digit);
    }
    written
}

/// `CREDITI.md`: what must be repeated by whoever publishes something made
/// with the map, the photographic sets that are in this very package, and
/// then the credits of the project as they are.
pub(crate) fn credits(sets: &[&Set]) -> String {
    let mut text = String::from(
        "# Crediti del pacchetto della mappa\n\n\
         Chi pubblica qualcosa fatto con questa mappa **deve** mostrare, dove si \
         leggono i crediti:\n\n\
         - **Mappa © OpenStreetMap contributors**, Open Database License (ODbL) 1.0 — \
         <https://www.openstreetmap.org/copyright>, col collegamento o l'indirizzo.\n\
         - **Rilievi aerei: Regione Emilia-Romagna**, CC BY 4.0 (terreno, altezze, \
         ortofoto), dicendo che i dati sono stati elaborati — \
         <https://geoportale.regione.emilia-romagna.it>.\n\
         - **Cartografia catastale: Agenzia delle Entrate**, CC BY 4.0 (i confini fra \
         le case dentro alcuni isolati), elaborata anche questa.\n\n\
         La ODbL chiede una cosa in più: chi **distribuisce i dati** della mappa \
         modificati (per esempio questi file cambiati, e non solo un gioco che li \
         mostra) deve offrirli con la stessa licenza. Nel dubbio vale il testo della \
         licenza: <https://opendatacommons.org/licenses/odbl/1-0/>.\n\n\
         Non è un obbligo, ma lo facciamo:\n\n\
         - Materiali fotografici: **Poly Haven**, CC0 1.0 (pubblico dominio) — \
         <https://polyhaven.com>.\n\
         - **Wikimedia Commons** e **KartaView** (CC BY e CC BY-SA, autori più \
         sotto): fotografie usate come **fonti di misure**. Nessuna loro immagine è \
         nel pacchetto.\n\n\
         In una riga:\n\n",
    );
    text.push_str("> ");
    text.push_str(COPYRIGHT);
    text.push_str("\n\n## Materiali fotografici in questo pacchetto\n\n");
    if sets.is_empty() {
        text.push_str(
            "Nessuno: tutte le texture di questo pacchetto sono dipinte in codice e \
             fanno parte del progetto.\n",
        );
    }
    let listed: Vec<String> = sets
        .iter()
        .map(|set| {
            let authors = if set.authors.is_empty() {
                "autore non indicato".to_owned()
            } else {
                set.authors.join(", ")
            };
            format!(
                "- `{}`: «{}», {authors} — {} — <{}>\n",
                set.surface.slug(),
                set.name,
                set.licence,
                set.page
            )
        })
        .collect();
    text.push_str(&listed.concat());
    text.push_str(
        "\nLe superfici che qui non compaiono hanno texture dipinte in codice, parte \
         del progetto.\n\n---\n\nQui sotto, per intero, i crediti del progetto da cui \
         la mappa nasce (`docs/CREDITI.md`): le fotografie citate sono servite a \
         prendere misure, nessuna è dentro il pacchetto.\n\n",
    );
    // The project's own title one step down: this file has its own.
    text.push_str(&PROJECT_CREDITS.replacen(
        "# Crediti e licenze",
        "## Crediti e licenze del progetto",
        1,
    ));
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_leaves_only_with_every_name_filled() {
        let facts = [("nome", "Rimini".to_owned()), ("formato", "1".to_owned())];
        assert_eq!(
            filled("{{nome}}, formato {{formato}} ({{nome}})", &facts),
            Ok("Rimini, formato 1 (Rimini)".to_owned())
        );
        let hole = filled("{{nome}} del {{data}}", &facts).expect_err("a hole");
        assert!(hole.contains("{{data}}"), "{hole}");
        // The text written by hand names only what `pack` knows how to fill:
        // with nothing given, the first hole is reported.
        assert!(readme(&[]).is_err());
    }

    #[test]
    fn numbers_are_written_as_italians_read_them() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1000), "1.000");
        assert_eq!(thousands(3_456_789), "3.456.789");
        assert_eq!(thousands(12_345), "12.345");
    }

    #[test]
    fn the_credits_name_who_must_be_named_and_carry_those_of_the_project() {
        let text = credits(&[]);
        for owed in [
            "OpenStreetMap contributors",
            "ODbL",
            "Regione Emilia-Romagna",
            "CC BY 4.0",
            "Agenzia delle Entrate",
            "Poly Haven",
            "Wikimedia Commons",
            "KartaView",
            "Nessuna loro immagine",
            "dipinte in codice",
            "## Crediti e licenze del progetto",
            "Che cosa NON è stato usato",
        ] {
            assert!(text.contains(owed), "{owed}");
        }
        // One title only.
        assert_eq!(text.matches("\n# ").count(), 0);
        assert!(text.starts_with("# Crediti del pacchetto"));
    }
}
