//! What an import found, and what it had to leave out.

use std::collections::BTreeMap;
use std::fmt;

/// The account of an import: for people, and for the tests.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// When the data were current, as the source writes it (may be empty).
    pub data_date: String,
    /// Elements of the source, by kind: nodes, ways, relations.
    pub read: [usize; 3],
    /// Corrections applied on top of the source.
    pub corrections: usize,
    /// Buildings whose height was measured from the air.
    pub measured: usize,
    /// Buildings of the map cut into their bodies, where the heights measured
    /// over them change; and how many bodies they make together.
    pub split: (usize, usize),
    /// Buildings whose eaves were set so that, seen from the air, they are as
    /// high as they were measured.
    pub settled: usize,
    /// Buildings the survey has nothing over though the picture shows their
    /// tiles: as high as the lowest house they lean on.
    pub as_their_neighbours: usize,
    /// Pieces of a block with nothing on them: yards, left open.
    pub yards: usize,
    /// Roofs somebody saw on the picture from the air, given to a building.
    pub roofs_by_eye: usize,
    /// What stands on the roofs: seen there, or put where it usually is.
    pub on_roofs: crate::on_roofs::OnRoofCount,
    /// The signs that hang on the walls.
    pub signs: crate::signs::SignCount,
    /// Roofs whose colour was seen in the picture from the air: those of
    /// tiles, and those of anything else.
    pub roofs_seen: (usize, usize),
    /// Roofs measured from the air: those the file holds and believes, those
    /// given to a building or to a body, and those left out because their
    /// numbers make no roof.
    pub roofs_measured: (usize, usize, usize),
    /// Buildings (or bodies of buildings) opened where a lane goes through
    /// them.
    pub opened: usize,
    /// The lowest and the highest ground of the map, in decimetres above
    /// the sea, where the ground was measured.
    pub ground: Option<(i32, i32)>,
    /// Pieces of the designs of the pavings: those laid, and those left out
    /// because their numbers make no sense or they lie outside the map.
    pub inlays: (usize, usize),
    /// Parts of the squares whose cubes are laid as somebody saw them: those
    /// that count, and those left out like the pieces of a design.
    pub beds: (usize, usize),
    /// Lids and grates in the ground, and those left out.
    pub covers: (usize, usize),
    /// Streets of which somebody measured what lies beside the carriageway,
    /// and descriptions left out because they make no sense.
    pub sections: (usize, usize),
    /// The trees: how many, and from where.
    pub trees: crate::trees::TreeCount,
    /// Houses somebody told from the rest of their block: those that stand
    /// as buildings of their own, and those left out because they do not
    /// fit the wall of their block.
    pub houses: (usize, usize),
    /// What somebody drew beside the map: lines drawn again where they were
    /// measured, and elements the map does not have.
    pub drawn: (usize, usize),
    /// Steps and platforms somebody wrote down: those one can walk on, and
    /// those left out because their measures make no sense.
    pub walkways: (usize, usize),
    /// Ends of measured porticoes nobody saw: those opened because one walks
    /// on beyond them (an estimate), and those left closed.
    pub portico_ends: (usize, usize),
    /// Each of those ends: the house and the place, whether it was opened.
    pub portico_places: Vec<(String, bool)>,
    /// Stairs of the map: those with their steps, and those left as slopes
    /// because the ground of the city does not climb there.
    pub stairs: (usize, usize),
    /// What the years left on the walls: elements and pieces of ground that
    /// have a patina, marks somebody saw, marks that are estimates.
    pub patinas: (usize, usize, usize),
    /// Quays lower than the town, measured along the water.
    pub quays: usize,
    /// Tracks and platforms of the railway, and how many of the platforms
    /// are as high as they were measured from the air; roads raised to the
    /// rails where they cross the tracks.
    pub railway: [usize; 4],
    /// What was left out, by reason: the elements, as `way/123`.
    pub left_out: BTreeMap<&'static str, Vec<String>>,
}

impl Report {
    pub(crate) fn leave_out(&mut self, reason: &'static str, element: &str) {
        self.left_out
            .entry(reason)
            .or_default()
            .push(element.to_owned());
    }

    /// How many elements were left out, for whatever reason.
    pub fn left_out_count(&self) -> usize {
        self.left_out.values().map(Vec::len).sum()
    }

    /// What somebody described by hand: houses inside the blocks, lines and
    /// things drawn beside the map.
    fn described(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.houses != (0, 0) {
            writeln!(
                f,
                "case descritte dentro gli isolati: {} in piedi, {} scartate",
                self.houses.0, self.houses.1
            )?;
        }
        if self.drawn != (0, 0) {
            writeln!(
                f,
                "disegnati accanto alla mappa: {} linee rimesse al loro posto, {} elementi nuovi",
                self.drawn.0, self.drawn.1
            )?;
        }
        if self.walkways != (0, 0) {
            writeln!(
                f,
                "scale e pavimenti scritti a mano: {} in piedi, {} scartati",
                self.walkways.0, self.walkways.1
            )?;
        }
        if self.portico_ends != (0, 0) {
            writeln!(
                f,
                "capi dei portici che nessuno ha visto: {} aperti (stima: di là si passa), {} chiusi (di là c'è un muro)",
                self.portico_ends.0, self.portico_ends.1
            )?;
            for (place, open) in &self.portico_places {
                let how = if *open { "aperto" } else { "chiuso" };
                writeln!(f, "  {place}: {how}")?;
            }
        }
        if self.stairs != (0, 0) {
            writeln!(
                f,
                "scale della mappa: {} coi loro gradini, {} in piano (lì il terreno non sale)",
                self.stairs.0, self.stairs.1
            )?;
        }
        if self.signs != crate::signs::SignCount::default() {
            writeln!(
                f,
                "insegne, targhe e civici: {} ({} senza scritta perché non si legge, {} luminose)",
                self.signs.hung, self.signs.blank, self.signs.lit
            )?;
        }
        if self.quays != 0 {
            writeln!(f, "banchine basse lungo l'acqua: {}", self.quays)?;
        }
        Ok(())
    }
}

impl Report {
    /// What is known of the roofs and of what stands on them, in lines.
    fn on_the_roofs(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.roofs_seen != (0, 0) {
            writeln!(
                f,
                "tetti visti dall'alto: {} (a coppi {}, d'altro {})",
                self.roofs_seen.0 + self.roofs_seen.1,
                self.roofs_seen.0,
                self.roofs_seen.1
            )?;
        }
        if self.roofs_by_eye > 0 {
            writeln!(f, "tetti visti a occhio dall'alto: {}", self.roofs_by_eye)?;
        }
        if self.on_roofs != crate::on_roofs::OnRoofCount::default() {
            writeln!(
                f,
                "sui tetti: {} cose viste dall'alto, {} comignoli e canne stimati",
                self.on_roofs.seen, self.on_roofs.estimated
            )?;
        }
        if self.roofs_measured != (0, 0, 0) {
            writeln!(
                f,
                "tetti misurati dall'alto: {} posati su {} nel file, {} scartati",
                self.roofs_measured.1, self.roofs_measured.0, self.roofs_measured.2
            )?;
        }
        Ok(())
    }

    /// What was laid on the ground beyond what the map says, in lines.
    fn on_the_ground(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.inlays != (0, 0) {
            writeln!(
                f,
                "disegni delle pavimentazioni: {} pezzi posati, {} scartati",
                self.inlays.0, self.inlays.1
            )?;
        }
        if self.beds != (0, 0) {
            writeln!(
                f,
                "posa dei cubetti: {} pezzi di piazza, {} scartati",
                self.beds.0, self.beds.1
            )?;
        }
        if self.railway != [0; 4] {
            let [tracks, platforms, high, crossings] = self.railway;
            writeln!(
                f,
                "ferrovia: {tracks} binari, {platforms} marciapiedi ({high} con la quota del rilievo), {crossings} attraversamenti a raso"
            )?;
        }
        if self.covers != (0, 0) {
            writeln!(
                f,
                "chiusini e caditoie: {}, {} scartati",
                self.covers.0, self.covers.1
            )?;
        }
        if self.sections != (0, 0) {
            writeln!(
                f,
                "strade con le loro fasce ai lati: {}, {} descrizioni scartate",
                self.sections.0, self.sections.1
            )?;
        }
        Ok(())
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [nodes, ways, relations] = self.read;
        writeln!(
            f,
            "letti: {nodes} punti, {ways} linee, {relations} relazioni"
        )?;
        if !self.data_date.is_empty() {
            writeln!(f, "dati aggiornati al: {}", self.data_date)?;
        }
        if self.corrections > 0 {
            writeln!(f, "correzioni applicate: {}", self.corrections)?;
        }
        if self.measured > 0 {
            writeln!(f, "altezze misurate dall'aereo: {} edifici", self.measured)?;
        }
        if self.split.0 > 0 {
            writeln!(
                f,
                "edifici divisi nei loro corpi: {} (ne fanno {})",
                self.split.0, self.split.1
            )?;
        }
        if self.settled > 0 {
            writeln!(
                f,
                "gronde messe dove le vede l'aereo: {} edifici; {} più nuovi del rilievo, alti come il vicino più basso; {} cortili aperti",
                self.settled, self.as_their_neighbours, self.yards
            )?;
        }
        self.on_the_roofs(f)?;
        self.on_the_ground(f)?;
        if self.trees != crate::trees::TreeCount::default() {
            let trees = &self.trees;
            writeln!(
                f,
                "alberi: {} ({} della mappa, {} nei filari, {} visti dall'alto); altezza misurata \
                 per {}, portamento noto per {}; {} lasciati fuori, {} misure scartate",
                trees.all(),
                trees.mapped,
                trees.in_rows,
                trees.seen,
                trees.with_height,
                trees.with_form,
                trees.left_out,
                trees.bad_measures
            )?;
        }
        self.described(f)?;
        if self.patinas.0 > 0 {
            let (all, seen, estimated) = self.patinas;
            writeln!(
                f,
                "superfici vissute: {all} fra edifici, muri e pezzi di suolo ({seen} segni visti, {estimated} stimati)"
            )?;
        }
        if self.opened > 0 {
            writeln!(f, "edifici aperti da un passaggio: {}", self.opened)?;
        }
        if let Some((lowest, highest)) = self.ground {
            writeln!(
                f,
                "terreno: da {:.1} a {:.1} m sul mare",
                f64::from(lowest) * 0.1,
                f64::from(highest) * 0.1
            )?;
        }
        if self.left_out.is_empty() {
            return writeln!(f, "niente lasciato fuori");
        }
        writeln!(f, "lasciati fuori: {}", self.left_out_count())?;
        for (reason, elements) in &self.left_out {
            let shown: Vec<&str> = elements.iter().take(4).map(String::as_str).collect();
            let more = if elements.len() > shown.len() {
                ", …"
            } else {
                ""
            };
            writeln!(
                f,
                "  {reason}: {} ({}{more})",
                elements.len(),
                shown.join(", ")
            )?;
        }
        Ok(())
    }
}
