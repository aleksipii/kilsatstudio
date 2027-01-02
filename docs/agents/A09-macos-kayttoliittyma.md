# A09 — macOS ja käyttöliittymä

> **Status: päivitetty 2026-12-26.** Käyttöliittymätasot 2 ja 3 ovat koodissa (`apps/studio-desktop/src/ui_levels.rs`, `ik_drag.rs`); PR #118 ja #210 yhdistetty. Graafista käsikokeilua ei ole tässä todennettu. Tarkistettu 2026-12-26 `git log`-historiasta; testejä ei ajettu.

Tila: **tasot 2 ja 3 toteutettu koodissa** (alun perin ready; KS-004, ORK-G2-02; PR #118 yhdistetty `a2ddf7f` käyttäjän luvalla; `done` odottaa G2:ta ja graafista käsikokeilua; `model_policy.rs` A07:n katselmuksella) · Portti: G3 · Tehtävä: KS-004 · Lähtö: commit `496a8a4`

## Tavoite

Tarjota avattava macOS-sovellus, jossa toisto, pysäytys ja aikahyppy toimivat, ja
kolme käyttöliittymätasoa (Progressive Disclosure). Rajata muistin ja resurssien omistus;
raskas työ pois tapahtumasilmukasta.

## Lähtötiedot

- `apps/studio-desktop/src/main.rs` (egui/eframe), `playback.rs`, `timeline_edit.rs`,
  `*_worker.rs`, `stick_studio.rs`, `webcam_pose.rs`, `studio_help.rs`
- `apps/studio-desktop/README.md`, `KAYTTOOHJE.md`
- `services/head-pose/` (Swift-apuohjelma)
- [ui-workspace.md](../ui-workspace.md), [ADR-A01-01](../a01-architecture.md)
- Raportin luvut 4.2 ja 5.1–5.2

## Nykytila (koodista)

- Työpöytäsovellus on egui/eframe (ADR-A01-01). SwiftUI-kuorta ei ole eikä sitä ole hyväksytty.
- Taustatyöt ovat erillisissä worker-moduuleissa; Kokoro-asennus, äänentoisto (rodio) ja
  päänseuranta-apuohjelma ovat olemassa.
- Kolmea nimettyä käyttöliittymätasoa ei löytynyt.

## Sallittu muutosalue

- `apps/studio-desktop/src/**`, `apps/studio-desktop/README.md`, `KAYTTOOHJE.md`
- Ei SwiftUI-uudelleenkirjoitusta ilman erillistä päätöstä (ADR-A01-01).

## Riippuvuudet

- Edeltää: G2 (A04–A08), A07 (No AI -politiikka), A06 (raahaus).
- Kuluttajat: A10 (macOS-käynnistyksen näyttö).

## Tehtävät — tarkistuslista

- [x] Taso 1 — Käsikirjoitus ja esikatselu: YAML-editori, kanvas, Play/Pause/Scrub.
- [ ] Taso 2 — Visuaaliset ohjaimet: viseemitarkistus ja ilme/asentoavaimet, pää, esineet ja
      kamera ovat tasolla 2, ja A06:n fysiikkaprofiilit (ζ) näkyvät vain luettavina.
      **Estetty:** profiilin valinnalla ei ole vielä kuluttajaa; vapautuksen ratkaisu on A04:n
      KS-003d.
- [ ] Taso 3 — Syväarkkitehtuuri: sääntöluettelo (vain luku), rig-nivelet, luut, vihjesäännöt,
      klipit ja jousiparametrit m, k, c (A06, vain luku) ovat tasolla 3. **Estetty:** IK-kohteen
      aikajanaraita ja ratkaisu kohtausarvioinnissa (A04, KS-003d); A05:n `solve_limb_ik` on valmis.
- [x] Tasovalinta tallentuu UI-tilaan, ei dokumenttiin (`Studio.ui_level`; ei `.kilsat`-tiedostossa).
- [x] Toisto, pysäytys ja aikahyppy käyttävät A04:n arvioijaa; testi
      `a09_transport_tests::play_pause_and_seek_show_the_same_evaluated_frame` (toisto ja aikahyppy
      osuvat 24 kHz:n ruudukolle ja antavat saman `motion_scene::evaluate`-tuloksen; pysäytys ei
      etene).
- [x] No AI -tila valittavissa projektikohtaisesti (`ProjectDocument.model_policy`, työkalupalkki);
      tiukassa tilassa puhesynteesiä, Kokoron asennusta/testiä, Rhubarb-kohdistusta ja kameran
      päänseurantaa ei käynnistetä. Repliikki ilman tuotua WAVia hylätään ennen työn alkua.
- [ ] Raahaus kirjautuu EventLogiin (A03) — **tehty** (`drag`/`release`, 24 kHz, jokainen ele
      päättyy yhteen vapautukseen, tallentuu `ProjectDocument.event_log`). **Estetty:** vapautus
      ei käytä A06:n jousta: A06:n `Spring::from_release` on mainissa, mutta EventLog → alkuarvot
      kuuluu A04:lle (KS-003d, ei avattu). Lisäksi kaikki raahauksen tapahtumat ovat samassa
      näytepaikassa (pysäytetty toistopää), joten `release_state` tarvitsee eleen oman aikaleiman —
      päätettävä KS-003d:ssä.
- [x] Synteesi, suuri lataus tai koodaus ei aja tapahtumasilmukassa (No AI -tarkistus tehdään
      ennen taustatyön käynnistystä; taustatyöt pysyvät workereissa).
- [x] Käynnistysohje README:ssä (`cargo run -p studio-desktop`); käynnistys kirjattu alla.
- [x] Näyttömuutosten editori (PR #130 katselmus): `composition.screens` lisäys, muokkaus ja
      poisto (off/kuva/video, sovitus, at, rajaus, nopeus, silmukka, napautukset), virheet
      paneelissa, jokainen muutos yksi Kumoa-askel (`screen_cues.rs`, yksikkö- ja historiatestit).
- [x] Videon tuonti `assets/screens/`-kansioon ja ffprobe-luenta taustalla; esikatselun
      proxy-purku rajatulla taustajonolla, eteneminen, peruutus ja puuttuvan FFmpegin tila
      (`screen_video_worker.rs`; testit väärennetyillä työkaluilla, oikea FFmpeg `#[ignore]`).
      Graafista käsikokeilua ei ole tehty. Työpöydän Vie video ei vielä pura täysikokoista videota.
- [x] Aikajanan zoomaus (Lähennä/Loitonna/Sovita, Cmd+vieritys ja nipistys osoittimen kohdalta,
      Cmd+=/-/0 kohdistettuna, sivuttaisvieritys ja liukusäädin, toistopään seuraaminen),
      monivalinta (Cmd- ja Shift-napsautus, Shift+↑/↓, Cmd+A, Esc), ryhmän siirto vetämällä tai
      Alt+←/→ ja ryhmän poisto vahvistuksella yhtenä Kumoa-askeleena, sekä päällekkäisten
      palkkien pinoaminen omille riveilleen (`timeline_view.rs`, `main.rs`; yksikkötestit ja
      otsakkeeton egui-ajo). Graafista käsikokeilua oikeassa ikkunassa ei ole tehty.
- [x] Tilarivin vakavuus (`status.rs`): virheet punaisina, huomautukset oranssina, ruudunlukijan
      nimi ja vihje alkavat vakavuudella; vanhentunut viesti korvataan kohtauksen yhteenvedolla;
      Tarkista/Kumoa eivät enää ilmoita "0 repliikkiä", ja äänen uudelleenvalmisteluohje näytetään
      vain kohtauksille, joissa on repliikkejä.

- [x] Oikean ikkunan löydökset, erä 3 (haara `fix/realwindow-batch3`, pohja PR #215):
      laukaisinselite pieneksi kulmaan näyttämön sisälle ja pois kasvojen päältä; näyttämölle
      vähimmäiskorkeus ja IK-/viseemiraidoille oma vieritettävä kaistale; raidan nimi ei peitä
      0 s:n avainta; luun valinta muuntaa tason sijainnin luun koordinaatteihin ja takaisin;
      jousiprofiilit ja suun muodot suomeksi; vaihtosarjat tasolla 2; Tikku-ukkostudio kysyy
      tallentamattomista muutoksista; aikaviivaimen napsautus osuu kokonaiseen ruutuun.
- [x] K01 (lopetus) ja K02 (palautus), haara `fix/k01-dock-quit`: järjestelmän lopetuspyyntö
      kysyy tallentamattomista muutoksista, palautuskopio kirjoitetaan myös viimeisen syötteen
      jälkeen ja tallennettu tai hylätty työ ei palaa. Oikeassa ikkunassa todennettu lopetuspyyntö,
      kysymysikkuna ja palautustarjous; painikkeiden napsauttaminen käsin on tekemättä.
- [x] K32 (käyttöliittymä), haara `feat/k32-ui`: Vienti-vaiheesta viedään kohtauksen ja koko
      jakson dialogi-, tehoste- ja musiikkiraidat WAV-tiedostoina uuteen kansioon taustalla.
      Todennettu vain yksikkö- ja otsakkeettomilla testeillä.

- [x] K13 (haara `feat/k13-controlled-actions`): toiminnot englanninkielisinä lauseina
      käsikirjoitusvaiheessa (`controlled_actions.rs`): esikatselu tekstinä, tukemattomat lauseet
      suomeksi ja käyttö estetty niiden ajan, käyttö yhtenä Kumoa-askeleena (korvaa projektin).
      Yksikkö- ja otsakkeettomat egui-testit; oikeassa ikkunassa ei kokeiltu.

- [x] Roadmap-PR 5 (haara `feat/line-editor`): repliikkieditori ja Tee jakso (`line_editor.rs`;
      D1-osa `motion-script/src/dialogue.rs`, D2 `motion-scene` `retext_line`). Yksikkö- ja
      otsakkeettomat egui-testit; oikeassa ikkunassa ei kokeiltu. Avoinna: U3:n hahmovalitsin
      nimille (MIKA → hahmo) ja D1:n live-ohjaustila (vaatii R4:n).
- [x] Tuotearvion K14 (käyttöliittymä) ja vanhentunut esikatselu, haara
      `feat/preview-and-rule-origins`: kirjoitettaessa näkyy viimeksi tarkistettu kuva merkittynä
      (`stale_preview.rs`), ja sääntöjen lisäysten lähde, pois käytöstä kytkeminen ja poisto ovat
      Muokkaa-välilehdellä (`rule_suggestions.rs`). Yksikkö- ja otsakkeettomat egui-testit;
      oikeassa ikkunassa ei kokeiltu. Avoinna: yksittäisen lisäyksen poisto (vaatii säännön
      skeemamuutoksen, `motion-script`, orkestroija).

- [x] K24 (haara `feat/pronunciation-ui`): nimen ääntämisen korjaus Puhe-välilehdellä ilman
      YAML:ia (`pronunciation_ui.rs`). Lausuasu tallentuu olemassa olevaan `pronunciations:`-karttaan
      muodossa `say: …` (`motion-lipsync/src/respell.rs`), ja `dialogue_jobs` sekä puheohjaus lukevat
      sen puheeseen; tekstitykset säilyvät. Yksi Kumoa-askel, Tee jakso säilyttää merkinnät. Testattu
      yksikkö-, välimuisti- (korvikeajoympäristö) ja otsakkeettomilla egui-testeillä; oikeaa mallia
      ei ajettu eikä oikeaa ikkunaa kokeiltu.

- [x] K31 (haara `feat/koeta-k31-kasvo-otto`): nauhoitetun kasvo-oton esikatselu näyttämöllä
      ennen lisäystä ja oton hylkäys (`webcam_pose.rs`, `main.rs`). Yksikkö- ja otsakkeettomat
      egui-testit syötetyllä otolla; kameraa ja oikeaa ikkunaa ei käytetty.

## Hyväksymisehdot

- Sovellus käynnistyy macOS:llä ohjeen mukaan (kirjattu laite, macOS-versio, commit).
- Toisto, pysäytys ja aikahyppy toimivat; tasot 1–3 ovat käytettävissä.
- Työtilan tarkistukset läpäisevät.

## Lopputulema

Odotettu: kolmitasoinen käyttöliittymä nykyiseen egui-sovellukseen, No AI -valinta,
raahausliitos, käynnistysohje ja kirjattu macOS-käynnistysnäyttö.

### Toteutunut lopputulema

Tietojen häviäminen (haara `fix/replace-undo-data-loss`): projektin korvaaminen ja Kumoa/Tee
uudelleen palauttavat nyt myös otosmerkinnät, tekstitysvalinnan, tallennuspolun ja -kansion,
raahaukset, hahmoreseptit, suun ajoitukset ja keskeneräiset repliikkimuutokset (`Binding`,
`project_history.rs`); "Ei tekoälyä" pysyy päällä. Repliikkimuutokset eivät siirry toiseen
projektiin, ja repliikkiluonnos tallentuu myös editorista poistumisen jälkeen. Regressiotestit
`line_editor.rs`:ssä; graafista käsikokeilua ei ole tehty.

K20 (osa, PR #323): rajausvaroitukset (`framing_warnings.rs`): puhujan leikkautuvat tai peitetyt
kasvot ja näkymätön liike tai ele. `fmt`, `check`, `clippy --all-targets` ja `test --workspace`
läpi paikallisesti macOS:llä; graafista käsikokeilua ei ole tehty. Kameran lukitus on tekemättä.

Haara `feat/a09-ui-levels`, pohja `60c7310`.

- Uusi `apps/studio-desktop/src/ui_levels.rs`: `UiLevel` (1–3), `Tool`-rajaus, tasovalitsin ja
  `DragRecorder` (EventLog v1, 24 kHz, enintään 64 välitapahtumaa elettä kohden).
- `motion-project`: valinnaiset kentät `model_policy` ja `event_log`; vanhat projektit avautuvat
  ennallaan. Huom: muutos on A09:n sallitun alueen ulkopuolella (`crates/motion-project`) ja
  vaatii A07:n/orkestroijan hyväksynnän.

Ajetut tarkistukset (Apple M1, iMac21,2, macOS 27.0.1 / 26A434):

- `cargo fmt --all --check` — läpi
- `cargo check --workspace` — läpi
- `cargo clippy --workspace --all-targets` — läpi, ei varoituksia
- `cargo test --workspace` — läpi (studio-desktop 279/279, motion-project 24/24)

Päivitetty mainin (`9c69902`, A05/A06/A08 G2) yhdistämisen jälkeen; tarkistukset ajettu uudelleen.

macOS-käynnistys: `cargo run -p studio-desktop` -binääri käynnistyi samalla laitteella ja pysyi
käynnissä ~13 s ilman virhetulostetta, sitten suljettiin. Ikkunaa ei kuvattu (näytön tallennuslupa
puuttui), eikä tasojen vaihtoa, raahausta tai No AI -valintaa kokeiltu käsin graafisesti; ne on
testattu vain yksikkötesteillä.

Näyttömuutokset ja videon tuonti (haara `feat/desktop-screen-cues`, pohja PR #135
`feat/screen-video-export-episode`): uudet `apps/studio-desktop/src/screen_cues.rs` ja
`screen_video_worker.rs`, liitos `main.rs`:ään (Muokkaa-välilehti, taso 2; esikatselun
`ArtContext.screen_videos`). Tarkistukset ja niiden tulokset on kirjattu PR:n kuvaukseen.
`real_ffmpeg_import_and_preview_decode` ajettiin paikallisesti Homebrew FFmpeg 9.0.2:lla (läpi).
Käyttöliittymää ei kokeiltu käsin.

Aikajana ja tilarivi (haara `feat/timeline-status`, pohja `origin/feat/studio-pro-pass`, PR #205):
uudet `apps/studio-desktop/src/timeline_view.rs` (näkymä, zoomaus, tikit, rivien pinoaminen,
monivalinta, ryhmän siirto) ja `status.rs` (vakavuus, luokittelu, vanhentumisen tunnistus,
yhteenvedot); liitokset `main.rs`:ään. Ryhmän siirto ja poisto tehdään peräkkäisillä
`motion_script::apply_event`/`remove_event`-kutsuilla yhdeksi historiamerkinnäksi (sama malli kuin
`motion_blocks::insert`). Tilarivin vanhat `self.status = …`-sijoitukset luokitellaan tekstistä;
selvät virhehaarat käyttävät `set_error`ia. Hahmo- ja huulisynkka-alueiden rivejä ei muutettu.
Tarkistukset ja tulokset on kirjattu PR:n kuvaukseen. Oikeaa ikkunaa ei avattu eikä mitään
napsautettu; testit ajavat egui-kontekstia ilman ikkunaa.

Oikean ikkunan erä 3 (haara `fix/realwindow-batch3`, pohja `edb5597` = PR #215 + main):
`swap_triggers.rs` (selite: `legend_rect`, kasvojen väistö, elisointi, tasolla 2 näkyvä paneeli),
`direct_manipulation.rs` (`face_bounds`), `main.rs` (näyttämön vähimmäiskorkeus, ohjainkaistale,
raitakaistale, ruutuun napsautus), `timeline_view.rs` (`lane_label`), `ik_drag.rs`,
`viseme_lane.rs` (suomenkieliset muotonimet), `xsheet_panel.rs`, `art_editor.rs`
(`rebase_layer`, `keep_stage_placement`), `ui_levels.rs` (`Tool::SwapTriggers`, profiilinimet),
`unsaved_guard.rs` (`Action::StickStudio`), `KAYTTOOHJE.md`. Kohdat 1, 2 ja 7 kokeiltiin oikeassa
ikkunassa (1408 × 773) ennen ja jälkeen; muut vain yksikkö- ja otsakkeettomilla egui-testeillä.
Tarkistukset ja tulokset ovat PR:n kuvauksessa.

Teema ja komponentit (haara `feat/ui-theme-components`, roadmap-PR 1, hyväksytty suunnitelma
`docs/design/proposal.md` luvut 4 ja 7): uudet `theme.rs` (tumma, vaalea ja molemmat
korkeakontrastiset tokenit, oma kohdistusrengas) ja `components.rs` (pää-, sivu- ja poistopainike,
valittu, syy-estetty, käynnissä, kortti, vaihepalkki). Teema on käytössä koko sovelluksessa.
Liitetty vain "Vie kohtaus" (pääpainike) ja kolme "Vahvista poisto" -painiketta; vaihepalkkia,
korttia, sivupainiketta ja käynnissä-tilaa ei ole vielä liitetty. Komponentit kuvattiin oikeassa
ikkunassa väliaikaisella, commitoimattomalla galleriaikkunalla (`docs/design/screens/`).
Näppäimistö- ja VoiceOver-käsikokeilua ei ole tehty.

Sovelluskuori (haara `feat/app-shell-stages`, roadmap-PR 3): kolme tasoa on korvattu neljällä
vaiheella (Käsikirjoitus, Hahmot ja paikat, Esikatselu, Vienti) ja "Asiantuntijatyökalut"-valinnalla
(uudet `shell.rs`, `inspector.rs`, `script_stage.rs`; `ui_levels.rs` sisältää enää raahaustallentimen
ja jousitaulukon). Kohteiden uudet paikat: `docs/design/app-shell-inventory.md`. Tason valintaa
koskevat yllä olevat kohdat kuvaavat aiempaa toteutusta. Ikkuna kuvattiin näkymittäin
(`docs/design/screens/shell-after-*.png`); näppäimistö- ja VoiceOver-käsikokeilua ei ole tehty.
Tarkistukset ovat PR:n kuvauksessa.

Ilman polkuja (haara `feat/no-paths`, roadmap-PR 2): uudet `projects.rs` (automaattiset projekti- ja vientikansiot,
ei korvausta) ja `voice_availability.rs` (selkeä viesti puuttuvasta äänestä). Perustilassa polkukentät ovat piilossa ja
tiedostot valitaan ikkunasta; asiantuntijatyökaluissa kentät näkyvät ennallaan. Puhepaketilla koottua sovellusta ei
rakennettu eikä ajettu, eikä tiedostonvalintaikkunoita tai "Näytä Finderissa" -painiketta napsautettu. Tarkistukset
ovat PR:n kuvauksessa.

Lopetus ja palautus, K01/K02 (haara `fix/k01-dock-quit`, pohja `d27ef5c`): `quit_menu.rs` on
korvattu `quit_hook.rs`:llä, joka lisää winitin sovellusdelegaattiin `applicationShouldTerminate:`-
metodin (yksi dokumentoitu `unsafe`-kohta). `recovery.rs` ajastaa seuraavan tarkistuksen ja poistaa
palautetun kopion tallennuksen jälkeen. Peruttu uloskirjautuminen tai sammutus on käynnistettävä
uudelleen.

Ajetut tarkistukset (MacBook Mac17,5, Apple A18 Pro, macOS 27.2.1 / 26B131): `cargo fmt --all
--check`, `cargo check --workspace`, `cargo clippy --workspace --all-targets` (ei varoituksia) ja
`cargo test --workspace` (1995 läpi, 0 virhettä, 16 ohitettu). Oikea sovellus ajettiin erillisessä
HOME-kansiossa väliaikaisella, commitoimattomalla testikytkimellä (merkitsee lähteen muutetuksi tai
jättää koukun asentamatta); lopetuspyyntö lähetettiin `NSRunningApplication terminate` -kutsulla:

- puhdas työ: sovellus sulkeutui;
- muutettu työ ilman koukkua: sovellus sulkeutui kysymättä (vika toistui);
- muutettu työ koukun kanssa: sovellus jäi käyntiin ja näytti Tallenna / Hylkää / Peruuta;
- `kill -9` ja uusi käynnistys: palautustarjous näkyi, ja lopetus vastaamatta säilytti kopion.

Dockin valikkoa, Cmd+Q:ta, uloskirjautumista ja ikkunan painikkeita ei napsautettu käsin.

Ääniraitojen vienti (haara `feat/k32-ui`, riippuu PR #320:sta): uusi
`apps/studio-desktop/src/stem_export.rs`; liitokset `main.rs`:ään ja `inspector.rs`:ään. Kansio
valitaan olemassa olevalla kansionvalitsimella, ja kohtaukset valmistellaan omassa säikeessä
samalla puhe- ja No AI -säännöllä kuin esikatselussa. Ajettu (arm64, macOS 27.2.1 / 26B131):
`cargo fmt --all --check`, `cargo check --workspace`, `cargo clippy --workspace --all-targets`
(ei varoituksia) ja `cargo test --workspace` (2012 läpi, 0 virhettä, 17 ohitettu). Oikeaa ikkunaa
tai kansionvalitsinta ei avattu, eikä tiedostoja avattu ulkoisessa äänieditorissa.

Tekstitysten vienti, K23:n käyttöliittymäosa (haara `feat/k23-ui`, PR #327, vaatii PR #319:n): uusi
`apps/studio-desktop/src/subtitle_export.rs`; Vienti-näkymästä SRT tai WebVTT valitulle kohtaukselle
ja valmistellulle koko projektille, kansiovalitsin ja uusi numeroitu tiedosto taustasäikeessä.
Ajettu: `cargo fmt --all --check`, `cargo check --workspace`, `cargo clippy --workspace
--all-targets` (ei varoituksia), `cargo test --workspace` (2015 läpi, 0 virhettä, 17 ohitettu).
Ei kokeiltu oikeassa ikkunassa eikä koko projektin polkua valmistellulla koosteella.

Avoinna: vapautuksen jousi ja IK-kohteet kohtausarvioinnissa (A04, KS-003d), sen jälkeen
profiilin valinta käyttöliittymään; graafinen käsikokeilu tasoista; `motion-project`-muutoksen
hyväksyntä (A07/orkestroija).

Aiemmat tallennukset, K35 (haara `feat/k35-ui`, riippuu PR #321:stä): `save_history.rs` säilyttää
enintään 10 tallennettua käsikirjoitusta projektia kohti sovelluksen tietokansiossa ja näyttää
muuttuneet vuorosanat ja otokset. Palautusta ei ole (jatkotyö). Graafista käsikokeilua ei ole tehty;
tarkistukset ovat PR:n kuvauksessa.

Ääntämisen korjaus, K24 (haara `feat/pronunciation-ui`): sovitut muutokset sallitun alueen
ulkopuolella ovat `motion-lipsync` (`respell.rs`, `say:`-arvot `Pronunciations::from_map`:ssa),
`motion-script` (`apply_pronunciation`) ja `motion-voice` (`dialogue_jobs`). Välimuisti koskee vain
Kokoroa: Piper ja macOS:n ääni tekevät kaikki repliikit uudelleen kuten ennenkin. ARPAbet-merkintöjä
mikään puheääni ei toteuta (paneeli sanoo sen), eikä repliikin omaa äänitiedostoa vaihdeta. Kuuntelua
oikealla Kokorolla, Piperilla tai macOS:n äänellä ei ole tehty. Tarkistukset ovat PR:n kuvauksessa.

Repliikkieditori (haara `feat/line-editor`): vaiheen 1 yläosassa rivit (puhuja, tunne, teksti,
tauko, kohtaus), lisäys, poisto palautuksella, järjestely ja koko tekstin liittäminen. Tee jakso
muodostaa `Story`-arvon ja vie sen olemassa olevaan tarinakääntäjään (arvioidut kestot) tai
puhetyöjonoon (mitatut kestot); korvaamisesta kysytään ensin ja käyttö on yksi Kumoa-askel.
Valmiin jakson repliikin tekstiä voi muuttaa, jolloin myöhemmät ajat siirtyvät. Keskeneräinen
luettelo tallentuu tiedostoon `line-draft.json` sovelluksen tietokansiossa. Automaattiohjauksen
rajoja ei muutettu. Sovitut muutokset sallitun alueen ulkopuolella: `crates/motion-script`
(`dialogue.rs`, `story.rs`:n `Serialize`) ja `crates/motion-scene` (`event_edit.rs`).
Tekemättä: nimien hahmovalitsin kuvineen, `direction:`-live-ohjaus (R4), esikatselu tyhjenee
edelleen MotionScript-tekstiä kirjoitettaessa Tarkista-painallukseen asti. Sovellusta ei
käynnistetty eikä puhetta tuotettu oikealla mallilla. Tarkistukset ovat PR:n kuvauksessa.

**Vienti, pystykuva ja kontrasti (2026-12-29):** koko projektin viennin muodot ja
sivupaneelien rivit mahtuvat 290 pisteen paneeliin; aikajanan palkkien tekstit ovat
vähintään 4,5:1; projektin asetuksissa on 16:9-, 9:16- ja 1:1-valinnat ja pariton
MP4-koko ilmoitetaan suomeksi ennen vientiä; rajausvaroitus huomaa kesken loppuvan
lavasteen ja sen alla seisovan hahmon, ja lattiaa voi jatkaa yhdellä kumottavalla
muokkauksella. Tekemättä: automaattinen uudelleenrajaus (K30); vieritysalueiden
nimettömät Tab-pysäkit (egui 0.31:n `ScrollArea` tekee sisällöstään ja
vierityspalkeistaan kohdistettavia). Tarkistettu vain ikkunattomilla testeillä.

Vanhentunut esikatselu ja sääntöjen lähteet (haara `feat/preview-and-rule-origins`): MotionScript-
tekstin muokkaus pudottaa tarkistetun käsikirjoituksen kuten ennenkin, joten vienti, toisto,
tallennuksen johdannaiset ja muokkaukset pysyvät estettyinä; erillinen kopio vain piirretään,
merkinnällä "Esikatselu on vanhentunut". Epäonnistunut tarkistus säilyttää kuvan ja projektin
vaihto (`History::epoch`) hylkää sen. Säännön poisto tai käytöstä kytkeminen on tavallinen
käsikirjoitusmuutos (`apply_rules`, yksi Kumoa-askel). Automaattiohjaus säilyttää sen; Tee jakso
korvaa koko projektin eikä säilytä aiempia sääntöjä tai käsin tehtyjä muutoksia (ennallaan).
Aikajana on edelleen tyhjä vanhentuneessa tilassa. Tarkistukset ovat PR:n kuvauksessa.

**K08 ensikäyttö (haara `feat/koeta-k08-ensikaytto`):** käytettävyyskokeen paketti on
tiedostossa [usability-trial.md](../usability-trial.md). Kokeita ei ole pidetty. Ikkunattomassa
läpikäynnissä löytynyt vika korjattu: opastettu ja tyhjä uusi jakso saavat suomenkieliset äänet
(Piper) ja kohtaus on "Kohtaus 1". Puhetta ei kuunneltu eikä sovellusta käynnistetty.

Kasvo-otto, K31 (haara `feat/koeta-k31-kasvo-otto`): esikatselu rakentaa kopion siitä
käsikirjoituksesta, jonka lisäys tuottaisi (`apply_head_recording`), ja näyttää sen samalla
kompositorilla ja arvioijalla; lähdettä, historiaa ja toistopäätä ei muuteta. Toistopään siirto
säilyttää luonnoksen. Ei projektimuodon muutosta. Fyysistä kameraa, kamera-apuohjelmaa ja oikeaa
ikkunaa ei kokeiltu. Tarkistukset ovat PR:n kuvauksessa.

Ulkoasun läpikäynti (haara `fix/ulkoasu-lapikaynti`): näkymät piirrettiin ikkunatta PNG-kuviksi
uudella, ohitetulla testillä `ui_snapshot` (oma CPU-rasteroija, ei GPU-piirtäjä) koossa 1280 × 720 ja
1440 × 900, tumma ja vaalea teema. Korjattu: sivupaneelien leikkautuvat rivit, aikajanan
ääniosion peittäneet hahmoraidat, kohtaus- ja hahmolistat luontityökalujen yläpuolelle,
näyttämön otsikkorivi, dialogien sijainti, kenttien tekstin keskitys ja "-0 s". Avoinna: vaalean
teeman tummat estetyt painikkeet (nykyinen 4,5:1-vaatimus estää vaalennuksen), aikajanan pieni
raitakorkeus 1280 × 720 -ikkunassa ja esimerkin hahmot päällekkäin hetkellä 0 s. Oikeaa ikkunaa
ei avattu.

Helppokäyttöisyys, erä 1 (haara `feat/helppokayttoisyys-1`): ensikäynnistyksen esimerkki on nyt
`examples/tervetuloa.kilsat` (tuottaa `scripts/generate_welcome_example.py`): kaksi Tikku-ukkostudion
hahmoa erillään kahvilataustalla, äänetön lähde ja suomenkieliset repliikit. Alapalkin oikeassa
reunassa on jokaisessa vaiheessa yksi korostettu seuraavan askeleen painike (`next_step.rs`);
"Tee jakso" ja "Vie kohtaus" siirtyivät siihen. Jakson rajat ja viennin ohje ovat suljettuina
osioina. Yksikkö-, ikkunattomat egui-testit ja `ui_snapshot`-kuvat; oikeaa ikkunaa, VoiceOveria
tai näppäimistöä ei kokeiltu eikä käyttäjäkoetta pidetty. Tarkistukset ovat PR:n kuvauksessa.

Helppokäyttöisyys, erä 2 (haara `feat/helppokayttoisyys-2`): kun kohtauksen puhetta ei voi tehdä,
Vienti-vaiheen "Seuraava: valmistele ääni" -painikkeen vieressä ovat "Vie ilman ääntä" ja "Tuo
äänite" (ensimmäiselle äänittömälle repliikille). Aikajanan hahmoraidalla eri lajit jakavat rivin
ja uusi rivi tehdään vain päällekkäisille palkeille; esimerkin molemmat hahmot näkyvät koossa
1280 × 720 ja 1440 × 900, kun puhetta ei ole valmisteltu. Tervetuloikkunan ja Puhe-välilehden
pitkät tekstit ovat lyhyitä rivejä, joiden koko teksti on vihjeessä ja ruudunlukijalla. Kun puhe on
valmisteltu, päällekkäiset palkit voivat vaatia raitojen vierittämistä; tätä ei ole nähty oikealla
puheella. Yksikkö-, ikkunattomat egui-testit ja `ui_snapshot`-kuvat; oikeaa ikkunaa, VoiceOveria
tai näppäimistöä ei kokeiltu. Tarkistukset ovat PR:n kuvauksessa.

## Kopioitava tehtävänanto

> Toimi agenttina A09. Lue `AGENTS.md`, `docs/agents/README.md` ja
> `docs/agents/A09-macos-kayttoliittyma.md`. Rakenna nykyiseen egui-sovellukseen;
> älä aloita SwiftUI-siirtoa. Tee tarkistuslistan tehtävät, aja tarkistukset ja päivitä
> tarkistuslista sekä Toteutunut lopputulema.
