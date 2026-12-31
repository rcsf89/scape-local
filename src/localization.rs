//! Offline catalogue. PT-PT is the canonical text; no locale or user data leaves this process.
//! Parameter values are opaque. Translate at the presentation boundary before interpolation.
use crate::app::UiLanguage;

fn index(lang: UiLanguage) -> usize {
    match lang {
        UiLanguage::PtPt => 0, UiLanguage::En => 1, UiLanguage::De => 2,
        UiLanguage::Es => 3, UiLanguage::It => 4, UiLanguage::Fr => 5,
    }
}
pub fn endonym(lang: UiLanguage) -> &'static str { lang.label() }

pub fn lookup(lang: UiLanguage, pt: &str) -> Option<&'static str> {
    let key = match pt {
        // Stable effect/filter IDs used by structured profile comparisons.
        "Shift" => "Transição de cores", "Still" => "Luz fixa", "Breathe" => "Respiração",
        "WaveRipple" => "Onda", "TwoColorFade" => "Gradiente bicolor", "LavaLamp" => "Lava Lamp",
        "Peak" => "Pico", "LowShelf" => "Prateleira de graves", "HighShelf" => "Prateleira de agudos",
        _ => pt,
    };
    CATALOG.iter().find(|row| row[0] == key).map(|row| row[index(lang)])
}
/// Pass catalogue keys, never user text. Unknown technical messages stay intact.
pub fn tr<'a>(lang: UiLanguage, pt: &'a str) -> &'a str { lookup(lang, pt).unwrap_or(pt) }


/// Display-only labels for explicitly selected, predefined catalogue entries.
/// The left column is the canonical identifier/name used by the original
/// factory/community data. Do not pass names from a user's editable fields
/// here. Keep this table separate from tr()/notice() so even a matching user
/// string is not automatically reinterpreted as a predefined name.
const PRESET_LABELS: &[(&str,[&str;6])] = &[
    ("Curva Harman",["Curva Harman","Harman curve","Harman-Kurve","Curva Harman","Curva Harman","Courbe Harman"]),
    ("Balanced",["Equilibrado","Balanced","Ausgewogen","Equilibrado","Bilanciato","Équilibré"]),
    ("Bright",["Som brilhante","Bright","Brillanter Klang","Sonido brillante","Suono brillante","Son brillant"]),
    ("Bass Boosted",["Graves reforçados","Bass Boosted","Bassverstärkt","Graves reforzados","Bassi potenziati","Graves renforcés"]),
    ("GadgetryTech",["GadgetryTech","GadgetryTech","GadgetryTech","GadgetryTech","GadgetryTech","GadgetryTech"]),
    ("Full-Body Gaming & Music",["Jogos e música (som encorpado)","Full-Body Gaming & Music","Gaming & Musik (voller Klang)","Juegos y música (sonido pleno)","Giochi e musica (suono corposo)","Jeux et musique (son riche)"]),
    ("Harman 2018",["Harman 2018","Harman 2018","Harman 2018","Harman 2018","Harman 2018","Harman 2018"]),
    ("Fun/V-Shape",["Divertido / em V","Fun/V-Shape","Spaß / V-Form","Divertido / en V","Divertente / a V","Ludique / en V"]),
    ("FPS Competitivo",["FPS Competitivo","Competitive FPS","Kompetitive FPS","FPS competitivos","FPS competitivi","FPS compétitif"]),
    ("Balance",["Equilíbrio","Balance","Ausbalanciert","Equilibrio","Equilibrio","Équilibre"]),
    ("Clarity",["Nitidez","Clarity","Klarheit","Claridad","Chiarezza","Clarté"]),
    ("Depth",["Profundidade","Depth","Tiefe","Profundidad","Profondità","Profondeur"]),
    ("Northern lights",["Aurora boreal","Northern lights","Nordlicht","Aurora boreal","Aurora boreale","Aurore boréale"]),
    ("Summer sky",["Céu de verão","Summer sky","Sommerhimmel","Cielo de verano","Cielo d’estate","Ciel d’été"]),
    ("Sunset",["Pôr do sol","Sunset","Sonnenuntergang","Puesta de sol","Tramonto","Coucher de soleil"]),
    ("Starfall",["Chuva de estrelas","Starfall","Sternschnuppenregen","Lluvia de estrellas","Pioggia di stelle","Pluie d’étoiles"]),
    ("Glistening ice",["Gelo cintilante","Glistening ice","Glitzerndes Eis","Hielo brillante","Ghiaccio scintillante","Glace scintillante"]),
    ("Pink sapphire",["Safira rosa","Pink sapphire","Rosa Saphir","Zafiro rosa","Zaffiro rosa","Saphir rose"]),
    ("Lunar mist",["Névoa lunar","Lunar mist","Mondnebel","Bruma lunar","Foschia lunare","Brume lunaire"]),
    ("Mystic night",["Noite mística","Mystic night","Mystische Nacht","Noche mística","Notte mistica","Nuit mystique"]),
    ("Campfire",["Fogueira","Campfire","Lagerfeuer","Hoguera","Falò","Feu de camp"]),
    ("Radiant dawn",["Amanhecer radiante","Radiant dawn","Strahlende Morgenröte","Amanecer radiante","Alba radiosa","Aube radieuse"]),
    ("Equilibrado",["Equilibrado","Balanced","Ausgewogen","Equilibrado","Bilanciato","Équilibré"]),
    ("Jogos",["Jogos","Gaming","Gaming","Juegos","Giochi","Jeux"]),
    ("Música",["Música","Music","Musik","Música","Musica","Musique"]),
];
const FACTORY_EQ_NAMES: [&str;3] = ["Balance","Clarity","Depth"];

pub fn lookup_preset_label(lang:UiLanguage,canonical:&str)->Option<&'static str>{
    PRESET_LABELS.iter().find(|row| row.0==canonical).map(|row|row.1[index(lang)])
}

/// Only for a known catalogue item's display label. Unknown keys are returned
/// unchanged; no reverse translation or rewriting of names/IDs is performed.
pub fn preset_label<'a>(lang:UiLanguage,canonical:&'a str)->&'a str{
    lookup_preset_label(lang,canonical).unwrap_or(canonical)
}
/// Factory EQ positions in the original stable ordering (zero-based).
pub fn factory_eq_label(lang:UiLanguage,index:usize)->Option<&'static str>{
    FACTORY_EQ_NAMES.get(index).and_then(|name|lookup_preset_label(lang,name))
}
/// Community EQ choices in the original stable ordering (zero-based).
pub fn community_eq_label(lang:UiLanguage,index:usize)->Option<&'static str>{
    crate::eq::COMMUNITY_EQ_NAMES.get(index).and_then(|name|lookup_preset_label(lang,name))
}
/// The official RGB theme enumeration supplies the canonical name.
pub fn rgb_theme_label(lang:UiLanguage,theme:crate::rgb::FractalTheme)->&'static str{
    preset_label(lang,theme.name())
}
/// Render a read-only label for an EQ preset already identified by its
/// canonical complete content, never by its name alone. An editable name or
/// a user-owned profile should keep its original text regardless of locale.
/// Even here a custom preset named "Balance" with changed bands remains
/// exactly "Balance". This helper does not establish provenance/authorship.
pub fn eq_preset_label<'a>(lang:UiLanguage,preset:&'a crate::eq::EqPreset)->&'a str{
    let name=preset.name.as_str();
    if let Some(position)=FACTORY_EQ_NAMES.iter().position(|key|*key==name){
        if crate::eq::factory_presets().get(position).is_some_and(|p|p==preset){
            return factory_eq_label(lang,position).unwrap_or(name);
        }
    }
    if let Some(position)=crate::eq::COMMUNITY_EQ_NAMES.iter().position(|key|*key==name){
        if crate::eq::community_preset(position).is_ok_and(|p| &p==preset){
            return community_eq_label(lang,position).unwrap_or(name);
        }
    }
    name
}


/// These three explicitly recognized local library names remain translated
/// even after their parameters have been edited. This is display-only:
/// the stored name, lookup identity, edit field, export and automation rules
/// are never changed. All other names, including personal names, stay literal.
pub fn local_profile_label<'a>(lang:UiLanguage,profile:&'a crate::app::Profile)->&'a str{
    let name=profile.name.as_str();
    match name{
        "Equilibrado"|"Jogos"|"Música"=>preset_label(lang,name),
        _=>name,
    }
}


/// Display only: the enum's stable serialized identity is independent of
/// the localized design name and tagline.
pub fn appearance_theme_label(lang:UiLanguage,theme:crate::app::AppearanceTheme)->&'static str{
    tr(lang,theme.label())
}
pub fn appearance_theme_heading(lang:UiLanguage,theme:crate::app::AppearanceTheme)->&'static str{
    use crate::app::AppearanceTheme;
    tr(lang,match theme {
        AppearanceTheme::AuroraGlass=>"Aurora Viva — o teu som, à tua maneira.",
        AppearanceTheme::SpectrumStudio=>"Órbita — tudo à volta dos teus auscultadores.",
        AppearanceTheme::PulseControl=>"Noir Instrumento — controla cada detalhe.",
    })
}

fn parts(s: &str) -> impl Iterator<Item = (usize,usize,usize)> + '_ {
    s.match_indices('{').filter_map(move |(start,_)| {
        let tail = &s[start+1..];
        let n = tail.bytes().take_while(u8::is_ascii_digit).count();
        if n == 0 || !tail[n..].starts_with('}') { return None; }
        Some((start, start+n+2, tail[..n].parse().ok()?))
    })
}
/// Single pass over the translated template. An argument containing "{1}" is literal.
pub fn fmt(lang: UiLanguage, key: &str, args: &[&str]) -> String {
    let template = tr(lang, key);
    let mut out = String::with_capacity(template.len());
    let mut last = 0;
    for (start,end,n) in parts(template) {
        out.push_str(&template[last..start]);
        out.push_str(args.get(n).copied().unwrap_or(&template[start..end]));
        last = end;
    }
    out.push_str(&template[last..]);
    out
}
pub fn error(lang: UiLanguage, msg: &str) -> String { notice(lang, msg) }

/// For messages from known UI/backend emitters, not for arbitrary user content or arbitrary dumps.
pub fn notice(lang: UiLanguage, msg: &str) -> String {
    if let Some(s) = lookup(lang, msg) { return s.to_owned(); }
    // Some original EQ/mic validation messages were authored in English.
    if let Some(row) = CATALOG.iter().find(|r| r[1] == msg) { return row[index(lang)].to_owned(); }
    for (key, original_en) in DYNAMIC {
        for template in [*key, *original_en] {
            if let Some((before, after)) = template.split_once("{0}") {
                if before.is_empty() && after.is_empty() { continue; }
                if let Some(value) = msg.strip_prefix(before).and_then(|s| s.strip_suffix(after)) {
                    return fmt(lang, key, &[value]);
                }
            }
        }
    }
    // Windows APIs return a machine-specific status code; preserve it unmodified.
    if let Some((stage, code)) = msg.rsplit_once(" (erro Windows ") {
        if let (Some(s), Some(c)) = (lookup(lang,stage), code.strip_suffix(')')) {
            return fmt(lang, "{0} (erro Windows {1})", &[s,c]);
        }
    }
    msg.to_owned()
}
const CATALOG: &[[&str;6]] = &[
    ["Aurora Viva", "Vivid Aurora", "Lebendige Aurora", "Aurora Viva", "Aurora viva", "Aurore éclatante"],
    ["Órbita", "Orbit", "Umlaufbahn", "Órbita", "Orbita", "Orbite"],
    ["Noir Instrumento", "Noir Instrument", "Noir-Instrument", "Instrumento Noir", "Strumento Noir", "Instrument noir"],
    ["Aurora Viva — o teu som, à tua maneira.", "Vivid Aurora — your sound, your way.", "Lebendige Aurora — dein Sound, dein Stil.", "Aurora Viva — tu sonido, a tu manera.", "Aurora viva — il tuo suono, a modo tuo.", "Aurore éclatante — ton son, à ta façon."],
    ["Órbita — tudo à volta dos teus auscultadores.", "Orbit — everything revolves around your headset.", "Umlaufbahn — alles dreht sich um dein Headset.", "Órbita — todo gira alrededor de tus auriculares.", "Orbita — tutto ruota intorno alle tue cuffie.", "Orbite — tout gravite autour de ton casque."],
    ["Noir Instrumento — controla cada detalhe.", "Noir Instrument — control every detail.", "Noir-Instrument — jedes Detail im Griff.", "Instrumento Noir — controla cada detalle.", "Strumento Noir — controlla ogni dettaglio.", "Instrument noir — maîtrise chaque détail."],
    ["Ligação real","Device connection","Geräteverbindung","Conexión real","Connessione reale","Connexion réelle"],
    ["Consulta real","Device read","Geräteabfrage","Consulta real","Lettura reale","Lecture réelle"],
    ["Seleção RGB","RGB selection","RGB-Auswahl","Selección RGB","Selezione RGB","Sélection RGB"],
    ["Gravação RGB","RGB save","RGB-Speicherung","Guardado RGB","Salvataggio RGB","Enregistrement RGB"],
    ["Seleção EQ","EQ selection","EQ-Auswahl","Selección EQ","Selezione EQ","Sélection EQ"],
    ["Prévia EQ","EQ preview","EQ-Vorschau","Vista previa EQ","Anteprima EQ","Aperçu EQ"],
    ["Gravação EQ","EQ save","EQ-Speicherung","Guardado EQ","Salvataggio EQ","Enregistrement EQ"],
    ["Leitura do EQ físico","Device EQ read","Geräte-EQ-Lesung","Lectura del EQ físico","Lettura dell’EQ fisico","Lecture de l’EQ physique"],
    ["{0} · EQ {1} · modo {2}","{0} · EQ {1} · mode {2}","{0} · EQ {1} · Modus {2}","{0} · EQ {1} · modo {2}","{0} · EQ {1} · modo {2}","{0} · EQ {1} · mode {2}"],
    ["{0} · EQ {1}","{0} · EQ {1}","{0} · EQ {1}","{0} · EQ {1}","{0} · EQ {1}","{0} · EQ {1}"],
    ["Pode ter sido enviada uma alteração.","A change may have been sent.","Eine Änderung wurde möglicherweise gesendet.","Puede haberse enviado un cambio.","Potrebbe essere stata inviata una modifica.","Une modification peut avoir été envoyée."],
    ["Nenhuma escrita física iniciada nesta operação.","No physical write started in this operation.","Bei diesem Vorgang wurde kein physischer Schreibvorgang begonnen.","No se inició ninguna escritura física en esta operación.","Nessuna scrittura fisica avviata in questa operazione.","Aucune écriture physique lancée lors de cette opération."],
    ["Falha real: {0}\r\nEtapa: {1}\r\n{2}\r\nMotivo: {3}","Device failure: {0}\r\nStage: {1}\r\n{2}\r\nReason: {3}","Gerätefehler: {0}\r\nSchritt: {1}\r\n{2}\r\nGrund: {3}","Fallo real: {0}\r\nEtapa: {1}\r\n{2}\r\nMotivo: {3}","Errore reale: {0}\r\nFase: {1}\r\n{2}\r\nMotivo: {3}","Échec matériel : {0}\r\nÉtape : {1}\r\n{2}\r\nMotif : {3}"],
    ["Primeira falha desta sessão:","First failure of this session:","Erster Fehler dieser Sitzung:","Primer fallo de esta sesión:","Primo errore di questa sessione:","Premier échec de cette session :"],
    ["Sessão real bloqueada. Reinicia a aplicação e lê o estado; não repitas a alteração.","Device session blocked. Restart the app and read the state; do not repeat the change.","Gerätesitzung gesperrt. App neu starten und Status lesen; Änderung nicht wiederholen.","Sesión real bloqueada. Reinicia la aplicación y lee el estado; no repitas el cambio.","Sessione reale bloccata. Riavvia l’app e leggi lo stato; non ripetere la modifica.","Session matérielle bloquée. Redémarrez l’application et lisez l’état ; ne répétez pas la modification."],
    ["Motivo original P911: {0}","Original P911 reason: {0}","Ursprünglicher P911-Grund: {0}","Motivo original P911: {0}","Motivo originale P911: {0}","Motif P911 initial : {0}"],
    ["Pré-validação real","Device preflight","Geräte-Vorabprüfung","Prevalidación real","Prevalidazione reale","Vérification préalable matérielle"],
    ["Pré-validação EQ","EQ preflight","EQ-Vorabprüfung","Prevalidación EQ","Prevalidazione EQ","Vérification préalable EQ"],
    ["Ligação exclusiva P911","P911 exclusive connection","Exklusive P911-Verbindung","Conexión exclusiva P911","Connessione esclusiva P911","Connexion P911 exclusive"],
    ["F1/21 · estado","F1/21 · status","F1/21 · Status","F1/21 · estado","F1/21 · stato","F1/21 · état"],
    ["A7/07 → F1/21 · seleção","A7/07 → F1/21 · selection","A7/07 → F1/21 · Auswahl","A7/07 → F1/21 · selección","A7/07 → F1/21 · selezione","A7/07 → F1/21 · sélection"],
    ["A7/04 · referência EQ","A7/04 · EQ baseline","A7/04 · EQ-Referenz","A7/04 · referencia EQ","A7/04 · riferimento EQ","A7/04 · référence EQ"],
    ["Preparação do plano EQ","EQ plan preparation","EQ-Planvorbereitung","Preparación del plan EQ","Preparazione del piano EQ","Préparation du plan EQ"],
    ["A7/01 · parâmetros","A7/01 · parameters","A7/01 · Parameter","A7/01 · parámetros","A7/01 · parametri","A7/01 · paramètres"],
    ["A7/02 · coeficientes","A7/02 · coefficients","A7/02 · Koeffizienten","A7/02 · coeficientes","A7/02 · coefficienti","A7/02 · coefficients"],
    ["A7/03 · commit","A7/03 · commit","A7/03 · Commit","A7/03 · commit","A7/03 · commit","A7/03 · commit"],
    ["A7/04 · leitura EQ","A7/04 · EQ read","A7/04 · EQ-Lesung","A7/04 · lectura EQ","A7/04 · lettura EQ","A7/04 · lecture EQ"],
    ["A7/05 · leitura de coeficientes","A7/05 · coefficient read","A7/05 · Koeffizientenlesung","A7/05 · lectura de coeficientes","A7/05 · lettura dei coefficienti","A7/05 · lecture des coefficients"],
    ["A7/04 · leitura de identificador","A7/04 · identifier read","A7/04 · Kennungslesung","A7/04 · lectura de identificador","A7/04 · lettura identificatore","A7/04 · lecture de l’identifiant"],
    ["F1/21 · confirmação final","F1/21 · final verification","F1/21 · Abschlussbestätigung","F1/21 · confirmación final","F1/21 · conferma finale","F1/21 · confirmation finale"],
    ["Operação real","Device operation","Gerätevorgang","Operación real","Operazione reale","Opération réelle"],
    ["EQ físico ativo: {0} · {1} bandas.","Active physical EQ: {0} · {1} bands.","Aktiver physischer EQ: {0} · {1} Bänder.","EQ físico activo: {0} · {1} bandas.","EQ fisico attivo: {0} · {1} bande.","EQ physique actif : {0} · {1} bandes."],
    ["Configuração de referência de fábrica.","Factory reference configuration.","Werksreferenzkonfiguration.","Configuración de referencia de fábrica.","Configurazione di riferimento di fabbrica.","Configuration de référence d’usine."],
    ["Configuração atribuída à posição física.","Configuration assigned to the physical slot.","Konfiguration dem physischen Slot zugeordnet.","Configuración asignada a la posición física.","Configurazione assegnata allo slot fisico.","Configuration attribuée à l’emplacement physique."],
    ["Posição do rascunho local: {0}.","Local draft slot: {0}.","Lokaler Entwurfs-Slot: {0}.","Posición del borrador local: {0}.","Slot della bozza locale: {0}.","Emplacement du brouillon local : {0}."],
    ["Iguais","Matching","Gleich","Iguales","Uguali","Identiques"],
    ["Diferentes","Different","Unterschiedlich","Diferentes","Diversi","Différents"],
    ["Parâmetros: {0}. Coeficientes: {1}. Identificador guardado: {2}.","Parameters: {0}. Coefficients: {1}. Saved identifier: {2}.","Parameter: {0}. Koeffizienten: {1}. Gespeicherte Kennung: {2}.","Parámetros: {0}. Coeficientes: {1}. Identificador guardado: {2}.","Parametri: {0}. Coefficienti: {1}. Identificatore salvato: {2}.","Paramètres : {0}. Coefficients : {1}. Identifiant enregistré : {2}."],
    ["Posições diferentes; não comparadas.","Different slots; not compared.","Unterschiedliche Slots; nicht verglichen.","Posiciones distintas; no comparadas.","Slot diversi; non confrontati.","Emplacements différents ; non comparés."],
    ["Banda {0}: {1}, {2} Hz, {3} dB, Q {4}","Band {0}: {1}, {2} Hz, {3} dB, Q {4}","Band {0}: {1}, {2} Hz, {3} dB, Q {4}","Banda {0}: {1}, {2} Hz, {3} dB, Q {4}","Banda {0}: {1}, {2} Hz, {3} dB, Q {4}","Bande {0} : {1}, {2} Hz, {3} dB, Q {4}"],
    ["Leitura concluída; nenhuma alteração enviada nem aplicada ao rascunho.","Read complete; no changes sent or applied to the draft.","Lesung abgeschlossen; keine Änderungen gesendet oder am Entwurf angewendet.","Lectura completada; ningún cambio enviado ni aplicado al borrador.","Lettura completata; nessuna modifica inviata o applicata alla bozza.","Lecture terminée ; aucune modification envoyée ni appliquée au brouillon."],
    ["Ler EQ físico","Read device EQ","Geräte-EQ lesen","Leer EQ físico","Leggi EQ fisico","Lire l’EQ physique"],
    ["REAL • reiniciar","LIVE • restart","GERÄT • Neustart","REAL • reiniciar","REALE • riavvio","RÉEL • redémarrer"],
    ["Reinicia a app","Restart app","App neu starten","Reinicia la app","Riavvia l’app","Redémarrer l’appli"],
    ["Ler o EQ físico ativo e comparar com o rascunho local validado? Não serão alteradas definições nem campos pendentes.","Read the active physical EQ and compare it with the validated local draft? No settings or pending fields will be changed.","Aktiven physischen EQ lesen und mit dem validierten lokalen Entwurf vergleichen? Keine Einstellungen oder ausstehenden Felder werden geändert.","¿Leer el EQ físico activo y compararlo con el borrador local validado? No se cambiarán ajustes ni campos pendientes.","Leggere l’EQ fisico attivo e confrontarlo con la bozza locale convalidata? Non saranno modificate impostazioni né campi in sospeso.","Lire l’EQ physique actif et le comparer au brouillon local validé ? Aucun réglage ni champ en attente ne sera modifié."],
    ["Sessão P911 incerta; reinicia a aplicação e verifica o dispositivo antes de voltar a ligar. Motivo original: {0}","Uncertain P911 session; restart the app and check the device before reconnecting. Original reason: {0}","Unsichere P911-Sitzung; App neu starten und Gerät vor dem Verbinden prüfen. Ursprünglicher Grund: {0}","Sesión P911 incierta; reinicia la aplicación y verifica el dispositivo antes de volver a conectar. Motivo original: {0}","Sessione P911 incerta; riavvia l’app e verifica il dispositivo prima di riconnetterti. Motivo originale: {0}","Session P911 incertaine ; redémarrez l’application et vérifiez le périphérique avant de reconnecter. Motif initial : {0}"],
    ["Seleção EQ sem leitura de confirmação.","EQ selection without verification read.","EQ-Auswahl ohne Bestätigungslesung.","Selección EQ sin lectura de confirmación.","Selezione EQ senza lettura di conferma.","Sélection EQ sans lecture de confirmation."],
    ["Alteração EQ sem verificação completa.","EQ change without complete verification.","EQ-Änderung ohne vollständige Bestätigung.","Cambio EQ sin verificación completa.","Modifica EQ senza verifica completa.","Modification EQ sans vérification complète."],
    ["Alteração RGB sem verificação completa.","RGB change without complete verification.","RGB-Änderung ohne vollständige Bestätigung.","Cambio RGB sin verificación completa.","Modifica RGB senza verifica completa.","Modification RGB sans vérification complète."],
    ["Alteração real sem leitura de confirmação.","Device change without verification read.","Geräteänderung ohne Bestätigungslesung.","Cambio real sin lectura de confirmación.","Modifica reale senza lettura di conferma.","Modification réelle sans lecture de confirmation."],
    ["Janela de resposta opcional da seleção EQ ainda aberta.","Optional EQ selection response window still open.","Optionales Antwortfenster der EQ-Auswahl noch offen.","Ventana opcional de respuesta EQ aún abierta.","Finestra opzionale di risposta EQ ancora aperta.","Fenêtre de réponse facultative EQ encore ouverte."],
    ["Predefinições EQ 2/3","EQ 2/3 presets","EQ 2/3 Presets","Preajustes EQ 2/3","Preset EQ 2/3","Préréglages EQ 2/3"],
    ["Predefinição EQ da comunidade inválida.","Invalid community EQ preset.","Ungültiges Community-EQ-Preset.","Preajuste EQ de la comunidad no válido.","Preset EQ della community non valido.","Préréglage EQ de la communauté invalide."],
    ["Abre EQ 2 ou 3 para usar uma predefinição da comunidade.","Open EQ 2 or 3 to use a community preset.","EQ 2 oder 3 öffnen, um ein Community-Preset zu verwenden.","Abre EQ 2 o 3 para usar un preajuste de la comunidad.","Apri EQ 2 o 3 per usare un preset della community.","Ouvrez EQ 2 ou 3 pour utiliser un préréglage de la communauté."],
    ["Predefinição {0} carregada no rascunho local; nenhuma alteração enviada nem guardada nos auscultadores.","Preset {0} loaded into the local draft; no changes sent to or saved on the headphones.","Preset {0} in lokalen Entwurf geladen; keine Änderungen an das Headset gesendet oder darauf gespeichert.","Preajuste {0} cargado en el borrador local; ningún cambio enviado ni guardado en los auriculares.","Preset {0} caricato nella bozza locale; nessuna modifica inviata o salvata sulle cuffie.","Préréglage {0} chargé dans le brouillon local ; aucune modification envoyée ni enregistrée sur le casque."],
    ["Ativo local","Local active","Lokal aktiv","Activo local","Attivo locale","Actif local"],
    ["Ativar local","Activate locally","Lokal aktivieren","Activar localmente","Attiva locale","Activer localement"],
    ["Posição local","Local slot","Lokaler Slot","Posición local","Slot locale","Emplacement local"],
    ["EQ 1 (fábrica)","EQ 1 (factory)","EQ 1 (Werk)","EQ 1 (fábrica)","EQ 1 (fabbrica)","EQ 1 (usine)"],
    ["Selecionar EQ real","Select device EQ","Geräte-EQ wählen","Seleccionar EQ real","Seleziona EQ reale","Sélectionner l’EQ réel"],
    ["Prévia EQ real","Preview device EQ","Geräte-EQ testen","Vista previa EQ real","Anteprima EQ reale","Aperçu EQ réel"],
    ["Guardar EQ (persistente)","Save EQ (persistent)","EQ speichern (dauerhaft)","Guardar EQ (persistente)","Salva EQ (persistente)","Enregistrer EQ (persistant)"],
    ["EQ 1 Balanced: só leitura real.","EQ 1 Balanced: device read-only.","EQ 1 Balanced: Gerät nur lesbar.","EQ 1 Balanced: solo lectura real.","EQ 1 Balanced: sola lettura reale.","EQ 1 Balanced : lecture seule."],
    ["Lê primeiro o estado real.","Read device state first.","Zuerst Gerätestatus lesen.","Lee primero el estado real.","Leggi prima lo stato reale.","Lisez d’abord l’état réel."],
    ["Seleciona primeiro o EQ real.","Select device EQ first.","Zuerst Geräte-EQ wählen.","Selecciona primero el EQ real.","Seleziona prima l’EQ reale.","Sélectionnez d’abord l’EQ réel."],
    ["Ganho 0 dB = sem efeito.","0 dB gain = no effect.","0 dB Gain = keine Wirkung.","Ganancia 0 dB = sin efecto.","Guadagno 0 dB = nessun effetto.","Gain 0 dB = aucun effet."],
    ["EQ físico (lido): {0}\r\nBandas Usar: {1}/5\r\n{2}","Device EQ (read): {0}\r\nBands enabled: {1}/5\r\n{2}","Geräte-EQ (gelesen): {0}\r\nBänder aktiv: {1}/5\r\n{2}","EQ físico (leído): {0}\r\nBandas activas: {1}/5\r\n{2}","EQ fisico (letto): {0}\r\nBande attive: {1}/5\r\n{2}","EQ physique (lu) : {0}\r\nBandes actives : {1}/5\r\n{2}"],
    ["Selecionado real","Selected on device","Am Gerät gewählt","Seleccionado real","Selezionato sul dispositivo","Sélectionné sur casque"],
    ["Resultado do EQ real","Device EQ result","Ergebnis Geräte-EQ","Resultado del EQ real","Risultato EQ reale","Résultat de l’EQ réel"],
    ["EQ 1 Balanced é de fábrica; só as posições 2 e 3 podem ser selecionadas e editadas neste candidato.","EQ 1 Balanced is a factory preset; only slots 2 and 3 can be selected and edited in this candidate.","EQ 1 Balanced ist ein Werksprofil; in diesem Kandidaten können nur Slot 2 und 3 ausgewählt und bearbeitet werden.","EQ 1 Balanced es de fábrica; solo se pueden seleccionar y editar las posiciones 2 y 3 en este candidato.","EQ 1 Balanced è di fabbrica; in questa versione si possono selezionare e modificare solo gli slot 2 e 3.","EQ 1 Balanced est un profil d’usine ; seuls les emplacements 2 et 3 peuvent être sélectionnés et modifiés dans cette version."],
    ["Lê primeiro o estado real; abre EQ 2 ou 3 no editor e seleciona-o se ainda não estiver ativo.","Read the device state first; open EQ 2 or 3 in the editor and select it if it is not already active.","Zuerst Gerätestatus lesen; EQ 2 oder 3 im Editor öffnen und auswählen, falls noch nicht aktiv.","Lee primero el estado real; abre EQ 2 o 3 en el editor y selecciónalo si aún no está activo.","Leggi prima lo stato reale; apri EQ 2 o 3 nell’editor e selezionalo se non è già attivo.","Lisez d’abord l’état réel ; ouvrez EQ 2 ou 3 dans l’éditeur et sélectionnez-le s’il n’est pas encore actif."],
    ["Baixa primeiro o volume manualmente. Selecionar a posição EQ {0} nos auscultadores? Não serão alterados parâmetros nem coeficientes.","First lower the volume manually. Select EQ slot {0} on the headphones? No parameters or coefficients will be altered.","Zuerst Lautstärke manuell senken. EQ-Slot {0} am Headset auswählen? Parameter und Koeffizienten werden nicht geändert.","Baja primero el volumen manualmente. ¿Seleccionar la posición EQ {0} en los auriculares? No se cambiarán parámetros ni coeficientes.","Abbassa prima il volume manualmente. Selezionare lo slot EQ {0} sulle cuffie? Parametri e coefficienti non saranno modificati.","Baissez d’abord le volume manuellement. Sélectionner l’emplacement EQ {0} sur le casque ? Aucun paramètre ni coefficient ne sera modifié."],
    ["Baixa primeiro o volume manualmente. Guardar EQ {0} ({1} bandas) de forma persistente nos auscultadores? Substitui apenas esta posição física já ativa; não existe cópia integral do EQ anterior. Zero bandas significa EQ plano. Não são alteradas as outras posições.","First lower the volume manually. Persistently save EQ {0} ({1} bands) to the headphones? This replaces only the already active physical slot; there is no complete backup of its previous EQ. Zero bands means flat EQ. Other slots remain unchanged.","Zuerst Lautstärke manuell senken. EQ {0} ({1} Bänder) dauerhaft am Headset speichern? Nur der bereits aktive physische Slot wird ersetzt; es gibt keine vollständige Sicherung des vorherigen EQ. Null Bänder bedeutet flacher EQ. Andere Slots bleiben unverändert.","Baja primero el volumen manualmente. ¿Guardar EQ {0} ({1} bandas) de forma persistente en los auriculares? Solo sustituye esta posición física ya activa; no hay copia íntegra del EQ anterior. Cero bandas significa EQ plano. Las demás posiciones no cambian.","Abbassa prima il volume manualmente. Salvare EQ {0} ({1} bande) in modo persistente sulle cuffie? Sostituisce solo lo slot fisico già attivo; non esiste una copia completa dell’EQ precedente. Zero bande significa EQ piatto. Gli altri slot non cambiano.","Baissez d’abord le volume manuellement. Enregistrer durablement EQ {0} ({1} bandes) sur le casque ? Seul l’emplacement physique déjà actif est remplacé ; il n’existe pas de sauvegarde intégrale de l’EQ précédent. Zéro bande signifie EQ plat. Les autres emplacements restent inchangés."],
    ["Baixa primeiro o volume manualmente. Enviar prévia EQ modo 1 com {1} bandas apenas para a posição física já ativa {0}? Zero bandas significa EQ plano. Não será feita gravação permanente; confirma o som nos auscultadores.","First lower the volume manually. Send mode 1 EQ preview with {1} bands only to the already active physical slot {0}? Zero bands means flat EQ. No permanent save will be made; check the sound on the headphones.","Zuerst Lautstärke manuell senken. Modus-1-EQ-Vorschau mit {1} Bändern nur an bereits aktiven physischen Slot {0} senden? Null Bänder bedeutet flacher EQ. Keine dauerhafte Speicherung; Klang am Headset prüfen.","Baja primero el volumen manualmente. ¿Enviar vista previa EQ modo 1 con {1} bandas solo a la posición física ya activa {0}? Cero bandas significa EQ plano. No se realizará guardado permanente; comprueba el sonido en los auriculares.","Abbassa prima il volume manualmente. Inviare l’anteprima EQ modo 1 con {1} bande solo allo slot fisico già attivo {0}? Zero bande significa EQ piatto. Nessun salvataggio permanente; verifica il suono sulle cuffie.","Baissez d’abord le volume manuellement. Envoyer l’aperçu EQ mode 1 avec {1} bandes uniquement à l’emplacement physique déjà actif {0} ? Zéro bande signifie EQ plat. Aucun enregistrement permanent ; vérifiez le son sur le casque."],
    ["Candidato hardware não validado. Liga explicitamente; grava iluminação, seleciona EQ 2/3 e aplica prévia ou gravação EQ, microfone por ação. Perfis e automatismos continuam locais.","Unvalidated hardware candidate. Connect explicitly; save lighting, select EQ 2/3 then preview or save EQ, microphone per action. Profiles and automation remain local.","Ungeprüfter Hardware-Kandidat. Explizit verbinden; Beleuchtung speichern, EQ 2/3 auswählen und EQ testen oder speichern, Mikrofon einzeln ändern. Profile und Automatik bleiben lokal.","Candidato de hardware sin validar. Conecta explícitamente; guarda iluminación, selecciona EQ 2/3 y aplica vista previa o guardado EQ, micrófono por acción. Perfiles y automatismos siguen siendo locales.","Candidato hardware non validato. Connetti esplicitamente; salva illuminazione, seleziona EQ 2/3 e applica anteprima o salvataggio EQ, microfono per singola azione. Profili e automazioni restano locali.","Candidat matériel non validé. Connectez explicitement ; enregistrez l’éclairage, sélectionnez EQ 2/3 puis appliquez l’aperçu ou l’enregistrement EQ, micro séparément. Profils et automatisations restent locaux."],
    ["Posição EQ ativa desconhecida.","Active EQ slot unknown.","Aktiver EQ-Slot unbekannt.","Posición EQ activa desconocida.","Slot EQ attivo sconosciuto.","Emplacement EQ actif inconnu."],
    ["A posição EQ solicitada já está ativa; nenhuma alteração enviada.","The requested EQ slot is already active; no change sent.","Der gewünschte EQ-Slot ist bereits aktiv; keine Änderung gesendet.","La posición EQ solicitada ya está activa; no se ha enviado ningún cambio.","Lo slot EQ richiesto è già attivo; nessuna modifica inviata.","L’emplacement EQ demandé est déjà actif ; aucune modification envoyée."],
    ["Seleção EQ física confirmada por leitura. Nenhum parâmetro nem coeficiente foi alterado.","Physical EQ selection confirmed by read-back. No parameters or coefficients altered.","Physische EQ-Auswahl per Rücklesen bestätigt. Keine Parameter oder Koeffizienten geändert.","Selección física EQ confirmada por lectura. No se cambiaron parámetros ni coeficientes.","Selezione EQ fisica confermata tramite lettura. Nessun parametro o coefficiente modificato.","Sélection EQ physique confirmée par lecture. Aucun paramètre ni coefficient modifié."],
    ["Sem leitura da referência EQ de fábrica.","No read-back of the factory EQ reference.","Keine Lesung der Werks-EQ-Referenz.","Sin lectura de la referencia EQ de fábrica.","Nessuna lettura del riferimento EQ di fabbrica.","Aucune lecture de la référence EQ d’usine."],
    ["A referência EQ de fábrica não foi confirmada.","The factory EQ reference was not confirmed.","Werks-EQ-Referenz nicht bestätigt.","La referencia EQ de fábrica no se confirmó.","Riferimento EQ di fabbrica non confermato.","Référence EQ d’usine non confirmée."],
    ["Coeficientes EQ lidos não correspondem ao plano enviado.","Read-back EQ coefficients do not match the sent plan.","Gelesene EQ-Koeffizienten entsprechen nicht dem gesendeten Plan.","Los coeficientes EQ leídos no coinciden con el plan enviado.","I coefficienti EQ letti non corrispondono al piano inviato.","Les coefficients EQ lus ne correspondent pas au plan envoyé."],
    ["Sem leitura de confirmação dos metadados EQ.","No EQ metadata verification read.","Keine Bestätigungslesung der EQ-Metadaten.","Sin lectura de confirmación de metadatos EQ.","Nessuna lettura di conferma dei metadati EQ.","Aucune lecture de confirmation des métadonnées EQ."],
    ["Identificador EQ guardado não corresponde ao enviado.","Saved EQ identifier does not match the sent identifier.","Gespeicherte EQ-Kennung entspricht nicht der gesendeten Kennung.","El identificador EQ guardado no coincide con el enviado.","L’identificatore EQ salvato non corrisponde a quello inviato.","L’identifiant EQ enregistré ne correspond pas à celui envoyé."],
    ["EQ modo 2 guardado: posição ativa, parâmetros, coeficientes e identificador confirmados por leitura. Efeito auditivo e retenção após reinício não verificados.","Mode 2 EQ saved: active slot, parameters, coefficients and identifier confirmed by read-back. Audible effect and retention after restart not verified.","Modus-2-EQ gespeichert: aktiver Slot, Parameter, Koeffizienten und Kennung per Rücklesen bestätigt. Hörwirkung und Erhalt nach Neustart nicht geprüft.","EQ modo 2 guardado: posición activa, parámetros, coeficientes e identificador confirmados por lectura. Efecto audible y retención tras reinicio sin verificar.","EQ modo 2 salvato: slot attivo, parametri, coefficienti e identificatore confermati tramite lettura. Effetto udibile e conservazione dopo il riavvio non verificati.","EQ mode 2 enregistré : emplacement actif, paramètres, coefficients et identifiant confirmés par lecture. Effet audible et conservation après redémarrage non vérifiés."],
    ["Só as posições EQ 2 e 3 são editáveis.","Only EQ slots 2 and 3 are editable.","Nur EQ-Slots 2 und 3 sind bearbeitbar.","Solo las posiciones EQ 2 y 3 son editables.","Solo gli slot EQ 2 e 3 sono modificabili.","Seuls les emplacements EQ 2 et 3 sont modifiables."],
    ["O conteúdo EQ lido não confirma a alteração solicitada.","Read-back EQ data does not confirm the requested change.","Gelesene EQ-Daten bestätigen die gewünschte Änderung nicht.","El contenido EQ leído no confirma el cambio solicitado.","I dati EQ letti non confermano la modifica richiesta.","Les données EQ lues ne confirment pas la modification demandée."],
    ["O identificador do perfil EQ guardado não corresponde ao enviado.","Saved EQ profile identifier does not match the sent identifier.","Kennung des gespeicherten EQ-Profils entspricht nicht der gesendeten Kennung.","El identificador del perfil EQ guardado no coincide con el enviado.","L’identificatore del profilo EQ salvato non corrisponde a quello inviato.","L’identifiant du profil EQ enregistré ne correspond pas à celui envoyé."],
    ["Consulta primeiro a configuração EQ de referência da posição ativa.","Read the active slot’s EQ baseline first.","Zuerst EQ-Referenzkonfiguration des aktiven Slots lesen.","Consulta primero la configuración EQ de referencia de la posición activa.","Leggi prima la configurazione EQ di riferimento dello slot attivo.","Consultez d’abord la configuration EQ de référence de l’emplacement actif."],
    ["Gravação permanente EQ não autorizada.","Permanent EQ save not authorized.","Dauerhafte EQ-Speicherung nicht autorisiert.","Guardado permanente EQ no autorizado.","Salvataggio EQ permanente non autorizzato.","Enregistrement permanent EQ non autorisé."],
    ["Outra alteração aguarda confirmação.","Another change awaits confirmation.","Andere Änderung wartet auf Bestätigung.","Otro cambio espera confirmación.","Un’altra modifica attende conferma.","Une autre modification attend confirmation."],
    ["Plano de gravação EQ não canónico.","Non-canonical EQ save plan.","Nichtkanonischer EQ-Speicherplan.","Plan de guardado EQ no canónico.","Piano di salvataggio EQ non canonico.","Plan d’enregistrement EQ non canonique."],
    ["Posição EQ física ativa desconhecida.","Active physical EQ slot unknown.","Aktiver physischer EQ-Slot unbekannt.","Posición EQ física activa desconocida.","Slot EQ fisico attivo sconosciuto.","Emplacement EQ physique actif inconnu."],
    ["A posição EQ solicitada já está ativa.","Requested EQ slot already active.","Gewünschter EQ-Slot bereits aktiv.","La posición EQ solicitada ya está activa.","Lo slot EQ richiesto è già attivo.","L’emplacement EQ demandé est déjà actif."],
    ["Aguarda o prazo de confirmação da seleção anterior.","Wait for the previous selection confirmation deadline.","Bestätigungsfrist der vorherigen Auswahl abwarten.","Espera el plazo de confirmación de la selección anterior.","Attendi il termine di conferma della selezione precedente.","Attendez le délai de confirmation de la sélection précédente."],
    ["Pacote EQ fora do plano de gravação autorizado; não repetir.","EQ packet outside the authorized save plan; do not repeat.","EQ-Paket außerhalb des autorisierten Speicherplans; nicht wiederholen.","Paquete EQ fuera del plan de guardado autorizado; no repetir.","Pacchetto EQ fuori dal piano di salvataggio autorizzato; non ripetere.","Paquet EQ hors du plan d’enregistrement autorisé ; ne pas répéter."],
    ["Sem plano de gravação EQ explicitamente autorizado.","No explicitly authorized EQ save plan.","Kein explizit autorisierter EQ-Speicherplan.","Sin plan de guardado EQ autorizado explícitamente.","Nessun piano di salvataggio EQ esplicitamente autorizzato.","Aucun plan d’enregistrement EQ explicitement autorisé."],
    ["Identificador EQ inválido.","Invalid EQ identifier.","Ungültige EQ-Kennung.","Identificador EQ no válido.","Identificatore EQ non valido.","Identifiant EQ invalide."],
    ["Falta a leitura de estado dos auscultadores após seleção de EQ.","Headset status read missing after EQ selection.","Headset-Statuslesung nach EQ-Auswahl fehlt.","Falta la lectura del estado de los auriculares tras selección EQ.","Manca la lettura dello stato delle cuffie dopo la selezione EQ.","Lecture de l’état du casque manquante après sélection EQ."],
    ["A seleção de EQ não foi confirmada; resultado incerto.","EQ selection not confirmed; result uncertain.","EQ-Auswahl nicht bestätigt; Ergebnis ungewiss.","Selección EQ sin confirmar; resultado incierto.","Selezione EQ non confermata; risultato incerto.","Sélection EQ non confirmée ; résultat incertain."],
    ["Identidade/formato EQ não confirmado.","EQ identity/format not confirmed.","EQ-Identität/-Format nicht bestätigt.","Identidad/formato EQ sin confirmar.","Identità/formato EQ non confermati.","Identité/format EQ non confirmé."],
    ["Commit EQ não corresponde ao perfil solicitado.","EQ commit does not match the requested profile.","EQ-Commit entspricht nicht dem angeforderten Profil.","Commit EQ no corresponde al perfil solicitado.","Commit EQ non corrisponde al profilo richiesto.","Commit EQ ne correspond pas au profil demandé."],
    ["Lava Lamp","Lava Lamp","Lavalampe","Lámpara de lava","Lampada lava","Lampe à lave"],
    ["Efeito RGB não suportado para gravação.","RGB effect not supported for saving.","RGB-Effekt kann nicht gespeichert werden.","Efecto RGB no compatible con el guardado.","Effetto RGB non supportato per il salvataggio.","Effet RGB non pris en charge pour l’enregistrement."],
    ["Linha temporal RGB vazia.","Empty RGB timeline.","Leere RGB-Zeitleiste.","Cronología RGB vacía.","Sequenza temporale RGB vuota.","Séquence temporelle RGB vide."],
    ["Número de fotogramas RGB fora dos limites.","RGB frame count out of bounds.","RGB-Bildanzahl außerhalb der Grenzen.","Número de fotogramas RGB fuera de los límites.","Numero di fotogrammi RGB fuori dai limiti.","Nombre d’images RGB hors limites."],
    ["Metadados temporais do efeito Lava inválidos.","Invalid Lava effect timing metadata.","Ungültige Zeitmetadaten des Lava-Effekts.","Metadatos temporales del efecto Lava no válidos.","Metadati temporali dell’effetto Lava non validi.","Métadonnées temporelles de l’effet Lava invalides."],
    ["Pré-visualização local. Guarda nos auscultadores para enviar; Lava usa uma sequência reproduzível.","Local preview. Save to headphones to send; Lava uses a repeatable sequence.","Lokale Vorschau. Zum Senden am Headset speichern; Lava verwendet eine reproduzierbare Sequenz.","Vista previa local. Guarda en auriculares para enviar; Lava usa una secuencia reproducible.","Anteprima locale. Salva sulle cuffie per inviare; Lava usa una sequenza riproducibile.","Aperçu local. Enregistrez sur le casque pour envoyer ; Lava utilise une séquence reproductible."],
    ["12 LEDs • pré-visualização local; Lava usa uma sequência reproduzível.","12 LEDs • local preview; Lava uses a repeatable sequence.","12 LEDs • lokale Vorschau; Lava verwendet eine reproduzierbare Sequenz.","12 LED • vista previa local; Lava usa una secuencia reproducible.","12 LED • anteprima locale; Lava usa una sequenza riproducibile.","12 LED • aperçu local ; Lava utilise une séquence reproductible."],
    ["Tema {0}: sequência Lava reproduzível. Usa Guardar iluminação nos auscultadores para a enviar.","Theme {0}: repeatable Lava sequence. Use Save lighting to headphones to send it.","Thema {0}: reproduzierbare Lava-Sequenz. Zum Senden Beleuchtung am Headset speichern wählen.","Tema {0}: secuencia Lava reproducible. Usa Guardar iluminación en auriculares para enviarla.","Tema {0}: sequenza Lava riproducibile. Usa Salva luci sulle cuffie per inviarla.","Thème {0} : séquence Lava reproductible. Utilisez Enregistrer l’éclairage du casque pour l’envoyer."],
    ["Tema {0}: sequência Lava reproduzível. Nenhum comando foi enviado.","Theme {0}: repeatable Lava sequence. No command was sent.","Thema {0}: reproduzierbare Lava-Sequenz. Kein Befehl gesendet.","Tema {0}: secuencia Lava reproducible. No se ha enviado ningún comando.","Tema {0}: sequenza Lava riproducibile. Nessun comando inviato.","Thème {0} : séquence Lava reproductible. Aucune commande envoyée."],
    ["Guardar «{0}» (Lava Lamp) nos auscultadores? Esta ação substitui de forma persistente o efeito RGB do slot 1 e seleciona-o. A sequência aleatória é reproduzível; a emissão física ainda não foi validada. Não existe cópia integral do efeito anterior. Será verificado o cabeçalho. Não desligues o equipamento durante a gravação.","Save “{0}” (Lava Lamp) to the headphones? This permanently replaces and selects the RGB effect in slot 1. The random sequence is repeatable; physical light output has not yet been validated. There is no complete backup of the previous effect. The header will be checked. Do not disconnect the device while saving.","„{0}“ (Lavalampe) am Headset speichern? Der RGB-Effekt in Slot 1 wird dauerhaft ersetzt und ausgewählt. Die Zufallssequenz ist reproduzierbar; die physische Lichtausgabe ist noch nicht validiert. Es gibt keine vollständige Sicherung des vorherigen Effekts. Der Header wird geprüft. Gerät während des Speicherns nicht trennen.","¿Guardar «{0}» (Lámpara de lava) en los auriculares? Esta acción reemplaza permanentemente y selecciona el efecto RGB de la posición 1. La secuencia aleatoria es reproducible; la emisión física aún no se ha validado. No hay copia íntegra del efecto anterior. Se comprobará la cabecera. No desconectes el equipo durante el guardado.","Salvare «{0}» (Lampada lava) sulle cuffie? L’azione sostituisce in modo persistente e seleziona l’effetto RGB dello slot 1. La sequenza casuale è riproducibile; l’emissione fisica non è ancora convalidata. Non esiste una copia completa del precedente effetto. Verrà verificata l’intestazione. Non scollegare il dispositivo durante il salvataggio.","Enregistrer « {0} » (lampe à lave) sur le casque ? Cette action remplace durablement et sélectionne l’effet RGB de l’emplacement 1. La séquence aléatoire est reproductible ; l’émission physique n’a pas encore été validée. Il n’existe pas de sauvegarde intégrale de l’effet précédent. L’en-tête sera vérifié. Ne déconnectez pas le casque pendant l’enregistrement."],
    ["{0}% · bateria","{0}% · battery","{0} % · Akku","{0}% · batería","{0}% · batteria","{0} % · batterie"],
    ["{0}% · última leitura","{0}% · last reading","{0} % · letzte Messung","{0}% · última lectura","{0}% · ultima lettura","{0} % · dernière lecture"],
    ["Sem ligação (lido há {0}s)","No link (read {0}s ago)","Keine Verbindung (vor {0}s)","Sin enlace (hace {0}s)","Nessun collegamento ({0}s fa)","Pas de liaison (il y a {0}s)"],
    ["Carregamento: {0}","Charging: {0}","Ladevorgang: {0}","En carga: {0}","In carica: {0}","En charge : {0}"],
    ["Ligado · bateria {0}% ({1}s)","Connected · battery {0}% ({1}s)","Verbunden · Akku {0}% ({1}s)","Conectado · batería {0}% ({1}s)","Connesso · batteria {0}% ({1}s)","Connecté · batterie {0}% ({1}s)"],
    ["Ligado (lido há {0}s)","Connected (read {0}s ago)","Verbunden (vor {0}s gelesen)","Conectado (leído hace {0}s)","Connesso (letto {0}s fa)","Connecté (lu il y a {0}s)"],
    ["Leitura antiga ({0}s)","Stale reading ({0}s)","Veraltete Lesung ({0}s)","Lectura antigua ({0}s)","Lettura vecchia ({0}s)","Lecture ancienne ({0}s)"],
    ["Guardar iluminação nos auscultadores","Save lighting to headphones","Beleuchtung am Headset speichern","Guardar iluminación en auriculares","Salva luci sulle cuffie","Enregistrer l’éclairage du casque"],
    ["Ligar/desligar RGB","Toggle RGB","RGB ein/aus","Activar/desactivar RGB","Attiva/disattiva RGB","Activer/désactiver RGB"],
    ["Aplicar EQ temporário","Apply temporary EQ","Temporären EQ anwenden","Aplicar EQ temporal","Applica EQ temporaneo","Appliquer l’EQ temporaire"],
    ["Ajustar retorno real","Adjust device sidetone","Sidetone am Headset ändern","Ajustar retorno real","Regola ritorno reale","Régler le retour réel"],
    ["Aplicar ENC real","Apply device ENC","ENC am Headset anwenden","Aplicar ENC real","Applica ENC reale","Appliquer l’ENC réel"],
    ["Simular rascunho (local)","Simulate draft (local)","Entwurf simulieren (lokal)","Simular borrador (local)","Simula bozza (locale)","Simuler le brouillon (local)"],
    ["Parar","Stop","Stopp","Parar","Ferma","Arrêter"],
    ["REAL • em curso","LIVE • running","GERÄT • Vorgang läuft","REAL • en curso","REALE • in corso","RÉEL • en cours"],
    ["REAL • ligado (lido)","LIVE • connected (read)","GERÄT • verbunden (gelesen)","REAL • conectado (leído)","REALE • connesso (letto)","RÉEL • connecté (lu)"],
    ["REAL • por confirmar","LIVE • unconfirmed","GERÄT • unbestätigt","REAL • sin confirmar","REALE • da confermare","RÉEL • non confirmé"],
    ["REAL • desligado","LIVE • disconnected","GERÄT • getrennt","REAL • desconectado","REALE • disconnesso","RÉEL • déconnecté"],
    ["Operação real em curso. Usa Parar para cancelar.","Device operation in progress. Use Stop to cancel.","Gerätevorgang läuft. Zum Abbrechen Stopp wählen.","Operación real en curso. Usa Parar para cancelar.","Operazione reale in corso. Usa Ferma per annullare.","Opération réelle en cours. Choisissez Arrêter pour annuler."],
    ["Resultado da iluminação real","Device lighting result","Ergebnis der Gerätebeleuchtung","Resultado de iluminación real","Risultato illuminazione reale","Résultat de l’éclairage réel"],
    ["Resultado da operação real","Device operation result","Ergebnis des Gerätevorgangs","Resultado de la operación real","Risultato dell’operazione reale","Résultat de l’opération réelle"],
    ["Guardar «{0}» nos auscultadores? Esta ação substitui de forma persistente o efeito RGB do slot 1 e seleciona-o. Não existe cópia integral do efeito anterior. Será verificado o cabeçalho, não a emissão de luz. Não desligues o equipamento durante a gravação.","Save “{0}” to the headphones? This permanently replaces and selects the RGB effect in slot 1. There is no complete backup of the previous effect. The header will be checked, not light output. Do not disconnect the device while saving.","„{0}“ am Headset speichern? Der RGB-Effekt in Slot 1 wird dauerhaft ersetzt und ausgewählt. Es gibt keine vollständige Sicherung des vorherigen Effekts. Der Header, nicht die Lichtausgabe, wird geprüft. Gerät während des Speicherns nicht trennen.","¿Guardar «{0}» en los auriculares? Esta acción reemplaza permanentemente y selecciona el efecto RGB de la posición 1. No hay copia íntegra del efecto anterior. Se comprobará la cabecera, no la emisión de luz. No desconectes el equipo durante el guardado.","Salvare «{0}» sulle cuffie? L’azione sostituisce in modo persistente e seleziona l’effetto RGB dello slot 1. Non esiste una copia completa del precedente effetto. Verrà verificata l’intestazione, non l’emissione di luce. Non scollegare il dispositivo durante il salvataggio.","Enregistrer « {0} » sur le casque ? Cette action remplace durablement et sélectionne l’effet RGB de l’emplacement 1. Il n’existe pas de sauvegarde intégrale de l’effet précédent. L’en-tête sera vérifié, pas la lumière émise. Ne déconnectez pas le casque pendant l’enregistrement."],
    ["Tema {0} selecionado localmente. Usa Guardar iluminação nos auscultadores para o enviar.","Theme {0} selected locally. Use Save lighting to headphones to send it.","Thema {0} lokal ausgewählt. Zum Senden Beleuchtung am Headset speichern wählen.","Tema {0} seleccionado localmente. Usa Guardar iluminación en auriculares para enviarlo.","Tema {0} selezionato localmente. Usa Salva luci sulle cuffie per inviarlo.","Thème {0} sélectionné localement. Utilisez Enregistrer l’éclairage du casque pour l’envoyer."],
    ["RGB desligado no rascunho local. Usa Ligar/desligar RGB para desligar o efeito real.","RGB off in the local draft. Use Toggle RGB to switch off the device effect.","RGB im lokalen Entwurf aus. RGB ein/aus schaltet den Geräteeffekt aus.","RGB apagado en el borrador local. Usa Activar/desactivar RGB para apagar el efecto real.","RGB spento nella bozza locale. Usa Attiva/disattiva RGB per spegnere l’effetto reale.","RGB éteint dans le brouillon local. Utilisez Activer/désactiver RGB pour éteindre l’effet réel."],
    ["Candidato hardware não validado. Liga explicitamente; grava iluminação compatível nos auscultadores, EQ temporário e microfone por ação. Perfis e automatismos continuam locais.","Unvalidated hardware candidate. Connect explicitly; save compatible lighting to headphones, apply temporary EQ and adjust microphone one action at a time. Profiles and automation remain local.","Ungeprüfter Hardware-Kandidat. Explizit verbinden; kompatible Beleuchtung am Headset speichern, temporären EQ und Mikrofon einzeln anwenden. Profile und Automatik bleiben lokal.","Candidato de hardware sin validar. Conecta explícitamente; guarda iluminación compatible en auriculares, EQ temporal y micrófono por acción. Perfiles y automatismos siguen siendo locales.","Candidato hardware non validato. Connetti esplicitamente; salva illuminazione compatibile sulle cuffie, EQ temporaneo e microfono per singola azione. Profili e automazioni restano locali.","Candidat matériel non validé. Connectez explicitement ; enregistrez l’éclairage compatible sur le casque, appliquez l’EQ temporaire et réglez le micro séparément. Profils et automatisations restent locaux."],
    ["Para desligar o RGB, usa o controlo Ligar/desligar RGB; não é necessário substituir o efeito guardado.","To turn RGB off, use Toggle RGB; replacing the stored effect is not necessary.","Zum Ausschalten RGB ein/aus verwenden; gespeicherten Effekt nicht ersetzen.","Para apagar RGB, usa Activar/desactivar RGB; no es necesario reemplazar el efecto guardado.","Per spegnere RGB, usa Attiva/disattiva RGB; non serve sostituire l’effetto memorizzato.","Pour éteindre RGB, utilisez Activer/désactiver RGB ; il n’est pas nécessaire de remplacer l’effet enregistré."],
    ["Sem leitura dos metadados RGB existentes.","Could not read the existing RGB metadata.","Vorhandene RGB-Metadaten nicht lesbar.","No se pudieron leer los metadatos RGB existentes.","Impossibile leggere i metadati RGB esistenti.","Impossible de lire les métadonnées RGB existantes."],
    ["Plano de gravação RGB inválido.","Invalid RGB save plan.","Ungültiger RGB-Speicherplan.","Plan de guardado RGB no válido.","Piano di salvataggio RGB non valido.","Plan d’enregistrement RGB invalide."],
    ["Sem leitura de confirmação RGB.","No RGB verification read.","Keine RGB-Bestätigungslesung.","Sin lectura de confirmación RGB.","Nessuna lettura di conferma RGB.","Aucune lecture de confirmation RGB."],
    ["Metadados RGB lidos não correspondem à iluminação enviada; não repetir.","Read-back RGB metadata does not match the sent lighting; do not repeat.","Gelesene RGB-Metadaten entsprechen nicht der gesendeten Beleuchtung; nicht wiederholen.","Los metadatos RGB leídos no coinciden con la iluminación enviada; no repetir.","I metadati RGB letti non corrispondono all’illuminazione inviata; non ripetere.","Les métadonnées RGB lues ne correspondent pas à l’éclairage envoyé ; ne pas répéter."],
    ["Seleção do efeito RGB guardado não confirmada; não repetir.","Selection of the saved RGB effect not confirmed; do not repeat.","Auswahl des gespeicherten RGB-Effekts nicht bestätigt; nicht wiederholen.","Selección del efecto RGB guardado sin confirmar; no repetir.","Selezione dell’effetto RGB memorizzato non confermata; non ripetere.","Sélection de l’effet RGB enregistré non confirmée ; ne pas répéter."],
    ["Iluminação gravada: cabeçalho/metadados e seleção do efeito confirmados por leitura. Fotogramas e emissão física de luz não verificados.","Lighting saved: header/metadata and effect selection confirmed by read-back. Frames and physical light output not verified.","Beleuchtung gespeichert: Header/Metadaten und Effektauswahl per Rücklesen bestätigt. Einzelbilder und physische Lichtausgabe nicht geprüft.","Iluminación guardada: cabecera/metadatos y selección del efecto confirmados por lectura. Fotogramas y emisión física de luz sin verificar.","Illuminazione salvata: intestazione/metadati e selezione dell’effetto confermate tramite lettura. Fotogrammi ed emissione fisica di luce non verificati.","Éclairage enregistré : en-tête/métadonnées et sélection de l’effet confirmés par lecture. Images et émission physique de lumière non vérifiées."],
    ["Erro Windows {0}: P911 ocupado; fecha o Adjust Pro e outras aplicações que controlam o dispositivo.","Windows error {0}: P911 is busy; close Adjust Pro and other apps controlling the device.","Windows-Fehler {0}: P911 ist belegt; Adjust Pro und andere gerätesteuernde Apps schließen.","Error de Windows {0}: P911 ocupado; cierra Adjust Pro y otras aplicaciones que controlen el dispositivo.","Errore Windows {0}: P911 occupato; chiudi Adjust Pro e le altre app che controllano il dispositivo.","Erreur Windows {0} : P911 occupé ; fermez Adjust Pro et les autres applications contrôlant le périphérique."],
    ["Erro Windows {0}: acesso exclusivo a P911 recusado pelo Windows.","Windows error {0}: exclusive access to P911 denied by Windows.","Windows-Fehler {0}: Windows hat exklusiven Zugriff auf P911 verweigert.","Error de Windows {0}: acceso exclusivo a P911 denegado por Windows.","Errore Windows {0}: Windows ha negato l’accesso esclusivo a P911.","Erreur Windows {0} : accès exclusif à P911 refusé par Windows."],
    ["Erro Windows {0}: interface P911 indisponível; volta a detetá-la.","Windows error {0}: P911 interface unavailable; detect it again.","Windows-Fehler {0}: P911-Schnittstelle nicht verfügbar; erneut erkennen.","Error de Windows {0}: interfaz P911 no disponible; vuelve a detectarla.","Errore Windows {0}: interfaccia P911 non disponibile; rilevala di nuovo.","Erreur Windows {0} : interface P911 indisponible ; détectez-la à nouveau."],
    ["Erro Windows {0}: não foi possível abrir P911 em exclusivo.","Windows error {0}: could not open P911 exclusively.","Windows-Fehler {0}: P911 konnte nicht exklusiv geöffnet werden.","Error de Windows {0}: no se pudo abrir P911 en exclusiva.","Errore Windows {0}: impossibile aprire P911 in esclusiva.","Erreur Windows {0} : impossible d’ouvrir P911 en accès exclusif."],
    ["Plano de gravação RGB não canónico.","Non-canonical RGB save plan.","Nichtkanonischer RGB-Speicherplan.","Plan de guardado RGB no canónico.","Piano di salvataggio RGB non canonico.","Plan d’enregistrement RGB non canonique."],
    ["A ligação por rádio dos auscultadores não está confirmada.","The wireless headset connection is not confirmed.","Funkverbindung des Headsets nicht bestätigt.","La conexión inalámbrica de los auriculares no está confirmada.","Connessione radio delle cuffie non confermata.","Connexion sans fil du casque non confirmée."],
    ["A Iluminação Dinâmica do Windows está a controlar o RGB; nenhuma alteração permitida.","Windows Dynamic Lighting is controlling RGB; no change allowed.","Windows Dynamic Lighting steuert RGB; Änderung nicht zulässig.","Iluminación dinámica de Windows controla RGB; no se permite cambiarlo.","Illuminazione dinamica di Windows controlla RGB; modifica non consentita.","L’éclairage dynamique de Windows contrôle RGB ; aucune modification autorisée."],
    ["O controlo da Iluminação Dinâmica do Windows não está confirmado; RGB bloqueado.","Windows Dynamic Lighting ownership not confirmed; RGB blocked.","Zuständigkeit von Windows Dynamic Lighting nicht bestätigt; RGB gesperrt.","Control de Iluminación dinámica de Windows sin confirmar; RGB bloqueado.","Controllo di Illuminazione dinamica di Windows non confermato; RGB bloccato.","Contrôle de l’éclairage dynamique de Windows non confirmé ; RGB bloqué."],
    ["Gravação permanente RGB não autorizada.","Permanent RGB save not authorized.","Dauerhafte RGB-Speicherung nicht autorisiert.","Guardado permanente RGB no autorizado.","Salvataggio RGB permanente non autorizzato.","Enregistrement permanent RGB non autorisé."],
    ["Outra alteração aguarda confirmação; não iniciar gravação RGB.","Another change awaits verification; do not start RGB saving.","Andere Änderung wartet auf Bestätigung; RGB-Speicherung nicht starten.","Otro cambio espera confirmación; no iniciar guardado RGB.","Un’altra modifica attende conferma; non avviare il salvataggio RGB.","Une autre modification attend confirmation ; ne pas lancer l’enregistrement RGB."],
    ["Consulta primeiro os metadados atuais do efeito RGB guardado.","Read the current stored RGB effect metadata first.","Zuerst aktuelle Metadaten des gespeicherten RGB-Effekts lesen.","Consulta primero los metadatos actuales del efecto RGB guardado.","Leggi prima i metadati attuali dell’effetto RGB memorizzato.","Consultez d’abord les métadonnées actuelles de l’effet RGB enregistré."],
    ["Sem plano de gravação RGB explicitamente autorizado.","No explicitly authorized RGB save plan.","Kein explizit autorisierter RGB-Speicherplan.","Sin plan de guardado RGB autorizado explícitamente.","Nessun piano di salvataggio RGB autorizzato esplicitamente.","Aucun plan d’enregistrement RGB explicitement autorisé."],
    ["Pacote RGB fora do plano autorizado; não repetir.","RGB packet outside the authorized plan; do not repeat.","RGB-Paket außerhalb des autorisierten Plans; nicht wiederholen.","Paquete RGB fuera del plan autorizado; no repetir.","Pacchetto RGB fuori dal piano autorizzato; non ripetere.","Paquet RGB hors du plan autorisé ; ne pas répéter."],
    ["Sequência RGB incompleta; não iniciar outras operações.","Incomplete RGB sequence; do not start other operations.","RGB-Sequenz unvollständig; keine anderen Vorgänge starten.","Secuencia RGB incompleta; no iniciar otras operaciones.","Sequenza RGB incompleta; non avviare altre operazioni.","Séquence RGB incomplète ; ne pas lancer d’autres opérations."],
    ["Falta a verificação do efeito RGB guardado.","Verification of the stored RGB effect is missing.","Bestätigung des gespeicherten RGB-Effekts fehlt.","Falta verificar el efecto RGB guardado.","Manca la verifica dell’effetto RGB memorizzato.","Vérification de l’effet RGB enregistré manquante."],
    ["Falta a leitura dos metadados RGB de confirmação.","RGB metadata verification read is missing.","Bestätigungslesung der RGB-Metadaten fehlt.","Falta la lectura de confirmación de metadatos RGB.","Manca la lettura di conferma dei metadati RGB.","Lecture de confirmation des métadonnées RGB manquante."],
    ["Seleção do efeito RGB não confirmada.","RGB effect selection not confirmed.","RGB-Effektauswahl nicht bestätigt.","Selección del efecto RGB sin confirmar.","Selezione dell’effetto RGB non confermata.","Sélection de l’effet RGB non confirmée."],
    ["Os metadados RGB guardados não correspondem ao efeito solicitado.","Stored RGB metadata does not match the requested effect.","Gespeicherte RGB-Metadaten entsprechen nicht dem angeforderten Effekt.","Los metadatos RGB guardados no coinciden con el efecto solicitado.","I metadati RGB memorizzati non corrispondono all’effetto richiesto.","Les métadonnées RGB enregistrées ne correspondent pas à l’effet demandé."],
    ["Usa o comando de desligar RGB; não substitui o efeito guardado.","Use the RGB off command; it does not replace the stored effect.","RGB-Ausschaltbefehl verwenden; er ersetzt den gespeicherten Effekt nicht.","Usa el comando de apagado RGB; no reemplaza el efecto guardado.","Usa il comando di spegnimento RGB; non sostituisce l’effetto memorizzato.","Utilisez la commande d’arrêt RGB ; elle ne remplace pas l’effet enregistré."],
    ["A posição EQ mudou antes da alteração.","The EQ slot changed before mutation.","EQ-Slot vor Änderung gewechselt.","La posición EQ cambió antes de la modificación.","La posizione EQ è cambiata prima della modifica.","La position EQ a changé avant modification."],
    ["Plano de coeficientes EQ inválido.","Invalid EQ coefficient plan.","Ungültiger EQ-Koeffizientenplan.","Plan de coeficientes EQ no válido.","Piano dei coefficienti EQ non valido.","Plan de coefficients EQ non valide."],
    ["Sem leitura de confirmação dos coeficientes EQ.","No EQ coefficient readback.","Kein Rücklesen der EQ-Koeffizienten.","Sin lectura de confirmación de los coeficientes EQ.","Nessuna rilettura dei coefficienti EQ.","Aucune lecture de confirmation des coefficients EQ."],
    ["Coeficientes EQ lidos não correspondem ao plano temporário.","Read EQ coefficients do not match the temporary plan.","Gelesene EQ-Koeffizienten entsprechen nicht dem temporären Plan.","Los coeficientes EQ leídos no coinciden con el plan temporal.","I coefficienti EQ letti non corrispondono al piano temporaneo.","Les coefficients EQ lus ne correspondent pas au plan temporaire."],
    ["A posição EQ mudou durante a confirmação.","The EQ slot changed during verification.","EQ-Slot während Bestätigung gewechselt.","La posición EQ cambió durante la confirmación.","La posizione EQ è cambiata durante la verifica.","La position EQ a changé pendant la confirmation."],
    ["Prévia EQ modo 1: posição ativa, parâmetros e coeficientes confirmados por leitura; sem comando de gravação permanente nem verificação auditiva.","EQ mode 1 preview: active slot, settings and coefficients confirmed by readback; no permanent save command or audible verification.","EQ-Modus-1-Vorschau: aktiver Slot, Einstellungen und Koeffizienten durch Rücklesen bestätigt; kein dauerhafter Speicherbefehl und keine Hörprüfung.","Vista previa EQ modo 1: posición activa, parámetros y coeficientes confirmados por lectura; sin comando de guardado permanente ni verificación auditiva.","Anteprima EQ modo 1: posizione attiva, parametri e coefficienti confermati da rilettura; nessun comando di salvataggio permanente o verifica uditiva.","Aperçu EQ mode 1 : position active, paramètres et coefficients confirmés par lecture ; aucune commande d’enregistrement permanent ni vérification auditive."],
    ["Estado do cancelamento de ruído desconhecido.","Noise cancellation state unknown.","Status der Rauschunterdrückung unbekannt.","Estado de cancelación de ruido desconocido.","Stato di cancellazione del rumore sconosciuto.","État de l’annulation de bruit inconnu."],
    ["Retorno de voz já corresponde ao estado lido; sem alteração.","Sidetone already matches read status; no change.","Sidetone entspricht bereits gelesenem Status; keine Änderung.","Retorno ya coincide con el estado leído; sin cambios.","Ritorno già corrispondente allo stato letto; nessuna modifica.","Retour déjà conforme à l’état lu ; aucune modification."],
    ["Passo do retorno de voz não autorizado.","Sidetone step not authorized.","Sidetone-Schritt nicht erlaubt.","Paso de retorno no autorizado.","Passo del ritorno non autorizzato.","Étape du retour non autorisée."],
    ["Um passo do retorno de voz confirmado por leitura; consulta o nível atual antes de repetir manualmente.","One sidetone step confirmed by readback; read the current level before manually repeating.","Ein Sidetone-Schritt durch Rücklesen bestätigt; aktuellen Pegel vor manueller Wiederholung lesen.","Un paso de retorno confirmado por lectura; consulta el nivel actual antes de repetir manualmente.","Un passo del ritorno confermato da rilettura; leggi il livello attuale prima di ripetere manualmente.","Une étape du retour confirmée par lecture ; consultez le niveau actuel avant toute répétition manuelle."],
    ["Cancelamento de ruído já corresponde ao estado lido; sem alteração.","Noise cancellation already matches read status; no change.","Rauschunterdrückung entspricht bereits gelesenem Status; keine Änderung.","Cancelación de ruido ya coincide con el estado leído; sin cambios.","Cancellazione del rumore già corrispondente allo stato letto; nessuna modifica.","Annulation de bruit déjà conforme à l’état lu ; aucune modification."],
    ["Estado do cancelamento de ruído confirmado por leitura; áudio físico não verificado.","Noise cancellation state confirmed by readback; actual audio unverified.","Status der Rauschunterdrückung durch Rücklesen bestätigt; tatsächliches Audio ungeprüft.","Estado de cancelación de ruido confirmado por lectura; audio físico sin verificar.","Stato di cancellazione del rumore confermato da rilettura; audio fisico non verificato.","État de l’annulation de bruit confirmé par lecture ; audio réel non vérifié."],
    ["Comando excluído do candidato de hardware.","Command excluded from the hardware candidate.","Befehl im Hardware-Kandidaten ausgeschlossen.","Comando excluido del candidato de hardware.","Comando escluso dal candidato hardware.","Commande exclue du candidat matériel."],
    ["Consulta ou alteração física fora da autorização explícita.","Physical query or change outside explicit authorization.","Hardware-Abfrage oder Änderung außerhalb ausdrücklicher Genehmigung.","Consulta o cambio físico fuera de autorización explícita.","Interrogazione o modifica fisica fuori autorizzazione esplicita.","Lecture ou modification matérielle hors autorisation explicite."],
    ["Auscultadores por confirmar.","Headset connection unconfirmed.","Headset-Verbindung unbestätigt.","Auriculares por confirmar.","Cuffie da confermare.","Casque à confirmer."],
    ["Estado RGB desconhecido.","RGB state unknown.","RGB-Status unbekannt.","Estado RGB desconocido.","Stato RGB sconosciuto.","État RGB inconnu."],
    ["O estado RGB solicitado já está ativo.","Requested RGB state already active.","Angeforderter RGB-Status bereits aktiv.","El estado RGB solicitado ya está activo.","Lo stato RGB richiesto è già attivo.","L’état RGB demandé est déjà actif."],
    ["Nível inicial do retorno de voz desconhecido.","Initial sidetone level unknown.","Anfänglicher Sidetone-Pegel unbekannt.","Nivel inicial de retorno desconocido.","Livello iniziale del ritorno sconosciuto.","Niveau initial du retour inconnu."],
    ["Estado inicial do microfone não verificável.","Initial microphone state not verifiable.","Anfänglicher Mikrofonstatus nicht überprüfbar.","Estado inicial del micrófono no verificable.","Stato iniziale del microfono non verificabile.","État initial du micro non vérifiable."],
    ["Passo relativo do retorno de voz não verificável.","Relative sidetone step not verifiable.","Relativer Sidetone-Schritt nicht überprüfbar.","Paso relativo de retorno no verificable.","Passo relativo del ritorno non verificabile.","Étape relative du retour non vérifiable."],
    ["A partir de zero é necessário o passo inicial documentado.","Starting from zero requires the documented initial step.","Ab Null ist der dokumentierte Initialschritt erforderlich.","Desde cero se requiere el paso inicial documentado.","Da zero è richiesto il passo iniziale documentato.","À partir de zéro, l’étape initiale documentée est requise."],
    ["Passo relativo do retorno de voz inválido.","Invalid relative sidetone step.","Ungültiger relativer Sidetone-Schritt.","Paso relativo de retorno no válido.","Passo relativo del ritorno non valido.","Étape relative du retour non valide."],
    ["Nível de destino do retorno de voz desconhecido.","Target sidetone level unknown.","Ziel-Sidetone-Pegel unbekannt.","Nivel de destino de retorno desconocido.","Livello di destinazione del ritorno sconosciuto.","Niveau cible du retour inconnu."],
    ["Descida relativa não documentada.","Relative decrease undocumented.","Relative Verringerung nicht dokumentiert.","Descenso relativo no documentado.","Riduzione relativa non documentata.","Réduction relative non documentée."],
    ["Passo de microfone não permitido.","Microphone step not allowed.","Mikrofonschritt nicht erlaubt.","Paso de micrófono no permitido.","Passo del microfono non consentito.","Étape du micro non autorisée."],
    ["O estado do microfone solicitado já está ativo.","Requested microphone state already active.","Angeforderter Mikrofonstatus bereits aktiv.","El estado del micrófono solicitado ya está activo.","Lo stato del microfono richiesto è già attivo.","L’état du micro demandé est déjà actif."],
    ["Ligação incerta durante a leitura de confirmação.","Connection uncertain during readback.","Verbindung beim Rücklesen ungewiss.","Conexión incierta durante la lectura de confirmación.","Connessione incerta durante la rilettura.","Connexion incertaine pendant la lecture de confirmation."],
    ["Estado RGB não confirmado.","RGB state not confirmed.","RGB-Status nicht bestätigt.","Estado RGB sin confirmar.","Stato RGB non confermato.","État RGB non confirmé."],
    ["Resposta do microfone divergente; não repetir.","Microphone response differs; do not repeat.","Mikrofonantwort abweichend; nicht wiederholen.","Respuesta de micrófono discrepante; no repetir.","Risposta del microfono divergente; non ripetere.","Réponse du micro divergente ; ne pas répéter."],
    ["Plano de EQ não canónico.","Non-canonical EQ plan.","Nichtkanonischer EQ-Plan.","Plan EQ no canónico.","Piano EQ non canonico.","Plan EQ non canonique."],
    ["Coeficiente EQ fora da sequência canónica.","EQ coefficient outside the canonical sequence.","EQ-Koeffizient außerhalb kanonischer Sequenz.","Coeficiente EQ fuera de la secuencia canónica.","Coefficiente EQ fuori sequenza canonica.","Coefficient EQ hors séquence canonique."],
    ["Commit EQ sem todos os coeficientes do perfil ativo.","EQ commit without all active profile coefficients.","EQ-Commit ohne alle Koeffizienten des aktiven Profils.","Commit EQ sin todos los coeficientes del perfil activo.","Commit EQ senza tutti i coefficienti del profilo attivo.","Commit EQ sans tous les coefficients du profil actif."],
    ["O conteúdo EQ lido não confirma o modo em tempo real.","Read EQ content does not confirm real-time mode.","Gelesener EQ-Inhalt bestätigt Echtzeitmodus nicht.","El contenido EQ leído no confirma el modo en tiempo real.","Il contenuto EQ letto non conferma la modalità in tempo reale.","Le contenu EQ lu ne confirme pas le mode temps réel."],
    ["Coeficiente EQ lido não corresponde ao enviado.","Read EQ coefficient differs from sent value.","Gelesener EQ-Koeffizient weicht vom gesendeten Wert ab.","El coeficiente EQ leído no coincide con el enviado.","Il coefficiente EQ letto non corrisponde a quello inviato.","Le coefficient EQ lu diffère de la valeur envoyée."],
    ["A posição EQ ativa mudou durante a verificação.","Active EQ slot changed during verification.","Aktiver EQ-Slot während Prüfung gewechselt.","La posición EQ activa cambió durante la verificación.","La posizione EQ attiva è cambiata durante la verifica.","La position EQ active a changé pendant la vérification."],
    ["Ligação cancelada.","Connection canceled.","Verbindung abgebrochen.","Conexión cancelada.","Connessione annullata.","Connexion annulée."],
    ["Ligação interrompida; não são permitidas novas operações.","Connection interrupted; no new operations allowed.","Verbindung unterbrochen; keine neuen Vorgänge erlaubt.","Conexión interrumpida; no se permiten nuevas operaciones.","Connessione interrotta; nessuna nuova operazione consentita.","Connexion interrompue ; aucune nouvelle opération autorisée."],
    ["Consulta primeiro o estado atual dos auscultadores.","First read the current headset status.","Zuerst aktuellen Headset-Status lesen.","Consulta primero el estado actual de los auriculares.","Leggi prima lo stato attuale delle cuffie.","Lisez d’abord l’état actuel du casque."],
    ["Sequência EQ incompleta; não iniciar outras operações.","EQ sequence incomplete; do not start other operations.","EQ-Sequenz unvollständig; keine anderen Vorgänge starten.","Secuencia EQ incompleta; no iniciar otras operaciones.","Sequenza EQ incompleta; non avviare altre operazioni.","Séquence EQ incomplète ; ne pas lancer d’autres opérations."],
    ["A alteração exige leitura de estado antes de qualquer novo comando.","Change requires a status read before any new command.","Änderung erfordert Statusabfrage vor jedem neuen Befehl.","El cambio requiere lectura de estado antes de otro comando.","La modifica richiede lettura dello stato prima di un nuovo comando.","La modification exige une lecture d’état avant toute nouvelle commande."],
    ["Ligação perdida durante a verificação; não repetir a alteração.","Connection lost during verification; do not repeat change.","Verbindung während Prüfung verloren; Änderung nicht wiederholen.","Conexión perdida durante la verificación; no repetir el cambio.","Connessione persa durante la verifica; non ripetere la modifica.","Connexion perdue pendant la vérification ; ne pas répéter la modification."],
    ["Alteração física não autorizada.","Physical change not authorized.","Hardware-Änderung nicht genehmigt.","Cambio físico no autorizado.","Modifica fisica non autorizzata.","Modification matérielle non autorisée."],
    ["Falta a leitura de confirmação; não repetir alterações.","Missing readback; do not repeat changes.","Rücklesen fehlt; Änderungen nicht wiederholen.","Falta lectura de confirmación; no repetir cambios.","Manca la rilettura; non ripetere modifiche.","Lecture de confirmation manquante ; ne pas répéter les modifications."],
    ["Sequência EQ incompleta.","EQ sequence incomplete.","EQ-Sequenz unvollständig.","Secuencia EQ incompleta.","Sequenza EQ incompleta.","Séquence EQ incomplète."],
    ["Sequência EQ anterior incompleta.","Previous EQ sequence incomplete.","Vorherige EQ-Sequenz unvollständig.","Secuencia EQ anterior incompleta.","Sequenza EQ precedente incompleta.","Séquence EQ précédente incomplète."],
    ["Só é permitida a posição EQ já ativa e confirmada.","Only the already active and confirmed EQ slot is allowed.","Nur der bereits aktive und bestätigte EQ-Slot ist erlaubt.","Solo se permite la posición EQ ya activa y confirmada.","È consentita solo la posizione EQ già attiva e confermata.","Seule la position EQ déjà active et confirmée est autorisée."],
    ["Sem sequência EQ ativa.","No active EQ sequence.","Keine aktive EQ-Sequenz.","Sin secuencia EQ activa.","Nessuna sequenza EQ attiva.","Aucune séquence EQ active."],
    ["Uma consulta não é uma alteração.","A query is not a change.","Eine Abfrage ist keine Änderung.","Una consulta no es un cambio.","Una lettura non è una modifica.","Une lecture n’est pas une modification."],
    ["Resposta fora da sequência esperada.","Reply outside expected sequence.","Antwort außerhalb erwarteter Sequenz.","Respuesta fuera de la secuencia esperada.","Risposta fuori dalla sequenza prevista.","Réponse hors séquence attendue."],
    ["HARDWARE NÃO VALIDADO","HARDWARE UNVALIDATED","HARDWARE UNGEPRÜFT","HARDWARE SIN VALIDAR","HARDWARE NON VALIDATO","MATÉRIEL NON VALIDÉ"],
    ["Ligar real","Connect real","Real verbinden","Conectar real","Connetti reale","Connecter réel"],
    ["Desligar real","Disconnect","Trennen","Desconectar","Disconnetti","Déconnecter"],
    ["Ler estado","Read status","Status lesen","Leer estado","Leggi stato","Lire état"],
    ["RGB real","Real RGB","Echtes RGB","RGB real","RGB reale","RGB réel"],
    ["EQ modo 1","EQ mode 1","EQ Modus 1","EQ modo 1","EQ modo 1","EQ mode 1"],
    ["Retorno real","Real sidetone","Sidetone real","Retorno real","Ritorno reale","Retour réel"],
    ["ENC real","Real ENC","Echte ENC","ENC real","ENC reale","ENC réel"],
    ["Parar real","Stop real","Real stoppen","Parar real","Arresta reale","Arrêter réel"],
    ["Scape Local • Candidato hardware não validado","Scape Local • Unvalidated hardware candidate","Scape Local • Ungeprüfter Hardware-Kandidat","Scape Local • Candidato de hardware sin validar","Scape Local • Candidato hardware non validato","Scape Local • Candidat matériel non validé"],
    ["Operação real em curso.","Real operation in progress.","Hardware-Vorgang läuft.","Operación real en curso.","Operazione reale in corso.","Opération matérielle en cours."],
    ["Última leitura há {0} s; não há consulta automática.","Last read {0} s ago; no automatic polling.","Letztes Lesen vor {0} s; keine automatische Abfrage.","Última lectura hace {0} s; sin consulta automática.","Ultima lettura {0} s fa; nessuna interrogazione automatica.","Dernière lecture il y a {0} s ; aucune interrogation automatique."],
    ["Sessão real desligada; estado desconhecido.","Real session disconnected; status unknown.","Hardware-Sitzung getrennt; Status unbekannt.","Sesión real desconectada; estado desconocido.","Sessione reale disconnessa; stato sconosciuto.","Session matérielle déconnectée ; état inconnu."],
    ["Auscultadores ligados (lido): {0}\r\nEQ ativo: {1}  RGB selecionado: {2}\r\nRetorno ligado: {3}  Nível de retorno: {4}  ENC: {5}","Headset connected (read): {0}\r\nActive EQ: {1}  RGB selected: {2}\r\nSidetone enabled: {3}  Sidetone level: {4}  ENC: {5}","Headset verbunden (gelesen): {0}\r\nAktiver EQ: {1}  RGB gewählt: {2}\r\nSidetone aktiv: {3}  Sidetone-Pegel: {4}  ENC: {5}","Auriculares conectados (leído): {0}\r\nEQ activo: {1}  RGB seleccionado: {2}\r\nRetorno activo: {3}  Nivel de retorno: {4}  ENC: {5}","Cuffie connesse (letto): {0}\r\nEQ attivo: {1}  RGB selezionato: {2}\r\nRitorno attivo: {3}  Livello di ritorno: {4}  ENC: {5}","Casque connecté (lu) : {0}\r\nEQ actif : {1}  RGB sélectionné : {2}\r\nRetour actif : {3}  Niveau de retour : {4}  ENC : {5}"],
    ["Comunicação real não autorizada nesta sessão.","Real communication is not authorized in this session.","Hardware-Kommunikation in dieser Sitzung nicht erlaubt.","Comunicación real no autorizada en esta sesión.","Comunicazione reale non autorizzata in questa sessione.","Communication matérielle non autorisée dans cette session."],
    ["Aguarda ou cancela a operação real em curso.","Wait for or cancel the current real operation.","Laufenden Hardware-Vorgang abwarten oder abbrechen.","Espera o cancela la operación real en curso.","Attendi o annulla l’operazione reale in corso.","Attendez ou annulez l’opération matérielle en cours."],
    ["Operação real cancelada antes de comunicar.","Real operation canceled before communication.","Hardware-Vorgang vor Kommunikation abgebrochen.","Operación real cancelada antes de comunicar.","Operazione reale annullata prima di comunicare.","Opération matérielle annulée avant communication."],
    ["Não foi possível iniciar a operação real.","Could not start the real operation.","Hardware-Vorgang konnte nicht gestartet werden.","No se pudo iniciar la operación real.","Impossibile avviare l’operazione reale.","Impossible de lancer l’opération matérielle."],
    ["Operação real em curso. Usa Parar real para cancelar.","Real operation in progress. Use Stop real to cancel.","Hardware-Vorgang läuft. Zum Abbrechen Real stoppen wählen.","Operación real en curso. Usa Parar real para cancelar.","Operazione reale in corso. Usa Arresta reale per annullare.","Opération matérielle en cours. Utilisez Arrêter réel pour annuler."],
    ["Cancelamento pedido; aguarda o encerramento da sessão real.","Cancellation requested; wait for the real session to close.","Abbruch angefordert; Ende der Hardware-Sitzung abwarten.","Cancelación solicitada; espera el cierre de la sesión real.","Annullamento richiesto; attendi la chiusura della sessione reale.","Annulation demandée ; attendez la fermeture de la session matérielle."],
    ["A operação real terminou sem resultado verificável.","Real operation ended without a verifiable result.","Hardware-Vorgang ohne überprüfbares Ergebnis beendet.","La operación real terminó sin resultado verificable.","Operazione reale terminata senza risultato verificabile.","Opération matérielle terminée sans résultat vérifiable."],
    ["Sessão real encerrada; nenhuma alteração será repetida automaticamente. {0}","Real session closed; no change will be repeated automatically. {0}","Hardware-Sitzung geschlossen; keine Änderung wird automatisch wiederholt. {0}","Sesión real cerrada; ningún cambio se repetirá automáticamente. {0}","Sessione reale chiusa; nessuna modifica verrà ripetuta automaticamente. {0}","Session matérielle fermée ; aucune modification ne sera répétée automatiquement. {0}"],
    ["Sessão real desligada. As alterações confirmadas não são revertidas automaticamente.","Real session disconnected. Confirmed changes are not automatically reverted.","Hardware-Sitzung getrennt. Bestätigte Änderungen werden nicht automatisch rückgängig gemacht.","Sesión real desconectada. Los cambios confirmados no se revierten automáticamente.","Sessione reale disconnessa. Le modifiche confermate non vengono annullate automaticamente.","Session matérielle déconnectée. Les modifications confirmées ne sont pas annulées automatiquement."],
    ["Abrir uma ligação exclusiva ao Scape e consultar o estado? Nenhuma definição será alterada.","Open an exclusive Scape connection and read status? No setting will be changed.","Exklusive Scape-Verbindung öffnen und Status lesen? Keine Einstellung wird geändert.","¿Abrir una conexión exclusiva al Scape y leer el estado? No se cambiará ningún ajuste.","Aprire una connessione esclusiva al Scape e leggere lo stato? Nessuna impostazione verrà modificata.","Ouvrir une connexion exclusive au Scape et lire l’état ? Aucun réglage ne sera modifié."],
    ["Consultar agora o estado real do Scape?","Read Scape's real status now?","Aktuellen Scape-Status jetzt lesen?","¿Leer ahora el estado real del Scape?","Leggere ora lo stato reale dello Scape?","Lire maintenant l’état réel du Scape ?"],
    ["Selecionar RGB {0} no efeito já armazenado? Não serão enviados o tema, as cores ou o brilho locais.","Select RGB {0} using the already stored effect? Local theme, colors and brightness will not be sent.","RGB {0} mit bereits gespeichertem Effekt wählen? Lokales Design, Farben und Helligkeit werden nicht gesendet.","¿Seleccionar RGB {0} con el efecto ya almacenado? No se enviarán el tema, los colores ni el brillo locales.","Selezionare RGB {0} con l’effetto già memorizzato? Tema, colori e luminosità locali non saranno inviati.","Sélectionner RGB {0} avec l’effet déjà enregistré ? Le thème, les couleurs et la luminosité locaux ne seront pas envoyés."],
    ["Baixa primeiro o volume manualmente. Enviar prévia EQ modo 1 apenas para a posição física já ativa {0}? Não será enviado comando de gravação permanente; hardware ainda não validado.","Lower the volume manually first. Send EQ mode 1 preview only to the already active physical slot {0}? No permanent save command will be sent; hardware remains unvalidated.","Lautstärke zuerst manuell senken. EQ-Modus-1-Vorschau nur an den bereits aktiven Hardware-Slot {0} senden? Kein dauerhafter Speicherbefehl; Hardware ungeprüft.","Baja primero el volumen manualmente. ¿Enviar vista previa EQ modo 1 solo a la posición física ya activa {0}? No se enviará un comando de guardado permanente; hardware sin validar.","Abbassa prima manualmente il volume. Inviare l’anteprima EQ modo 1 solo alla posizione fisica già attiva {0}? Nessun comando di salvataggio permanente; hardware non validato.","Baissez d’abord le volume manuellement. Envoyer l’aperçu EQ mode 1 uniquement à la position matérielle déjà active {0} ? Aucune commande d’enregistrement permanent ; matériel non validé."],
    ["Executar um único passo do retorno de voz real? Confirma primeiro o volume confortável; não haverá repetição automática.","Perform one real sidetone step? First check a comfortable volume; no automatic repetition.","Einen echten Sidetone-Schritt ausführen? Zuerst angenehme Lautstärke prüfen; keine automatische Wiederholung.","¿Ejecutar un único paso del retorno real? Comprueba primero un volumen cómodo; sin repetición automática.","Eseguire un solo passo del ritorno reale? Verifica prima un volume confortevole; nessuna ripetizione automatica.","Effectuer une seule étape du retour réel ? Vérifiez d’abord un volume confortable ; aucune répétition automatique."],
    ["Alterar apenas o cancelamento de ruído real do microfone para o valor do rascunho?","Change only the real microphone noise cancellation to the draft value?","Nur die echte Mikrofon-Rauschunterdrückung auf den Entwurfswert ändern?","¿Cambiar solo la cancelación de ruido real del micrófono al valor del borrador?","Modificare solo la cancellazione del rumore reale del microfono al valore della bozza?","Modifier uniquement l’annulation de bruit réelle du micro selon le brouillon ?"],
    ["Comando real fora da página correspondente.","Real command outside its corresponding page.","Hardware-Befehl außerhalb der zugehörigen Seite.","Comando real fuera de la página correspondiente.","Comando reale fuori dalla pagina corrispondente.","Commande matérielle hors de la page correspondante."],
    ["Desliga a sessão real antes de ocultar a janela.","Disconnect the real session before hiding the window.","Hardware-Sitzung vor dem Ausblenden trennen.","Desconecta la sesión real antes de ocultar la ventana.","Disconnetti la sessione reale prima di nascondere la finestra.","Déconnectez la session matérielle avant de masquer la fenêtre."],
    ["Candidato hardware não validado. Liga explicitamente; RGB real só liga/desliga o efeito já armazenado, EQ apenas modo 1 e microfone por ação. Sem aplicação integral ou gravação permanente.","Unvalidated hardware candidate. Connect explicitly; real RGB only toggles the stored effect, EQ mode 1 only, microphone per action. No whole-profile apply or permanent save.","Ungeprüfter Hardware-Kandidat. Explizit verbinden; RGB schaltet nur gespeicherten Effekt, EQ nur Modus 1, Mikrofon einzeln. Keine Komplettanwendung oder dauerhafte Speicherung.","Candidato de hardware sin validar. Conecta explícitamente; RGB real solo conmuta el efecto almacenado, EQ solo modo 1 y micrófono por acción. Sin aplicación integral ni guardado permanente.","Candidato hardware non validato. Connetti esplicitamente; RGB reale commuta solo l’effetto memorizzato, EQ solo modo 1 e microfono per azione. Nessuna applicazione integrale o salvataggio permanente.","Candidat matériel non validé. Connectez explicitement ; RGB réel commute seulement l’effet enregistré, EQ mode 1 uniquement, micro par action. Ni application intégrale ni enregistrement permanent."],
    ["Candidato real indisponível nesta compilação.","Real candidate unavailable in this build.","Hardware-Kandidat in diesem Build nicht verfügbar.","Candidato real no disponible en esta compilación.","Candidato reale non disponibile in questa build.","Candidat matériel indisponible dans cette version."],
    ["candidato hardware, operação em curso","hardware candidate, operation in progress","Hardware-Kandidat, Vorgang läuft","candidato de hardware, operación en curso","candidato hardware, operazione in corso","candidat matériel, opération en cours"],
    ["candidato hardware, interface aberta; última leitura","hardware candidate, interface open; last reading","Hardware-Kandidat, Schnittstelle offen; letzte Lesung","candidato de hardware, interfaz abierta; última lectura","candidato hardware, interfaccia aperta; ultima lettura","candidat matériel, interface ouverte ; dernière lecture"],
    ["candidato hardware, sem ligação","hardware candidate, disconnected","Hardware-Kandidat, getrennt","candidato de hardware, sin conexión","candidato hardware, non connesso","candidat matériel, déconnecté"],
    ["Usa o controlo explícito de ligação real.","Use the explicit real-connect control.","Explizite Hardware-Verbindungsschaltfläche verwenden.","Usa el control explícito de conexión real.","Usa il comando esplicito di connessione reale.","Utilisez la commande explicite de connexion matérielle."],
    ["Usa o controlo explícito de consulta real.","Use the explicit real-status control.","Explizite Hardware-Statusabfrage verwenden.","Usa el control explícito de consulta real.","Usa il comando esplicito di lettura reale.","Utilisez la commande explicite de lecture matérielle."],
    ["Aplicação integral de perfil ao equipamento bloqueada.","Whole-profile hardware application is blocked.","Komplette Profilanwendung auf Hardware gesperrt.","Aplicación integral del perfil al equipo bloqueada.","Applicazione integrale del profilo all’hardware bloccata.","Application intégrale du profil au matériel bloquée."],
    ["Comunicação real bloqueada durante a recuperação da configuração.","Real communication is blocked during configuration recovery.","Hardware-Kommunikation bei Konfigurationswiederherstellung gesperrt.","Comunicación real bloqueada durante la recuperación de configuración.","Comunicazione reale bloccata durante il recupero della configurazione.","Communication matérielle bloquée pendant la récupération de configuration."],
    ["Desliga primeiro a interface real existente.","Disconnect the existing real interface first.","Vorhandene Hardware-Schnittstelle zuerst trennen.","Desconecta primero la interfaz real existente.","Disconnetti prima l’interfaccia reale esistente.","Déconnectez d’abord l’interface matérielle existante."],
    ["Liga primeiro o equipamento real.","Connect the real device first.","Zuerst das echte Gerät verbinden.","Conecta primero el equipo real.","Connetti prima il dispositivo reale.","Connectez d’abord le matériel réel."],
    ["Sessão real cancelada; desliga a interface.","Real session canceled; disconnect the interface.","Hardware-Sitzung abgebrochen; Schnittstelle trennen.","Sesión real cancelada; desconecta la interfaz.","Sessione reale annullata; disconnetti l’interfaccia.","Session matérielle annulée ; déconnectez l’interface."],
    ["Resultado real de sessão já encerrada; não reutilizado.","Result from an already closed real session; not reused.","Ergebnis einer bereits geschlossenen Hardware-Sitzung; nicht wiederverwendet.","Resultado real de una sesión ya cerrada; no reutilizado.","Risultato reale di una sessione già chiusa; non riutilizzato.","Résultat d’une session matérielle déjà fermée ; non réutilisé."],
    ["Operação real cancelada; resultado por verificar.","Real operation canceled; result unverified.","Hardware-Vorgang abgebrochen; Ergebnis ungeprüft.","Operación real cancelada; resultado por verificar.","Operazione reale annullata; risultato da verificare.","Opération matérielle annulée ; résultat à vérifier."],
    ["Interface P911 verificada; estado lido, sem alterar definições.","P911 interface verified; status read without changing settings.","P911-Schnittstelle geprüft; Status ohne Einstellungsänderung gelesen.","Interfaz P911 verificada; estado leído sin cambiar ajustes.","Interfaccia P911 verificata; stato letto senza cambiare impostazioni.","Interface P911 vérifiée ; état lu sans modifier les réglages."],
    ["Interface aberta; ligação aos auscultadores por confirmar.","Interface open; headset connection unconfirmed.","Schnittstelle offen; Headset-Verbindung unbestätigt.","Interfaz abierta; conexión de auriculares por confirmar.","Interfaccia aperta; connessione delle cuffie da confermare.","Interface ouverte ; connexion du casque à confirmer."],
    ["Sem resposta à alteração real.","No reply to the real change.","Keine Antwort auf Hardware-Änderung.","Sin respuesta al cambio real.","Nessuna risposta alla modifica reale.","Aucune réponse à la modification matérielle."],
    ["Alteração real sem confirmação por leitura; não repetida.","Real change not confirmed by readback; not repeated.","Hardware-Änderung nicht durch Rücklesen bestätigt; nicht wiederholt.","Cambio real sin confirmación por lectura; no repetido.","Modifica reale non confermata da rilettura; non ripetuta.","Modification matérielle non confirmée par lecture ; non répétée."],
    ["Estado do RGB desconhecido.","RGB state unknown.","RGB-Status unbekannt.","Estado RGB desconocido.","Stato RGB sconosciuto.","État RGB inconnu."],
    ["Seleção do RGB já correspondia ao estado lido; sem alteração.","RGB selection already matched read status; no change.","RGB-Auswahl entsprach bereits gelesenem Status; keine Änderung.","Selección RGB ya coincidía con el estado leído; sin cambios.","Selezione RGB già corrispondente allo stato letto; nessuna modifica.","Sélection RGB déjà conforme à l’état lu ; aucune modification."],
    ["Estado do RGB incerto após alteração.","RGB state uncertain after change.","RGB-Status nach Änderung ungewiss.","Estado RGB incierto tras el cambio.","Stato RGB incerto dopo la modifica.","État RGB incertain après modification."],
    ["Seleção do efeito RGB existente confirmada por leitura; emissão física de luz não verificada.","Selection of the existing RGB effect confirmed by readback; actual light emission unverified.","Auswahl des vorhandenen RGB-Effekts durch Rücklesen bestätigt; tatsächliche Lichtausgabe ungeprüft.","Selección del efecto RGB existente confirmada por lectura; emisión física de luz sin verificar.","Selezione dell’effetto RGB esistente confermata da rilettura; emissione fisica di luce non verificata.","Sélection de l’effet RGB existant confirmée par lecture ; émission réelle de lumière non vérifiée."],
    ["Só é permitida a posição EQ já ativa e confirmada no equipamento.","Only the already active and confirmed device EQ slot is allowed.","Nur der bereits aktive und bestätigte Geräte-EQ-Slot ist erlaubt.","Solo se permite la posición EQ ya activa y confirmada en el equipo.","È consentita solo la posizione EQ già attiva e confermata nel dispositivo.","Seule la position EQ déjà active et confirmée sur le matériel est autorisée."],
    ["A posição EQ ativa não tem uma configuração de referência verificável.","The active EQ slot has no verifiable baseline settings.","Der aktive EQ-Slot hat keine überprüfbare Ausgangskonfiguration.","La posición EQ activa no tiene una configuración de referencia verificable.","La posizione EQ attiva non ha una configurazione di riferimento verificabile.","La position EQ active n’a pas de configuration de référence vérifiable."],
    ["Temas Fractal","Fractal themes","Fractal-Designs","Temas Fractal","Temi Fractal","Thèmes Fractal"],
    ["Iluminação personalizada","Custom lighting","Eigene Beleuchtung","Iluminación personalizada","Illuminazione personalizzata","Éclairage personnalisé"],
    ["Padrão de iluminação","Lighting pattern","Beleuchtungsmuster","Patrón de iluminación","Schema di illuminazione","Motif d’éclairage"],
    ["RGB desligado","RGB Off","RGB aus","RGB apagado","RGB spento","RGB désactivé"],
    ["{0} (selecionado)","{0} (selected)","{0} (ausgewählt)","{0} (seleccionado)","{0} (selezionato)","{0} (sélectionné)"],
    ["Tema {0} selecionado no rascunho local; nenhum comando foi enviado.","Theme {0} selected in the local draft; no command was sent.","Design {0} im lokalen Entwurf ausgewählt; kein Befehl gesendet.","Tema {0} seleccionado en el borrador local; no se ha enviado ningún comando.","Tema {0} selezionato nella bozza locale; nessun comando inviato.","Thème {0} sélectionné dans le brouillon local ; aucune commande envoyée."],
    ["RGB desligado no rascunho local; nenhum comando foi enviado.","RGB off in the local draft; no command was sent.","RGB im lokalen Entwurf aus; kein Befehl gesendet.","RGB apagado en el borrador local; no se ha enviado ningún comando.","RGB spento nella bozza locale; nessun comando inviato.","RGB désactivé dans le brouillon local ; aucune commande envoyée."],
    ["Cores do efeito • seleciona uma cor para a alterar.", "Effect colours • select a colour to edit.", "Effektfarben • Farbe zum Bearbeiten auswählen.", "Colores del efecto • selecciona un color para cambiarlo.", "Colori dell'effetto • seleziona un colore da modificare.", "Couleurs de l'effet • sélectionnez une couleur à modifier."],
    ["Cor {0}", "Colour {0}", "Farbe {0}", "Color {0}", "Colore {0}", "Couleur {0}"],
    ["Não foi possível abrir o seletor de cor.", "Could not open the colour picker.", "Die Farbauswahl konnte nicht geöffnet werden.", "No se pudo abrir el selector de color.", "Impossibile aprire il selettore del colore.", "Impossible d'ouvrir le sélecteur de couleur."],
    ["Posição de cor inválida.", "Invalid colour position.", "Ungültige Farbposition.", "Posición de color no válida.", "Posizione del colore non valida.", "Position de couleur non valide."],
    ["Cor atualizada na pré-visualização local.", "Colour updated in the local preview.", "Farbe in der lokalen Vorschau aktualisiert.", "Color actualizado en la vista previa local.", "Colore aggiornato nell'anteprima locale.", "Couleur mise à jour dans l'aperçu local."],
    ["A cor permanece igual.", "The colour is unchanged.", "Die Farbe bleibt unverändert.", "El color no ha cambiado.", "Il colore rimane invariato.", "La couleur reste inchangée."],
    ["Seleção de cor cancelada. Nenhuma alteração.", "Colour selection cancelled. Nothing changed.", "Farbauswahl abgebrochen. Keine Änderung.", "Selección de color cancelada. Sin cambios.", "Selezione del colore annullata. Nessuna modifica.", "Sélection de couleur annulée. Aucune modification."],
    ["Equipamento", "Device", "Gerät", "Dispositivo", "Dispositivo", "Matériel"],
    ["Iluminação RGB", "RGB lighting", "RGB-Beleuchtung", "Iluminación RGB", "Illuminazione RGB", "Éclairage RGB"],
    ["Perfis e automatismos", "Profiles & automation", "Profile und Automatisierung", "Perfiles y automatización", "Profili e automazioni", "Profils et automatisation"],
    ["Brilho", "Brightness", "Helligkeit", "Brillo", "Luminosità", "Luminosité"],
    ["Velocidade", "Speed", "Geschwindigkeit", "Velocidad", "Velocità", "Vitesse"],
    ["Perfil ativo", "Active profile", "Aktives Profil", "Perfil activo", "Profilo attivo", "Profil actif"],
    ["Regras", "Rules", "Regeln", "Reglas", "Regole", "Règles"],
    ["Fixado", "Pinned", "Fixiert", "Fijado", "Bloccato", "Épinglé"],
    ["Não fixado", "Not pinned", "Nicht fixiert", "No fijado", "Non bloccato", "Non épinglé"],
    ["Tema inválido.", "Invalid theme.", "Ungültiges Design.", "Tema no válido.", "Tema non valido.", "Thème non valide."],
    ["Idioma inválido.", "Invalid language.", "Ungültige Sprache.", "Idioma no válido.", "Lingua non valida.", "Langue non valide."],
    ["Falha na fila de eventos do Windows.", "Windows event queue failed.", "Fehler in der Windows-Ereigniswarteschlange.", "Error en la cola de eventos de Windows.", "Errore nella coda degli eventi di Windows.", "Échec de la file d’événements de Windows."],
    ["Sem resposta do dongle.", "No response from the adapter.", "Keine Antwort vom Adapter.", "El adaptador no responde.", "Nessuna risposta dall’adattatore.", "Aucune réponse de l’adaptateur."],
    ["Sem resposta de estado dos auscultadores.", "No headset status response.", "Keine Statusantwort vom Headset.", "Sin respuesta de estado de los auriculares.", "Nessuna risposta sullo stato delle cuffie.", "Aucune réponse sur l’état du casque."],
    ["Sem confirmação da seleção EQ.", "No confirmation of EQ selection.", "Keine Bestätigung der EQ-Auswahl.", "Sin confirmación de la selección de EQ.", "Nessuna conferma della selezione EQ.", "Aucune confirmation de la sélection EQ."],
    ["Seleção EQ incerta; operação interrompida.", "EQ selection uncertain; operation stopped.", "EQ-Auswahl ungewiss; Vorgang unterbrochen.", "Selección de EQ incierta; operación interrumpida.", "Selezione EQ incerta; operazione interrotta.", "Sélection EQ incertaine ; opération interrompue."],
    ["O conteúdo lido da posição EQ {0} não confirma o rascunho.", "Data read from EQ slot {0} does not match the draft.", "Die aus EQ-Platz {0} gelesenen Daten bestätigen den Entwurf nicht.", "El contenido leído en la posición EQ {0} no coincide con el borrador.", "Il contenuto letto nella posizione EQ {0} non corrisponde alla bozza.", "Le contenu lu dans l’emplacement EQ {0} ne correspond pas au brouillon."],
    ["Ligação incerta durante a confirmação do microfone.", "Uncertain connection during microphone verification.", "Unklare Verbindung bei der Mikrofonprüfung.", "Conexión incierta durante la verificación del micrófono.", "Collegamento incerto durante la verifica del microfono.", "Connexion incertaine pendant la vérification du micro."],
    ["Nível inicial desconhecido.", "Initial level unknown.", "Ausgangspegel unbekannt.", "Nivel inicial desconocido.", "Livello iniziale sconosciuto.", "Niveau initial inconnu."],
    ["Passo relativo inválido.", "Invalid relative step.", "Ungültiger relativer Schritt.", "Paso relativo no válido.", "Passo relativo non valido.", "Pas relatif non valide."],
    ["Passo de retorno de voz não documentado.", "Undocumented sidetone step.", "Undokumentierte Mithörtonstufe.", "Paso de retorno de voz no documentado.", "Passo del ritorno di voce non documentato.", "Pas de retour voix non documenté."],
    ["Comando de microfone sem verificação conhecida.", "No known verification for this microphone command.", "Keine bekannte Bestätigung für diesen Mikrofonbefehl.", "No hay verificación conocida de este comando del micrófono.", "Nessuna verifica nota per questo comando del microfono.", "Aucune vérification connue pour cette commande du micro."],
    ["Alteração do microfone inesperada: operação interrompida, sem repetir o comando.", "Unexpected microphone change: operation interrupted; command not repeated.", "Unerwartete Mikrofonänderung: Vorgang unterbrochen, Befehl nicht wiederholt.", "Cambio inesperado del micrófono: operación interrumpida sin repetir el comando.", "Modifica imprevista del microfono: operazione interrotta senza ripetere il comando.", "Modification inattendue du micro : opération interrompue sans répéter la commande."],
    ["Auscultadores não confirmados como ligados.", "Headset connection not confirmed.", "Headset-Verbindung nicht bestätigt.", "Conexión de los auriculares no confirmada.", "Connessione delle cuffie non confermata.", "Connexion du casque non confirmée."],
    ["Sem leitura de confirmação EQ.", "No EQ verification readback.", "Keine bestätigende EQ-Rückmeldung.", "Sin lectura de confirmación de EQ.", "Nessuna rilettura di conferma EQ.", "Aucune relecture de confirmation EQ."],
    ["Sem metadados RGB de confirmação.", "No RGB metadata for confirmation.", "Keine RGB-Metadaten zur Bestätigung.", "Sin metadatos RGB de confirmación.", "Nessun metadato RGB di conferma.", "Aucune métadonnée RGB de confirmation."],
    ["Os metadados RGB lidos não correspondem ao rascunho.", "RGB metadata read back does not match the draft.", "Die gelesenen RGB-Metadaten stimmen nicht mit dem Entwurf überein.", "Los metadatos RGB leídos no coinciden con el borrador.", "I metadati RGB letti non corrispondono alla bozza.", "Les métadonnées RGB lues ne correspondent pas au brouillon."],
    ["A seleção EQ mudou durante a verificação.", "EQ selection changed during verification.", "EQ-Auswahl während der Prüfung geändert.", "La selección EQ cambió durante la verificación.", "La selezione EQ è cambiata durante la verifica.", "La sélection EQ a changé pendant la vérification."],
    ["Seleção EQ mudou durante a confirmação.", "EQ selection changed during confirmation.", "EQ-Auswahl während der Bestätigung geändert.", "La selección EQ cambió durante la confirmación.", "La selezione EQ è cambiata durante la conferma.", "La sélection EQ a changé pendant la confirmation."],
    ["estado de luz confirmado, animação não confirmada", "lighting state confirmed, animation unconfirmed", "Beleuchtungsstatus bestätigt, Animation unbestätigt", "estado de iluminación confirmado, animación sin confirmar", "stato delle luci confermato, animazione non confermata", "état de l’éclairage confirmé, animation non confirmée"],
    ["estado de luz não confirmado", "lighting state unconfirmed", "Beleuchtungsstatus unbestätigt", "estado de iluminación sin confirmar", "stato delle luci non confermato", "état de l’éclairage non confirmé"],
    ["EQ e microfone verificados por leitura. RGB: {0}.", "EQ and microphone verified by readback. RGB: {0}.", "EQ und Mikrofon durch Rücklesen geprüft. RGB: {0}.", "EQ y micrófono verificados por lectura. RGB: {0}.", "EQ e microfono verificati tramite rilettura. RGB: {0}.", "EQ et micro vérifiés par relecture. RGB : {0}."],
    ["Alteração relativa de microfone não pode ser agrupada.", "A relative microphone change cannot be grouped.", "Eine relative Mikrofonänderung lässt sich nicht gruppieren.", "Un cambio relativo del micrófono no se puede agrupar.", "Una modifica relativa del microfono non può essere raggruppata.", "Une modification relative du micro ne peut pas être regroupée."],
    ["Alteração de microfone sem confirmação, não repetida.", "Microphone change unconfirmed; not repeated.", "Mikrofonänderung nicht bestätigt, nicht wiederholt.", "Cambio del micrófono sin confirmar; no se ha repetido.", "Modifica del microfono non confermata e non ripetuta.", "Modification du micro non confirmée et non répétée."],
    ["Limite de alterações de microfone atingido.", "Microphone change limit reached.", "Maximale Anzahl an Mikrofonänderungen erreicht.", "Límite de cambios del micrófono alcanzado.", "Limite di modifiche al microfono raggiunto.", "Limite de modifications du micro atteinte."],
    ["Cabeçalho RGB incompleto.", "Incomplete RGB header.", "Unvollständiger RGB-Header.", "Cabecera RGB incompleta.", "Intestazione RGB incompleta.", "En-tête RGB incomplet."],
    ["Metadados de efeito demasiado grandes.", "Effect metadata too large.", "Effektmetadaten zu groß.", "Metadatos del efecto demasiado grandes.", "Metadati dell’effetto troppo grandi.", "Métadonnées d’effet trop volumineuses."],
    ["Resposta de iluminação incompleta ou demasiado longa.", "Lighting response incomplete or too long.", "Beleuchtungsantwort unvollständig oder zu lang.", "Respuesta de iluminación incompleta o demasiado larga.", "Risposta dell’illuminazione incompleta o troppo lunga.", "Réponse d’éclairage incomplète ou trop longue."],
    ["Resposta de metadados RGB inválida ou recusada.", "RGB metadata response invalid or rejected.", "RGB-Metadatenantwort ungültig oder abgewiesen.", "Respuesta de metadatos RGB no válida o rechazada.", "Risposta dei metadati RGB non valida o rifiutata.", "Réponse de métadonnées RGB non valide ou refusée."],
    ["Velocidades RGB inconsistentes.", "Inconsistent RGB speeds.", "Widersprüchliche RGB-Geschwindigkeiten.", "Velocidades RGB incoherentes.", "Velocità RGB incoerenti.", "Vitesses RGB incohérentes."],
    ["Banda ativa numa posição de EQ não atribuída.", "Enabled band in an unassigned EQ slot", "Aktives Band auf einem nicht zugewiesenen EQ-Platz.", "Banda activa en una posición EQ no asignada.", "Banda attiva in una posizione EQ non assegnata.", "Bande active dans un emplacement EQ non attribué."],
    ["O índice da banda de EQ deve estar entre 0 e 4.", "EQ band index must be in 0–4", "Der EQ-Bandindex muss zwischen 0 und 4 liegen.", "El índice de la banda de EQ debe estar entre 0 y 4.", "L’indice della banda EQ deve essere compreso tra 0 e 4.", "L’indice de bande EQ doit être compris entre 0 et 4."],
    ["Estado ou contexto incorreto na resposta dos coeficientes de EQ.", "EQ coefficient reply status or context mismatch", "Status oder Kontext der EQ-Koeffizientenantwort stimmt nicht.", "Estado o contexto incorrecto en la respuesta de los coeficientes EQ.", "Stato o contesto errato nella risposta dei coefficienti EQ.", "État ou contexte incorrect dans la réponse des coefficients EQ."],
    ["A resposta de metadados EQ pertence a outra posição.", "EQ metadata reply belongs to a different slot", "Die EQ-Metadatenantwort gehört zu einem anderen Platz.", "La respuesta de metadatos EQ corresponde a otra posición.", "La risposta dei metadati EQ appartiene a un’altra posizione.", "La réponse des métadonnées EQ concerne un autre emplacement."],
    ["A posição de leitura EQ deve estar entre 1 e 5.", "EQ read slot must be in 1–5", "Der EQ-Leseplatz muss zwischen 1 und 5 liegen.", "La posición de lectura EQ debe estar entre 1 y 5.", "La posizione di lettura EQ deve essere compresa tra 1 e 5.", "L’emplacement de lecture EQ doit être compris entre 1 et 5."],
    ["A resposta de definições EQ refere-se a outra posição ou taxa.", "EQ settings reply belongs to a different slot/rate", "Die EQ-Einstellungsantwort gehört zu einem anderen Platz oder einer anderen Rate.", "La respuesta de ajustes EQ corresponde a otra posición o frecuencia de muestreo.", "La risposta delle impostazioni EQ appartiene a un’altra posizione o frequenza di campionamento.", "La réponse des réglages EQ concerne un autre emplacement ou une autre fréquence d’échantillonnage."],
    ["Marcador de resposta plana misturado com bandas de EQ normais.", "Flat marker mixed with normal EQ bands", "Marker für linearen Frequenzgang mit normalen EQ-Bändern kombiniert.", "Marcador de respuesta plana mezclado con bandas de EQ normales.", "Indicatore di risposta piatta combinato con bande EQ normali.", "Marqueur de réponse plate mélangé à des bandes EQ normales."],
    ["Byte de ativação da banda EQ inválido.", "Invalid EQ band enable byte", "Ungültiges Aktivierungsbyte für das EQ-Band.", "Byte de activación de la banda EQ no válido.", "Byte di attivazione della banda EQ non valido.", "Octet d’activation de bande EQ non valide."],
    ["Cabeçalho ou comprimento da resposta EQ dos auscultadores inválido.", "Invalid headphone EQ response header/length", "Ungültiger Header oder ungültige Länge der Headset-EQ-Antwort.", "Cabecera o longitud de respuesta EQ de los auriculares no válida.", "Intestazione o lunghezza della risposta EQ delle cuffie non valida.", "En-tête ou longueur de la réponse EQ du casque non valide."],
    ["Identificador de perfil EQ em UTF-8 inválido.", "Invalid UTF-8 EQ preset identifier", "Ungültige UTF-8-Kennung für das EQ-Preset.", "Identificador de preajuste EQ en UTF-8 no válido.", "Identificatore del preset EQ in UTF-8 non valido.", "Identifiant de préréglage EQ en UTF-8 non valide."],
    ["Coeficiente EQ não finito na resposta do dispositivo.", "Non-finite EQ coefficient in device response", "Nicht endlicher EQ-Koeffizient in der Geräteantwort.", "Coeficiente EQ no finito en la respuesta del dispositivo.", "Coefficiente EQ non finito nella risposta del dispositivo.", "Coefficient EQ non fini dans la réponse du matériel."],
    ["Só é possível escrever nas posições de EQ 1 a 3 dos auscultadores.", "Only headphone EQ slots 1–3 are writable", "Nur die Headset-EQ-Plätze 1 bis 3 sind beschreibbar.", "Solo se puede escribir en las posiciones EQ 1 a 3 de los auriculares.", "È possibile scrivere solo nelle posizioni EQ da 1 a 3 delle cuffie.", "Seuls les emplacements EQ 1 à 3 du casque sont accessibles en écriture."],
    ["Identificador de perfil EQ incompleto.", "Truncated EQ preset identifier", "Unvollständige EQ-Preset-Kennung.", "Identificador de preajuste EQ incompleto.", "Identificatore del preset EQ incompleto.", "Identifiant de préréglage EQ incomplet."],
    ["Identificador de taxa de EQ desconhecido: {0}.", "Unknown headphone EQ rate ID {0}", "Unbekannte Kennung der Headset-EQ-Rate: {0}.", "Identificador de frecuencia EQ desconocido: {0}.", "Identificatore della frequenza EQ sconosciuto: {0}.", "Identifiant de fréquence EQ inconnu : {0}."],
    ["São necessários auscultadores ligados e um estado atualizado.", "A connected headset and fresh status are required.", "Ein verbundenes Headset und ein aktueller Status sind erforderlich.", "Se requieren auriculares conectados y un estado actualizado.", "Sono necessarie cuffie collegate e uno stato aggiornato.", "Un casque connecté et un état à jour sont nécessaires."],
    ["É necessário um nível inicial exato de retorno de voz.", "An exact sidetone baseline is required.", "Ein genauer Ausgangspegel für den Mithörton ist erforderlich.", "Se necesita un nivel inicial exacto de retorno de voz.", "È necessario un livello iniziale esatto del ritorno di voce.", "Un niveau initial exact de retour voix est nécessaire."],
    ["Comprimento dos dados de estado inválido.", "Invalid state payload length.", "Ungültige Länge der Statusdaten.", "Longitud de los datos de estado no válida.", "Lunghezza dei dati di stato non valida.", "Longueur des données d’état non valide."],
    ["Estado do cancelamento de ruído do microfone desconhecido.", "Microphone noise cancellation state is unknown.", "Status der Mikrofon-Rauschunterdrückung unbekannt.", "Se desconoce el estado de la cancelación de ruido del micrófono.", "Lo stato della cancellazione del rumore del microfono è sconosciuto.", "État de la réduction du bruit du micro inconnu."],
    ["Não é uma resposta de estado do Scape.", "Not a Scape state response.", "Keine Scape-Statusantwort.", "No es una respuesta de estado de Scape.", "Non è una risposta di stato Scape.", "Ce n’est pas une réponse d’état Scape."],
    ["Nível de retorno desconhecido; não é seguro aplicar alterações relativas.", "Sidetone level is unknown; no relative change is safe.", "Mithörpegel unbekannt; relative Änderungen sind nicht sicher.", "Nivel de retorno desconocido; ningún cambio relativo es seguro.", "Livello del ritorno sconosciuto; nessuna modifica relativa è sicura.", "Niveau de retour inconnu ; aucune modification relative n’est sûre."],
    ["Estado do retorno de voz desconhecido.", "Sidetone state is unknown.", "Mithörtonstatus unbekannt.", "Estado del retorno de voz desconocido.", "Stato del ritorno di voce sconosciuto.", "État du retour voix inconnu."],
    ["A resposta de estado indicou o erro 0x{0}.", "State response reported error 0x{0}.", "Statusantwort meldet Fehler 0x{0}.", "La respuesta de estado indica el error 0x{0}.", "La risposta di stato ha segnalato l’errore 0x{0}.", "La réponse d’état a signalé l’erreur 0x{0}."],
    ["Dados de estado do adaptador incompletos.", "Truncated dongle state.", "Unvollständige Adapterstatusdaten.", "Datos de estado del adaptador incompletos.", "Dati di stato dell’adattatore incompleti.", "Données d’état de l’adaptateur incomplètes."],
    ["Dados de estado dos auscultadores incompletos.", "Truncated headset state.", "Unvollständige Headset-Statusdaten.", "Datos de estado de los auriculares incompletos.", "Dati di stato delle cuffie incompleti.", "Données d’état du casque incomplètes."],
    ["Alteração relativa do retorno de voz não suportada.", "Unsupported relative sidetone change.", "Relative Änderung des Mithörtons nicht unterstützt.", "Cambio relativo del retorno de voz no compatible.", "Modifica relativa del ritorno di voce non supportata.", "Modification relative du retour voix non prise en charge."],
    ["Scape Local • Não foi possível abrir", "Scape Local • Could not open", "Scape Local • Öffnen fehlgeschlagen", "Scape Local • No se ha podido abrir", "Scape Local • Impossibile aprire", "Scape Local • Ouverture impossible"],
    ["A aparência mudou apenas nesta sessão. {0}", "Appearance changed for this session only. {0}", "Darstellung nur für diese Sitzung geändert. {0}", "La apariencia ha cambiado solo para esta sesión. {0}", "L’aspetto è cambiato solo per questa sessione. {0}", "L’apparence a changé pour cette session uniquement. {0}"],
    ["Perfil local: {0} • Sessão sem gravação", "Local profile: {0} • Changes not saved", "Lokales Profil: {0} • Sitzung ohne Speicherung", "Perfil local: {0} • Sesión sin guardado", "Profilo locale: {0} • Sessione senza salvataggio", "Profil local : {0} • Session sans enregistrement"],
    ["Tema atualizado (localmente).", "Theme updated locally.", "Design lokal aktualisiert.", "Tema actualizado localmente.", "Tema aggiornato localmente.", "Thème mis à jour localement."],
    ["Animações atualizadas (localmente).", "Animations updated locally.", "Animationen lokal aktualisiert.", "Animaciones actualizadas localmente.", "Animazioni aggiornate localmente.", "Animations mises à jour localement."],
    ["Preferências visuais atualizadas (localmente).", "Display preferences updated locally.", "Darstellungseinstellungen lokal aktualisiert.", "Preferencias visuales actualizadas localmente.", "Preferenze visive aggiornate localmente.", "Préférences d’affichage mises à jour localement."],
    ["Visão geral", "Overview", "Übersicht", "Vista general", "Panoramica", "Vue d’ensemble"],
    ["Iluminação", "Lighting", "Beleuchtung", "Iluminación", "Illuminazione", "Éclairage"],
    ["Equalizador", "Equalizer", "Equalizer", "Ecualizador", "Equalizzatore", "Égaliseur"],
    ["Microfone", "Microphone", "Mikrofon", "Micrófono", "Microfono", "Microphone"],
    ["Perfis", "Profiles", "Profile", "Perfiles", "Profili", "Profils"],
    ["Automatismos", "Automation", "Automatisierung", "Automatización", "Automazioni", "Automatisation"],
    ["Transição de cores", "Color shift", "Farbwechsel", "Transición de colores", "Transizione di colori", "Transition de couleurs"],
    ["Luz fixa", "Steady light", "Dauerlicht", "Luz fija", "Luce fissa", "Éclairage fixe"],
    ["Respiração", "Breathing", "Pulsieren", "Respiración", "Respiro", "Respiration"],
    ["Onda", "Wave", "Welle", "Onda", "Onda", "Vague"],
    ["Gradiente bicolor", "Two-color fade", "Zweifarbiger Verlauf", "Degradado bicolor", "Sfumatura bicolore", "Dégradé bicolore"],
    ["Pico", "Peak", "Glockenfilter", "Pico", "Picco", "Filtre en cloche"],
    ["Prateleira de graves", "Low shelf", "Tiefen-Shelving", "Estantería de graves", "Shelf dei bassi", "Plateau grave"],
    ["Prateleira de agudos", "High shelf", "Höhen-Shelving", "Estantería de agudos", "Shelf degli alti", "Plateau aigu"],
    ["Sim", "Yes", "Ja", "Sí", "Sì", "Oui"],
    ["Não", "No", "Nein", "No", "No", "Non"],
    ["Desconhecido", "Unknown", "Unbekannt", "Desconocido", "Sconosciuto", "Inconnu"],
    ["Desconhecida", "Unknown", "Unbekannt", "Desconocida", "Sconosciuta", "Inconnue"],
    ["Seleciona um item da lista.", "Select an item from the list.", "Wähle einen Eintrag aus der Liste.", "Selecciona un elemento de la lista.", "Seleziona un elemento dall’elenco.", "Sélectionne un élément dans la liste."],
    ["Scape Local • Confirmação", "Scape Local • Confirmation", "Scape Local • Bestätigung", "Scape Local • Confirmación", "Scape Local • Conferma", "Scape Local • Confirmation"],
    ["O adaptador USB pode estar presente sem os auscultadores estarem ligados por rádio. A consulta de inventário só lê os metadados do Windows.", "The USB adapter may be present even if the headset has no wireless connection. The inventory reads Windows metadata only.", "Der USB-Adapter kann vorhanden sein, ohne dass das Headset per Funk verbunden ist. Die Geräteabfrage liest nur Windows-Metadaten.", "El adaptador USB puede estar presente sin que los auriculares estén conectados de forma inalámbrica. El inventario solo lee metadatos de Windows.", "L’adattatore USB può essere presente anche se le cuffie non sono collegate via radio. L’inventario legge solo i metadati di Windows.", "La présence de l’adaptateur USB ne garantit pas la connexion radio du casque. L’inventaire lit uniquement les métadonnées de Windows."],
    ["Ver dispositivos no Windows", "View Windows devices", "Windows-Geräte anzeigen", "Ver dispositivos en Windows", "Mostra dispositivi Windows", "Afficher les appareils Windows"],
    ["Estado do equipamento", "Device status", "Gerätestatus", "Estado del dispositivo", "Stato del dispositivo", "État du matériel"],
    ["Bateria: {0}     Carregamento: {1}     Ligação sem fios: {2}\r\nMicrofone silenciado: {3}     Haste de microfone: {4}\r\nSem telemetria não é possível distinguir repouso, base de carregamento, Bluetooth ou desligado.", "Battery: {0}     Charging: {1}     Wireless: {2}\r\nMicrophone muted: {3}     Microphone boom: {4}\r\nWithout telemetry, sleep, docked, Bluetooth and powered-off states cannot be distinguished.", "Akku: {0}     Ladevorgang: {1}     Funkverbindung: {2}\r\nMikrofon stumm: {3}     Mikrofonarm: {4}\r\nOhne Telemetrie lassen sich Ruhemodus, Ladestation, Bluetooth und ausgeschalteter Zustand nicht unterscheiden.", "Batería: {0}     En carga: {1}     Conexión inalámbrica: {2}\r\nMicrófono silenciado: {3}     Brazo del micrófono: {4}\r\nSin telemetría no es posible distinguir entre reposo, base de carga, Bluetooth y apagado.", "Batteria: {0}     In carica: {1}     Connessione wireless: {2}\r\nMicrofono disattivato: {3}     Asta del microfono: {4}\r\nSenza telemetria non è possibile distinguere tra sospensione, base di ricarica, Bluetooth e spegnimento.", "Batterie : {0}     En charge : {1}     Sans fil : {2}\r\nMicro coupé : {3}     Perche du micro : {4}\r\nSans télémétrie, impossible de distinguer la veille, le socle de charge, le Bluetooth et l’arrêt."],
    ["Não há gravação, reprodução, telemetria remota nem alterações automáticas no dispositivo. O botão Aplicar simula aqui a confirmação de um perfil.", "No recording, playback, remote telemetry or automatic changes to the device. Apply simulates confirming a profile.", "Keine Aufnahme, Wiedergabe, Ferntelemetrie oder automatischen Geräteänderungen. Anwenden simuliert die Bestätigung eines Profils.", "No se graba ni se reproduce audio, no hay telemetría remota ni cambios automáticos en el dispositivo. Aplicar simula la confirmación de un perfil.", "Nessuna registrazione, riproduzione, telemetria remota o modifica automatica del dispositivo. Applica simula la conferma di un profilo.", "Aucun enregistrement, aucune lecture audio, aucune télémétrie distante ni modification automatique du matériel. Appliquer simule la confirmation d’un profil."],
    ["Ver diagnóstico local", "View local diagnostics", "Lokale Diagnose anzeigen", "Ver diagnóstico local", "Mostra diagnostica locale", "Afficher le diagnostic local"],
    ["Recolher na área de notificação", "Minimize to tray", "In den Infobereich minimieren", "Minimizar al área de notificación", "Riduci nell’area di notifica", "Réduire dans la zone de notification"],
    ["Luzes ligadas", "Lights on", "Beleuchtung ein", "Luces encendidas", "Luci accese", "Éclairage activé"],
    ["Brilho (%)", "Brightness (%)", "Helligkeit (%)", "Brillo (%)", "Luminosità (%)", "Luminosité (%)"],
    ["Velocidade (%)", "Speed (%)", "Geschwindigkeit (%)", "Velocidad (%)", "Velocità (%)", "Vitesse (%)"],
    ["Cores do efeito (RRGGBB, separadas por espaços)", "Effect colors (RRGGBB, space-separated)", "Effektfarben (RRGGBB, durch Leerzeichen getrennt)", "Colores del efecto (RRGGBB, separados por espacios)", "Colori dell’effetto (RRGGBB, separati da spazi)", "Couleurs de l’effet (RRGGBB, séparées par des espaces)"],
    ["Onda: subida / topo / descida (0–25), frequência (0–100)", "Wave: rise / hold / fall (0–25), frequency (0–100)", "Welle: Anstieg / Plateau / Abfall (0–25), Frequenz (0–100)", "Onda: subida / meseta / bajada (0–25), frecuencia (0–100)", "Onda: salita / apice / discesa (0–25), frequenza (0–100)", "Vague : montée / plateau / descente (0–25), fréquence (0–100)"],
    ["Atualizar pré-visualização", "Update preview", "Vorschau aktualisieren", "Actualizar vista previa", "Aggiorna anteprima", "Actualiser l’aperçu"],
    ["Posição no perfil local", "Local profile slot", "Speicherplatz im lokalen Profil", "Posición del perfil local", "Posizione nel profilo locale", "Emplacement dans le profil local"],
    ["Abrir posição", "Open slot", "Platz öffnen", "Abrir posición", "Apri posizione", "Ouvrir l’emplacement"],
    ["EQ ativo", "Active EQ", "Aktiver EQ", "EQ activo", "EQ attivo", "EQ actif"],
    ["Tornar ativo", "Set active", "Aktivieren", "Activar", "Attiva", "Activer"],
    ["Nome", "Name", "Name", "Nombre", "Nome", "Nom"],
    ["Usar", "Use", "Nutzen", "Usar", "Usa", "Utiliser"],
    ["Filtro", "Filter", "Filter", "Filtro", "Filtro", "Filtre"],
    ["Frequência (Hz)", "Frequency (Hz)", "Frequenz (Hz)", "Frecuencia (Hz)", "Frequenza (Hz)", "Fréquence (Hz)"],
    ["Ganho (dB)", "Gain (dB)", "Verstärkung (dB)", "Ganancia (dB)", "Guadagno (dB)", "Gain (dB)"],
    ["Atualizar curva", "Update curve", "Kurve aktualisieren", "Actualizar curva", "Aggiorna curva", "Actualiser la courbe"],
    ["20 Hz                                     Curva local (escala logarítmica, ±20 dB)                                    20 kHz", "20 Hz                         Local curve (log scale, ±20 dB)                         20 kHz", "20 Hz                         Lokale Kurve (logarithmisch, ±20 dB)                         20 kHz", "20 Hz                         Curva local (escala logarítmica, ±20 dB)                         20 kHz", "20 Hz                         Curva locale (scala logaritmica, ±20 dB)                         20 kHz", "20 Hz                         Courbe locale (échelle logarithmique, ±20 dB)                         20 kHz"],
    ["Importar código EQ", "Import EQ code", "EQ-Code importieren", "Importar código EQ", "Importa codice EQ", "Importer le code EQ"],
    ["Gerar código EQ", "Generate EQ code", "EQ-Code erzeugen", "Generar código EQ", "Genera codice EQ", "Générer le code EQ"],
    ["Ouvir a minha voz nos auscultadores (retorno)", "Hear my voice in the headset (sidetone)", "Eigene Stimme im Headset hören (Mithörton)", "Oír mi voz en los auriculares (retorno)", "Ascolta la mia voce in cuffia (ritorno)", "Entendre ma voix dans le casque (retour)"],
    ["Nível de retorno (0 a 100%)", "Sidetone level (0–100%)", "Mithörpegel (0–100 %)", "Nivel de retorno (0–100 %)", "Livello del ritorno (0–100%)", "Niveau du retour (0 à 100 %)"],
    ["Cancelamento de ruído do microfone", "Microphone noise cancellation", "Mikrofon-Rauschunterdrückung", "Cancelación de ruido del micrófono", "Cancellazione del rumore del microfono", "Réduction du bruit du micro"],
    ["Guardar no rascunho", "Save to draft", "Im Entwurf speichern", "Guardar en el borrador", "Salva nella bozza", "Enregistrer dans le brouillon"],
    ["O volume de entrada pertence ao Windows. Esta aplicação não grava nem reproduz som e não altera as definições globais de áudio.", "Windows controls input volume. This app does not record or play audio or change system audio settings.", "Die Eingangslautstärke wird von Windows gesteuert. Diese App nimmt keinen Ton auf, gibt keinen Ton wieder und ändert keine systemweiten Audioeinstellungen.", "Windows controla el volumen de entrada. Esta aplicación no graba ni reproduce sonido ni cambia los ajustes de audio del sistema.", "Il volume di ingresso è gestito da Windows. Questa app non registra né riproduce audio e non modifica le impostazioni audio di sistema.", "Windows gère le volume d’entrée. L’application n’enregistre ni ne lit de son et ne modifie pas les paramètres audio du système."],
    ["Desfazer", "Undo", "Rückgängig", "Deshacer", "Annulla modifica", "Annuler la modification"],
    ["Aplicar (simular)", "Apply (simulate)", "Anwenden (simulieren)", "Aplicar (simular)", "Applica (simula)", "Appliquer (simuler)"],
    ["Guardar perfil local", "Save local profile", "Lokales Profil speichern", "Guardar perfil local", "Salva profilo locale", "Enregistrer le profil local"],
    ["Biblioteca no computador • não é uma cópia dos três slots físicos.", "Library on this computer • not a copy of the three device slots.", "Bibliothek auf diesem PC • keine Kopie der drei Geräteplätze.", "Biblioteca en este equipo • no es una copia de las tres posiciones del dispositivo.", "Libreria su questo computer • non è una copia delle tre posizioni sul dispositivo.", "Bibliothèque sur cet ordinateur • ce n’est pas une copie des trois emplacements du matériel."],
    ["Carregar no rascunho", "Load into draft", "In Entwurf laden", "Cargar en el borrador", "Carica nella bozza", "Charger dans le brouillon"],
    ["Guardar como", "Save as", "Speichern unter", "Guardar como", "Salva come", "Enregistrer sous"],
    ["Renomear", "Rename", "Umbenennen", "Cambiar nombre", "Rinomina", "Renommer"],
    ["Eliminar", "Delete", "Löschen", "Eliminar", "Elimina", "Supprimer"],
    ["Repor rascunho", "Reset draft", "Entwurf zurücksetzen", "Restablecer borrador", "Reimposta bozza", "Réinitialiser le brouillon"],
    ["Comparar os dois perfis", "Compare both profiles", "Beide Profile vergleichen", "Comparar los dos perfiles", "Confronta i due profili", "Comparer les deux profils"],
    ["Ver histórico", "View history", "Verlauf anzeigen", "Ver historial", "Mostra cronologia", "Afficher l’historique"],
    ["Importar perfil JSON", "Import JSON profile", "JSON-Profil importieren", "Importar perfil JSON", "Importa profilo JSON", "Importer un profil JSON"],
    ["Exportar rascunho", "Export draft", "Entwurf exportieren", "Exportar borrador", "Esporta bozza", "Exporter le brouillon"],
    ["Cópia da biblioteca", "Back up library", "Bibliothek sichern", "Copia de la biblioteca", "Backup della libreria", "Sauvegarder la bibliothèque"],
    ["Restaurar biblioteca", "Restore library", "Bibliothek wiederherstellen", "Restaurar biblioteca", "Ripristina libreria", "Restaurer la bibliothèque"],
    ["Importar cria um rascunho. Guardar grava na biblioteca local. As cópias não leem nem guardam o estado do equipamento.", "Import creates a draft. Save writes to the local library. Backups neither read nor save the device state.", "Der Import erstellt einen Entwurf. Speichern schreibt in die lokale Bibliothek. Sicherungen lesen und speichern den Gerätezustand nicht.", "Importar crea un borrador. Guardar lo añade a la biblioteca local. Las copias no leen ni guardan el estado del dispositivo.", "L’importazione crea una bozza. Salva scrive nella libreria locale. I backup non leggono né salvano lo stato del dispositivo.", "L’importation crée un brouillon. Enregistrer écrit dans la bibliothèque locale. Les sauvegardes ne lisent ni n’enregistrent l’état du matériel."],
    ["Selecionar perfil local consoante a aplicação em primeiro plano", "Select a local profile for the foreground app", "Lokales Profil anhand der aktiven App auswählen", "Elegir un perfil local según la aplicación activa", "Seleziona il profilo locale in base all’app in primo piano", "Choisir le profil local selon l’application au premier plan"],
    ["Fixar o perfil atual (ignorar mudanças de aplicação)", "Pin current profile (ignore app switches)", "Aktuelles Profil fixieren (App-Wechsel ignorieren)", "Fijar el perfil actual (ignorar cambios de aplicación)", "Blocca il profilo attuale (ignora i cambi di app)", "Épingler le profil actuel (ignorer les changements d’application)"],
    ["Nome exato do executável (.exe)", "Exact executable name (.exe)", "Genauer Dateiname der Anwendung (.exe)", "Nombre exacto del ejecutable (.exe)", "Nome esatto dell’eseguibile (.exe)", "Nom exact de l’exécutable (.exe)"],
    ["Perfil", "Profile", "Profil", "Perfil", "Profilo", "Profil"],
    ["Adicionar ou atualizar regra", "Add or update rule", "Regel hinzufügen oder ändern", "Añadir o actualizar regla", "Aggiungi o aggiorna regola", "Ajouter ou modifier la règle"],
    ["Sem regras", "No rules", "Keine Regeln", "Sin reglas", "Nessuna regola", "Aucune règle"],
    ["Remover regra", "Remove rule", "Regel entfernen", "Quitar regla", "Rimuovi regola", "Supprimer la règle"],
    ["Atalho global Ctrl+Alt+L para mostrar ou ocultar esta janela", "Use Ctrl+Alt+L to show or hide this window globally", "Globales Kürzel Strg+Alt+L zum Ein- oder Ausblenden dieses Fensters", "Atajo global Ctrl+Alt+L para mostrar u ocultar esta ventana", "Scorciatoia globale Ctrl+Alt+L per mostrare o nascondere la finestra", "Raccourci global Ctrl+Alt+L pour afficher ou masquer cette fenêtre"],
    ["Bateria fraca (%)", "Low battery (%)", "Niedriger Akkustand (%)", "Batería baja (%)", "Batteria scarica (%)", "Batterie faible (%)"],
    ["Bateria crítica (%)", "Critical battery (%)", "Kritischer Akkustand (%)", "Batería crítica (%)", "Batteria critica (%)", "Batterie critique (%)"],
    ["Guardar preferências", "Save preferences", "Einstellungen speichern", "Guardar preferencias", "Salva preferenze", "Enregistrer les préférences"],
    ["Testar avisos localmente", "Test alerts locally", "Warnungen lokal testen", "Probar avisos localmente", "Prova gli avvisi locali", "Tester les alertes locales"],
    ["O atalho é opcional e exclusivo desta sessão. Avisos reais exigem bateria verificada. O teste de avisos é sintético e não altera o estado do equipamento.", "The shortcut is optional and applies only to this session. Real alerts require a verified battery level. Test alerts use simulated data and do not change the device state.", "Das Kürzel ist optional und gilt nur für diese Sitzung. Echte Warnungen benötigen einen bestätigten Akkustand. Der Test verwendet simulierte Daten und ändert den Gerätezustand nicht.", "El atajo es opcional y solo se aplica a esta sesión. Los avisos reales requieren un nivel de batería verificado. La prueba usa datos simulados y no altera el dispositivo.", "La scorciatoia è facoltativa e vale solo per questa sessione. Gli avvisi reali richiedono un livello di batteria verificato. Il test usa dati simulati e non modifica il dispositivo.", "Le raccourci est facultatif et limité à cette session. Les alertes réelles nécessitent un niveau de batterie vérifié. Le test utilise des données simulées et ne modifie pas le matériel."],
    ["Efeito inválido.", "Invalid effect.", "Ungültiger Effekt.", "Efecto no válido.", "Effetto non valido.", "Effet non valide."],
    ["Brilho inválido (0–100).", "Invalid brightness (0–100).", "Ungültige Helligkeit (0–100).", "Brillo no válido (0–100).", "Luminosità non valida (0–100).", "Luminosité non valide (0–100)."],
    ["Velocidade inválida (0–100).", "Invalid speed (0–100).", "Ungültige Geschwindigkeit (0–100).", "Velocidad no válida (0–100).", "Velocità non valida (0–100).", "Vitesse non valide (0–100)."],
    ["Usa quatro números para a onda.", "Use four numbers for the wave.", "Gib vier Zahlen für die Welle ein.", "Usa cuatro números para la onda.", "Usa quattro numeri per l’onda.", "Utilise quatre nombres pour la vague."],
    ["Indica quatro valores para a onda.", "Enter four wave values.", "Gib vier Werte für die Welle ein.", "Introduce cuatro valores para la onda.", "Inserisci quattro valori per l’onda.", "Saisis quatre valeurs pour la vague."],
    ["Frequência inválida.", "Invalid frequency.", "Ungültige Frequenz.", "Frecuencia no válida.", "Frequenza non valida.", "Fréquence non valide."],
    ["Ganho inválido.", "Invalid gain.", "Ungültige Verstärkung.", "Ganancia no válida.", "Guadagno non valido.", "Gain non valide."],
    ["Q inválido.", "Invalid Q.", "Ungültiger Q-Wert.", "Q no válido.", "Q non valido.", "Facteur Q non valide."],
    ["Nível de retorno inválido.", "Invalid sidetone level.", "Ungültiger Mithörpegel.", "Nivel de retorno no válido.", "Livello del ritorno non valido.", "Niveau de retour non valide."],
    ["A alteração está apenas em memória; não foi gravada. {0}", "The change is in memory only; it was not saved. {0}", "Die Änderung ist nur im Arbeitsspeicher und wurde nicht gespeichert. {0}", "El cambio solo está en memoria; no se ha guardado. {0}", "La modifica è solo in memoria e non è stata salvata. {0}", "La modification est uniquement en mémoire et n’a pas été enregistrée. {0}"],
    ["Já existe outro perfil com esse nome. Substituir esse perfil guardado?", "Another profile has this name. Replace the saved profile?", "Ein anderes Profil trägt diesen Namen. Das gespeicherte Profil ersetzen?", "Ya existe otro perfil con ese nombre. ¿Sustituir el perfil guardado?", "Esiste già un altro profilo con questo nome. Sostituire il profilo salvato?", "Un autre profil porte ce nom. Remplacer le profil enregistré ?"],
    ["Cancelado. O perfil guardado não foi substituído.", "Canceled. The saved profile was not replaced.", "Abgebrochen. Das gespeicherte Profil wurde nicht ersetzt.", "Cancelado. No se ha sustituido el perfil guardado.", "Operazione annullata. Il profilo salvato non è stato sostituito.", "Annulé. Le profil enregistré n’a pas été remplacé."],
    ["Existem campos por guardar. Mudar de perfil local mesmo assim?", "Some fields are unsaved. Switch local profiles anyway?", "Einige Felder sind ungespeichert. Lokales Profil trotzdem wechseln?", "Hay campos sin guardar. ¿Cambiar de perfil local de todos modos?", "Ci sono campi non salvati. Cambiare comunque profilo locale?", "Certains champs ne sont pas enregistrés. Changer tout de même de profil local ?"],
    ["Cancelado. Os campos ainda estão disponíveis.", "Canceled. Your entries are still available.", "Abgebrochen. Die Eingaben bleiben erhalten.", "Cancelado. Los datos introducidos siguen disponibles.", "Operazione annullata. I dati inseriti sono ancora disponibili.", "Annulé. Les valeurs saisies restent disponibles."],
    ["Perfil local selecionado; escolha guardada. Nenhum comando foi enviado.", "Local profile selected and saved as the current choice. No commands were sent.", "Lokales Profil ausgewählt und Auswahl gespeichert. Es wurden keine Befehle gesendet.", "Perfil local seleccionado y elección guardada. No se ha enviado ningún comando.", "Profilo locale selezionato e scelta salvata. Nessun comando inviato.", "Profil local sélectionné et choix enregistré. Aucune commande envoyée."],
    ["crítica", "critical", "kritisch", "crítica", "critica", "critique"],
    ["fraca", "low", "niedrig", "baja", "scarica", "faible"],
    ["{0}Bateria {1}: {2}%", "{0}Battery {1}: {2}%", "{0}Akkustand {1}: {2} %", "{0}Batería {1}: {2} %", "{0}Batteria {1}: {2}%", "{0}Batterie {1} : {2} %"],
    ["Área de notificação indisponível. A janela continua acessível.", "Notification area unavailable. The window is still accessible.", "Infobereich nicht verfügbar. Das Fenster bleibt zugänglich.", "Área de notificación no disponible. La ventana sigue accesible.", "Area di notifica non disponibile. La finestra rimane accessibile.", "Zone de notification indisponible. La fenêtre reste accessible."],
    ["Área de notificação indisponível; a janela foi recuperada.", "Notification area unavailable; the window was restored.", "Infobereich nicht verfügbar; das Fenster wurde wiederhergestellt.", "Área de notificación no disponible; se ha restaurado la ventana.", "Area di notifica non disponibile; la finestra è stata ripristinata.", "Zone de notification indisponible ; la fenêtre a été restaurée."],
    ["Menu de notificação indisponível.", "Notification menu unavailable.", "Benachrichtigungsmenü nicht verfügbar.", "Menú de notificación no disponible.", "Menu di notifica non disponibile.", "Menu de notification indisponible."],
    ["Abrir Scape Local", "Open Scape Local", "Scape Local öffnen", "Abrir Scape Local", "Apri Scape Local", "Ouvrir Scape Local"],
    ["Selecionar local: {0}", "Select local profile: {0}", "Lokales Profil wählen: {0}", "Seleccionar perfil local: {0}", "Seleziona profilo locale: {0}", "Choisir le profil local : {0}"],
    ["Sair", "Exit", "Beenden", "Salir", "Esci", "Quitter"],
    ["Ficheiros JSON (*.json)", "JSON files (*.json)", "JSON-Dateien (*.json)", "Archivos JSON (*.json)", "File JSON (*.json)", "Fichiers JSON (*.json)"],
    ["Todos os ficheiros", "All files", "Alle Dateien", "Todos los archivos", "Tutti i file", "Tous les fichiers"],
    ["Não foi possível abrir o seletor de ficheiro ({0}).", "Could not open the file picker ({0}).", "Der Dateidialog konnte nicht geöffnet werden ({0}).", "No se ha podido abrir el selector de archivos ({0}).", "Impossibile aprire la finestra di selezione file ({0}).", "Impossible d’ouvrir le sélecteur de fichiers ({0})."],
    ["Existem campos ainda por guardar. Mudar de página e cancelar esses campos?", "Some fields are unsaved. Change pages and discard these entries?", "Einige Felder sind ungespeichert. Seite wechseln und diese Eingaben verwerfen?", "Hay campos sin guardar. ¿Cambiar de página y descartar esos datos?", "Ci sono campi non salvati. Cambiare pagina e scartare i dati inseriti?", "Certains champs ne sont pas enregistrés. Changer de page et abandonner ces valeurs ?"],
    ["Campos por validar repostos. O histórico anterior foi preservado.", "Pending fields reset. Previous history was preserved.", "Ungeprüfte Felder zurückgesetzt. Der bisherige Verlauf bleibt erhalten.", "Campos pendientes de validar restablecidos. Se ha conservado el historial anterior.", "Campi da convalidare reimpostati. La cronologia precedente è stata conservata.", "Champs en attente de validation réinitialisés. L’historique précédent est conservé."],
    ["Última alteração ao rascunho desfeita.", "Last draft change undone.", "Letzte Entwurfsänderung rückgängig gemacht.", "Último cambio del borrador deshecho.", "Ultima modifica alla bozza annullata.", "Dernière modification du brouillon annulée."],
    ["Simular a aplicação deste rascunho? Não serão enviados comandos.", "Simulate applying this draft? No commands will be sent.", "Anwenden dieses Entwurfs simulieren? Es werden keine Befehle gesendet.", "¿Simular la aplicación de este borrador? No se enviará ningún comando.", "Simulare l’applicazione della bozza? Non verrà inviato alcun comando.", "Simuler l’application de ce brouillon ? Aucune commande ne sera envoyée."],
    ["Cancelado. Nenhuma aplicação simulada efetuada.", "Canceled. No simulation was run.", "Abgebrochen. Keine Simulation ausgeführt.", "Cancelado. No se ha ejecutado ninguna simulación.", "Operazione annullata. Nessuna simulazione eseguita.", "Annulé. Aucune simulation effectuée."],
    ["Perfil guardado na biblioteca local.", "Profile saved to the local library.", "Profil in der lokalen Bibliothek gespeichert.", "Perfil guardado en la biblioteca local.", "Profilo salvato nella libreria locale.", "Profil enregistré dans la bibliothèque locale."],
    ["Inventário simulado • adaptador presente; rádio por confirmar", "Simulated inventory • adapter present; wireless link unconfirmed", "Simulierte Geräteübersicht • Adapter vorhanden; Funkverbindung unbestätigt", "Inventario simulado • adaptador presente; conexión inalámbrica sin confirmar", "Inventario simulato • adattatore presente; collegamento radio non confermato", "Inventaire simulé • adaptateur présent ; liaison radio non confirmée"],
    ["Não foi encontrado um dispositivo Scape nos metadados do Windows.", "No Scape device found in Windows metadata.", "In den Windows-Metadaten wurde kein Scape-Gerät gefunden.", "No se ha encontrado ningún dispositivo Scape en los metadatos de Windows.", "Nessun dispositivo Scape trovato nei metadati di Windows.", "Aucun appareil Scape trouvé dans les métadonnées de Windows."],
    ["Inventário de metadados concluído; o estado físico permanece por confirmar.", "Metadata inventory complete; the actual device state remains unconfirmed.", "Metadaten erfasst; der tatsächliche Gerätezustand bleibt unbestätigt.", "Inventario de metadatos completado; el estado real del dispositivo sigue sin confirmarse.", "Inventario dei metadati completato; lo stato fisico resta da confermare.", "Inventaire des métadonnées terminé ; l’état réel du matériel reste à confirmer."],
    ["Diagnóstico local • Scape Local", "Local diagnostics • Scape Local", "Lokale Diagnose • Scape Local", "Diagnóstico local • Scape Local", "Diagnostica locale • Scape Local", "Diagnostic local • Scape Local"],
    ["Diagnóstico local preparado; sem comunicação física.", "Local diagnostics ready; no device communication.", "Lokale Diagnose bereit; keine Gerätekommunikation.", "Diagnóstico local preparado; sin comunicación con el dispositivo.", "Diagnostica locale pronta; nessuna comunicazione con il dispositivo.", "Diagnostic local prêt ; aucune communication avec le matériel."],
    ["Rascunho atualizado. Nenhuma comunicação com o equipamento.", "Draft updated. No device communication.", "Entwurf aktualisiert. Keine Gerätekommunikation.", "Borrador actualizado. Sin comunicación con el dispositivo.", "Bozza aggiornata. Nessuna comunicazione con il dispositivo.", "Brouillon mis à jour. Aucune communication avec le matériel."],
    ["Posição EQ ativa alterada no rascunho local.", "Active EQ slot changed in the local draft.", "Aktiver EQ-Platz im lokalen Entwurf geändert.", "Posición EQ activa modificada en el borrador local.", "Posizione EQ attiva modificata nella bozza locale.", "Emplacement EQ actif modifié dans le brouillon local."],
    ["EQ importado", "Imported EQ", "Importierter EQ", "EQ importado", "EQ importato", "EQ importé"],
    ["Código EQ importado no rascunho local; edição anterior disponível em Desfazer.", "EQ code imported into the local draft. Use Undo to restore the previous edit.", "EQ-Code in den lokalen Entwurf importiert. Die vorherige Bearbeitung lässt sich mit Rückgängig wiederherstellen.", "Código EQ importado en el borrador local. Usa Deshacer para recuperar la edición anterior.", "Codice EQ importato nella bozza locale. Usa Annulla modifica per ripristinare quella precedente.", "Code EQ importé dans le brouillon local. Utilise Annuler la modification pour revenir à la version précédente."],
    ["Código EQ pronto para copiar.", "EQ code ready to copy.", "EQ-Code kann kopiert werden.", "Código EQ listo para copiar.", "Codice EQ pronto da copiare.", "Code EQ prêt à être copié."],
    ["Perfil guardado.", "Profile saved.", "Profil gespeichert.", "Perfil guardado.", "Profilo salvato.", "Profil enregistré."],
    ["Perfil renomeado.", "Profile renamed.", "Profil umbenannt.", "Nombre del perfil cambiado.", "Profilo rinominato.", "Profil renommé."],
    ["Eliminar este perfil da biblioteca local?", "Delete this profile from the local library?", "Dieses Profil aus der lokalen Bibliothek löschen?", "¿Eliminar este perfil de la biblioteca local?", "Eliminare questo profilo dalla libreria locale?", "Supprimer ce profil de la bibliothèque locale ?"],
    ["Perfil eliminado da biblioteca.", "Profile deleted from the library.", "Profil aus der Bibliothek gelöscht.", "Perfil eliminado de la biblioteca.", "Profilo eliminato dalla libreria.", "Profil supprimé de la bibliothèque."],
    ["Cancelado. O perfil não foi eliminado.", "Canceled. The profile was not deleted.", "Abgebrochen. Das Profil wurde nicht gelöscht.", "Cancelado. No se ha eliminado el perfil.", "Operazione annullata. Il profilo non è stato eliminato.", "Annulé. Le profil n’a pas été supprimé."],
    ["Repor os valores do rascunho local? O equipamento e o perfil guardado não mudam.", "Reset the local draft? The device and saved profile will not change.", "Lokalen Entwurf zurücksetzen? Gerät und gespeichertes Profil bleiben unverändert.", "¿Restablecer el borrador local? El dispositivo y el perfil guardado no cambiarán.", "Reimpostare la bozza locale? Il dispositivo e il profilo salvato non cambieranno.", "Réinitialiser le brouillon local ? Le matériel et le profil enregistré ne seront pas modifiés."],
    ["Rascunho reposto.", "Draft reset.", "Entwurf zurückgesetzt.", "Borrador restablecido.", "Bozza reimpostata.", "Brouillon réinitialisé."],
    ["Cancelado. O rascunho não foi reposto.", "Canceled. The draft was not reset.", "Abgebrochen. Der Entwurf wurde nicht zurückgesetzt.", "Cancelado. No se ha restablecido el borrador.", "Operazione annullata. La bozza non è stata reimpostata.", "Annulé. Le brouillon n’a pas été réinitialisé."],
    ["Comparação dos dois perfis locais.", "Comparison of the two local profiles.", "Vergleich der beiden lokalen Profile.", "Comparación de los dos perfiles locales.", "Confronto dei due profili locali.", "Comparaison des deux profils locaux."],
    ["Histórico local do rascunho apresentado.", "Local draft history displayed.", "Lokaler Entwurfsverlauf angezeigt.", "Se muestra el historial local del borrador.", "Cronologia locale della bozza visualizzata.", "Historique local du brouillon affiché."],
    ["Importar perfil", "Import profile", "Profil importieren", "Importar perfil", "Importa profilo", "Importer un profil"],
    ["Criar cópia da biblioteca", "Create library backup", "Bibliothekssicherung erstellen", "Crear copia de la biblioteca", "Crea backup della libreria", "Créer une sauvegarde de la bibliothèque"],
    ["Substituir a biblioteca local pela cópia selecionada?", "Replace the local library with the selected backup?", "Lokale Bibliothek durch die gewählte Sicherung ersetzen?", "¿Sustituir la biblioteca local por la copia seleccionada?", "Sostituire la libreria locale con il backup selezionato?", "Remplacer la bibliothèque locale par la sauvegarde sélectionnée ?"],
    ["Cancelado. A biblioteca não foi restaurada.", "Canceled. The library was not restored.", "Abgebrochen. Die Bibliothek wurde nicht wiederhergestellt.", "Cancelado. No se ha restaurado la biblioteca.", "Operazione annullata. La libreria non è stata ripristinata.", "Annulé. La bibliothèque n’a pas été restaurée."],
    ["{0}: concluído localmente.", "{0}: completed locally.", "{0}: lokal abgeschlossen.", "{0}: operación local completada.", "{0}: operazione locale completata.", "{0} : opération locale terminée."],
    ["{0}: cancelado. Nenhuma operação realizada.", "{0}: canceled. No action was taken.", "{0}: abgebrochen. Keine Aktion ausgeführt.", "{0}: cancelado. No se ha realizado ninguna operación.", "{0}: annullato. Nessuna operazione eseguita.", "{0} : annulé. Aucune opération effectuée."],
    ["Preferência de troca automática local guardada.", "Local automatic switching preference saved.", "Einstellung für lokalen automatischen Wechsel gespeichert.", "Preferencia local de cambio automático guardada.", "Preferenza di cambio automatico locale salvata.", "Préférence de changement automatique local enregistrée."],
    ["Bloqueio manual atualizado.", "Manual profile lock updated.", "Manuelle Profilsperre aktualisiert.", "Bloqueo manual del perfil actualizado.", "Blocco manuale del profilo aggiornato.", "Verrouillage manuel du profil mis à jour."],
    ["Regra guardada.", "Rule saved.", "Regel gespeichert.", "Regla guardada.", "Regola salvata.", "Règle enregistrée."],
    ["Regra removida.", "Rule removed.", "Regel entfernt.", "Regla eliminada.", "Regola rimossa.", "Règle supprimée."],
    ["Atalho global atualizado.", "Global shortcut updated.", "Globales Tastenkürzel aktualisiert.", "Atajo global actualizado.", "Scorciatoia globale aggiornata.", "Raccourci global mis à jour."],
    ["Limite de bateria fraca inválido.", "Invalid low battery threshold.", "Ungültiger Schwellenwert für niedrigen Akkustand.", "Umbral de batería baja no válido.", "Soglia di batteria scarica non valida.", "Seuil de batterie faible non valide."],
    ["Limite crítico inválido.", "Invalid critical threshold.", "Ungültiger kritischer Schwellenwert.", "Umbral crítico no válido.", "Soglia critica non valida.", "Seuil critique non valide."],
    ["Usa 0 < crítico < fraco < 100.", "Use 0 < critical < low < 100.", "Es muss gelten: 0 < kritisch < niedrig < 100.", "Usa 0 < crítico < bajo < 100.", "Usa 0 < critico < basso < 100.", "Utilise 0 < critique < faible < 100."],
    ["Limiares de bateria guardados.", "Battery thresholds saved.", "Akkuschwellen gespeichert.", "Umbrales de batería guardados.", "Soglie della batteria salvate.", "Seuils de batterie enregistrés."],
    ["Aviso fraco indisponível.", "Low battery alert unavailable.", "Warnung bei niedrigem Akkustand nicht verfügbar.", "Aviso de batería baja no disponible.", "Avviso batteria scarica non disponibile.", "Alerte de batterie faible indisponible."],
    ["Aviso crítico indisponível.", "Critical battery alert unavailable.", "Warnung bei kritischem Akkustand nicht verfügbar.", "Aviso de batería crítica no disponible.", "Avviso batteria critica non disponibile.", "Alerte de batterie critique indisponible."],
    ["TESTE SINTÉTICO: fraca {0}%; crítica {1}%. O nível real permanece desconhecido.", "SIMULATED TEST: low {0}%; critical {1}%. The actual level remains unknown.", "SIMULIERTER TEST: niedrig {0} %; kritisch {1} %. Der tatsächliche Akkustand bleibt unbekannt.", "PRUEBA SIMULADA: baja {0} %; crítica {1} %. El nivel real sigue siendo desconocido.", "TEST SIMULATO: scarica {0}%; critica {1}%. Il livello reale resta sconosciuto.", "TEST SIMULÉ : faible {0} % ; critique {1} %. Le niveau réel reste inconnu."],
    ["Sair sem guardar o rascunho local?", "Exit without saving the local draft?", "Beenden, ohne den lokalen Entwurf zu speichern?", "¿Salir sin guardar el borrador local?", "Uscire senza salvare la bozza locale?", "Quitter sans enregistrer le brouillon local ?"],
    ["Cancelado. A janela continua aberta.", "Canceled. The window remains open.", "Abgebrochen. Das Fenster bleibt geöffnet.", "Cancelado. La ventana sigue abierta.", "Operazione annullata. La finestra rimane aperta.", "Annulé. La fenêtre reste ouverte."],
    ["Não concluído: {0}", "Not completed: {0}", "Nicht abgeschlossen: {0}", "No se ha completado: {0}", "Operazione non completata: {0}", "Opération non terminée : {0}"],
    ["Scape Local • abrir", "Scape Local • open", "Scape Local • öffnen", "Scape Local • abrir", "Scape Local • apri", "Scape Local • ouvrir"],
    ["Modo de simulação. O equipamento não será contactado.", "Simulation mode. The device will not be contacted.", "Simulationsmodus. Es wird keine Verbindung zum Gerät hergestellt.", "Modo de simulación. No se establecerá comunicación con el dispositivo.", "Modalità simulazione. Il dispositivo non verrà contattato.", "Mode simulation. Aucune communication avec le matériel."],
    ["Não foi possível registar a janela.", "Could not register the window.", "Das Fenster konnte nicht registriert werden.", "No se ha podido registrar la ventana.", "Impossibile registrare la finestra.", "Impossible d’enregistrer la fenêtre."],
    ["Não foi possível registar a pré-visualização.", "Could not register the preview.", "Die Vorschau konnte nicht registriert werden.", "No se ha podido registrar la vista previa.", "Impossibile registrare l’anteprima.", "Impossible d’enregistrer l’aperçu."],
    ["Scape Local • Configuração dos auscultadores", "Scape Local • Headset settings", "Scape Local • Headset-Einstellungen", "Scape Local • Ajustes de los auriculares", "Scape Local • Impostazioni delle cuffie", "Scape Local • Réglages du casque"],
    ["Não foi possível criar a janela principal.", "Could not create the main window.", "Das Hauptfenster konnte nicht erstellt werden.", "No se ha podido crear la ventana principal.", "Impossibile creare la finestra principale.", "Impossible de créer la fenêtre principale."],
    ["Inventário ainda não consultado.", "Inventory not yet checked.", "Geräteübersicht noch nicht abgerufen.", "Inventario aún no consultado.", "Inventario non ancora consultato.", "Inventaire pas encore consulté."],
    ["SCAPE LOCAL", "SCAPE LOCAL", "SCAPE LOCAL", "SCAPE LOCAL", "SCAPE LOCAL", "SCAPE LOCAL"],
    ["SIMULAÇÃO OFFLINE", "OFFLINE SIMULATION", "OFFLINE-SIMULATION", "SIMULACIÓN SIN CONEXIÓN", "SIMULAZIONE OFFLINE", "SIMULATION HORS LIGNE"],
    ["Explorar", "Explore", "Entdecken", "Explorar", "Esplora", "Explorer"],
    ["Perfil local", "Local profile", "Lokales Profil", "Perfil local", "Profilo locale", "Profil local"],
    ["Tema", "Theme", "Design", "Tema", "Tema", "Thème"],
    ["Idioma", "Language", "Sprache", "Idioma", "Lingua", "Langue"],
    ["Animações", "Animations", "Animationen", "Animaciones", "Animazioni", "Animations"],
    ["Animações locais", "Local animations", "Lokale Animationen", "Animaciones locales", "Animazioni locali", "Animations locales"],
    ["Movimento reduzido pelo Windows", "Motion reduced by Windows", "Bewegung durch Windows reduziert", "Movimiento reducido por Windows", "Movimento ridotto da Windows", "Animations réduites par Windows"],
    ["Alto contraste do Windows", "Windows high contrast", "Hoher Kontrast in Windows", "Alto contraste de Windows", "Contrasto elevato di Windows", "Contraste élevé de Windows"],
    ["Aparência atualizada (localmente).", "Appearance updated locally.", "Darstellung lokal aktualisiert.", "Apariencia actualizada localmente.", "Aspetto aggiornato localmente.", "Apparence mise à jour localement."],
    ["Idioma atualizado (localmente).", "Language updated locally.", "Sprache lokal aktualisiert.", "Idioma actualizado localmente.", "Lingua aggiornata localmente.", "Langue mise à jour localement."],
    ["Não foi possível guardar a aparência.", "Could not save appearance settings.", "Die Darstellungseinstellungen konnten nicht gespeichert werden.", "No se han podido guardar los ajustes de apariencia.", "Impossibile salvare le impostazioni dell’aspetto.", "Impossible d’enregistrer les paramètres d’apparence."],
    ["Sessão sem gravação", "Changes not saved", "Sitzung ohne Speicherung", "Sesión sin guardado", "Sessione senza salvataggio", "Session sans enregistrement"],
    ["Tema: {0} · Idioma: {1}", "Theme: {0} · Language: {1}", "Design: {0} · Sprache: {1}", "Tema: {0} · Idioma: {1}", "Tema: {0} · Lingua: {1}", "Thème : {0} · Langue : {1}"],
    ["Perfil local: {0}", "Local profile: {0}", "Lokales Profil: {0}", "Perfil local: {0}", "Profilo locale: {0}", "Profil local : {0}"],
    ["Visão geral do rascunho", "Draft overview", "Entwurfsübersicht", "Vista general del borrador", "Panoramica della bozza", "Aperçu du brouillon"],
    ["O teu som, à tua maneira.", "Your sound, your way.", "Dein Sound, dein Stil.", "Tu sonido, a tu manera.", "Il tuo suono, a modo tuo.", "Ton son, à ta façon."],
    ["Um universo de cor.", "A universe of color.", "Ein Universum voller Farben.", "Un universo de color.", "Un universo di colori.", "Un univers de couleurs."],
    ["Controla cada detalhe.", "Control every detail.", "Jedes Detail im Griff.", "Controla cada detalle.", "Controlla ogni dettaglio.", "Maîtrise chaque détail."],
    ["Aparência local · sem comandos físicos", "Local appearance · no device commands", "Lokale Darstellung · keine Gerätebefehle", "Apariencia local · sin comandos al dispositivo", "Aspetto locale · nessun comando al dispositivo", "Apparence locale · aucune commande au matériel"],
    ["Cores e curva do rascunho", "Draft colors and curve", "Farben und Kurve des Entwurfs", "Colores y curva del borrador", "Colori e curva della bozza", "Couleurs et courbe du brouillon"],
    ["Pré-visualização local", "Local preview", "Lokale Vorschau", "Vista previa local", "Anteprima locale", "Aperçu local"],
    ["12 LEDs · sem comunicação", "12 LEDs · no device communication", "12 LEDs · ohne Geräteverbindung", "12 LED · sin comunicación", "12 LED · nessuna comunicazione", "12 LED · sans communication"],
    ["Equalização", "Equalization", "Klangregelung", "Ecualización", "Equalizzazione", "Égalisation"],
    ["Posição EQ", "EQ slot", "EQ-Platz", "Posición EQ", "Posizione EQ", "Emplacement EQ"],
    ["Estado local", "Local status", "Lokaler Status", "Estado local", "Stato locale", "État local"],
    ["Rascunho", "Draft", "Entwurf", "Borrador", "Bozza", "Brouillon"],
    ["Sem ligação física", "No device connection", "Keine Geräteverbindung", "Sin conexión al dispositivo", "Nessun collegamento al dispositivo", "Aucune connexion au matériel"],
    ["Animação pausada", "Animation paused", "Animation pausiert", "Animación en pausa", "Animazione in pausa", "Animation en pause"],
    ["Resposta em frequência", "Frequency response", "Frequenzgang", "Respuesta en frecuencia", "Risposta in frequenza", "Réponse en fréquence"],
    ["Sem dados de EQ", "No EQ data", "Keine EQ-Daten", "Sin datos de EQ", "Nessun dato EQ", "Aucune donnée EQ"],
    ["Sem pré-visualização", "No preview", "Keine Vorschau", "Sin vista previa", "Nessuna anteprima", "Aucun aperçu"],
    ["Rascunho local", "Local draft", "Lokaler Entwurf", "Borrador local", "Bozza locale", "Brouillon local"],
    ["Bateria desconhecida", "Battery level unknown", "Akkustand unbekannt", "Nivel de batería desconocido", "Livello batteria sconosciuto", "Niveau de batterie inconnu"],
    ["Ligação desconhecida", "Connection unknown", "Verbindung unbekannt", "Conexión desconocida", "Connessione sconosciuta", "Connexion inconnue"],
    ["Perfil não selecionado.", "No profile selected.", "Kein Profil ausgewählt.", "Ningún perfil seleccionado.", "Nessun profilo selezionato.", "Aucun profil sélectionné."],
    ["Perfil de EQ ativo", "Active EQ profile", "Aktives EQ-Profil", "Perfil EQ activo", "Profilo EQ attivo", "Profil EQ actif"],
    ["Sem diferenças em relação ao perfil selecionado.", "No differences from the selected profile.", "Keine Unterschiede zum gewählten Profil.", "Sin diferencias respecto al perfil seleccionado.", "Nessuna differenza rispetto al profilo selezionato.", "Aucune différence avec le profil sélectionné."],
    ["Sem alterações para desfazer.", "No changes to undo.", "Keine Änderungen zum Rückgängigmachen.", "No hay cambios que deshacer.", "Nessuna modifica da annullare.", "Aucune modification à annuler."],
    ["Rascunhos locais anteriores (mais recente primeiro):", "Previous local drafts (newest first):", "Frühere lokale Entwürfe (neueste zuerst):", "Borradores locales anteriores (más recientes primero):", "Bozze locali precedenti (dalla più recente):", "Brouillons locaux précédents (du plus récent au plus ancien) :"],
    ["rascunho sem perfil-base", "draft without a base profile", "Entwurf ohne Basisprofil", "borrador sin perfil de base", "bozza senza profilo di base", "brouillon sans profil de base"],
    ["ligado", "on", "ein", "activado", "attivo", "activé"],
    ["desligado", "off", "aus", "desactivado", "disattivato", "désactivé"],
    ["RGB", "RGB", "RGB", "RGB", "RGB", "RGB"],
    ["Efeito RGB", "RGB effect", "RGB-Effekt", "Efecto RGB", "Effetto RGB", "Effet RGB"],
    ["Brilho RGB (%)", "RGB brightness (%)", "RGB-Helligkeit (%)", "Brillo RGB (%)", "Luminosità RGB (%)", "Luminosité RGB (%)"],
    ["Velocidade RGB", "RGB speed", "RGB-Geschwindigkeit", "Velocidad RGB", "Velocità RGB", "Vitesse RGB"],
    ["Paleta RGB", "RGB palette", "RGB-Palette", "Paleta RGB", "Tavolozza RGB", "Palette RGB"],
    ["Onda (subida/topo/descida/frequência)", "Wave (rise/hold/fall/frequency)", "Welle (Anstieg/Plateau/Abfall/Frequenz)", "Onda (subida/meseta/bajada/frecuencia)", "Onda (salita/apice/discesa/frequenza)", "Vague (montée/plateau/descente/fréquence)"],
    ["ausente", "absent", "nicht vorhanden", "ausente", "assente", "absent"],
    ["Retorno de voz", "Sidetone", "Mithörton", "Retorno de voz", "Ritorno della voce", "Retour voix"],
    ["Nível de retorno (%)", "Sidetone level (%)", "Mithörpegel (%)", "Nivel de retorno (%)", "Livello del ritorno (%)", "Niveau du retour (%)"],
    ["Cancelamento de ruído", "Noise cancellation", "Rauschunterdrückung", "Cancelación de ruido", "Cancellazione del rumore", "Réduction du bruit"],
    ["Sem diferenças.", "No differences.", "Keine Unterschiede.", "Sin diferencias.", "Nessuna differenza.", "Aucune différence."],
    ["recuperação, original protegido", "recovery, original protected", "Wiederherstellung, Original geschützt", "recuperación, original protegido", "ripristino, originale protetto", "récupération, original protégé"],
    ["biblioteca local com bloqueio exclusivo", "local library, exclusively locked", "lokale Bibliothek, exklusiv gesperrt", "biblioteca local con bloqueo exclusivo", "libreria locale con blocco esclusivo", "bibliothèque locale à verrouillage exclusif"],
    ["sessão de simulação", "simulation session", "Simulationssitzung", "sesión de simulación", "sessione di simulazione", "session de simulation"],
    ["ligação autorizada; alterações apenas confirmadas", "authorized connection; confirmed changes only", "Verbindung autorisiert; nur bestätigte Änderungen", "conexión autorizada; solo cambios confirmados", "collegamento autorizzato; solo modifiche confermate", "connexion autorisée ; modifications confirmées uniquement"],
    ["simulação, zero relatórios físicos", "simulation, zero physical reports", "Simulation, keine physischen Reports", "simulación, cero informes físicos", "simulazione, zero report fisici", "simulation, aucun rapport physique"],
    ["Sem serial, endereço Bluetooth, caminhos, nomes de executáveis nem conteúdo de áudio.", "No serial number, Bluetooth address, paths, executable names or audio content.", "Keine Seriennummer, Bluetooth-Adresse, Pfade, Programmnamen oder Audioinhalte.", "Sin número de serie, dirección Bluetooth, rutas, nombres de ejecutables ni contenido de audio.", "Nessun numero di serie, indirizzo Bluetooth, percorso, nome di eseguibile o contenuto audio.", "Aucun numéro de série, adresse Bluetooth, chemin, nom d’exécutable ni contenu audio."],
    ["Backend físico não validado neste PC.", "Device backend not validated on this PC.", "Die Geräteanbindung wurde auf diesem PC nicht validiert.", "La comunicación física no se ha validado en este equipo.", "Il backend fisico non è stato convalidato su questo PC.", "La communication matérielle n’a pas été validée sur ce PC."],
    ["sim", "yes", "ja", "sí", "sì", "oui"],
    ["não", "no", "nein", "no", "no", "non"],
    ["Alterações locais: {0}", "Local changes: {0}", "Lokale Änderungen: {0}", "Cambios locales: {0}", "Modifiche locali: {0}", "Modifications locales : {0}"],
    ["{0}. {1} (base: {2}): {3}", "{0}. {1} (base: {2}): {3}", "{0}. {1} (Basis: {2}): {3}", "{0}. {1} (base: {2}): {3}", "{0}. {1} (base: {2}): {3}", "{0}. {1} (base : {2}) : {3}"],
    ["EQ {0} · nome", "EQ {0} · name", "EQ {0} · Name", "EQ {0} · nombre", "EQ {0} · nome", "EQ {0} · nom"],
    ["EQ {0} · banda {1}: {2} → {3}", "EQ {0} · band {1}: {2} → {3}", "EQ {0} · Band {1}: {2} → {3}", "EQ {0} · banda {1}: {2} → {3}", "EQ {0} · banda {1}: {2} → {3}", "EQ {0} · bande {1} : {2} → {3}"],
    ["Regra {0}: perfil local {1} (sem enviar aos auscultadores).", "Rule {0}: local profile {1} (not sent to the headset).", "Regel {0}: lokales Profil {1} (nicht an das Headset gesendet).", "Regla {0}: perfil local {1} (sin enviar a los auriculares).", "Regola {0}: profilo locale {1} (senza invio alle cuffie).", "Règle {0} : profil local {1} (aucun envoi au casque)."],
    ["Modo: {0}", "Mode: {0}", "Modus: {0}", "Modo: {0}", "Modalità: {0}", "Mode : {0}"],
    ["Armazenamento: {0}", "Storage: {0}", "Speicher: {0}", "Almacenamiento: {0}", "Archiviazione: {0}", "Stockage : {0}"],
    ["Operações simuladas: {0}", "Simulated operations: {0}", "Simulierte Vorgänge: {0}", "Operaciones simuladas: {0}", "Operazioni simulate: {0}", "Opérations simulées : {0}"],
    ["Bateria conhecida: {0}", "Battery level known: {0}", "Akkustand bekannt: {0}", "Nivel de batería conocido: {0}", "Livello batteria noto: {0}", "Niveau de batterie connu : {0}"],
    ["RGB: plano validado.", "RGB: plan validated.", "RGB: Plan validiert.", "RGB: plan validado.", "RGB: piano convalidato.", "RGB : plan validé."],
    ["RGB: apenas pré-visualização deste efeito.", "RGB: preview only for this effect.", "RGB: Dieser Effekt ist nur als Vorschau verfügbar.", "RGB: este efecto solo está disponible en vista previa.", "RGB: solo anteprima per questo effetto.", "RGB : cet effet est disponible en aperçu uniquement."],
    ["Simulação concluída: EQ e definições locais validados. {0} Microfone: valores locais, estado físico desconhecido. Nenhum comando foi enviado.", "Simulation complete: EQ and local settings validated. {0} Microphone: local values, actual state unknown. No commands were sent.", "Simulation abgeschlossen: EQ und lokale Einstellungen validiert. {0} Mikrofon: lokale Werte, tatsächlicher Zustand unbekannt. Es wurden keine Befehle gesendet.", "Simulación completada: EQ y ajustes locales validados. {0} Micrófono: valores locales, estado físico desconocido. No se ha enviado ningún comando.", "Simulazione completata: EQ e impostazioni locali convalidati. {0} Microfono: valori locali, stato fisico sconosciuto. Nessun comando inviato.", "Simulation terminée : EQ et réglages locaux validés. {0} Micro : valeurs locales, état physique inconnu. Aucune commande envoyée."],
    ["Perfis: {0} | regras: {1} | histórico: {2}", "Profiles: {0} | rules: {1} | history: {2}", "Profile: {0} | Regeln: {1} | Verlauf: {2}", "Perfiles: {0} | reglas: {1} | historial: {2}", "Profili: {0} | regole: {1} | cronologia: {2}", "Profils : {0} | règles : {1} | historique : {2}"],
    ["TESTE SINTÉTICO • ", "SIMULATED TEST • ", "SIMULIERTER TEST • ", "PRUEBA SIMULADA • ", "TEST SIMULATO • ", "TEST SIMULÉ • "],
    ["O perfil de EQ deve estar entre 1 e 3.", "The EQ profile must be between 1 and 3.", "Das EQ-Profil muss zwischen 1 und 3 liegen.", "El perfil EQ debe estar entre 1 y 3.", "Il profilo EQ deve essere compreso tra 1 e 3.", "Le profil EQ doit être compris entre 1 et 3."],
    ["Versão de configuração não suportada.", "Unsupported configuration version.", "Nicht unterstützte Konfigurationsversion.", "Versión de configuración no compatible.", "Versione della configurazione non supportata.", "Version de configuration non prise en charge."],
    ["Lista de perfis inválida.", "Invalid profile list.", "Ungültige Profilliste.", "Lista de perfiles no válida.", "Elenco dei profili non valido.", "Liste de profils non valide."],
    ["Nomes de perfil duplicados.", "Duplicate profile names.", "Doppelte Profilnamen.", "Nombres de perfil duplicados.", "Nomi dei profili duplicati.", "Noms de profils en double."],
    ["Demasiadas regras.", "Too many rules.", "Zu viele Regeln.", "Demasiadas reglas.", "Troppe regole.", "Trop de règles."],
    ["Regra inválida ou duplicada.", "Invalid or duplicate rule.", "Ungültige oder doppelte Regel.", "Regla no válida o duplicada.", "Regola non valida o duplicata.", "Règle non valide ou en double."],
    ["Limiares de bateria inválidos.", "Invalid battery thresholds.", "Ungültige Akkuschwellen.", "Umbrales de batería no válidos.", "Soglie della batteria non valide.", "Seuils de batterie non valides."],
    ["Histórico demasiado longo.", "History is too long.", "Verlauf zu lang.", "El historial es demasiado largo.", "Cronologia troppo lunga.", "Historique trop long."],
    ["Histórico com referências de perfil inconsistentes.", "Inconsistent profile references in history.", "Inkonsistente Profilverweise im Verlauf.", "Referencias de perfil incoherentes en el historial.", "Riferimenti ai profili incoerenti nella cronologia.", "Références de profils incohérentes dans l’historique."],
    ["Histórico associado a perfil inexistente.", "History references a missing profile.", "Der Verlauf verweist auf ein fehlendes Profil.", "El historial hace referencia a un perfil inexistente.", "La cronologia fa riferimento a un profilo inesistente.", "L’historique fait référence à un profil introuvable."],
    ["O ficheiro de configuração não é um ficheiro normal.", "The configuration file is not a regular file.", "Die Konfigurationsdatei ist keine reguläre Datei.", "El archivo de configuración no es un archivo normal.", "Il file di configurazione non è un file normale.", "Le fichier de configuration n’est pas un fichier ordinaire."],
    ["Sessão de recuperação: configuração local inválida ou ilegível. O original foi preservado; as alterações desta sessão não são persistidas. Podes exportar uma cópia para outro ficheiro.", "Recovery session: local configuration invalid or unreadable. The original was preserved; changes in this session are not saved. You can export a copy to another file.", "Wiederherstellungssitzung: Lokale Konfiguration ungültig oder unlesbar. Das Original bleibt erhalten; Änderungen dieser Sitzung werden nicht gespeichert. Eine Kopie lässt sich in eine andere Datei exportieren.", "Sesión de recuperación: configuración local no válida o ilegible. Se ha conservado el original; no se guardan los cambios de esta sesión. Puedes exportar una copia a otro archivo.", "Sessione di ripristino: configurazione locale non valida o illeggibile. L’originale è stato conservato; le modifiche della sessione non vengono salvate. Puoi esportare una copia in un altro file.", "Session de récupération : configuration locale non valide ou illisible. L’original est préservé ; les modifications de cette session ne sont pas enregistrées. Tu peux exporter une copie dans un autre fichier."],
    ["Perfil inexistente.", "Profile not found.", "Profil nicht gefunden.", "Perfil no encontrado.", "Profilo non trovato.", "Profil introuvable."],
    ["Já existe outro perfil com esse nome. Confirma a sua substituição.", "Another profile has this name. Confirm replacement.", "Ein anderes Profil trägt diesen Namen. Bitte bestätige das Ersetzen.", "Ya existe otro perfil con ese nombre. Confirma la sustitución.", "Un altro profilo ha questo nome. Conferma la sostituzione.", "Un autre profil porte ce nom. Confirme son remplacement."],
    ["Limite de perfis atingido.", "Profile limit reached.", "Profillimit erreicht.", "Límite de perfiles alcanzado.", "Limite di profili raggiunto.", "Limite de profils atteinte."],
    ["Já existe um perfil com esse nome.", "A profile with this name already exists.", "Ein Profil mit diesem Namen ist bereits vorhanden.", "Ya existe un perfil con ese nombre.", "Esiste già un profilo con questo nome.", "Un profil porte déjà ce nom."],
    ["Não podes eliminar o último perfil.", "You cannot delete the last profile.", "Das letzte Profil lässt sich nicht löschen.", "No puedes eliminar el último perfil.", "Non puoi eliminare l’ultimo profilo.", "Tu ne peux pas supprimer le dernier profil."],
    ["Remove as regras associadas antes de apagar este perfil.", "Remove linked rules before deleting this profile.", "Entferne vor dem Löschen des Profils die zugehörigen Regeln.", "Quita las reglas asociadas antes de eliminar este perfil.", "Rimuovi le regole associate prima di eliminare questo profilo.", "Supprime les règles associées avant de supprimer ce profil."],
    ["Não há alterações para desfazer.", "There are no changes to undo.", "Es gibt keine Änderungen zum Rückgängigmachen.", "No hay cambios que deshacer.", "Non ci sono modifiche da annullare.", "Il n’y a aucune modification à annuler."],
    ["Primeiro perfil inexistente.", "First profile not found.", "Erstes Profil nicht gefunden.", "Primer perfil no encontrado.", "Primo profilo non trovato.", "Premier profil introuvable."],
    ["Segundo perfil inexistente.", "Second profile not found.", "Zweites Profil nicht gefunden.", "Segundo perfil no encontrado.", "Secondo profilo non trovato.", "Deuxième profil introuvable."],
    ["Escolhe um destino diferente da configuração local e do ficheiro de bloqueio.", "Choose a destination other than the local configuration or lock file.", "Wähle ein anderes Ziel als die lokale Konfigurations- oder Sperrdatei.", "Elige un destino distinto del archivo de configuración local y del archivo de bloqueo.", "Scegli una destinazione diversa dal file di configurazione locale e dal file di blocco.", "Choisis une destination différente du fichier de configuration locale et du fichier de verrouillage."],
    ["Nome de executável inválido.", "Invalid executable name.", "Ungültiger Programmdateiname.", "Nombre de ejecutable no válido.", "Nome di eseguibile non valido.", "Nom d’exécutable non valide."],
    ["Perfil da regra inexistente.", "Rule profile not found.", "Profil der Regel nicht gefunden.", "Perfil de la regla no encontrado.", "Profilo della regola non trovato.", "Profil de la règle introuvable."],
    ["Limite de regras atingido.", "Rule limit reached.", "Regellimit erreicht.", "Límite de reglas alcanzado.", "Limite di regole raggiunto.", "Limite de règles atteinte."],
    ["Regra inexistente.", "Rule not found.", "Regel nicht gefunden.", "Regla no encontrada.", "Regola non trovata.", "Règle introuvable."],
    ["Armazenamento não configurado nesta sessão de teste.", "Storage is not configured in this test session.", "Für diese Testsitzung ist kein Speicher konfiguriert.", "El almacenamiento no está configurado en esta sesión de prueba.", "L’archiviazione non è configurata per questa sessione di test.", "Le stockage n’est pas configuré dans cette session de test."],
    ["A troca automática altera apenas o perfil local.", "Automatic switching changes only the local profile.", "Der automatische Wechsel ändert nur das lokale Profil.", "El cambio automático solo modifica el perfil local.", "Il cambio automatico modifica solo il profilo locale.", "Le changement automatique modifie uniquement le profil local."],
    ["A comunicação física está bloqueada nesta compilação de simulação.", "Device communication is blocked in this simulation build.", "Die Gerätekommunikation ist in dieser Simulationsversion gesperrt.", "La comunicación física está bloqueada en esta versión de simulación.", "La comunicazione fisica è bloccata in questa versione di simulazione.", "La communication matérielle est bloquée dans cette version de simulation."],
    ["Nome inválido (1 a 80 caracteres, sem espaços nas extremidades nem caracteres de controlo).", "Invalid name (1–80 characters, no leading or trailing spaces or control characters).", "Ungültiger Name (1–80 Zeichen, keine Leerzeichen am Rand oder Steuerzeichen).", "Nombre no válido (1–80 caracteres, sin espacios en los extremos ni caracteres de control).", "Nome non valido (1–80 caratteri, senza spazi alle estremità né caratteri di controllo).", "Nom non valide (1 à 80 caractères, sans espaces aux extrémités ni caractères de contrôle)."],
    ["Nome inválido.", "Invalid name.", "Ungültiger Name.", "Nombre no válido.", "Nome non valido.", "Nom non valide."],
    ["Usa apenas o nome exato de um executável, por exemplo jogo.exe.", "Use only the exact executable name, for example jogo.exe.", "Verwende nur den genauen Namen der Programmdatei, etwa jogo.exe.", "Usa solo el nombre exacto de un ejecutable, por ejemplo jogo.exe.", "Usa solo il nome esatto dell’eseguibile, per esempio jogo.exe.", "Utilise uniquement le nom exact de l’exécutable, par exemple jogo.exe."],
    ["O ficheiro de bloqueio existente não é válido; não foi alterado.", "The existing lock file is invalid and has not been changed.", "Die vorhandene Sperrdatei ist ungültig und wurde nicht geändert.", "El archivo de bloqueo existente no es válido y no se ha modificado.", "Il file di blocco esistente non è valido e non è stato modificato.", "Le fichier de verrouillage existant n’est pas valide et n’a pas été modifié."],
    ["O ficheiro de bloqueio não é válido.", "The lock file is invalid.", "Die Sperrdatei ist ungültig.", "El archivo de bloqueo no es válido.", "Il file di blocco non è valido.", "Le fichier de verrouillage n’est pas valide."],
    ["Seleciona um ficheiro normal, não uma ligação ou diretório.", "Select a regular file, not a link or directory.", "Wähle eine reguläre Datei, keinen Link und kein Verzeichnis.", "Selecciona un archivo normal, no un enlace ni una carpeta.", "Seleziona un file normale, non un collegamento o una cartella.", "Sélectionne un fichier ordinaire, pas un lien ni un dossier."],
    ["Ficheiro de configuração demasiado grande.", "The configuration file is too large.", "Die Konfigurationsdatei ist zu groß.", "El archivo de configuración es demasiado grande.", "Il file di configurazione è troppo grande.", "Le fichier de configuration est trop volumineux."],
    ["Ficheiro inválido.", "Invalid file.", "Ungültige Datei.", "Archivo no válido.", "File non valido.", "Fichier non valide."],
    ["O destino não é um ficheiro normal.", "The destination is not a regular file.", "Das Ziel ist keine reguläre Datei.", "El destino no es un archivo normal.", "La destinazione non è un file normale.", "La destination n’est pas un fichier ordinaire."],
    ["Configuração demasiado grande.", "Configuration too large.", "Konfiguration zu groß.", "Configuración demasiado grande.", "Configurazione troppo grande.", "Configuration trop volumineuse."],
    ["Destino inválido.", "Invalid destination.", "Ungültiges Ziel.", "Destino no válido.", "Destinazione non valida.", "Destination non valide."],
    ["Não foi possível localizar a aplicação: {0}", "Could not locate the app: {0}", "Anwendung nicht gefunden: {0}", "No se ha podido localizar la aplicación: {0}", "Impossibile trovare l’applicazione: {0}", "Impossible de localiser l’application : {0}"],
    ["Não foi possível verificar a configuração: {0}", "Could not verify the configuration: {0}", "Konfiguration konnte nicht geprüft werden: {0}", "No se ha podido comprobar la configuración: {0}", "Impossibile verificare la configurazione: {0}", "Impossible de vérifier la configuration : {0}"],
    ["Não foi possível bloquear a configuração local (pode estar aberta noutra instância): {0}", "Could not lock the local configuration (it may be open in another instance): {0}", "Lokale Konfiguration konnte nicht gesperrt werden (möglicherweise in einer anderen Instanz geöffnet): {0}", "No se ha podido bloquear la configuración local (puede estar abierta en otra instancia): {0}", "Impossibile bloccare la configurazione locale (potrebbe essere aperta in un’altra istanza): {0}", "Impossible de verrouiller la configuration locale (elle est peut-être ouverte dans une autre instance) : {0}"],
    ["Não foi possível verificar o ficheiro: {0}", "Could not verify the file: {0}", "Datei konnte nicht geprüft werden: {0}", "No se ha podido comprobar el archivo: {0}", "Impossibile verificare il file: {0}", "Impossible de vérifier le fichier : {0}"],
    ["Não foi possível abrir o ficheiro: {0}", "Could not open the file: {0}", "Datei konnte nicht geöffnet werden: {0}", "No se ha podido abrir el archivo: {0}", "Impossibile aprire il file: {0}", "Impossible d’ouvrir le fichier : {0}"],
    ["Formato inválido: {0}", "Invalid format: {0}", "Ungültiges Format: {0}", "Formato no válido: {0}", "Formato non valido: {0}", "Format non valide : {0}"],
    ["{0} (erro Windows {1})", "{0} (Windows error {1})", "{0} (Windows-Fehler {1})", "{0} (error de Windows {1})", "{0} (errore Windows {1})", "{0} (erreur Windows {1})"],
    ["Adaptador Fractal Scape detetado; ligação sem fios por confirmar", "Fractal Scape adapter detected; wireless connection unconfirmed", "Fractal Scape-Adapter erkannt; Funkverbindung unbestätigt", "Adaptador Fractal Scape detectado; conexión inalámbrica sin confirmar", "Adattatore Fractal Scape rilevato; connessione wireless da confermare", "Adaptateur Fractal Scape détecté ; connexion sans fil non confirmée"],
    ["Fractal Scape USB detetado; estado do dispositivo por confirmar", "Fractal Scape USB detected; device state unconfirmed", "Fractal Scape USB erkannt; Gerätezustand unbestätigt", "Fractal Scape USB detectado; estado del dispositivo sin confirmar", "Fractal Scape USB rilevato; stato del dispositivo da confermare", "Fractal Scape USB détecté ; état du matériel non confirmé"],
    ["Atalho inválido: apenas Ctrl+Alt+L para mostrar/ocultar", "Invalid shortcut: use only Ctrl+Alt+L to show/hide", "Ungültiges Kürzel: nur Strg+Alt+L zum Ein-/Ausblenden", "Atajo no válido: solo Ctrl+Alt+L para mostrar u ocultar", "Scorciatoia non valida: usa solo Ctrl+Alt+L per mostrare o nascondere", "Raccourci non valide : uniquement Ctrl+Alt+L pour afficher ou masquer"],
    ["Atalho só pode ser associado à janela desta aplicação", "The shortcut can only be bound to this app’s window", "Das Kürzel lässt sich nur an das Fenster dieser Anwendung binden", "El atajo solo se puede asociar a la ventana de esta aplicación", "La scorciatoia può essere associata solo alla finestra di questa app", "Le raccourci ne peut être associé qu’à la fenêtre de cette application"],
    ["Atalhos globais disponíveis apenas no Windows", "Global shortcuts are available on Windows only", "Globale Kürzel sind nur unter Windows verfügbar", "Los atajos globales solo están disponibles en Windows", "Le scorciatoie globali sono disponibili solo in Windows", "Les raccourcis globaux ne sont disponibles que sous Windows"],
    ["Formato de metadados USB inesperado", "Unexpected USB metadata format", "Unerwartetes USB-Metadatenformat", "Formato de metadatos USB inesperado", "Formato dei metadati USB imprevisto", "Format de métadonnées USB inattendu"],
    ["Inventário USB demasiado extenso", "USB inventory is too large", "USB-Geräteliste zu lang", "El inventario USB es demasiado extenso", "Inventario USB troppo esteso", "Inventaire USB trop volumineux"],
    ["Inventário USB disponível apenas no Windows", "USB inventory is available on Windows only", "USB-Geräteübersicht nur unter Windows verfügbar", "El inventario USB solo está disponible en Windows", "L’inventario USB è disponibile solo in Windows", "L’inventaire USB n’est disponible que sous Windows"],
    ["Inventário USB incompleto", "Incomplete USB inventory", "USB-Geräteübersicht unvollständig", "Inventario USB incompleto", "Inventario USB incompleto", "Inventaire USB incomplet"],
    ["Limite de bateria ou histerese inválidos", "Invalid battery threshold or hysteresis", "Ungültiger Akkuschwellenwert oder Hysteresewert", "Umbral de batería o histéresis no válidos", "Soglia di batteria o isteresi non valida", "Seuil de batterie ou hystérésis non valide"],
    ["Metadados USB de dimensão inesperada", "Unexpected USB metadata size", "Unerwartete Größe der USB-Metadaten", "Tamaño de metadatos USB inesperado", "Dimensione dei metadati USB imprevista", "Taille de métadonnées USB inattendue"],
    ["Não foi possível ativar o atalho", "Could not enable the shortcut", "Tastenkürzel konnte nicht aktiviert werden", "No se ha podido activar el atajo", "Impossibile attivare la scorciatoia", "Impossible d’activer le raccourci"],
    ["Não foi possível enumerar os dispositivos USB", "Could not enumerate USB devices", "USB-Geräte konnten nicht aufgelistet werden", "No se han podido enumerar los dispositivos USB", "Impossibile elencare i dispositivi USB", "Impossible de répertorier les appareils USB"],
    ["Não foi possível ler o inventário USB", "Could not read the USB inventory", "USB-Geräteübersicht konnte nicht gelesen werden", "No se ha podido leer el inventario USB", "Impossibile leggere l’inventario USB", "Impossible de lire l’inventaire USB"],
    ["Não foi possível ler os identificadores de produto USB", "Could not read USB product identifiers", "USB-Produktkennungen konnten nicht gelesen werden", "No se han podido leer los identificadores de producto USB", "Impossibile leggere gli identificatori di prodotto USB", "Impossible de lire les identifiants de produit USB"],
    ["A cor deve ter seis dígitos hexadecimais (RRGGBB).", "Enter six hexadecimal digits for the color (RRGGBB).", "Gib die Farbe mit sechs Hexadezimalstellen an (RRGGBB).", "Introduce seis dígitos hexadecimales para el color (RRGGBB).", "Inserisci sei cifre esadecimali per il colore (RRGGBB).", "Saisis six chiffres hexadécimaux pour la couleur (RRGGBB)."],
    ["A onda admite 0–25 LEDs por secção e frequência entre 0 e 100.", "The wave supports 0–25 LEDs per section and a frequency of 0–100.", "Die Welle erlaubt 0–25 LEDs je Abschnitt und eine Frequenz von 0 bis 100.", "La onda admite de 0 a 25 LED por sección y una frecuencia entre 0 y 100.", "L’onda ammette 0–25 LED per sezione e una frequenza tra 0 e 100.", "La vague accepte 0 à 25 LED par section et une fréquence de 0 à 100."],
    ["A onda necessita de pelo menos uma secção não nula.", "At least one wave section must be nonzero.", "Mindestens ein Wellenabschnitt muss größer als null sein.", "Al menos una sección de la onda debe ser distinta de cero.", "Almeno una sezione dell’onda deve essere diversa da zero.", "Au moins une section de la vague doit être non nulle."],
    ["A velocidade e o brilho têm de estar entre 0 e 100%.", "Speed and brightness must be between 0 and 100%.", "Geschwindigkeit und Helligkeit müssen zwischen 0 und 100 % liegen.", "La velocidad y el brillo deben estar entre el 0 y el 100 %.", "Velocità e luminosità devono essere comprese tra 0 e 100%.", "La vitesse et la luminosité doivent être comprises entre 0 et 100 %."],
    ["Cor inválida.", "Invalid color.", "Ungültige Farbe.", "Color no válido.", "Colore non valido.", "Couleur non valide."],
    ["Efeito demasiado grande.", "Effect is too large.", "Effekt zu groß.", "El efecto es demasiado grande.", "Effetto troppo grande.", "Effet trop volumineux."],
    ["Demasiados fotogramas.", "Too many frames.", "Zu viele Einzelbilder.", "Demasiados fotogramas.", "Troppi fotogrammi.", "Trop d’images."],
    ["Frequência RGB inválida.", "Invalid RGB frequency.", "Ungültige RGB-Frequenz.", "Frecuencia RGB no válida.", "Frequenza RGB non valida.", "Fréquence RGB non valide."],
    ["O efeito requer exatamente {0} cores.", "This effect requires exactly {0} colors.", "Der Effekt benötigt genau {0} Farben.", "El efecto requiere exactamente {0} colores.", "L’effetto richiede esattamente {0} colori.", "Cet effet nécessite exactement {0} couleurs."],
    ["O modo RGB guardado não corresponde a um efeito compatível.", "The saved RGB mode does not match a supported effect.", "Der gespeicherte RGB-Modus entspricht keinem unterstützten Effekt.", "El modo RGB guardado no corresponde a ningún efecto compatible.", "La modalità RGB salvata non corrisponde a un effetto supportato.", "Le mode RGB enregistré ne correspond à aucun effet géré."],
    ["O tempo de previsão tem de ser finito e não negativo.", "Preview time must be finite and nonnegative.", "Die Vorschauzeit muss endlich und nicht negativ sein.", "El tiempo de vista previa debe ser finito y no negativo.", "Il tempo di anteprima deve essere finito e non negativo.", "La durée de l’aperçu doit être finie et positive ou nulle."],
    ["Um perfil de EQ dos auscultadores admite até cinco bandas.", "A headphone EQ profile supports at most five bands", "Ein Headset-EQ-Profil unterstützt höchstens fünf Bänder.", "Un perfil EQ de los auriculares admite hasta cinco bandas.", "Un profilo EQ per le cuffie supporta al massimo cinque bande.", "Un profil EQ du casque accepte au maximum cinq bandes."],
    ["A frequência da banda deve estar entre 20 e 20 000 Hz.", "Band frequency must be within 20–20000 Hz", "Die Bandfrequenz muss zwischen 20 und 20.000 Hz liegen.", "La frecuencia de la banda debe estar entre 20 y 20 000 Hz.", "La frequenza della banda deve essere tra 20 e 20.000 Hz.", "La fréquence de la bande doit être comprise entre 20 et 20 000 Hz."],
    ["O ganho da banda deve ser finito e estar entre −10 e +10 dB.", "Band gain must be finite and within ±10 dB", "Die Bandverstärkung muss endlich sein und zwischen −10 und +10 dB liegen.", "La ganancia de la banda debe ser finita y estar entre −10 y +10 dB.", "Il guadagno della banda deve essere finito e compreso tra −10 e +10 dB.", "Le gain de la bande doit être fini et compris entre −10 et +10 dB."],
    ["O fator Q da banda deve ser finito e estar entre 0,5 e 10.", "Band Q must be finite and within 0.5–10", "Der Q-Faktor muss endlich sein und zwischen 0,5 und 10 liegen.", "El factor Q debe ser finito y estar entre 0,5 y 10.", "Il fattore Q deve essere finito e compreso tra 0,5 e 10.", "Le facteur Q doit être fini et compris entre 0,5 et 10."],
    ["A curva de EQ não tem um valor finito.", "EQ preview is not finite", "Die EQ-Vorschau enthält einen nicht endlichen Wert.", "La vista previa de EQ contiene un valor no finito.", "L’anteprima EQ contiene un valore non finito.", "L’aperçu EQ contient une valeur non finie."],
    ["A soma de verificação do código EQ não corresponde.", "EQ share code checksum mismatch", "Die Prüfsumme des EQ-Freigabecodes stimmt nicht.", "La suma de comprobación del código EQ no coincide.", "Il checksum del codice EQ non corrisponde.", "La somme de contrôle du code EQ ne correspond pas."],
    ["O código EQ excede o comprimento máximo suportado.", "EQ share code exceeds supported maximum length", "Der EQ-Freigabecode überschreitet die maximale Länge.", "El código EQ supera la longitud máxima admitida.", "Il codice EQ supera la lunghezza massima supportata.", "Le code EQ dépasse la longueur maximale prise en charge."],
    ["Comprimento ou número de bandas do código EQ incorreto.", "EQ share code has the wrong length or band count", "Länge oder Bandanzahl des EQ-Freigabecodes ist ungültig.", "La longitud o el número de bandas del código EQ es incorrecto.", "La lunghezza o il numero di bande del codice EQ è errato.", "La longueur ou le nombre de bandes du code EQ est incorrect."],
    ["Código EQ em Base64 inválido.", "Invalid Base64 EQ share code", "Ungültiger Base64-EQ-Freigabecode.", "Código EQ en Base64 no válido.", "Codice EQ Base64 non valido.", "Code EQ en Base64 non valide."],
    ["O identificador do perfil de EQ contém um caráter de controlo inválido.", "Invalid control character in EQ preset identifier", "Das EQ-Preset-Kennzeichen enthält ein ungültiges Steuerzeichen.", "El identificador del preajuste de EQ contiene un carácter de control no válido.", "L’identificatore del preset EQ contiene un carattere di controllo non valido.", "L’identifiant du préréglage EQ contient un caractère de contrôle non valide."],
    ["Coeficientes de EQ inválidos.", "Invalid EQ coefficients", "Ungültige EQ-Koeffizienten.", "Coeficientes de EQ no válidos.", "Coefficienti EQ non validi.", "Coefficients EQ non valides."],
    ["O identificador de perfil deve ter entre 1 e 54 bytes ASCII imprimíveis.", "Preset identifier must contain 1–54 printable ASCII bytes", "Eine Preset-Kennung muss 1–54 druckbare ASCII-Bytes enthalten.", "El identificador del preajuste debe contener entre 1 y 54 bytes ASCII imprimibles.", "L’identificatore del preset deve contenere da 1 a 54 byte ASCII stampabili.", "L’identifiant du préréglage doit contenir 1 à 54 octets ASCII imprimables."],
    ["A frequência da pré-visualização deve ser finita e estar entre 0 e 20 000 Hz.", "Preview frequency must be finite and within 0–20000 Hz", "Die Vorschaufrequenz muss endlich sein und zwischen 0 und 20.000 Hz liegen.", "La frecuencia de la vista previa debe ser finita y estar entre 0 y 20 000 Hz.", "La frequenza di anteprima deve essere finita e compresa tra 0 e 20.000 Hz.", "La fréquence de l’aperçu doit être finie et comprise entre 0 et 20 000 Hz."],
    ["Indica um nome de perfil não vazio (até 128 bytes UTF-8).", "Provide a non-empty profile name (up to 128 UTF-8 bytes)", "Gib einen nicht leeren Profilnamen ein (maximal 128 UTF-8-Bytes).", "Introduce un nombre de perfil no vacío (hasta 128 bytes UTF-8).", "Inserisci un nome di profilo non vuoto (fino a 128 byte UTF-8).", "Saisis un nom de profil non vide (128 octets UTF-8 au maximum)."],
    ["Versão do código EQ não suportada ou cabeçalho incompleto.", "Unsupported EQ share code version or truncated header", "Nicht unterstützte EQ-Code-Version oder unvollständiger Header.", "Versión del código EQ no compatible o cabecera incompleta.", "Versione del codice EQ non supportata o intestazione incompleta.", "Version du code EQ non prise en charge ou en-tête incomplet."],
    ["Dados reservados não suportados no código EQ.", "Unsupported reserved data in EQ share code", "Nicht unterstützte reservierte Daten im EQ-Freigabecode.", "Datos reservados no compatibles en el código EQ.", "Dati riservati non supportati nel codice EQ.", "Données réservées non prises en charge dans le code EQ."],
    ["Tipo de filtro EQ não suportado: {0}.", "Unsupported headphone EQ filter type {0}", "Nicht unterstützter Headset-EQ-Filtertyp: {0}.", "Tipo de filtro EQ no compatible: {0}.", "Tipo di filtro EQ non supportato: {0}.", "Type de filtre EQ non pris en charge : {0}."],
    ["O retorno de voz deve estar entre 0 e 100%, em passos de 10%.", "Sidetone must be between 0 and 100% in steps of 10%.", "Der Mithörpegel muss zwischen 0 und 100 % liegen, in Schritten von 10 %.", "El retorno de voz debe estar entre el 0 y el 100 %, en pasos del 10 %.", "Il ritorno della voce deve essere tra 0 e 100%, a incrementi del 10%.", "Le retour voix doit être compris entre 0 et 100 %, par pas de 10 %."],
    ["Ativa o retorno de voz antes de alterar o nível guardado.", "Enable sidetone before changing its stored level.", "Aktiviere den Mithörton, bevor du den gespeicherten Pegel änderst.", "Activa el retorno de voz antes de cambiar el nivel guardado.", "Attiva il ritorno della voce prima di modificare il livello salvato.", "Active le retour voix avant de modifier le niveau enregistré."],
    ["Formato do efeito RGB não reconhecido.", "Unrecognized RGB effect format.", "Unbekanntes RGB-Effektformat.", "Formato del efecto RGB no reconocido.", "Formato dell’effetto RGB non riconosciuto.", "Format d’effet RGB non reconnu."],
    ["Sem ligação real.", "No live connection.", "Keine Geräteverbindung.", "Sin conexión real.", "Nessun collegamento reale.", "Aucune connexion réelle."],
    ["Consulta real não autorizada nesta compilação.", "Device queries are not authorized in this build.", "Geräteabfragen sind in dieser Version nicht freigegeben.", "Las consultas al dispositivo no están autorizadas en esta versión.", "Le interrogazioni del dispositivo non sono autorizzate in questa versione.", "Les requêtes au matériel ne sont pas autorisées dans cette version."],
    ["Alteração real não autorizada nesta compilação.", "Device changes are not authorized in this build.", "Geräteänderungen sind in dieser Version nicht freigegeben.", "Los cambios en el dispositivo no están autorizados en esta versión.", "Le modifiche al dispositivo non sono autorizzate in questa versione.", "Les modifications du matériel ne sont pas autorisées dans cette version."],
    ["Foram encontrados {0} dispositivos compatíveis; ligação recusada por ambiguidade ou ausência.", "Found {0} compatible devices; connection refused because the match is ambiguous or missing.", "{0} kompatible Geräte gefunden; Verbindung wegen mehrdeutiger oder fehlender Zuordnung abgelehnt.", "Se han encontrado {0} dispositivos compatibles; conexión rechazada por ambigüedad o ausencia.", "Trovati {0} dispositivi compatibili; collegamento rifiutato per ambiguità o assenza.", "{0} appareils compatibles trouvés ; connexion refusée, correspondance ambiguë ou absente."],
    ["Ligação real autorizada; estado consultado, sem alteração de definições.", "Device connection authorized; status read without changing settings.", "Geräteverbindung autorisiert; Status ohne Einstellungsänderung gelesen.", "Conexión real autorizada; estado consultado sin modificar ajustes.", "Collegamento reale autorizzato; stato consultato senza modificare le impostazioni.", "Connexion matérielle autorisée ; état consulté sans modifier les réglages."],
    ["Estado atualizado a partir do dispositivo.", "Status updated from the device.", "Status vom Gerät aktualisiert.", "Estado actualizado desde el dispositivo.", "Stato aggiornato dal dispositivo.", "État mis à jour depuis le matériel."],
    ["Operação interrompida. Resultado possivelmente parcial; não foi repetida. {0}", "Operation interrupted. The result may be partial; the operation was not repeated. {0}", "Vorgang unterbrochen. Das Ergebnis kann unvollständig sein; keine Wiederholung. {0}", "Operación interrumpida. El resultado podría ser parcial; la operación no se ha repetido. {0}", "Operazione interrotta. Il risultato potrebbe essere parziale; l’operazione non è stata ripetuta. {0}", "Opération interrompue. Le résultat peut être partiel ; l’opération n’a pas été répétée. {0}"],
    ["SCAPE LOCAL   /   {0}       •       Simulação offline{1}", "SCAPE LOCAL   /   {0}       •       Offline simulation{1}", "SCAPE LOCAL   /   {0}       •       Offline-Simulation{1}", "SCAPE LOCAL   /   {0}       •       Simulación sin conexión{1}", "SCAPE LOCAL   /   {0}       •       Simulazione offline{1}", "SCAPE LOCAL   /   {0}       •       Simulation hors ligne{1}"],
    [" • Sessão sem gravação", " • Changes not saved", " • Sitzung ohne Speicherung", " • Sesión sin guardado", " • Sessione senza salvataggio", " • Session sans enregistrement"],
    ["EQ 1", "EQ 1", "EQ 1", "EQ 1", "EQ 1", "EQ 1"],
    ["EQ 2", "EQ 2", "EQ 2", "EQ 2", "EQ 2", "EQ 2"],
    ["EQ 3", "EQ 3", "EQ 3", "EQ 3", "EQ 3", "EQ 3"],
    ["Q", "Q", "Q", "Q", "Q", "Q"],
];
const DYNAMIC: &[(&str,&str)] = &[
    ("Sessão P911 incerta; reinicia a aplicação e verifica o dispositivo antes de voltar a ligar. Motivo original: {0}","Uncertain P911 session; restart the app and check the device before reconnecting. Original reason: {0}"),
    ("Erro Windows {0}: P911 ocupado; fecha o Adjust Pro e outras aplicações que controlam o dispositivo.","Windows error {0}: P911 is busy; close Adjust Pro and other apps controlling the device."),
    ("Erro Windows {0}: acesso exclusivo a P911 recusado pelo Windows.","Windows error {0}: exclusive access to P911 denied by Windows."),
    ("Erro Windows {0}: interface P911 indisponível; volta a detetá-la.","Windows error {0}: P911 interface unavailable; detect it again."),
    ("Erro Windows {0}: não foi possível abrir P911 em exclusivo.","Windows error {0}: could not open P911 exclusively."),
    ("A resposta de estado indicou o erro 0x{0}.","State response reported error 0x{0}."),
    ("O conteúdo lido da posição EQ {0} não confirma o rascunho.","Data read from EQ slot {0} does not match the draft."),
    ("Identificador de taxa de EQ desconhecido: {0}.","Unknown headphone EQ rate ID {0}"),
    ("A alteração está apenas em memória; não foi gravada. {0}","The change is in memory only; it was not saved. {0}"),
    ("Não foi possível abrir o seletor de ficheiro ({0}).","Could not open the file picker ({0})."),
    ("Não foi possível localizar a aplicação: {0}","Could not locate the app: {0}"),
    ("Não foi possível verificar a configuração: {0}","Could not verify the configuration: {0}"),
    ("Não foi possível bloquear a configuração local (pode estar aberta noutra instância): {0}","Could not lock the local configuration (it may be open in another instance): {0}"),
    ("Não foi possível verificar o ficheiro: {0}","Could not verify the file: {0}"),
    ("Não foi possível abrir o ficheiro: {0}","Could not open the file: {0}"),
    ("Formato inválido: {0}","Invalid format: {0}"),
    ("O efeito requer exatamente {0} cores.","This effect requires exactly {0} colors."),
    ("Tipo de filtro EQ não suportado: {0}.","Unsupported headphone EQ filter type {0}"),
    ("Foram encontrados {0} dispositivos compatíveis; ligação recusada por ambiguidade ou ausência.","Found {0} compatible devices; connection refused because the match is ambiguous or missing."),
    ("Operação interrompida. Resultado possivelmente parcial; não foi repetida. {0}","Operation interrupted. The result may be partial; the operation was not repeated. {0}"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;



    #[test]
    fn appearance_theme_labels_and_headings_are_localized_without_changing_identity(){
        use crate::app::AppearanceTheme;
        let themes=[
            (AppearanceTheme::AuroraGlass,"Aurora Viva","Vivid Aurora"),
            (AppearanceTheme::SpectrumStudio,"Órbita","Orbit"),
            (AppearanceTheme::PulseControl,"Noir Instrumento","Noir Instrument"),
        ];
        for (theme,portuguese,english) in themes{
            let original=serde_json::to_string(&theme).unwrap();
            assert_eq!(appearance_theme_label(UiLanguage::PtPt,theme),portuguese);
            assert_eq!(appearance_theme_label(UiLanguage::En,theme),english);
            for lang in UiLanguage::ALL{
                let name=appearance_theme_label(lang,theme);
                let heading=appearance_theme_heading(lang,theme);
                assert!(lookup(lang,theme.label()).is_some());
                assert!(heading.starts_with(&format!("{name} — ")));
                assert!(heading.len()>name.len());
                assert_eq!(serde_json::to_string(&theme).unwrap(),original);
            }
            assert_eq!(theme.label(),portuguese);
        }
        for lang in UiLanguage::ALL{
            let names=AppearanceTheme::ALL.into_iter()
                .map(|theme|appearance_theme_label(lang,theme)).collect::<BTreeSet<_>>();
            assert_eq!(names.len(),AppearanceTheme::ALL.len());
        }
    }

    #[test]
    fn predefined_labels_cover_the_six_locales_without_mutating_eq_identity() {
        let mut keys = BTreeSet::new();
        for (canonical,labels) in PRESET_LABELS{
            assert!(keys.insert(*canonical),"duplicate preset label key {canonical}");
            for lang in UiLanguage::ALL{
                let label=lookup_preset_label(lang,canonical).unwrap();
                assert_eq!(label,labels[index(lang)]);
                assert!(!label.trim().is_empty());
                assert!(!label.contains('\0'));
            }
        }
        let stock=crate::eq::factory_presets();
        let count=crate::eq::COMMUNITY_EQ_NAMES.len();
        for lang in UiLanguage::ALL{
            for (i,preset) in stock.iter().enumerate(){
                assert_eq!(FACTORY_EQ_NAMES[i],preset.name.as_str());
                assert_eq!(factory_eq_label(lang,i),Some(eq_preset_label(lang,preset)));
            }
            for i in 0..count{
                let p=crate::eq::community_preset(i).unwrap();
                let original=p.clone();
                let code=p.to_share_code().unwrap();
                let uid=p.preset_uid().unwrap();
                assert_eq!(community_eq_label(lang,i),Some(eq_preset_label(lang,&p)));
                assert_eq!(p,original);
                assert_eq!(p.to_share_code().unwrap(),code);
                assert_eq!(p.preset_uid().unwrap(),uid);
            }
            for theme in crate::rgb::FractalTheme::ALL{
                assert!(lookup_preset_label(lang,theme.name()).is_some());
                assert_eq!(rgb_theme_label(lang,theme),lookup_preset_label(lang,theme.name()).unwrap());
            }
            for name in ["Equilibrado","Jogos","Música"]{
                assert!(lookup_preset_label(lang,name).is_some());
            }
            let local=crate::app::AppState::new();
            for p in &local.profiles{
                assert_eq!(local_profile_label(lang,p),preset_label(lang,&p.name));
                let mut personal=p.clone();
                personal.lighting.brightness=if personal.lighting.brightness==50{49}else{50};
                assert_eq!(local_profile_label(lang,&personal),preset_label(lang,&p.name));
                assert_eq!(personal.name,p.name);
                personal=p.clone();
                personal.name="Personal games".into();
                assert_eq!(local_profile_label(lang,&personal),"Personal games");
            }

            assert_eq!(factory_eq_label(lang,3),None);
            assert_eq!(community_eq_label(lang,count),None);
            let custom_name="GadgetryTech {0} → Example ã";
            assert_eq!(preset_label(lang,custom_name),custom_name);
            let mut custom=stock[1].clone();
            custom.name=custom_name.into();
            assert_eq!(eq_preset_label(lang,&custom),custom.name.as_str());
            // Same name is not enough: a personal variant of a stock shape
            // stays literal, even if its display name matches a catalogue ID.
            custom=stock[1].clone();
            custom.bands[0].gain_db=1.25;
            assert_eq!(eq_preset_label(lang,&custom),"Clarity");
            custom=crate::eq::community_preset(1).unwrap();
            custom.bands[0].gain_db=1.25;
            assert_eq!(eq_preset_label(lang,&custom),"Balanced");
            assert_eq!(preset_label(lang,"GadgetryTech"),"GadgetryTech");
            assert_eq!(preset_label(lang,"Harman 2018"),"Harman 2018");
        }
        assert_eq!(factory_eq_label(UiLanguage::PtPt,0),Some("Equilíbrio"));
        assert_eq!(community_eq_label(UiLanguage::PtPt,3),Some("Graves reforçados"));
        assert_eq!(community_eq_label(UiLanguage::En,8),Some("Competitive FPS"));
        assert_eq!(rgb_theme_label(UiLanguage::PtPt,crate::rgb::FractalTheme::NorthernLights),"Aurora boreal");
    }

    #[test]
    fn complete_six_language_matrix_unique_keys_and_identical_placeholders() {
        let mut keys = BTreeSet::new();
        for row in CATALOG {
            assert!(keys.insert(row[0]),"duplicate: {}",row[0]);
            let placeholders = |s: &str| { let mut v:Vec<usize> = parts(s).map(|p| p.2).collect();v.sort_unstable(); v };
            let expected = placeholders(row[0]);
            for (i, lang) in UiLanguage::ALL.into_iter().enumerate() {
                let t = lookup(lang,row[0]).expect("missing catalogue row");
                assert_eq!(t,row[i]);
                assert!(!t.trim().is_empty());
                assert_eq!(placeholders(t),expected,"{}: {t}",row[0]);
                assert_eq!(t.matches('{').count(),expected.len(),"malformed placeholder: {t}");
                assert_eq!(t.matches('}').count(),expected.len(),"malformed placeholder: {t}");
                let args = ["a","b","c","d","e","f","g","h"];
                let output = fmt(lang,row[0],&args);
                assert!(!output.contains('{') && !output.contains('}'));
            }
            if let Some(max) = expected.last() {
                for n in 0..=*max { assert!(expected.contains(&n),"{} skips {n}",row[0]); }
            }
        }
        let languages:BTreeSet<_> = UiLanguage::ALL.into_iter().map(endonym).collect();
        assert_eq!(languages.len(),6);
        assert_eq!(index(UiLanguage::default()),0);
    }
    #[test]
    fn templates_never_retranslate_or_reparse_data() {
        let name = "Microfone {1} {0} →  Préféré / ã 🎧";
        let exe = "báß {0}.exe";
        for lang in UiLanguage::ALL {
            let msg = fmt(lang, "Regra {0}: perfil local {1} (sem enviar aos auscultadores).", &[exe,name]);
            assert!(msg.contains(exe) && msg.contains(name));
            let bad = "Z:\\Synthetic\\Profile{0} {1}.json";
            let msg = error(lang, &format!("Não foi possível abrir o ficheiro: {bad}"));
            assert!(msg.contains(bad));
            assert_eq!(notice(lang,"OEM: raw {3} µ"),"OEM: raw {3} µ");
        }
        assert_eq!(lookup(UiLanguage::En,"not a key"),None);
        assert_eq!(lookup(UiLanguage::PtPt,"Peak"),Some("Pico"));
        assert_eq!(error(UiLanguage::PtPt,"Invalid Base64 EQ share code"),"Código EQ em Base64 inválido.");
        assert_eq!(error(UiLanguage::De,"O efeito requer exatamente 3 cores."),"Der Effekt benötigt genau 3 Farben.");
        assert_eq!(error(UiLanguage::En,"Não foi possível ativar o atalho (erro Windows 1409)"),"Could not enable the shortcut (Windows error 1409)");
    }
    #[test]
    // Audit literal keys used at production call sites, not just entries already in CATALOG.
    // The dynamic label/choice inventories are checked separately below and in UI tests.
    fn production_literal_translation_calls_have_entries() {
        for (file, source) in [("ui",include_str!("ui.rs")),("app",include_str!("app.rs")),
                               ("appearance",include_str!("appearance.rs"))] {
            let production = source.split("pub fn smoke_gui").next().unwrap_or(source);
            let production = production.split("mod tests {").next().unwrap_or(production);
            let b = production.as_bytes();
            for f in ["tr","localized_fmt","loc_fmt","loc_notice","loc_error"] {
                for (start,_) in production.match_indices(f) {
                    if start != 0 && (b[start-1].is_ascii_alphanumeric() || b[start-1] == b'_') { continue; }
                    let mut i=start+f.len();
                    while b.get(i).is_some_and(u8::is_ascii_whitespace) { i+=1; }
                    if b.get(i)!=Some(&b'(') {continue;} i+=1;
                    let mut depth=0;
                    while let Some(&v)=b.get(i) {
                        i+=1;
                        match v {
                            b'(' => depth+=1,
                            b')' if depth>0 => depth-=1,
                            b')' | b';' | b'{' => break,
                            b',' if depth==0 => {
                                while b.get(i).is_some_and(u8::is_ascii_whitespace) { i+=1; }
                                if b.get(i)!=Some(&b'"') {break;}
                                let text=&production[i..];
                                // Standard Rust string escapes for the Win32 CRLF status template.
                                let mut key=String::new();
                                let mut escaped=false;
                                for c in text[1..].chars() {
                                    if escaped {
                                        key.push(match c { 'n'=>'\n','r'=>'\r','t'=>'\t','0'=>'\0',c=>c });
                                        escaped=false;
                                    } else if c=='\\' { escaped=true; }
                                    else if c=='"' {break;} else {key.push(c);}
                                }
                                assert!(lookup(UiLanguage::PtPt,&key).is_some(),"{file}: missing literal key: {key}");
                                break;
                            }
                            _=>{}
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn six_pages_preferences_actions_diagnostics_are_catalogued_without_fallback() {
        let keys = ["Visão geral","Iluminação","Equalizador","Microfone","Perfis","Automatismos",
            "Aplicar (simular)","Guardar perfil local","Guardar preferências","Eliminar","Restaurar biblioteca",
            "Idioma","Tema","Animações","Desconhecido","SIMULAÇÃO OFFLINE","Posição EQ","Bateria desconhecida",
            "Não concluído: {0}","Perfil local: {0}","O efeito requer exatamente {0} cores.",
            "Simular a aplicação deste rascunho? Não serão enviados comandos.","Operações simuladas: {0}",
            "Sessão sem gravação","Abrir Scape Local","Selecionar local: {0}","Sem ligação física",
            "Sem alterações para desfazer.","Inventário ainda não consultado.","Modo de simulação. O equipamento não será contactado."];
        for lang in UiLanguage::ALL { for key in keys { assert!(lookup(lang,key).is_some(),"{key}"); } }
    }
}

