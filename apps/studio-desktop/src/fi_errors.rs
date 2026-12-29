//! Finnish presentation of library error text: the single localization layer
//! every user-visible error passes through.
//!
//! The crates keep their typed `#[error]` messages in English (their tests pin
//! them). The desktop translates them here, in the UI layer:
//!
//! 1. serde position suffixes ("at line 3 column 4") become Finnish;
//! 2. whole-message templates ([`TEMPLATES`], `{}` matches any text) give a
//!    complete Finnish sentence and keep the technical values;
//! 3. "Finnish prefix: English detail" messages translate the detail
//!    recursively;
//! 4. known words and phrases ([`PHRASES`]) are replaced;
//! 5. text that still reads as English is framed as a technical detail, so the
//!    user never sees a bare English sentence as the error.
//!
//! Unknown text is never hidden: the original is always kept inside the frame.

/// Marker of the technical-detail frame; localizing is idempotent.
const FRAME: &str = "Virhe (tekninen lisätieto englanniksi): ";

/// Whole-message templates: `{}` in the English pattern matches any text and
/// becomes `{0}`, `{1}`... in the Finnish replacement. The first match wins.
const TEMPLATES: &[(&str, &str)] = &[
    // serde / YAML / JSON detail
    ("unknown variant {}, expected one of {}", "tuntematon arvo {0}; sallitut arvot: {1}"),
    ("unknown variant {}, expected {}", "tuntematon arvo {0}; sallittu arvo: {1}"),
    ("unknown field {}, expected one of {}", "tuntematon kenttä {0}; sallitut kentät: {1}"),
    ("unknown field {}, there are no fields", "tuntematon kenttä {0}; kenttiä ei sallita"),
    ("unknown field {}", "tuntematon kenttä {0}"),
    ("missing field {}", "puuttuva kenttä {0}"),
    ("duplicate field {}", "kenttä {0} on annettu kahdesti"),
    ("invalid type: {}, expected {}", "väärän tyyppinen arvo: {0}; odotettiin: {1}"),
    ("invalid value: {}, expected {}", "virheellinen arvo: {0}; odotettiin: {1}"),
    ("expected value", "arvo puuttuu"),
    ("EOF while parsing {}", "tiedosto päättyi kesken ({0})"),
    ("trailing characters", "tiedoston lopussa on ylimääräistä tekstiä"),
    ("key must be a string", "avaimen täytyy olla teksti"),
    // scripts and projects
    ("MotionScript syntax: {}", "MotionScript-kielioppivirhe: {0}"),
    ("motion {} for {}: body poses need a custom rig with legs", "asentoa {0} ei voi käyttää hahmolle {1}: asennot vaativat oman rigin, jossa on jalat. Valitse hahmo, jolla on oma rigi, tai käytä eleitä ja kävelyä"),
    ("{}: foot_lock for {}: the move at {} s must be straight and level (from y {} to y {})", "kohtaus {0}: jalan lukitus ei sovi hahmolle {1}: liikkeen kohdassa {2} s on oltava suora ja vaakasuora (alku y {3}, loppu y {4}). Käytä tavallista kävelyä tai tee liikkeestä vaakasuora"),
    ("{}: foot_lock for {}: {}", "kohtaus {0}: jalan lukitus ei onnistu hahmolle {1}: {2}"),
    ("foot_lock for {}: {}", "jalan lukitus ei onnistu hahmolle {0}: {1}"),
    ("the move at {} s must be straight and level (from y {} to y {})", "liikkeen kohdassa {0} s on oltava suora ja vaakasuora (y {1}…y {2})"),
    ("cannot turn at {} s in the middle of a walk", "hahmo ei voi kääntyä kohdassa {0} s kesken kävelyn"),
    ("cannot {} in the middle of a walk", "asentoa {0} ei voi vaihtaa kesken kävelyn"),
    ("MotionScript unsupported: {}", "MotionScript-komentoa ei tueta: {0}"),
    ("event {}: supported commands are {}", "tapahtumaa {0} ei tueta; tuetut komennot: {1}"),
    ("UnsupportedSceneMarker at bytes {}: scene markers are not implemented in this intake slice; one story scene per file", "Kohtausmerkkejä ei tueta (tavut {0}); yhdessä tiedostossa on yksi tarinakohtaus"),
    ("UnrecognizedLine at bytes {}: expected a timed line '[start–end] …'; continuation lines are not supported", "Tunnistamaton rivi (tavut {0}): odotettiin aikarivi '[alku–loppu] …'; jatkorivejä ei tueta"),
    ("source is {} bytes; the limit is {} bytes", "käsikirjoitus on {0} tavua; raja on {1} tavua"),
    ("MotionScript validation: {}", "MotionScript-tarkistus: {0}"),
    ("screenplay intake failed with {} error(s); first: {}", "käsikirjoituksen tuonti epäonnistui ({0} virhettä); ensimmäinen: {1}"),
    ("Project I/O: {}", "Projektin luku tai kirjoitus: {0}"),
    ("Project JSON: {}", "Projektin JSON: {0}"),
    ("Project screenplay: {}", "Projektin käsikirjoitus: {0}"),
    ("Project validation: {}", "Projektin tarkistus: {0}"),
    ("Unsupported project format version {}; supported versions are 1, 2, 3, 4 and 5", "projektin tiedostomuotoa {0} ei tueta; tuetut versiot ovat 1, 2, 3, 4 ja 5"),
    ("unsupported: {}", "ei tuettu: {0}"),
    ("unsupported editable timeline version {}", "muokattavan aikajanan versiota {0} ei tueta"),
    ("unknown scene reference: {}", "tuntematon kohtausviittaus: {0}"),
    ("scene {}: duration must be finite and positive", "kohtaus {0}: keston täytyy olla äärellinen ja positiivinen"),
    ("scene {} does not exist", "kohtausta {0} ei ole"),
    ("scene index {} does not exist", "kohtausta numero {0} ei ole"),
    ("scene id must not be empty", "kohtauksen tunnus ei saa olla tyhjä"),
    ("scene id must be non-empty text without control characters", "kohtauksen tunnuksen täytyy olla tekstiä ilman ohjausmerkkejä"),
    ("scene and output dimensions must be between 1 and 8192 pixels", "kohtauksen ja tulosteen koon täytyy olla 1-8192 kuvapistettä"),
    ("scene exceeds the 256 actor limit", "kohtauksessa on enemmän kuin 256 hahmoa"),
    ("scene export cancelled", "kohtauksen vienti peruttu"),
    ("export duration {} s must be finite and not negative", "viennin kesto {0} s ei ole kelvollinen: sen täytyy olla äärellinen eikä negatiivinen"),
    ("invalid scene export: {}", "kohtauksen vienti on virheellinen: {0}"),
    ("invalid sequence: {}", "virheellinen jakso: {0}"),
    ("unknown actor {}; characters are {}", "tuntematon hahmo {0}; hahmot: {1}"),
    ("unknown actor {}", "tuntematon hahmo {0}"),
    ("evaluation time must be finite and within scene duration", "ajan täytyy olla äärellinen ja kohtauksen keston sisällä"),
    ("animation time must be finite and nonnegative", "animaation ajan täytyy olla äärellinen eikä negatiivinen"),
    ("frame count exceeds the configured export budget", "ruutujen määrä ylittää viennin rajan"),
    ("invalid prepared animation reference: {}", "virheellinen viittaus valmisteltuun animaatioon: {0}"),
    ("edited timeline failed shared sequence validation: {}", "muokattu aikajana ei läpäissyt jakson tarkistusta: {0}"),
    ("editable timeline requires every source scene exactly once (1..1024 scenes)", "muokattavassa aikajanassa täytyy olla jokainen kohtaus täsmälleen kerran (1-1024 kohtausta)"),
    // rules, shots, events
    ("rule bound exceeded: {}", "sääntöjen raja ylittyi: {0}"),
    ("shot bound exceeded: {}", "kuvien raja ylittyi: {0}"),
    ("rule {}: unknown {} {}", "sääntö {0}: tuntematon {1} {2}"),
    ("rule {}: {}", "sääntö {0}: {1}"),
    ("rules conflict: {}", "säännöt ovat ristiriidassa: {0}"),
    ("shot {}: unknown {} {}", "kuva {0}: tuntematon {1} {2}"),
    ("shot {}: {}", "kuva {0}: {1}"),
    ("shots conflict: {}", "kuvat ovat ristiriidassa: {0}"),
    ("event log syntax: {}", "tapahtumalokin kielioppivirhe: {0}"),
    ("event log bound exceeded: {}", "tapahtumalokin raja ylittyi: {0}"),
    ("event log version {} is unsupported; supported version is {}", "tapahtumalokin versiota {0} ei tueta; tuettu versio: {1}"),
    ("event log sample_rate {} Hz is unsupported; event positions use the {} Hz dialogue clock", "tapahtumalokin näytetaajuutta {0} Hz ei tueta; tapahtumat käyttävät vuoropuhelun {1} Hz:n kelloa"),
    ("event log: {}", "tapahtumaloki: {0}"),
    ("{} is blocked by the strict model-free policy; {}", "{0} on estetty mallittomassa tilassa; {1}"),
    // swaps, triggers, takes
    ("{}: swaps version {} is not supported (expected {})", "{0}: vaihtojen versiota {1} ei tueta (odotettiin {2})"),
    ("{}: swap set {} has no variants", "{0}: vaihtosarjalla {1} ei ole vaihtoehtoja"),
    ("{}: swap set {}, variant {}: {}", "{0}: vaihtosarja {1}, vaihtoehto {2}: {3}"),
    ("{}: swap set {} has no variant {}", "{0}: vaihtosarjalla {1} ei ole vaihtoehtoa {2}"),
    ("{}: swap event names unknown swap set {}", "{0}: vaihtotapahtuma viittaa tuntemattomaan vaihtosarjaan {1}"),
    ("{}: trigger key {} is bound twice", "{0}: näppäin {1} on sidottu kahdesti"),
    ("{}: trigger {} names unknown swap set {}", "{0}: laukaisin {1} viittaa tuntemattomaan vaihtosarjaan {2}"),
    ("{}: trigger {}: swap set {} has no variant {}", "{0}: laukaisin {1}: vaihtosarjalla {2} ei ole vaihtoehtoa {3}"),
    ("{}: trigger {}: {}", "{0}: laukaisin {1}: {2}"),
    ("{}: no trigger is bound to key {}", "{0}: näppäimellä {1} ei ole laukaisinta"),
    ("a take may add at most {} events", "yksi otto voi lisätä enintään {0} tapahtumaa"),
    ("a gesture pressed at {} s has no time left before the scene ends", "kohtauksessa ei ole aikaa eleelle kohdassa {0} s"),
    ("press at {} s is outside the scene (0..{} s)", "painallus kohdassa {0} s on kohtauksen ulkopuolella (0..{1} s)"),
    // rig, physics, props
    ("rig has no visible parts to draw", "hahmolla ei ole piirrettäviä osia"),
    ("rig has no screen slot {}", "hahmolla ei ole näyttöpaikkaa {0}"),
    ("rig: {}", "hahmorakenne: {0}"),
    ("dangle joint {} is not in the rig", "heiluva nivel {0} ei kuulu hahmoon"),
    ("character has no {} joint", "hahmolla ei ole niveltä {0}"),
    ("this hand already holds the character's own prop", "tämä käsi pitää jo hahmon omaa esinettä"),
    ("limb {} needs joint {}", "raajalla {0} täytyy olla nivel {1}"),
    ("the prop is already there", "esine on jo siinä"),
    ("at most {} transfers per prop and scene", "yhdellä esineellä voi olla enintään {0} siirtoa kohtausta kohden"),
    ("prop {} has no state {}; its states are {}", "esineellä {0} ei ole tilaa {1}; sen tilat: {2}"),
    ("hand prop {}: {}", "käsiesine {0}: {1}"),
    ("hand prop catalog structure: {}", "käsiesineluettelon rakenne: {0}"),
    ("hand prop catalog exceeds 128 KiB", "käsiesineluettelo ylittää 128 KiB:n rajan"),
    ("holds needs a custom rig with hand_l / hand_r joints", "esineen pito vaatii oman hahmorakenteen, jossa on nivelet hand_l ja hand_r"),
    ("holds: unknown item {}; the stick-studio hand prop catalog has {}", "pito: tuntematon esine {0}; valittavissa: {1}"),
    ("invalid artwork: {}", "virheellinen kuvitus: {0}"),
    ("Artwork validation: {}", "kuvituksen tarkistus: {0}"),
    ("Artwork image I/O: {}", "kuvituskuvan luku tai kirjoitus: {0}"),
    ("caption: {}", "tekstitys: {0}"),
    ("custom rig texture unavailable: {}", "oman hahmon tekstuuri ei ole käytettävissä: {0}"),
    // library, store, characters
    ("asset {} does not exist", "kuvaresurssia {0} ei ole"),
    ("asset {} has no variant {}", "kuvaresurssilla {0} ei ole vaihtoehtoa {1}"),
    ("invalid asset id {}: {}", "virheellinen kuvaresurssin tunnus {0}: {1}"),
    ("license: {}", "lisenssi: {0}"),
    ("manifest JSON: {}", "luettelon JSON: {0}"),
    ("{}: symbolic links are not allowed in the library tree", "{0}: symboliset linkit eivät ole sallittuja kirjastossa"),
    ("{}: file name must be {}", "{0}: tiedoston nimen täytyy olla {1}"),
    ("{}: {} bytes exceeds the manifest limit of {}", "{0}: {1} tavua ylittää luettelon rajan {2}"),
    ("{}: duplicate identifier {}", "{0}: tunnus {1} on kahdesti"),
    ("{}: duplicate id {} (also in {})", "{0}: tunnus {1} on kahdesti (myös {2})"),
    ("{}: lies outside bounds", "{0}: arvo on sallitun alueen ulkopuolella"),
    ("{} is required for kind {}", "{0} vaaditaan lajille {1}"),
    ("{} is not allowed for kind {}", "{0} ei ole sallittu lajille {1}"),
    ("store I/O at {}: {}", "tallennustilan virhe ({0}): {1}"),
    ("object {} is not in the store", "objektia {0} ei löydy tallennustilasta"),
    ("object of {} bytes exceeds the store limit of {} bytes", "{0} tavun objekti ylittää tallennustilan rajan {1} tavua"),
    ("object {} was corrupt (content hashes to {}); the file was removed", "objekti {0} oli vioittunut; tiedosto poistettiin"),
    ("unsupported character recipe version {}", "hahmoreseptin versiota {0} ei tueta"),
    ("character id must be 1–{} ASCII letters, digits, _ or -", "hahmon tunnuksen täytyy olla 1-{0} kirjainta, numeroa, _ tai -"),
    ("at most {} items per background", "taustalla voi olla enintään {0} esinettä"),
    ("palette colour {} must be opaque", "paletin väri {0} ei saa olla läpinäkyvä"),
    ("assembled document is invalid: {}", "koottu asiakirja on virheellinen: {0}"),
    ("built rig is invalid: {}", "rakennettu hahmorakenne on virheellinen: {0}"),
    // GPU, render, export
    ("GPU operation cancelled", "GPU-toiminto peruttu"),
    ("GPU operation exceeded its polling deadline", "GPU-toiminto ylitti aikarajan"),
    ("GPU failure: {}", "GPU-virhe: {0}"),
    ("no adapter for explicitly selected backend", "valitulle GPU-taustajärjestelmälle ei löytynyt sovitinta"),
    ("hardware proof rejects CPU/software or mismatched adapters", "laitteistotodiste hylkää CPU- ja ohjelmistopiirtimen"),
    ("unsupported experimental GPU feature: {}", "kokeellista GPU-ominaisuutta ei tueta: {0}"),
    ("fixture pixel comparison failed: {}", "vertailukuvan pikselivertailu epäonnistui: {0}"),
    ("invalid evaluated camera, background color or scene opacity", "kameran, taustavärin tai kohtauksen läpinäkyvyyden arvo on virheellinen"),
    ("FFmpeg must be an explicit absolute path to a local executable: {}", "FFmpegin täytyy olla koko polulla annettu paikallinen ohjelma: {0}"),
    // generic path/field messages (after the specific ones above)
    ("exposure on must be 1, 2 or 3 frames, got {}", "näytön kesto (on) täytyy olla 1, 2 tai 3 ruutua, saatiin {0}"),
    ("pose blend weight must be finite and in 0..=1", "asennon sekoituspainon täytyy olla äärellinen luku väliltä 0-1"),
    ("pose must match the rig and produce bounded world transforms", "asennon täytyy sopia hahmorakenteeseen ja tuottaa rajatut koordinaatit"),
    ("pose must contain one valid transform per joint and produce bounded world transforms", "asennossa täytyy olla yksi kelvollinen muunnos jokaista niveltä kohden"),
    ("pose tracks must match the rig and contain at most 65536 keys in total", "asentoraitojen täytyy sopia hahmorakenteeseen ja sisältää enintään 65536 avainta"),
    ("time {} s is beyond the forced spring horizon", "aika {0} s ylittää pakotetun jousen laskenta-alueen"),
    ("spring {} must be finite{}", "jousen arvo ({0}) täytyy olla äärellinen{1}"),
    ("forced spring horizon must be finite and in 0..={} seconds", "pakotetun jousen laskenta-alueen täytyy olla 0-{0} sekuntia"),
    ("dangle joint {} is a hierarchy root; rotating it would move the whole character", "heiluva nivel {0} on hahmon juuri; sen kääntäminen liikuttaisi koko hahmoa"),
    ("dangle angle must be finite with |angle| <= {} rad", "heilunnan kulman täytyy olla äärellinen ja enintään {0} rad"),
    ("{}: unknown {} {}", "{0}: tuntematon {1} {2}"),
    ("{} at {}: {}", "{0} kohdassa {1}: {2}"),
    ("{}: sample {} is before the previous event of scene {} at sample {}", "{0}: näyte {1} on ennen kohtauksen {2} edellistä tapahtumaa (näyte {3})"),
    ("holds {} in the {} hand: {}", "pito {0} ({1} käsi): {2}"),
    ("{}: {} exceeds the limit of {}", "{0}: {1} ylittää rajan {2}"),
    ("{}: trigger key {} must be one lowercase letter a–z or digit 0–9", "{0}: näppäimen {1} täytyy olla yksi pieni kirjain a-z tai numero 0-9"),
    ("{}: swap sets {} and {} both control {}; one channel belongs to one set", "{0}: vaihtosarjat {1} ja {2} ohjaavat molemmat kanavaa {3}; yksi kanava kuuluu yhdelle sarjalle"),
    ("{}: swap set {} is a {} set; it is recorded with {} events, not swap events", "{0}: vaihtosarja {1} on {2}-sarja; se tallennetaan {3}-tapahtumina, ei vaihtotapahtumina"),
    ("{}: swap set {} ({}) needs a custom rig: {}", "{0}: vaihtosarja {1} ({2}) vaatii oman hahmorakenteen: {3}"),
    ("{}: trigger {} must name either set and variant, or gesture (with an optional duration)", "{0}: laukaisimelle {1} täytyy antaa joko sarja ja vaihtoehto tai ele (ja valinnainen kesto)"),
    ("at most {} anchors and {} prop cues per scene; split the scene", "kohtauksessa voi olla enintään {0} ankkuria ja {1} esinevihjettä; jaa kohtaus"),
    ("{} has more than one prop cue; put all actions for its prop in one cue", "hahmolla {0} on useita esinevihjeitä; laita esineen kaikki toiminnot yhteen vihjeeseen"),
    ("at most {} actions per prop cue", "yhdessä esinevihjeessä voi olla enintään {0} toimintoa"),
    ("action at {} s: {}", "toiminto kohdassa {0} s: {1}"),
    ("{} holds nothing; add holds: {} to the character", "{0} ei pidä mitään; lisää hahmolle holds: {1}"),
    ("layer {}: parallax {} must be finite and 0..=4", "taso {0}: parallaksin {1} täytyy olla äärellinen luku väliltä 0-4"),
    ("atmosphere strength {} must be finite and 0..=1", "ilmakehän voimakkuuden {0} täytyy olla äärellinen luku väliltä 0-1"),
    ("more than {} parallax entries", "parallaksimerkintöjä on yli {0}"),
    ("library exceeds {} manifests", "kirjastossa on yli {0} luetteloa"),
    ("{}: unexpected entry; manifests live in {}", "{0}: odottamaton tiedosto; luettelot kuuluvat kansioon {1}"),
    ("{}: kind {} belongs in {}", "{0}: laji {1} kuuluu kansioon {2}"),
    ("{}: {} is not distributable: {}", "{0}: {1} ei ole jaettavissa: {2}"),
    ("schema_version {} is not supported (expected {})", "schema_version {0} ei ole tuettu (odotettiin {1})"),
    ("kind {} does not match the prefix of id {}", "laji {0} ei vastaa tunnuksen {1} etuliitettä"),
    ("{}: palette slot {} is not defined", "{0}: paletin paikkaa {1} ei ole määritelty"),
    ("geometry.path {}: sha256 mismatch (manifest {}, file {})", "geometry.path {0}: sha256-tiiviste ei täsmää (luettelo {1}, tiedosto {2})"),
    ("character id must be 1-{} ASCII letters, digits, _ or -", "hahmon tunnuksen täytyy olla 1-{0} kirjainta, numeroa, _ tai -"),
    ("character recipe version 1 has no {}; use version {}", "hahmoreseptin versiossa 1 ei ole kenttää {0}; käytä versiota {1}"),
    ("invalid sha256 digest {} (expected 64 lowercase hex digits)", "virheellinen sha256-tiiviste {0} (odotettiin 64 pientä heksadesimaalimerkkiä)"),
    ("asset {} is a {}, expected {}", "kuvaresurssi {0} on {1}, odotettiin {2}"),
    ("asset {} has {} geometry, which cannot be assembled into art layers", "kuvaresurssin {0} geometriaa ({1}) ei voi koota kuvitustasoiksi"),
    ("asset {}: palette slot {} is not defined", "kuvaresurssi {0}: paletin paikkaa {1} ei ole määritelty"),
    ("mark {}: anchor {} does not resolve", "merkki {0}: ankkuria {1} ei löydy"),
    ("canvas {} × {} must be 16..=8192 pixels per side", "kankaan {0} × {1} sivujen täytyy olla 16-8192 kuvapistettä"),
    ("screen slot {}: no free arm can tap it ({})", "näyttöpaikka {0}: yksikään vapaa käsi ei yllä siihen ({1})"),
    ("tap press for slot {}: {}", "napautus paikkaan {0}: {1}"),
    ("pelvis joint {} must be the hierarchy root", "lantion nivelen {0} täytyy olla rakenteen juuri"),
    ("limb {}: joint {} must be a child of {}", "raaja {0}: nivelen {1} täytyy olla nivelen {2} lapsi"),
    ("rig with the attached prop is invalid: {}", "hahmorakenne kiinnitetyn esineen kanssa on virheellinen: {0}"),
    ("{}; partial output left at {}: cleanup failed: {}", "{0}; keskeneräinen tuloste jäi kohtaan {1}: siivous epäonnistui: {2}"),
    ("starts at {} s, before the previous transfer of this prop ends at {} s", "alkaa kohdassa {0} s, ennen kuin esineen edellinen siirto päättyy kohdassa {1} s"),
    ("actor {} has invalid coordinates, wave envelope, or label", "hahmolla {0} on virheelliset koordinaatit, aaltokäyrä tai nimilappu"),
    ("hand prop item name, size or part count is invalid", "käsiesineen nimi, koko tai osien määrä on virheellinen"),
    ("hand prop catalog needs schema_version 1 and 1..=32 items", "käsiesineluettelossa täytyy olla schema_version 1 ja 1-32 esinettä"),
    ("frame clock requires a finite positive duration, positive fps, and positive frame budget", "kuvakello vaatii äärellisen positiivisen keston, positiivisen kuvataajuuden ja ruutuenimmäismäärän"),
    ("experimental GPU geometry or fragment-work budget exceeded", "kokeellisen GPU-piirron geometria- tai pikselityörajat ylittyivät"),
    ("{}: image content is not supported in library art; use rectangle, ellipse or stroke", "{0}: kuvasisältöä ei tueta kirjaston kuvituksessa; käytä suorakulmiota, ellipsiä tai viivaa"),
    ("IK root and target must be finite and within ±1e6", "IK:n juuren ja kohteen täytyy olla äärellisiä ja välillä ±1e6"),
    ("IK bone lengths must be finite and between 1e-6 and 1e6", "IK:n luiden pituuksien täytyy olla äärellisiä ja välillä 1e-6-1e6"),
    ("IK limb joints must be distinct and their bones longer than 1e-6", "IK-raajan nivelten täytyy olla eri nivelet ja luiden pitempiä kuin 1e-6"),
    ("IK needs uniform, unsheared scale on the limb's parent and upper joints", "IK vaatii tasaisen, vääristymättömän mittakaavan raajan yläpuolisille nivelille"),
    ("limb joint {} may only rotate; a translation or scale offset detaches it", "raajan nivel {0} saa vain kiertyä; siirto tai skaalaus irrottaa sen"),
    ("grip offset must be within ±100, rotation ±180° and scale 0.25..=3", "otteen siirron täytyy olla välillä ±100, kierron ±180° ja mittakaavan 0,25-3"),
    ("time and duration must be finite, at >= 0 and 0 < duration <= {} s", "ajan ja keston täytyy olla äärellisiä; alku >= 0 ja 0 < kesto <= {0} s"),
    ("hand prop {}: screen must name its own glass and overlay parts and have a positive bounded rectangle", "käsiesine {0}: näytölle täytyy nimetä oma lasi- ja peiteosa ja positiivinen rajattu suorakulmio"),
    ("hand prop parts must use the local grip joint and bounded untextured vector shapes", "käsiesineen osien täytyy käyttää paikallista ote-niveltä ja rajattuja tekstuurittomia vektorimuotoja"),
    ("fixture dimensions must be 64..=2048 and readback allocation <= 32 MiB", "vertailukuvan koon täytyy olla 64-2048 ja luettavan muistin enintään 32 MiB"),
    ("track needs 1..=4096 strictly increasing finite nonnegative keys with valid transforms", "raidalla täytyy olla 1-4096 kasvavaa, äärellistä, ei-negatiivista avainta kelvollisilla muunnoksilla"),
    ("rig needs 1..=256 unique named joints in parent-before-child order with finite transforms", "hahmorakenteessa täytyy olla 1-256 yksilöllistä niveltä vanhempi ennen lasta ja äärelliset muunnokset"),
    ("custom rig requires version 1, unique stable IDs, valid parent references, bounded rigid polygon attachments and consistent variant, viseme, expression and eye references", "oma hahmorakenne vaatii version 1, yksilölliset tunnukset, kelvolliset vanhempiviittaukset, rajatut kiinnitykset ja yhtenäiset vaihtoehto-, suu-, ilme- ja silmäviittaukset"),
    ("Speech generation cancelled", "puheen tuottaminen peruttu"),
    // I/O words
    ("{}: No such file or directory (os error 2)", "{0}: tiedostoa tai kansiota ei löydy"),
    ("No such file or directory (os error 2)", "tiedostoa tai kansiota ei löydy"),
    ("Permission denied (os error 13)", "ei oikeutta tiedostoon"),
    ("Is a directory (os error 21)", "polku on kansio, ei tiedosto"),
    ("Not a directory (os error 20)", "polku ei ole kansio"),
    ("No space left on device (os error 28)", "levy on täynnä"),
    ("File exists (os error 17)", "tiedosto on jo olemassa"),
    // world model, buildings, stairs, terrain, weather and astronomy
    ("unsupported world schema version {}; expected {}", "maailmamallin versiota {0} ei tueta; odotettu versio on {1}"),
    ("invalid id {}: use 1-128 ASCII letters, digits, '_', '-', '.', '/'", "virheellinen tunniste {0}: käytä 1–128 ASCII-kirjainta, numeroa tai merkkejä _ - . /"),
    ("duplicate id {}", "tunniste {0} on käytössä kahdesti"),
    ("duplicate room id {}", "huonetunniste {0} on käytössä kahdesti"),
    ("unknown room id {}", "tuntematon huonetunniste {0}"),
    ("unknown id {}", "tuntematon tunniste {0}"),
    ("{} count {} exceeds the limit {}", "{0}: määrä {1} ylittää rajan {2}"),
    ("{} must not be empty", "{0} ei saa olla tyhjä"),
    ("{}: {} must be finite and within bounds", "{0}: arvon {1} täytyy olla äärellinen ja sallituissa rajoissa"),
    ("{} must be finite and within bounds", "arvon {0} täytyy olla äärellinen ja sallituissa rajoissa"),
    ("{} must be finite and within {}..={}, got {}", "arvon {0} täytyy olla äärellinen ja välillä {1}…{2}, nyt {3}"),
    ("{}: rectangle must have positive size inside the world", "{0}: suorakulmion koon täytyy olla positiivinen ja sen täytyy olla maailman sisällä"),
    ("{} refers to unknown id {}", "{0} viittaa tuntemattomaan tunnisteeseen {1}"),
    ("{} must lie inside its host zone {}", "{0}:n täytyy olla isäntäalueen {1} sisällä"),
    ("{}: host {} is not a wall zone", "{0}: isäntä {1} ei ole seinäalue"),
    ("arc {} connects an id to itself", "kaari {0} yhdistää tunnisteen itseensä"),
    ("room specification: {}", "huonemääritys: {0}"),
    ("derived artwork: {}", "johdettu kuvitus: {0}"),
    ("serialization: {}", "tallennusmuoto: {0}"),
    ("invalid room program: {}", "virheellinen huoneohjelma: {0}"),
    ("no valid layout in {} attempts: {}", "kelvollista asettelua ei löytynyt {0} yrityksellä: {1}"),
    ("no stair position fits between level {} and the one above", "portaille ei löydy paikkaa kerroksen {0} ja sen yläpuolisen kerroksen väliltä"),
    ("no riser count gives a riser within {}..={} for storey height {}", "millään nousujen määrällä nousu ei jää välille {0}…{1} kerroskorkeudella {2}"),
    ("riser {} is {}, outside {}..={}", "nousu {0} on {1}, mikä on välin {2}…{3} ulkopuolella"),
    ("tread {} is outside {}..={}", "askelma {0} on välin {1}…{2} ulkopuolella"),
    ("2*mean riser+tread = {} is outside {}..={}", "kaava 2 × keskinousu + askelma = {0} on välin {1}…{2} ulkopuolella"),
    ("risers sum to {} but the storey height is {}", "nousujen summa on {0}, mutta kerroskorkeus on {1}"),
    ("stair well of length {} leaves less than {} headroom (needs {})", "porrasaukon pituus {0} jättää alle {1} päänvaran (tarvitaan {2})"),
    ("{} is locked and cannot be changed", "{0} on lukittu, eikä sitä voi muuttaa"),
    ("stale repair: {} no longer matches the plan", "korjausehdotus on vanhentunut: {0} ei enää vastaa suunnitelmaa"),
    ("min_passage must be finite and in 0..=100", "min_passage-arvon täytyy olla äärellinen ja välillä 0–100"),
    ("asset {}: world model does not derive: {}", "kohde {0}: maailmamallista ei saada johdettua kuvaa: {1}"),
    ("astronomy: {}", "tähtitiede: {0}"),
    ("Weather: {} must be finite", "sää: arvon {0} täytyy olla äärellinen"),
    ("Weather: {} out of range", "sää: arvo {0} on sallitun alueen ulkopuolella"),
    ("Weather: {} {} exceeds limit {}", "sää: {0} {1} ylittää rajan {2}"),
];

/// (English phrase, Finnish replacement), matched case-sensitively in order.
const PHRASES: &[(&str, &str)] = &[
    (
        "the camera is locked; unlock it before changing the camera",
        "kamera on lukittu; avaa lukitus ennen kameran muuttamista",
    ),
    ("must be finite", "täytyy olla äärellinen luku"),
    ("must be positive", "täytyy olla positiivinen"),
    ("must not be empty", "ei saa olla tyhjä"),
    ("is empty", "on tyhjä"),
    ("already exists", "on jo olemassa"),
    ("does not exist", "ei ole olemassa"),
    ("not found", "ei löytynyt"),
    ("permission denied", "ei oikeutta tiedostoon"),
    (
        "No such file or directory",
        "tiedostoa tai kansiota ei löydy",
    ),
    ("unsupported command", "komentoa ei tueta"),
    ("unknown field", "tuntematon kenttä"),
    ("invalid reference", "virheellinen viittaus"),
    ("syntax error", "kielioppivirhe"),
    ("cancelled", "peruttu"),
    ("timed out", "aikaraja ylittyi"),
    ("failed", "epäonnistui"),
    ("invalid", "virheellinen"),
    ("missing", "puuttuu"),
];

/// Words whose presence marks text as still English after translation.
const ENGLISH_MARKERS: &[&str] = &[
    "the",
    "is",
    "are",
    "was",
    "were",
    "not",
    "must",
    "cannot",
    "expected",
    "requires",
    "unable",
    "could",
    "with",
    "from",
    "of",
    "at",
    "in",
    "for",
    "to",
    "and",
    "an",
    "a",
    "or",
    "be",
    "by",
    "has",
    "have",
    "no",
    "needs",
    "invalid",
    "unknown",
    "missing",
    "exceeds",
    "exceeded",
    "failed",
    "error",
    "unsupported",
    "mismatch",
    "found",
    "does",
    "did",
    "its",
    "this",
    "that",
    "than",
    "only",
    "may",
    "one",
    "per",
    "panicked",
    "lost",
    "refused",
    "limit",
    "bound",
    "unexpected",
];

fn still_english(text: &str) -> bool {
    text.split(|c: char| !c.is_alphabetic())
        .filter(|w| !w.is_empty())
        .filter(|w| w.is_ascii())
        .any(|w| ENGLISH_MARKERS.contains(&w.to_ascii_lowercase().as_str()))
}

/// Match `text` against `pattern` where `{}` matches any text.
fn capture<'a>(pattern: &str, text: &'a str) -> Option<Vec<&'a str>> {
    let parts: Vec<&str> = pattern.split("{}").collect();
    if parts.len() == 1 {
        return (pattern == text).then(Vec::new);
    }
    let first = parts[0];
    let last = parts[parts.len() - 1];
    if text.len() < first.len() + last.len() || !text.starts_with(first) || !text.ends_with(last) {
        return None;
    }
    let end = text.len() - last.len();
    let mut at = first.len();
    let mut found = Vec::new();
    for window in parts[1..parts.len() - 1].iter() {
        let hit = text[at..end].find(window)? + at;
        found.push(&text[at..hit]);
        at = hit + window.len();
    }
    found.push(&text[at..end]);
    // A leading wildcard is a name or path, never a whole "prefix: detail".
    if first.is_empty() && found[0].contains(": ") {
        return None;
    }
    Some(found)
}

/// serde's " at line N column M" suffix, as Finnish.
fn position_suffix(text: &str) -> (String, Option<String>) {
    if let Some(index) = text.rfind(" at line ") {
        let tail = &text[index + " at line ".len()..];
        if let Some((line, column)) = tail.split_once(" column ") {
            if line.chars().all(|c| c.is_ascii_digit())
                && !line.is_empty()
                && !column.is_empty()
                && column.chars().all(|c| c.is_ascii_digit())
            {
                return (
                    text[..index].to_owned(),
                    Some(format!(" (rivi {line}, sarake {column})")),
                );
            }
        }
    }
    (text.to_owned(), None)
}

/// Translation without the final frame: templates, then recursion over
/// "prefix: detail", then single phrases.
fn translate(text: &str) -> String {
    for (pattern, finnish) in TEMPLATES {
        if let Some(captures) = capture(pattern, text) {
            let mut out = (*finnish).to_owned();
            for (index, part) in captures.iter().enumerate() {
                out = out.replace(&format!("{{{index}}}"), &translate(part));
            }
            return out;
        }
    }
    if let Some((left, right)) = text.split_once(": ") {
        let (left, right) = (translate(left), translate(right));
        return format!("{left}: {right}");
    }
    let mut out = text.to_owned();
    for (english, finnish) in PHRASES {
        out = out.replace(english, finnish);
    }
    out
}

/// Finnish presentation of `text`. Finnish text passes through unchanged and
/// the function is idempotent. Text that is still English after translation
/// is framed as a technical detail (the original is kept verbatim).
pub fn localize(text: &str) -> String {
    if text.contains(FRAME) {
        return text.to_owned();
    }
    let (plain, position) = position_suffix(&text.replace('`', ""));
    let mut out = translate(&plain);
    if let Some(position) = position {
        out.push_str(&position);
    }
    if still_english(&out) {
        // Keep a Finnish lead-in ("Palikkaa ei voitu lisätä: ...") readable.
        if let Some((lead, detail)) = text.split_once(": ") {
            if !still_english(&translate(lead)) {
                return format!("{}: {FRAME}{detail}", translate(lead));
            }
        }
        format!("{FRAME}{text}")
    } else {
        out
    }
}

#[cfg(test)]
/// True when `text` is not a bare English sentence: Finnish, or framed.
pub fn is_presentable(text: &str) -> bool {
    text.contains(FRAME) || !still_english(text)
}

#[cfg(test)]
mod tests {
    use super::{is_presentable, localize};

    #[test]
    fn finnish_messages_are_untouched() {
        for text in [
            "Tallennus epäonnistui: levy on täynnä",
            "Projekti tallennettu: demo",
            "Vienti peruttu",
        ] {
            assert_eq!(localize(text), text);
        }
    }

    #[test]
    fn known_phrases_are_translated_inside_the_wrapped_message() {
        assert_eq!(
            localize("Palikkaa ei voitu lisätä: output already exists"),
            "Palikkaa ei voitu lisätä: output on jo olemassa"
        );
        assert!(localize("duration must be finite").contains("äärellinen"));
    }

    #[test]
    fn unknown_english_is_framed_in_finnish_not_shown_bare() {
        let out = localize("The renderer could not allocate a frame");
        assert!(out.starts_with("Virhe (tekninen lisätieto englanniksi): "));
        assert!(out.ends_with("The renderer could not allocate a frame"));
        // A Finnish lead-in stays readable and the detail is framed.
        let out = localize("Palikkaa ei voitu lisätä: The renderer could not allocate");
        assert!(
            out.starts_with("Palikkaa ei voitu lisätä: Virhe (tekninen"),
            "{out}"
        );
        // Idempotent: a message that passes the layer twice is not re-framed.
        assert_eq!(localize(&out), out);
    }

    #[test]
    fn serde_variant_errors_from_the_settings_file_are_finnish() {
        let out = localize(
            "unknown variant `Sepia`, expected one of `System`, `Light`, `Dark` at line 3 column 14",
        );
        assert_eq!(
            out,
            "tuntematon arvo Sepia; sallitut arvot: System, Light, Dark (rivi 3, sarake 14)"
        );
        assert!(is_presentable(&out));
        assert_eq!(
            localize("Asetukset: missing field `version` at line 1 column 2"),
            "Asetukset: puuttuva kenttä version (rivi 1, sarake 2)"
        );
    }

    #[test]
    fn worker_and_library_messages_are_translated_with_values_kept() {
        assert_eq!(localize("unknown actor Emma"), "tuntematon hahmo Emma");
        assert_eq!(localize("scene 4 does not exist"), "kohtausta 4 ei ole");
        assert_eq!(
            localize("Projekti: MotionScript validation: unknown actor Aino"),
            "Projekti: MotionScript-tarkistus: tuntematon hahmo Aino"
        );
    }

    /// Every `#[error("...")]` literal in the workspace, with placeholders
    /// filled in. The crates keep these in English, so each must pass through
    /// the localization layer without reaching the user as bare English.
    fn library_error_messages() -> Vec<String> {
        fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    if path.file_name().is_some_and(|n| n != "target") {
                        walk(&path, out);
                    }
                } else if path.extension().is_some_and(|e| e == "rs")
                    && path.file_name().is_some_and(|n| n != "fi_errors.rs")
                {
                    out.push(path);
                }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut files = Vec::new();
        walk(&root.join("crates"), &mut files);
        walk(&root.join("apps"), &mut files);
        let mut messages = Vec::new();
        for file in files {
            let text = std::fs::read_to_string(file).unwrap();
            let mut rest = text.as_str();
            while let Some(at) = rest.find("#[error(") {
                rest = &rest[at + "#[error(".len()..];
                let end = rest.find(")]").unwrap_or(rest.len());
                let attribute = &rest[..end];
                let mut message = String::new();
                let mut chars = attribute.chars().peekable();
                while let Some(c) = chars.next() {
                    if c != '"' {
                        continue;
                    }
                    while let Some(c) = chars.next() {
                        match c {
                            '"' => break,
                            '\\' => match chars.next() {
                                Some('\n') => {
                                    while chars.peek().is_some_and(|c| c.is_whitespace()) {
                                        chars.next();
                                    }
                                }
                                Some(other) => message.push(other),
                                None => {}
                            },
                            c => message.push(c),
                        }
                    }
                    break; // only the format string, not its arguments
                }
                // Fill `{name}` / `{0:?}` placeholders.
                let mut filled = String::new();
                let mut inside = false;
                for c in message.chars() {
                    match c {
                        '{' if !inside => inside = true,
                        '}' if inside => {
                            inside = false;
                            filled.push_str("x1");
                        }
                        _ if !inside => filled.push(c),
                        _ => {}
                    }
                }
                if !filled.trim().is_empty() {
                    messages.push(filled);
                }
            }
        }
        messages
    }

    #[test]
    fn no_library_error_reaches_the_user_as_bare_english() {
        let messages = library_error_messages();
        assert!(messages.len() > 150, "found only {}", messages.len());
        let mut bare = Vec::new();
        let mut translated = 0;
        for message in &messages {
            let out = localize(message);
            if !is_presentable(&out) {
                bare.push(format!("{message} -> {out}"));
            }
            if !out.contains("tekninen lisätieto") {
                translated += 1;
            }
        }
        assert!(bare.is_empty(), "bare English: {bare:#?}");
        // The table covers the messages a user can actually trigger; the rest
        // are framed. Guard against the table silently shrinking.
        assert!(
            translated * 100 >= messages.len() * 85,
            "only {translated} of {} messages translated",
            messages.len()
        );
    }

    #[test]
    fn pose_and_foot_lock_block_errors_are_finnish_with_next_steps() {
        let pose = localize(
            "MotionScript unsupported: motion sit for ALEX: body poses need a custom rig with legs",
        );
        assert!(pose.contains("oman rigin"), "{pose}");
        assert!(!pose.contains("body poses"), "{pose}");
        let lock = localize(
            "MotionScript unsupported: s1: foot_lock for ALEX: the move at 0 s must be straight and level (from y 756 to y 740)",
        );
        assert!(lock.contains("suora ja vaakasuora"), "{lock}");
        assert!(lock.contains("756") && lock.contains("740"), "{lock}");
        assert!(!lock.contains("foot_lock"), "{lock}");
        assert!(is_presentable(&lock) && is_presentable(&pose));
    }

    #[test]
    fn identifiers_and_numbers_do_not_trigger_the_marker() {
        assert_eq!(
            localize("Kohtaus scene_2: 24 fps"),
            "Kohtaus scene_2: 24 fps"
        );
    }

    #[test]
    fn unsupported_command_and_intake_messages_have_finnish_templates() {
        let cmd =
            localize("MotionScript unsupported: event dance: supported commands are speak, move");
        assert!(cmd.contains("ei tueta") && cmd.contains("dance"), "{cmd}");
        assert!(!cmd.contains("supported commands"), "{cmd}");
        for english in [
            "UnsupportedSceneMarker at bytes 10..20: scene markers are not implemented in this intake slice; one story scene per file",
            "UnrecognizedLine at bytes 4..9: expected a timed line '[start–end] …'; continuation lines are not supported",
        ] {
            let out = localize(english);
            assert!(!out.contains("Virhe (tekninen"), "{out}");
            assert!(!out.contains("not implemented") && !out.contains("continuation"), "{out}");
        }
    }
}
