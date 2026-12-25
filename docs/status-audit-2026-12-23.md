# Tilakatsaus 2026-12-23: mitä on tehty ja mitä ei

Pohja: `main` kohdassa `51dbf88` (PR #268). Päivitetty 2026-12-23 kohdassa `6d6a080`: #269–#274 ja #280 yhdistetty (ks. kohta 3.5 ja 6). Tämä on tilannekuva, ei hyväksyntä. Mikään tässä
ei väitä, että tuote, malli, laite tai taide olisi hyväksytty.

## Luottamustasot

Jokainen väite kuuluu yhteen tasoon. Pidä ne erillään.

| Merkintä | Merkitys |
| --- | --- |
| **V** | Varmistettu: ajettu tai luettu itse tässä katsauksessa (komento ja tulos tiedossa) |
| **L** | Luettu koodista tai dokumentista vain luku -agentin toimesta. Testejä **ei ajettu**; "testi on olemassa" ei tarkoita, että se menee läpi |
| **?** | Ei varmistettu |

Testimäärät ovat `#[test]`-attribuuttien lukumääriä (L), ellei toisin sanota.
Uusin varmistettu kokonaistulos: `cargo test --workspace` **1922 läpi, 0 epäonnistunutta, 16 ohitettua**,
`cargo fmt --check` ja `cargo clippy --workspace --all-targets` (0 varoitusta), ajettu macOS:llä
(Apple Silicon) aallon 1 yhdistetyllä tarkistuksella (#270–#273 yhdessä väliaikaisessa haarassa) ennen yhdistämistä (V).
Aiempi tulos 1911 läpi oli #267:n haarassa. 1922 ei ole ajettu `main`-haaran nykyisellä kärjellä (`6d6a080`);
#274 on vain dokumentteja ja #280 on `serde`-versionnosto, jota ei ajettu erikseen.

## 1. Mitä on tehty (toteutettu ja testikoodi olemassa)

| Alue | Tila |
| --- | --- |
| MotionScript: jäsennys, validointi, kääntäjä, diagnostiikka | Tehty (L): luokat Syntax, Schema, Version, Reference, Time, Unsupported, Validation, Limit; tuntemattomat komennot raportoidaan, ei ohiteta; raja 1 MiB / 1024 solmua / syvyys 32 kääntäjässä |
| `kilsat_story`, ScriptIntent, `auto_direction`, sääntömoottori | Tehty (L); ei `priority`-kenttää eikä ketjutusta (päätökset A03-D1/D2 vastaavat koodia) |
| Kontrolloitu englanti `interpret_en` (V3-viipale) | Tehty kirjastona (L, 10 testiä). **Ei kytketty työpöytään (V)** |
| Aikajana ja determinismi (`motion-scene`) | Tehty (L): seek = peräkkäinen toisto -testit |
| Projektin tallennus (versiot 1–3) | Tehty (L). Epäily, että `validate()` hylkäisi version 3:n, osoittautui vääräksi: `decode` asettaa versioksi `FORMAT_VERSION` latauksen jälkeen (V) |
| Rigit, IK, fysiikka, animaatioleikkeet | Tehty (L) |
| SVG-tuonti | Tehty (L, 13 integraatiotestiä) |
| Renderöinti: SVG → PNG (resvg), valot, sekoitus, rajaus, parallaksi | Tehty (L). Esikatselu ja vienti jakavat `sequence::compose`-funktion (L) |
| Vienti: PNG/SVG-sarjat, MP4, GIF/WebM, storyboard, animatic | Tehty (L); oikea ffmpeg-koodaus testataan vain `#[ignore]`-testeillä |
| Työpöytä: aikajana, inspektori, tarinan tuonti, `auto_direction`, vienti, kumoa, suomennetut virheet | Tehty (L): 585 testiä; ei TODO/FIXME-merkintöjä |
| Ääni: tuonti, aaltomuoto, miksaus, yksi 24 kHz:n näytekello | Tehty (L) |
| Puhe: SpeechProvider-raja, Kokoro-sivuvaunu, Piper (suomi), sisältöön perustuva välimuisti | Tehty (L); testit käyttävät mockeja ja feikkejä |
| Huulisynkka: viseemit, kohdistuksen alkuperä (Manual / Forced / Estimated) | Tehty (L) |
| Asset-kirjasto, huonegeneraattori, `Manifest.world`, esimerkkipaketti | Tehty (V: 1911 testiä läpi #267:n haarassa, 1922 aallon 1 tarkistuksessa, `validate_library` 0 varoitusta) |
| Maailmamoottori W1, W2, W3, W4, W5, W6, W8 | Rakenteellisesti tehty (L): vain rakenne- ja determinismitestejä |
| Maailman renderöinti SVG/PNG:ksi (#263) | Tehty (V: kuvat katsottu): tasaisia suorakulmioita, ei taidearviota |
| CI: fmt, clippy `-D warnings`, koko työtilan testit (Ubuntu + macOS), GPU-sopimus, media-koodaus, Python-testit | Olemassa (L): 14 työnkulkua |

## 2. Mitä on olemassa mutta ei kytketty mihinkään (V)

Näille ei löydy yhtään kutsujaa tuotantokoodissa (ei `crates/`, ei `apps/`, pois lukien omat testit ja
esimerkit). Tarkistettu `grep`-haulla tässä katsauksessa.

- Maailmamoottorin moduulit `plan`, `envelope`, `stairs`, `terrain` (myös `street_graph`), `flora`,
  `water`, `wear`, `program`, `placement`, `nav`, `checks`, `repair`.
- `motion-art::astronomy` ja `motion-art::weather`: vain testit ja esimerkki.
- `controlled_language`: vain `pub mod` -rivi `motion-script/src/lib.rs`:ssä; työpöytä ei käytä sitä.
- ProRes- ja OTIO-vienti: koodi ja testit olemassa; työpöydän vientityöntekijät eivät käytä (L).
- GPU-renderöinti: kokeellinen, oletuksena pois; tuotannon esikatselu ja vienti kulkevat CPU:n kautta (L).

Ainoa maailmamoottorin tuotantokytkentä: `Manifest.world` → `derive` → kokoonpano (V).

## 3. Mitä on tekemättä

### 3.1 Kehitys (ei aloitettu)

- **V1** (tuonti, kissahahmo): ei aloitettu. PSD-tuonnista on vain esitutkimus ja repon ulkopuolinen koe.
- **V2** (mesh/riggaus), **V4** (K1-näyttely), **V5–V9**: ei aloitettu (L).
- **W7** (Fresco-ympäristön tuonti): ei aloitettu; odottaa oikeaa Fresco-tiedostoa ja V1-päätöstä.
- **V0** vain osittain: K2:n käännösmittaus tehty; ihmisen aika, oikea Fresco-vienti ja käsimittaus puuttuvat.
- Kontrolloitu englanti: ei työpöydällä, ei suomea, ei monikkoa, viittauksia tai kamera-/valolauseita.
- Maailmamoottori: sää ei ole koottuun dokumenttiin eikä renderiin; aurinkovalot lisätään vasta renderissä;
  mikään osa ei ole työpöydällä; kaupunkiverkko ei tuota `WorldModel`-sisältöä.

### 3.2 Avoimet sopimuspyynnöt (omistajan päätös)

Fog vs Atmosphere; kerros/korkeuskenttä; ulko-oven tyyppi; lisää `ZoneKind`/`EntityKind` (kasvit, vesi);
lukkokenttä (nyt `QcOptions.locked`). W8:n `ItemUnplaceable` ja `BelowMinimum` eivät synny `audit()`:ssa.

### 3.3 Tuotteen hyväksyntä (dokumentoitu tekemättömäksi, ei väitetä tehdyksi)

- **Ikkunatestit**: yksikään V1/V3/W-ominaisuus ei ole ikkunatestattu. Painikeauditissa 415 kontrollia, 56
  klikattu headless-tilassa, 343 vain koodikatselmoitu (L). Vanhan ammattihyväksynnän (2026-12-15) monta
  kohtaa KAATUI tai oli testaamatta; myöhempien aaltojen korjauksia ei ole kirjattu takaisin.
- **VoiceOver**, ikkunakoko, saavutettavuus: testaamatta.
- **Oikea Kokoro-synteesi Apple Siliconilla**: sivuvaunun CPU-ajo 2026-12-15 (40 lausetta, 2 ääntä) on
  dokumentoitu, mutta raakadataa ei ole commitoitu; hyväksyntälistan rivit ovat kaikki `[ ]`. Muut
  kiihdytyspolut (Metal/Core ML/ONNX) arvioimatta.
- **Pakotettu kohdistus ja huulisynkan laatu**: Rhubarbin macOS-binääri on x86_64 eikä toimi ilman Rosettaa;
  mittausdokumentti kieltää itse validoivansa huulisynkkaa; Kokoron aikaleimat poikkeavat lopussa noin +288 ms.
- **Äänilaite, toisto, A/V-ajautuma, Metal-suorituskyky, webkamera/pään asento**: fyysisellä Macilla testaamatta
  (24 skenaariota listattu, CI kattaa 0).
- **Taidearvio**: maailmamoottori, parallaksi, tyylit ja liikkeet ilman ihmisarviota.

### 3.4 Julkaisu ja lisenssit

- Developer ID -allekirjoitus ja notarisointi: toteutettu ja yksikkötestattu, **ei ajettu oikealla identiteetillä**.
- Ei `v1.0.0`-tagia eikä GitHub Release -vaihetta (vaatii erillisen luvan).
- Puhemalleja ei ole paketissa (valinnainen `SPEECH_BUNDLE_DIRECTORY`); paketoitua puhetta ei testattu offline.
- Avoimet lisenssikohdat (`docs/dependency-audit.md`, 7 kohtaa): Kokoron per-ääni-oikeudet, Piperin
  GPL-3.0 -lähdevelvoite, eSpeak NG, FFmpeg-binäärin lisenssi, wheelien natiivikirjastot, Anton ja CMUdict
  hyväksymättä, transitiivinen audit. `distribution_approved: false`.
- Storytold-rajoitus: viittauksia ei löytynyt koodista, skripteistä, työnkuluista eikä riippuvuuksista
  (L); `Cargo.lock`-hakua ei ajettu erikseen (?).

### 3.5 Tekninen velka ja riskit

| Kohde | Tila |
| --- | --- |
| Työpöydän UI-säie | **Korjattu #273:lla (2026-12-23)**: tarinan tuonti, tarinan puheen esitarkistus ja `auto_direct_dialogue` ajetaan nyt `story_worker.rs`:ssä. Natiivia ikkunaa ei ajettu, kestoja ei mitattu; työtä ei voi keskeyttää (vanhentunut tulos hylätään) |
| Näytekello | **Korjattu #271:llä (2026-12-23)**: `seconds_to_sample_at` on yksi sääntö (lähin näyte) sijoittelulle, seekille ja cue-ajoille. Viseemirajat (`sample_boundary`) ovat tarkoituksella `ceil`, eli yksi sääntö ei kata niitä; seek-pyöristys muuttui (esim. 4 Hz: 0,499 s antaa kehyksen 2, ennen 1) |
| `motion_script::parse()` | **Korjattu #272:lla (2026-12-23)**: yli 1 MiB:n lähde hylätään ennen YAML-jäsennystä (`Error::Validation`). Kääntäjän uudelleenserialisoitu `script`-osa voi teoriassa ylittää rajan; ei testattu |
| `main.rs` | 15 500 riviä (27 % työpöydän koodista); `motion-script/src/lib.rs` 4 890 ja `story.rs` 2 977 riviä |
| `unwrap`/`expect` | Tuotantokoodissa muutamia, jotka nojaavat aiempaan validointiin (esim. `main.rs:3877, 4328, 4370, 5865`, `rules.rs:304, 338`); käyttäjäsyötteellä laukeavia ei varmistettu |
| Viennin aikaraja | Koodausvaiheen aikaraja kiinteä 300 s, ei skaalaudu pituuden mukaan; ffmpeg-vaiheessa ei edistymistietoa (L) |
| Pysyvä työjono | `motion-jobs` on rajattu työntekijäjoukko + DAG; uudelleenkäynnistyksen kestävää jonoa ei ole |
| CI | `dependabot.yml` lisätty (#270, yhdistetty `669f58b`; cargo ja github-actions, viikoittain, enintään 3 avointa PR:ää kummallekin) ja ensimmäinen Dependabot-PR (#280, serde) on jo yhdistetty. Puuttuu yhä: `rust-toolchain.toml` (toolchain `stable`, käännökset eivät toistettavia), `deny.toml` (`cargo-deny` ei asennettu eikä lisenssilistaa voitu johtaa), cargo-audit. Testit ajetaan `macos-latest`-runnerilla, paketointi `macos-15`:llä. macOS-työt peruuntuvat usein ilman runneria (kapasiteetti), joten "vihreä" ei ole aina vahvistettu |
| `.gitignore` | **Korjattu #270:llä (`669f58b`)**: lisätty `*.safetensors`, `*.gguf`, `.env`, `*.p12`, `*.pem`, `.DS_Store`, `*.dmg`; `git ls-files -ci --exclude-standard` on tyhjä. `*.bin` jätettiin tarkoituksella pois; kaikki `*.wav` on yhä estetty |
| iPad-sovellus | Ei yksikkötestikohdetta; CI vain `xcodebuild build` ilman allekirjoitusta/testejä; toteutuksen laajuus (8 Swift-tiedostoa) lukematta rivi riviltä (?) |
| Epävarmat lähdearvot | Astronomian Meeus-esimerkit ja kuun vaiheiden almanakka-arvot kirjattu "muistista, ei haettu uudelleen" (testitiedostossa) |
| Maailmamoottorin moduulit | `terrain`/`flora`/`water`/`wear` katettu vain 9 `nature_tests`-testillä; panikoivien kutsujen määrä käyttäjäsyötteellä mittaamatta |

## 4. Omistajapäätökset, jotka odottavat

Kehityssuunnitelman luku 5 (8 kohtaa): ulkoisen tekoälyn käyttö, kontrolloidun kielen L2, aloitus K1:llä,
ensimmäinen hahmotyyppi (kissa), taiteen arvioija, A03-D1/D2:n uudelleenavaus, suomi vai englanti ensin,
Fresco-tiedostot ja vientimuoto. Päätösten kirjausta ei löytynyt dokumenteista (?). Lisäksi kohdan 3.2
sopimuspyynnöt, `a01-open-decisions.md` (tila "review") ja kohdan 3.4 lisenssi- ja julkaisupäätökset.

## 5. Dokumentit, jotka ovat ristiriidassa tai vanhentuneet

- `docs/world-engine-agents.md`: korjattu (tila-taulukon W-rivit merkitty yhdistetyiksi #255:n kautta).
- `docs/master-progress.md`: otsikko päivitetty, #269/#274/#280 kirjattu.
- `docs/remaining-work.md` (2026-10-25), `HANDOFF-CODEX.md` (2026-12-14, seuraamaton tiedosto) ja
  `docs/professional-acceptance-status.md` (2026-12-15) ovat vanhentuneita; kahteen ensin mainittuun dokumenttiin
  on lisätty vanhentumisbanneri (HANDOFF-CODEX.md:tä ei muutettu).
- `docs/autonomous-studio-development-plan.md`: "ei toteutusta" -rivi merkitty vanhentuneeksi; vaihetilataulukkoa ei ole.
- #250–#267: "CI vihreä" on osin vahvistamatta, koska macOS-työt olivat kesken yhdistettäessä.

## 6. CI-tila

**Päivitys 2026-12-23 (V, `gh run list`):** `main`-kärjen `6d6a080` ajoista vain `Stick studio asset pack` oli valmistunut (onnistui); `Koeta Studio release app`, `macOS practical preview`, `Export QA`, `Audio foundation`, `Asset library`, `iPad app` olivat jonossa ja `Screen slots` kesken. Edellisen kärjen `4ab5803` `iPad app`, `Export QA` ja `Koeta Studio release app` peruuntuivat (cancelled). Mainin CI on siis **vahvistamatta vihreäksi**. Työnkulkuja on 14; `rust-toolchain.toml` ja `deny.toml` puuttuvat edelleen.

### Alkuperäinen katsaus (PR #267)

PR #267 (yhdistetty): `apple-silicon-preview`, molemmat `gpu-contracts (macos-latest)`, molemmat
`gpu-contracts (ubuntu-latest)`, molemmat `media-encoding` ja `real-asset-pack` läpi; molemmat
`rust (ubuntu-latest)`, molemmat `rust (macos-latest)`, `g2-export-macos`, `ipad-build` ja `library-macos`
vielä kesken. Mainin ajoista ei ole tässä katsauksessa uutta tulosta.

## Update 2026-12-26

Lisäys; yllä oleva tilannekuva on ennallaan. Seuraavat kohdat on korjattu `main`-haarassa tämän katsauksen jälkeen (PR-numerot `git log --merges` -tiedoista; testejä ei ajettu tämän dokumenttipäivityksen yhteydessä):

- Työkaluketjun pinnaus: `rust-toolchain.toml` (1.100.1, #282) ja Apple-käännöskohteet (#291). `deny.toml`/cargo-audit puuttuu edelleen.
- Viennin aikaraja ja edistyminen: koodauksen aikaraja skaalautuu tulosvideon kestoon ja FFmpegin `-progress`-virtaa luetaan (#286, `crates/motion-export/src/encode_progress.rs`). Oikean FFmpegin ajo on edelleen vain `#[ignore]`-testeissä.
- World-paneeli: `apps/studio-desktop/src/world_panel.rs` tuo kirjastopaikan maailman valot kohtaukseen (#283); sää ei ole mukana.
- Luotettavuus ja saavutettavuus: #285, #284. CI-karsinta: #288.
