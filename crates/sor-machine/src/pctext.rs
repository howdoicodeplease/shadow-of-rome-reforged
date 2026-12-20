//! PC wording for the game's memory-card messages.
//!
//! The save and load screens talk about "memory card (8MB) (for
//! PlayStation®2) in MEMORY CARD slot 1" and the console. On the PC the
//! card is the save folder, so once the game has loaded its message list
//! (`classMESSAGE::set_data`) each such message is rewritten in place, in
//! the game's own language: "No SHADOW OF ROME data in the save folder.",
//! "Do not close the game or switch off your PC." and so on.
//!
//! A message is a run of 6-byte records: a character (its code, its cell in
//! the font sheet and its advance) or a control code (byte 5 = 4: 3 is a
//! line break, 1 ends the message; the rest set colours, waits and choice
//! boxes). Only the text between control codes is replaced; the codes, and
//! so the layout, choices and timing, stay the game's. Characters are
//! encoded with records copied from the loaded messages themselves, so the
//! font, widths and accents are the game's. A replacement is only written
//! when it fits in the original's bytes and every character it needs is
//! known; otherwise the message stays as it was.

use std::collections::HashMap;

use sor_sim::guest::Guest;

/// `classMESSAGE::set_data(this, ptr, size, id)`.
pub const SET_DATA: u32 = 0x0021_8f60;
/// `classMESSAGE::mData[id]` (`classMESSDATA`, 0x34 bytes each).
const M_DATA: u32 = 0x4c64;
const MESSDATA_SIZE: u32 = 0x34;

const REC: u32 = 6;
const CODE_END: u8 = 0x01;
const CODE_NEWLINE: u8 = 0x03;
/// Longest message walked (records).
const MAX_RECS: u32 = 2048;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Lang {
    En,
    Fr,
    De,
    Es,
    It,
}

/// What a card message says, whatever its language.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    NoFolder,
    NoFolderShort,
    NoData,
    Create,
    SavingSor,
    UnformattedQ,
    Unformatted,
    Formatting,
    Loaded,
    NoSpace,
    NoSpaceSor,
    Checking,
    Select,
    Corrupt,
    Loading,
    LoadingSor,
    SavingData,
    LoadFail,
    SaveFail,
    FormatFail,
    CreateFail,
}

/// The kinds of the card-text segments of each message of the save/load
/// list, by message number (the same in every language).
fn kinds(no: u32) -> &'static [Kind] {
    use Kind::*;
    match no {
        1 => &[NoFolder],
        33 | 34 => &[NoFolderShort],
        2 | 3 => &[NoData, Create],
        4 | 5 => &[SavingSor],
        8 | 9 | 19 | 20 | 23 => &[NoSpace],
        10 | 11 | 24 | 25 => &[UnformattedQ],
        12 | 13 | 26 | 27 => &[Formatting],
        17 | 18 => &[Loaded],
        21 | 22 | 45 | 46 | 49 | 50 => &[SavingData],
        29 | 31 | 32 => &[Checking],
        30 => &[Select],
        35 | 79 => &[NoData],
        36 | 37 => &[Unformatted],
        38 | 80 => &[Corrupt],
        41 | 42 => &[Loading],
        44 | 75 => &[LoadFail],
        52 | 76 => &[SaveFail],
        53 | 54 => &[NoSpaceSor],
        56 | 57 => &[LoadingSor],
        73 | 77 => &[FormatFail],
        74 | 78 => &[CreateFail],
        _ => &[],
    }
}

fn text(lang: Lang, k: Kind) -> &'static str {
    use Kind::*;
    use Lang::*;
    match (lang, k) {
        (En, NoFolder) => "The save folder could not be opened.\nCheck the save location in Settings.",
        (En, NoFolderShort) => "The save folder could not be opened.",
        (En, NoData) => "No SHADOW OF ROME data in the save folder.",
        (En, Create) => "Create a save file in the save folder?",
        (En, SavingSor) => "Saving SHADOW OF ROME data.\nDo not close the game or switch off your PC.",
        (En, UnformattedQ) => "The save folder is not set up yet.\nSet it up now?",
        (En, Unformatted) => "The save folder is not set up yet.",
        (En, Formatting) => "Setting up the save folder.\nDo not close the game or switch off your PC.",
        (En, Loaded) => "SHADOW OF ROME data loaded from the save folder.",
        (En, NoSpace) => "Not enough free disk space for the save folder.",
        (En, NoSpaceSor) => "Not enough free disk space for the save folder.\nSHADOW OF ROME needs 166KB to save.",
        (En, Checking) => "Checking the save folder.\nDo not close the game or switch off your PC.",
        (En, Select) => "Please select a save location.",
        (En, Corrupt) => "The SHADOW OF ROME data in the save folder\nis damaged.",
        (En, Loading) => "Loading data.\nDo not close the game or switch off your PC.",
        (En, LoadingSor) => "Loading SHADOW OF ROME data.\nDo not close the game or switch off your PC.",
        (En, SavingData) => "Saving data.\nDo not close the game or switch off your PC.",
        (En, LoadFail) => "Load failed!\nCheck the save folder and try again.",
        (En, SaveFail) => "Save failed!\nCheck the save folder and try again.",
        (En, FormatFail) => "Setting up the save folder failed!\nCheck the save folder and try again.",
        (En, CreateFail) => "File creation failed!\nCheck the save folder and try again.",

        (Fr, NoFolder) => "Impossible d'ouvrir le dossier de sauvegarde.\nVérifiez son emplacement dans les Options.",
        (Fr, NoFolderShort) => "Impossible d'ouvrir le dossier de sauvegarde.",
        (Fr, NoData) => "Pas de données de SHADOW OF ROME\ndans le dossier de sauvegarde.",
        (Fr, Create) => "Créer un fichier dans le dossier de sauvegarde ?",
        (Fr, SavingSor) => "Sauvegarde de SHADOW OF ROME en cours.\nNe pas fermer le jeu ni éteindre le PC.",
        (Fr, UnformattedQ) => "Le dossier de sauvegarde n'est pas configuré.\nLe configurer maintenant ?",
        (Fr, Unformatted) => "Le dossier de sauvegarde n'est pas configuré.",
        (Fr, Formatting) => "Préparation du dossier de sauvegarde.\nNe pas fermer le jeu ni éteindre le PC.",
        (Fr, Loaded) => "Données de SHADOW OF ROME chargées\ndepuis le dossier de sauvegarde.",
        (Fr, NoSpace) => "Pas assez d'espace libre\npour le dossier de sauvegarde.",
        (Fr, NoSpaceSor) => "Pas assez d'espace libre pour le dossier de sauvegarde.\nSHADOW OF ROME nécessite 166KB pour sauvegarder.",
        (Fr, Checking) => "Vérification du dossier de sauvegarde.\nNe pas fermer le jeu ni éteindre le PC.",
        (Fr, Select) => "Veuillez choisir un emplacement de sauvegarde.",
        (Fr, Corrupt) => "Données de SHADOW OF ROME endommagées\ndans le dossier de sauvegarde.",
        (Fr, Loading) => "Chargement en cours.\nNe pas fermer le jeu ni éteindre le PC.",
        (Fr, LoadingSor) => "Chargement des données de SHADOW OF ROME en cours.\nNe pas fermer le jeu ni éteindre le PC.",
        (Fr, SavingData) => "Sauvegarde en cours.\nNe pas fermer le jeu ni éteindre le PC.",
        (Fr, LoadFail) => "Échec du chargement !\nVérifier le dossier de sauvegarde et réessayer.",
        (Fr, SaveFail) => "Échec de la sauvegarde !\nVérifier le dossier de sauvegarde et réessayer.",
        (Fr, FormatFail) => "Échec de la préparation du dossier de sauvegarde !\nVérifier le dossier et réessayer.",
        (Fr, CreateFail) => "Échec de création du fichier !\nVérifier le dossier de sauvegarde et réessayer.",

        (De, NoFolder) => "Der Speicherordner konnte nicht geöffnet werden.\nBitte den Speicherort in den Einstellungen prüfen.",
        (De, NoFolderShort) => "Der Speicherordner konnte nicht geöffnet werden.",
        (De, NoData) => "Keine SHADOW OF ROME-Daten im Speicherordner vorhanden.",
        (De, Create) => "Spielstand im Speicherordner anlegen?",
        (De, SavingSor) => "Speichert SHADOW OF ROME-Daten.\nSpiel nicht beenden und PC nicht ausschalten.",
        (De, UnformattedQ) => "Der Speicherordner ist noch nicht eingerichtet.\nJetzt einrichten?",
        (De, Unformatted) => "Der Speicherordner ist noch nicht eingerichtet.",
        (De, Formatting) => "Speicherordner wird eingerichtet.\nSpiel nicht beenden und PC nicht ausschalten.",
        (De, Loaded) => "SHADOW OF ROME-Daten aus dem Speicherordner geladen.",
        (De, NoSpace) => "Ungenügend Speicherplatz für den Speicherordner.",
        (De, NoSpaceSor) => "Ungenügend Speicherplatz für den Speicherordner.\nFür dieses Spiel werden 166KB benötigt.",
        (De, Checking) => "Speicherordner wird überprüft.\nSpiel nicht beenden und PC nicht ausschalten.",
        (De, Select) => "Bitte einen Speicherort wählen.",
        (De, Corrupt) => "SHADOW OF ROME-Daten im Speicherordner\nsind beschädigt.",
        (De, Loading) => "Lädt Daten.\nSpiel nicht beenden und PC nicht ausschalten.",
        (De, LoadingSor) => "Lädt SHADOW OF ROME-Daten.\nSpiel nicht beenden und PC nicht ausschalten.",
        (De, SavingData) => "Speichert Daten.\nSpiel nicht beenden und PC nicht ausschalten.",
        (De, LoadFail) => "Laden gescheitert! Bitte den Speicherordner\nprüfen und es noch einmal versuchen.",
        (De, SaveFail) => "Speichern gescheitert! Bitte den Speicherordner\nprüfen und es noch einmal versuchen.",
        (De, FormatFail) => "Einrichten gescheitert! Bitte den Speicherordner\nprüfen und es noch einmal versuchen.",
        (De, CreateFail) => "Erzeugen der Datei gescheitert! Bitte den\nSpeicherordner prüfen und es noch einmal versuchen.",

        (Es, NoFolder) => "No se puede abrir la carpeta de guardado.\nComprueba la ubicación en Ajustes.",
        (Es, NoFolderShort) => "No se puede abrir la carpeta de guardado.",
        (Es, NoData) => "No hay datos de SHADOW OF ROME\nen la carpeta de guardado.",
        (Es, Create) => "¿Crear un archivo en la carpeta de guardado?",
        (Es, SavingSor) => "Guardando datos de SHADOW OF ROME.\nNo cierres el juego ni apagues el PC.",
        (Es, UnformattedQ) => "La carpeta de guardado no está preparada.\n¿Prepararla ahora?",
        (Es, Unformatted) => "La carpeta de guardado no está preparada.",
        (Es, Formatting) => "Preparando la carpeta de guardado.\nNo cierres el juego ni apagues el PC.",
        (Es, Loaded) => "Datos de SHADOW OF ROME cargados\nde la carpeta de guardado.",
        (Es, NoSpace) => "No hay espacio suficiente en el disco\npara la carpeta de guardado.",
        (Es, NoSpaceSor) => "No hay espacio suficiente en el disco para la carpeta\nde guardado. SHADOW OF ROME necesita 166KB para guardar.",
        (Es, Checking) => "Comprobando la carpeta de guardado.\nNo cierres el juego ni apagues el PC.",
        (Es, Select) => "Selecciona una ubicación de guardado.",
        (Es, Corrupt) => "Los datos de SHADOW OF ROME de la carpeta\nde guardado están corruptos.",
        (Es, Loading) => "Cargando datos.\nNo cierres el juego ni apagues el PC.",
        (Es, LoadingSor) => "Cargando datos de SHADOW OF ROME.\nNo cierres el juego ni apagues el PC.",
        (Es, SavingData) => "Guardando datos.\nNo cierres el juego ni apagues el PC.",
        (Es, LoadFail) => "¡Error al cargar!\nComprueba la carpeta de guardado e inténtalo de nuevo.",
        (Es, SaveFail) => "¡Error al guardar!\nComprueba la carpeta de guardado e inténtalo de nuevo.",
        (Es, FormatFail) => "¡Error al preparar la carpeta de guardado!\nComprueba la carpeta e inténtalo de nuevo.",
        (Es, CreateFail) => "¡Error de creación de archivo!\nComprueba la carpeta de guardado e inténtalo de nuevo.",

        (It, NoFolder) => "Impossibile aprire la cartella dei salvataggi.\nControllare il percorso nelle Impostazioni.",
        (It, NoFolderShort) => "Impossibile aprire la cartella dei salvataggi.",
        (It, NoData) => "Nessun dato di SHADOW OF ROME\nnella cartella dei salvataggi.",
        (It, Create) => "Creare un file nella cartella dei salvataggi?",
        (It, SavingSor) => "Salvataggio dati in corso SHADOW OF ROME.\nNon chiudere il gioco e non spegnere il PC!",
        (It, UnformattedQ) => "La cartella dei salvataggi va preparata.\nPrepararla ora?",
        (It, Unformatted) => "La cartella dei salvataggi va preparata.",
        (It, Formatting) => "Preparazione della cartella dei salvataggi.\nNon chiudere il gioco e non spegnere il PC!",
        (It, Loaded) => "Dati di SHADOW OF ROME caricati\ndalla cartella dei salvataggi.",
        (It, NoSpace) => "Spazio libero su disco insufficiente\nper la cartella dei salvataggi.",
        (It, NoSpaceSor) => "Spazio libero su disco insufficiente per la cartella\ndei salvataggi. SHADOW OF ROME richiede 166KB.",
        (It, Checking) => "Controllo della cartella dei salvataggi in corso...\nNon chiudere il gioco e non spegnere il PC!",
        (It, Select) => "Scegliere dove salvare.",
        (It, Corrupt) => "I dati SHADOW OF ROME nella cartella\ndei salvataggi sono danneggiati.",
        (It, Loading) => "Caricamento dati in corso...\nNon chiudere il gioco e non spegnere il PC!",
        (It, LoadingSor) => "Caricamento dati di SHADOW OF ROME.\nNon chiudere il gioco e non spegnere il PC!",
        (It, SavingData) => "Salvataggio dati in corso...\nNon chiudere il gioco e non spegnere il PC!",
        (It, LoadFail) => "Caricamento fallito! Controllare la cartella\ndei salvataggi e riprovare.",
        (It, SaveFail) => "Salvataggio fallito! Controllare la cartella\ndei salvataggi e riprovare.",
        (It, FormatFail) => "Preparazione fallita! Controllare la cartella\ndei salvataggi e riprovare.",
        (It, CreateFail) => "Errore in creazione del file! Controllare la\ncartella dei salvataggi e riprovare.",
    }
}

/// One 6-byte record.
type Rec = [u8; 6];

/// Every plain ASCII character the game's font sheet holds, as the record
/// the game's own message lists use for it: `[code, 0, cell, 0, advance,
/// 2]` (read from the English lists; the sheet and its advances are the
/// same in every language). With these, PC wording is no longer limited to
/// the letters a list happens to use (a French list with no "q" can still
/// say "quitter"). `;`, `+` and `$` are not used by the English lists: their
/// advances are those of `:` and the digits.
const SHEET: &[(char, u8, u8)] = &[
    (' ', 0x0e, 0x39), ('!', 0x0a, 0x39), ('"', 0x14, 0x40), ('$', 0x1b, 0x70), ('&', 0x0f, 0x80),
    ('\'', 0x15, 0x20), ('(', 0x0c, 0x39), (')', 0x0d, 0x39), ('+', 0x18, 0x70), (',', 0x12, 0x39),
    ('-', 0x17, 0x3b), ('.', 0x13, 0x39), ('/', 0x19, 0x32), (':', 0x10, 0x34), (';', 0x11, 0x34),
    ('?', 0x0b, 0x62), ('@', 0x1a, 0x80), ('[', 0x50, 0x3b), (']', 0x51, 0x3b),
    ('A', 0x1c, 0x7b), ('B', 0x1d, 0x74), ('C', 0x1e, 0x7b), ('D', 0x1f, 0x80), ('E', 0x20, 0x70),
    ('F', 0x21, 0x66), ('G', 0x22, 0x80), ('H', 0x23, 0x80), ('I', 0x24, 0x3b), ('J', 0x25, 0x3b),
    ('K', 0x26, 0x79), ('L', 0x27, 0x62), ('M', 0x28, 0x80), ('N', 0x29, 0x80), ('O', 0x2a, 0x80),
    ('P', 0x2b, 0x69), ('Q', 0x2c, 0x80), ('R', 0x2d, 0x79), ('S', 0x2e, 0x69), ('T', 0x2f, 0x76),
    ('U', 0x30, 0x80), ('V', 0x31, 0x79), ('W', 0x32, 0x80), ('X', 0x33, 0x80), ('Y', 0x34, 0x74),
    ('Z', 0x35, 0x76), ('a', 0x36, 0x64), ('b', 0x37, 0x72), ('c', 0x38, 0x5d), ('d', 0x39, 0x74),
    ('e', 0x3a, 0x69), ('f', 0x3b, 0x40), ('g', 0x3c, 0x6d), ('h', 0x3d, 0x72), ('i', 0x3e, 0x39),
    ('j', 0x3f, 0x39), ('k', 0x40, 0x6b), ('l', 0x41, 0x36), ('m', 0x42, 0x80), ('n', 0x43, 0x72),
    ('o', 0x44, 0x76), ('p', 0x45, 0x74), ('q', 0x46, 0x72), ('r', 0x47, 0x4d), ('s', 0x48, 0x56),
    ('t', 0x49, 0x49), ('u', 0x4a, 0x72), ('v', 0x4b, 0x60), ('w', 0x4c, 0x80), ('x', 0x4d, 0x64),
    ('y', 0x4e, 0x60), ('z', 0x4f, 0x64),
];

static FULL_FONT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// PC wording may use every letter of the font sheet (true, default) or
/// only the letters the message list itself uses (false: how the port
/// worked before). `SOR_FULL_FONT=0|1` overrides.
pub fn set_full_font(on: bool) {
    FULL_FONT.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn full_font() -> bool {
    match std::env::var("SOR_FULL_FONT").as_deref() {
        Ok("0") => false,
        Ok("1") => true,
        _ => FULL_FONT.load(std::sync::atomic::Ordering::Relaxed),
    }
}

/// Fills in the font sheet's characters a list's own glyphs lack.
pub(crate) fn add_sheet_glyphs(glyphs: &mut HashMap<u8, Rec>) {
    if !full_font() {
        return;
    }
    for &(c, cell, adv) in SHEET {
        glyphs.entry(c as u8).or_insert([c as u8, 0, cell, 0, adv, 2]);
    }
    // Digits: cells 0-9, all one width.
    for d in 0..10u8 {
        glyphs.entry(b'0' + d).or_insert([b'0' + d, 0, d, 0, 0x70, 2]);
    }
}

fn is_code(r: &Rec) -> bool {
    r[5] == 4 || r[1] != 0
}

/// The game's byte for a character (Latin-1, as the messages store it).
fn byte_of(c: char) -> Option<u8> {
    u8::try_from(u32::from(c)).ok()
}

/// What a text segment says about the card, and in which language.
fn card_lang(s: &str) -> Option<Lang> {
    if !(s.contains("PlayStation") || s.contains("MEMORY CARD")) {
        return None;
    }
    let l = if s.contains("(for ") || s.contains(" slot") {
        Lang::En
    } else if s.contains("(pour ") || s.contains("fente") {
        Lang::Fr
    } else if s.contains("(für ") || s.contains("Steckplatz") {
        Lang::De
    } else if s.contains("(para ") || s.contains("ranura") {
        Lang::Es
    } else if s.contains("(per ") || s.contains("ingresso") {
        Lang::It
    } else {
        return None;
    };
    Some(l)
}

/// Rewrites one message (its records) in place; `None` leaves it alone.
fn rewrite(recs: &[Rec], no: u32, glyphs: &HashMap<u8, Rec>) -> Option<Vec<Rec>> {
    let want = kinds(no);
    if want.is_empty() {
        return None;
    }
    // Text segments: runs of characters and line breaks.
    let mut out: Vec<Rec> = Vec::with_capacity(recs.len());
    let mut i = 0;
    let mut k = 0;
    let mut changed = false;
    while i < recs.len() {
        let r = recs[i];
        // A segment starts at a character and runs over characters and
        // line breaks; every other code is copied as it is.
        let is_text = |r: &Rec| !is_code(r) || (r[0] == CODE_NEWLINE && r[5] == 4 && r[1] == 0);
        if is_code(&r) {
            out.push(r);
            i += 1;
            continue;
        }
        let start = i;
        while i < recs.len() && is_text(&recs[i]) {
            i += 1;
        }
        let seg = &recs[start..i];
        // Trailing line breaks stay (they space the box).
        let body_end = seg.iter().rposition(|r| !is_code(r)).map_or(0, |p| p + 1);
        let s: String = seg[..body_end]
            .iter()
            .map(|r| if is_code(r) { '\n' } else { char::from(r[0]) })
            .collect();
        let Some(lang) = card_lang(&s) else {
            out.extend_from_slice(seg);
            continue;
        };
        let Some(&kind) = want.get(k) else {
            out.extend_from_slice(seg);
            continue;
        };
        k += 1;
        let mut new: Vec<Rec> = Vec::new();
        let mut ok = true;
        for c in text(lang, kind).chars() {
            if c == '\n' {
                new.push([CODE_NEWLINE, 0, 0, 0, 0, 4]);
                continue;
            }
            match byte_of(c).and_then(|b| glyphs.get(&b)) {
                Some(g) => new.push(*g),
                None => {
                    ok = false;
                    break;
                }
            }
        }
        if !ok {
            out.extend_from_slice(seg);
            continue;
        }
        out.extend(new);
        out.extend_from_slice(&seg[body_end..]);
        changed = true;
    }
    (changed && out.len() <= recs.len()).then_some(out)
}

fn read_rec(g: &mut dyn Guest, a: u32) -> Rec {
    let mut r = [0u8; 6];
    for (j, b) in r.iter_mut().enumerate() {
        *b = g.read_u8(a.wrapping_add(j as u32));
    }
    r
}

/// The records of the message at `p`, up to and including its end code.
fn read_message(g: &mut dyn Guest, p: u32) -> Vec<Rec> {
    let mut v = Vec::new();
    for k in 0..MAX_RECS {
        let r = read_rec(g, p + k * REC);
        v.push(r);
        if r[0] == CODE_END && r[5] == 4 && r[1] == 0 {
            break;
        }
    }
    v
}

/// The text of message `no` in list `id` of the message system at
/// `this`, codes left out and line breaks as spaces. `None` when the list
/// is not loaded.
pub fn message_text(g: &mut dyn Guest, this: u32, id: u32, no: u32) -> Option<String> {
    if id > 15 {
        return None;
    }
    let md = this.wrapping_add(M_DATA + id * MESSDATA_SIZE);
    let list = g.read_u32(md + 4);
    let num = g.read_u32(md + 8);
    if list == 0 || num == 0 || num > 8192 || no >= num {
        return None;
    }
    let p = g.read_u32(list + 4 * no);
    if p == 0 {
        return None;
    }
    let mut s = String::new();
    for r in read_message(g, p) {
        match (is_code(&r), r[0]) {
            (true, CODE_NEWLINE) => s.push(' '),
            (true, _) => {}
            (false, b) => s.push(char::from(b)),
        }
    }
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    (!s.is_empty()).then_some(s)
}

/// After `set_data(this, …, id)`: rewrites the card messages of list `id`.
/// Returns how many messages changed.
pub fn after_set_data(g: &mut dyn Guest, this: u32, id: u32) -> usize {
    if id > 15 {
        return 0;
    }
    let md = this.wrapping_add(M_DATA + id * MESSDATA_SIZE);
    let list = g.read_u32(md + 4);
    let num = g.read_u32(md + 8);
    if list == 0 || num == 0 || num > 1000 {
        return 0;
    }
    let msgs: Vec<(u32, Vec<Rec>)> = (0..num)
        .map(|i| {
            let p = g.read_u32(list + 4 * i);
            (p, if p == 0 { Vec::new() } else { read_message(g, p) })
        })
        .collect();
    // Is this the save/load list? It has card wording.
    let card = msgs.iter().any(|(_, m)| {
        let s: String = m.iter().filter(|r| !is_code(r)).map(|r| char::from(r[0])).collect();
        s.contains("MEMORY CARD")
    });
    if !card {
        return 0;
    }
    let mut glyphs: HashMap<u8, Rec> = HashMap::new();
    for (_, m) in &msgs {
        for r in m.iter().filter(|r| !is_code(r)) {
            glyphs.entry(r[0]).or_insert(*r);
        }
    }
    add_sheet_glyphs(&mut glyphs);
    let mut n = 0;
    for (no, (p, m)) in msgs.iter().enumerate() {
        if let Some(new) = rewrite(m, no as u32, &glyphs) {
            for (k, r) in new.iter().enumerate() {
                for (j, b) in r.iter().enumerate() {
                    g.write_u8(p + k as u32 * REC + j as u32, *b);
                }
            }
            n += 1;
        }
    }
    if std::env::var_os("SOR_PCTEXT_DUMP").is_some() {
        for (no, (p, _)) in msgs.iter().enumerate() {
            if *p == 0 || (kinds(no as u32).is_empty() && std::env::var_os("SOR_PCTEXT_DUMP") != Some("all".into())) {
                continue;
            }
            let s: String = read_message(g, *p)
                .iter()
                .map(|r| match (is_code(r), r[0]) {
                    (true, CODE_NEWLINE) => '/',
                    (true, _) => '|',
                    (false, b) => char::from(b),
                })
                .collect();
            eprintln!("PCTEXT {id} {no}: {s}");
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glyphs_for(s: &str) -> HashMap<u8, Rec> {
        s.chars()
            .filter_map(byte_of)
            .map(|b| (b, [b, 0, b, 0, 0x6d, 2]))
            .collect()
    }

    fn enc(s: &str) -> Vec<Rec> {
        s.chars()
            .map(|c| if c == '\n' { [3, 0, 0, 0, 0, 4] } else { [byte_of(c).unwrap(), 0, 1, 0, 0x6d, 2] })
            .collect()
    }

    fn dec(v: &[Rec]) -> String {
        v.iter()
            .map(|r| if is_code(r) { if r[0] == 3 { '\n' } else { '|' } } else { char::from(r[0]) })
            .collect()
    }

    #[test]
    fn rewrites_text_and_keeps_codes() {
        let head = vec![[7, 0, 0, 0, 0, 4], [0x34, 1, 1, 0, 0, 4]];
        let mut m = head.clone();
        m.extend(enc("No SHADOW OF ROME data present on\nmemory card (8MB) (for PlayStation@2) in\nMEMORY CARD slot 1.\n"));
        m.push([8, 0, 0, 0, 0, 4]);
        m.extend(enc("Create a save file on\nmemory card (8MB) (for PlayStation@2) in\nMEMORY CARD slot 1?\n"));
        m.push([0x0b, 0, 0, 0, 0, 4]);
        m.extend(enc("Yes"));
        m.push([1, 0, 0, 0, 0, 4]);
        let all: String = (32u8..127).map(char::from).collect();
        let out = rewrite(&m, 2, &glyphs_for(&all)).unwrap();
        assert_eq!(
            dec(&out),
            "||No SHADOW OF ROME data in the save folder.\n|Create a save file in the save folder?\n|Yes|"
        );
        assert!(out.len() <= m.len());
    }

    #[test]
    fn languages_are_told_apart() {
        assert_eq!(card_lang("la memory card (8MB) (pour PlayStation®2)"), Some(Lang::Fr));
        assert_eq!(card_lang("MEMORY CARD-Steckplatz 1"), Some(Lang::De));
        assert_eq!(card_lang("de la ranura para MEMORY CARD 1"), Some(Lang::Es));
        assert_eq!(card_lang("nell'ingresso MEMORY CARD 1"), Some(Lang::It));
        assert_eq!(card_lang("Yes"), None);
    }

    #[test]
    fn missing_glyphs_leave_the_message_alone() {
        let m = enc("No memory card (8MB) (for PlayStation@2) inserted in\nMEMORY CARD slot 1.");
        assert!(rewrite(&m, 33, &glyphs_for("abc")).is_none());
    }

    #[test]
    fn every_text_fits_a_long_original() {
        // The shortest originals hold about 60 characters; every PC text is
        // checked against the original at run time, this only catches typos.
        for l in [Lang::En, Lang::Fr, Lang::De, Lang::Es, Lang::It] {
            for no in 0..100 {
                for &k in kinds(no) {
                    assert!(text(l, k).chars().count() < 120, "{l:?} {k:?}");
                }
            }
        }
    }
}

#[cfg(test)]
mod sheet_tests {
    use super::*;

    #[test]
    fn sheet_glyphs_fill_gaps_only() {
        let mut g: HashMap<u8, Rec> = HashMap::new();
        g.insert(b'q', [b'q', 0, 0x46, 0, 0x72, 2]);
        g.insert(b'e', [b'e', 9, 9, 9, 9, 9]);
        add_sheet_glyphs(&mut g);
        assert_eq!(g[&b'e'], [b'e', 9, 9, 9, 9, 9], "the list's own record wins");
        assert_eq!(g[&b'Q'], [b'Q', 0, 0x2c, 0, 0x80, 2]);
        assert_eq!(g[&b'7'], [b'7', 0, 7, 0, 0x70, 2]);
        assert_eq!(g.len(), SHEET.len() + 10);
    }
}
