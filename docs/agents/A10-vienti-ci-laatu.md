# A10 — Vienti, CI ja laadunvarmistus

> **Status: päivitetty 2026-12-26.** PR #123 ja #126 on yhdistetty. Täyden HD:n suoratoistoprofiili on olemassa (`StreamingProfile::full_hd_24` tiedostossa `crates/motion-export/src/streaming.rs`). Oikea FFmpeg-ajo vain `#[ignore]`-testeissä: ei tässä todennettu. Tarkistettu 2026-12-26 `git log`-historiasta; testejä ei ajettu.

Tila: **vienti-QA yhdistetty** (alun perin review; PR #123, #126) · Portit: G3–G4 · Tehtävät: KS-004, KS-005 · Lähtö: commit `496a8a4`

## Tavoite

Varmistaa ruutuaikaan perustuva vienti (`t = frame / fps`), äänen synkronointi,
regressiotarkistukset ja suorituskykymittaus; tuottaa toistettava vientikomento,
CI ja tulosraportti.

## Lähtötiedot

- `crates/motion-export/src/lib.rs` (`export_scene*`, `Progress`, `Report`, `Error`),
  `media.rs` (paikallinen FFmpeg), `sequence.rs`, `streaming.rs`, `tests/`
- `.github/workflows/*.yml` (audio, macos-preview, macos-release, stick-studio-preview, …)
- [frame-export.md](../frame-export.md), [media-export.md](../media-export.md),
  [fullhd-performance.md](../fullhd-performance.md), [practical-testing.md](../practical-testing.md),
  [build-evidence.md](../build-evidence.md), `docs/evidence/`

## Nykytila (koodista)

- PNG/SVG-ruutuvienti ja FFmpeg-koodaus käyttäjän valitsemalla paikallisella FFmpegillä.
- CI ajaa Rust- ja Python-testit macOS:llä ja Ubuntulla sekä esikatselu-/julkaisutyönkulut.
- Mallittoman ympäristön koko ketjun ajoa ei ole kirjattu.

## Sallittu muutosalue

- `crates/motion-export/**`, `.github/workflows/**`, `tests/`, `docs/evidence/`,
  vienti- ja suorituskykydokumentit.

## Riippuvuudet

- Edeltää: G2 (A04–A08), A09 (macOS-sovellus).
- Kuluttaja: orkestroija (G4-hyväksyntä).

## Tehtävät — tarkistuslista

- [x] Varmista ja dokumentoi, että vienti laskee jokaisen ruudun ajasta `t = frame / fps`
      samalla arvioijalla kuin esikatselu.
      → `encode_frame` käyttää `motion_audio::clock::frame_to_sample`a; testi
      `export_preview_parity_tests`; `docs/frame-export.md`.
- [x] Testi: ruutumäärä = `frame_count(kesto, fps)`; äänen kesto näytteinä vastaa videota
      sovitulla toleranssilla. → `tests/g2_export.rs` (G2 + 6 fps × 5 kestoa;
      toleranssi alle yhden ruudun).
- [x] Epäonnistuva vienti (puuttuva FFmpeg, täysi levy, peruutus) → tyypitetty virhe,
      osittaiset tiedostot siivotaan tai merkitään; testi. → `Error::EncoderUnavailable`,
      `Error::PartialOutput`; täysi levy oikealla 2 MiB RAM-levyllä.
- [x] Toistettava vientikomento G2-näytekohtaukselle (README tai skripti).
      → `--example g2_export`, [docs/evidence/g2-export](../evidence/g2-export/README.md).
- [x] Regressio: G2-kohtauksen ruutuhashit tai kuvavertailu CI:hin.
- [x] Mallittoman polun CI-ajo: ei mallilatauksia, ei synteesi-/tunnistinprosesseja.
- [x] Suorituskykymittaus: laite, macOS, resoluutio, fps, kohtaus, commit; ei väitteitä
      60/120 FPS:stä tai 100 000 entiteetistä ilman mittausta.
- [ ] Kokoa G4-raportti: testit, vertailukuvat, macOS-käynnistys, vienti, mittaukset.
      (Odottaa G3:a: A09:n käyttöliittymä ja puhelin G2-kohtauksessa, KS-003c.)
- [x] ORK-LIB-01: asset-kirjaston CI-työnkulku `.github/workflows/asset-library.yml`
      (kirjoitettu ja YAML/shell-syntaksi tarkistettu paikallisesti).
- [ ] ORK-LIB-01: työnkulun ensimmäinen vihreä ajo macOS:llä (ajetaan vasta PR:ssä).

## Hyväksymisehdot

- Ruutumäärä, äänen kesto ja epäonnistuvan viennin käsittely on tarkistettu testein.
- CI ajaa uudet tarkistukset macOS:llä; tulokset linkitetty.
- Mittaustulokset sisältävät olosuhteet.

## Lopputulema

Odotettu: toistettava vientikomento, CI-laajennukset, regressiotarkistus, mittausraportti
ja G4-näyttökooste orkestroijalle.

### Toteutunut lopputulema

**A10 / KS-004 (vienti-QA) — 27.10.2026**, haara `feat/a10-export-qa`, pohja `main` `d9b88ae`.
Tila alun perin `review` (PR #123 sittemmin yhdistetty); ORK päättää hyväksynnästä.

- **Kello ja arvioija.** `encode_frame` laskee näytteen kanonisella kellolla
  (`motion_audio::clock::frame_to_sample`, ORK-G1-04) eikä omalla kopiolla. Testi
  `export_preview_parity_tests` (G2, ruudut 0, 1, 23, 47, 48, 72, 95): aika on täsmälleen
  `i / fps`, viety SVG on sama kuin suora `evaluate` + `render_svg_with_art`, ja
  esikatselun (`ScenePreview::render`) pikselit ovat samat kuin viedyn SVG:n rasterointi
  esikatselukokoon.
- **Ruutumäärä ja äänen kesto.** `tests/g2_export.rs`: G2 = 96 ruutua = `frame_count(4, 24)`,
  manifestin jokaisen ruudun näyte, WAV 96 000 näytettä; lisäksi 6 ruudunopeutta
  (7, 12, 24, 25, 30, 60) × 5 kestoa (0,04–2,5 s, myös 1/3 ja 1,01 s). Sovittu toleranssi:
  ääni `round(kesto × 24000)` näytettä ja ero videon pituuteen alle yksi ruutu.
- **Epäonnistuva vienti.** Uudet virhetyypit `Error::EncoderUnavailable { path }` ja
  `Error::PartialOutput { path, cause, cleanup }` (alkuperäinen virhe säilyy, jäänyt
  hakemisto nimetään); siivous yhdessä `discard_partial`-funktiossa (`lib.rs`, `media.rs`,
  `sequence.rs`). Testit: puuttuva/suhteellinen FFmpeg, peruutus 10 ruudun jälkeen,
  I/O-virhe kesken sarjan, epäonnistuva siivous (unix, ei-root) ja oikea täysi levy
  (ENOSPC, 2 MiB RAM-levy; `#[ignore]`, CI macOS ajaa).
- **Toistettava komento.** `cargo run --locked --release -p motion-export --example g2_export
  -- OUT_DIR svg|png|mp4 [--ffmpeg PATH] [--runs N]`; JSON-yhteenveto. Ohje:
  [docs/evidence/g2-export/README.md](../evidence/g2-export/README.md).
- **Regressio.** Koko 96 ruudun SVG-sarjan tiiviste ja ruudut 24/72 kaikilla alustoilla;
  PNG-ruudut 24/72 Apple Siliconilla (samat kuin A08:n kirjaamat vientihashit).
- **Mallittoman polun CI.** Uusi työnkulku `.github/workflows/export-qa.yml` (macos-15):
  `ModelPolicy::Strict` + `prepare_scene_model_free`, ajo `sandbox-exec`issä (verkko ja
  prosessit kielletty, paitsi vientiohjelma ja MP4:lle FFmpeg), tyhjä `HOME`,
  `PATH=/nonexistent`; tarkistukset: `HOME` tyhjä, ei mallitiedostoja, hiekkalaatikon
  kontrolli estää `curl`in ja `/bin/echo`n. MP4: 96 dekoodattua ruutua, ääni/video < 1/24 s.
- **Mittaus.** Paikallinen: iMac21,2 Apple M1 8 GiB, macOS 27.0.1, rustc 1.99.1, release,
  G2 1920x1080 24 fps 96 ruutua: SVG mediaani 30,4 ms, PNG 1531,9 ms (7 ajoa + lämmittely),
  [local-apple-m1.json](../evidence/g2-export/local-apple-m1.json). CI-ajurin mittaus
  työnkulun yhteenvedossa. Kyse on offline-viennin ajasta, ei toisto- tai esikatselu-FPS:stä;
  60/120 FPS:ää tai 100 000 entiteettiä ei ole mitattu eikä väitetä.
- **Paikalliset tarkistukset** (macOS 27.0.1, Apple M1): `cargo fmt --all --check` ok;
  `cargo check --workspace` ok; `cargo clippy --workspace --all-targets` 0 varoitusta;
  `cargo test --workspace` 976 läpäisi, 0 epäonnistui, 9 ohitettu. Täyden levyn testi
  ajettu erikseen RAM-levyllä: läpi.
- **CI macOS** (`Export QA`, mittaus commitissa `c594cb8` [ajo](https://github.com/aleksipii/kilsatstudio/actions/runs/40558399213); head `d5203c0` [ajo](https://github.com/aleksipii/kilsatstudio/actions/runs/40560366530) läpi): GitHub `macos-15`,
  VirtualMac2,1 Apple M1 (virtual) 3 CPU 7 GiB, macOS 15.7.9 (24G830), rustc 1.99.1.
  `g2_export` 7 läpi / 1 ohitettu, pariteettitesti läpi, täysi levy RAM-levyllä läpi,
  hiekkalaatikon kontrolli estää verkon ja prosessit, mallittomat SVG/PNG 96 ruutua ja
  96 000 näytettä (SVG-sarjan tiiviste = kirjattu), MP4: 96 dekoodattua ruutua, video 4,000 s,
  ääni 4,000 s. Ajoaika (5 ajoa): SVG mediaani 31,9 ms, PNG 3038,0 ms. Ensimmäinen ajo
  (`5fa82c8`) kaatui skriptivirheeseen MP4-vaiheessa; korjattu `c594cb8`:ssä.
  Lisäksi `Audio foundation` (`rust` macOS + Ubuntu) ajaa uudet testit `--workspace`-ajossa.
- **Rajaus (ORK-katselmus).** Hiekkalaatikko todistaa, ettei verkkoyhteyksiä eikä
  aliprosesseja ole; mallittomuuden takaavat `ModelPolicy::Strict` ja `DisabledSpeechProvider`.
  G2:ssa ei ole puhetta, joten tuotua WAVia ei ole vielä ajettu tiukalla polulla.
- **Jatkotyö 28.10.2026 (`feat/a10-export-followups`, PR #123:n jälkeen).**
  - Tiivisteillä on yksi lähde: `crates/motion-export/tests/support/g2.rs`
    (`G2_SCENE_SHA256`, `G2_SVG_*`, `G2_PNG_*`). Testi, `g2_export`-komento ja `Export QA`
    lukevat sen; työnkulun ympäristömuuttujakopio poistettiin. Kohtauksen muutos kaatuu
    ensin `G2_SCENE_SHA256`-tarkistukseen ohjeella päivittää tiivisteet samassa PR:ssä.
    Komento raportoi `sequence_matches_reference` ja päättyy virheeseen SVG-poikkeamasta.
  - Kiinteä `model_policy`-kenttä korvattiin kentällä `model_policy_refused`, joka luetaan
    ajon aikana `ModelPolicy::permit`-kutsuista.
  - Striimaava MP4 siivoaa epäonnistumisen jälkeen eksplisiittisesti ja palauttaa
    `Error::PartialOutput`in, jos siivous epäonnistuu (aiemmin virhe hukkui `Drop`iin).
    Testi `failed_streaming_cleanup_reports_the_cause_and_the_leftover_directory` (unix,
    ei root): vale-enkooderi lukitsee väliaikaishakemiston ja jumiutuu aikarajan yli.
  - Paikallinen mittaus uudelleen commitista `71ad594` (main `10b012a` + jatkotyö; SVG/PNG-
    vientikoodi sama kuin `10b012a`:ssa): SVG mediaani 30,5 ms, PNG 1964,7 ms (7 ajoa +
    lämmittely), [local-apple-m1-2026-10-28.json](../evidence/g2-export/local-apple-m1-2026-10-28.json).
    Kone oli kuormitettu (kuormitus noin 10/24), joten PNG:n 28 %:n ero 27.10. ajoon ei
    ole koodin ansiota tai syytä; kumpikaan ei ole eristetty vertailuajo.
  - Tarkistukset (macOS 27.0.1, Apple M1): `cargo fmt --all --check` ok; `cargo check
    --workspace` ok; `cargo clippy --workspace --all-targets` 0 varoitusta; `cargo test
    --workspace` 986 läpäisi, 0 epäonnistui, 9 ohitettu. Hiekkalaatikossa ajetut mallittomat
    SVG- ja PNG-viennit läpi (96 ruutua, SVG = viite).
- **Tekemättä.** G4-raportti (odottaa G3:a). MP4-vientiä ei ajettu paikallisesti (koneella ei
  FFmpegiä); se ajetaan CI:ssä. Fyysisen Macin GUI-esikatselun FPS:ää ei mitattu.
  KS-002h:n `tests/support`-kellokopio (`SAMPLE_RATE`-vakio) on yhä erillinen vakio.
  Mallittoman polun ajo tuodulla puheella odottaa A07:n KS-002e:tä (käyttäjän äänite ja
  käyttölupa). Tilan päivitys PR #123:n yhdistämisen jälkeen kuuluu orkestroijalle.

**A10 / ORK-LIB-01 (asset-kirjaston CI) — 28.10.2026**, haara `feat/asset-library`
(pohja `main` `9342979`). Tila `review`; ORK commitoi ja päättää hyväksynnästä.

- **Työnkulku** `.github/workflows/asset-library.yml` (`Asset library`), malli
  `export-qa.yml`/`stick-studio-preview.yml`: `runs-on: macos-15`, `timeout-minutes: 30`,
  `permissions: contents: read`, `concurrency` `asset-library-${{ github.ref }}` +
  `cancel-in-progress`. Triggerit `pull_request`, `push` (`main`, `feat/asset-library`)
  polkurajauksella (`crates/motion-library/**`, `crates/motion-art/**`,
  `examples/stick-studio/library/**`, `examples/stick-studio/props/**`,
  `scripts/generate_library_props.py`, `docs/asset-library.md`, `Cargo.toml`, `Cargo.lock`,
  työnkulku itse) ja `workflow_dispatch`. Actionit samat kuin muissa: `actions/checkout@v4`,
  `actions/setup-python@v5` (3.12), `dtolnay/rust-toolchain@stable` (`rustfmt, clippy`);
  Rust-välimuistia ei käytetä, kuten muissakaan työnkuluissa.
- **Vaiheet:** (1) `python3 scripts/generate_library_props.py`, sitten
  `git status --porcelain --untracked-files=all -- examples/stick-studio/library`; ei-tyhjä
  tulos (muutettu tai uusi jäljittämätön tiedosto) kaataa ajon ja tulostaa muutokset;
  (2) `cargo fmt --all --check`; (3) `cargo clippy --locked -p motion-library --all-targets
  -- -D warnings`; (4) `cargo test --locked -p motion-library`; (5) `cargo run --locked -p
  motion-library --example validate_library -- examples/stick-studio --distribution`.
- **Tarkistettu paikallisesti:** PyYAML puuttuu ja `actionlint` ei ole asennettu, joten YAML
  jäsennettiin `ruby -ryaml` (`YAML.safe_load`): avaimet, haarat ja 8 vaihetta oikein.
  Vaiheen 1 skripti `bash -n` ok. `git status --porcelain --untracked-files=all` havaitsi
  worktreessä sekä muutetun (` M`) että jäljittämättömän (`??`) tiedoston.
- **Jatko (ORK-pyyntö):** vaiheeseen 1 lisättiin props-generaattorin jälkeen A08:n
  generaattori `cargo run --locked -p motion-library --example generate_stick_library --
  examples/stick-studio` (kirjoittaa `library/{backgrounds,locations,sets}`); tarkistus
  kattaa koko `examples/stick-studio/library`. Polkurajaukseen lisättiin
  `examples/stick-studio/backgrounds/**` (taustat migroidaan niistä);
  `crates/motion-library/examples/**` kuuluu jo `crates/motion-library/**`:n alle.
  YAML jäsennetty uudelleen (`ruby -ryaml`), vaiheen 1 skripti `bash -n` ok.
- **Paikallinen ajo (vaihe 1):** `python3 scripts/generate_library_props.py` (101 esinettä:
  20 `rig_project`, 81 `art`; 0 vanhentunutta poistettu) ja `generate_stick_library`
  (valmiiksi rakennettu dev-profiili). Sen jälkeen `git status --porcelain
  --untracked-files=all -- examples/stick-studio/library` näytti vain 144 ORK:n
  stagettamaa `A `-riviä, ei muutettuja eikä jäljittämättömiä tiedostoja, joten
  generoidut tiedostot ovat ajan tasalla.
- **Ei tarkistettu:** työnkulkua ei ole ajettu GitHubissa. Vaiheita 2–5 (fmt, clippy, test,
  `validate_library`) ei ajettu paikallisesti, koska raskaat cargo-buildit oli rajattu pois.

**Jaksojen vientirajat ja puheeseen sovitus — 29.12.2026**, haara `fix/export-limit-speech-fit`.

- Tavallinen "Tee jakso" -jakso kaatui vientiin (`keyframe/live-clip evaluation exceeds one
  million work units`, noin 20 s kahdella hahmolla). Ruutusarjan työ-, pikseli- ja
  levyrajat on mitoitettu rivieditorin pituuksille (`crates/motion-export`); muistirajat ja
  live-kerrosten raja ennallaan. Koko projektin viennissä kuvituksen työ lasketaan
  kohtauksittain. Mittaukset: [frame-export.md](../frame-export.md).
- "dialogue exceeds scene": Vienti-näkymän "Sovita ajoitus puheeseen" siirtää ajoitusta
  mitatun puheen mukaan yhtenä kumottavana muutoksena
  (`motion_scene::event_edit::fit_speech`, sama sääntö kuin `retext_line`).
- Ei tarkistettu: fyysisen ikkunan käyttö, oikea Kokoro/Piper-synteesi sovituksessa,
  kymmenen minuutin projekti ja kuuden hahmon mittaus.

**K26, pitkä vienti — 29.12.2026**, haara `feat/koeta-k26-pitka-vienti`.

- Syy 1,3–1,5 GB:n huippumuistiin: resvg piirtää rajatun kohtausryhmän kerrokselle, jonka
  koko muuttuu kameraliikkeessä joka ruudulla, ja macOS:n allokaattori piti vapautetut
  lohkot. `motion_export::ReleasingAllocator` palauttaa vähintään 1 MiB:n lohkot heti;
  työpöytäsovellus ottaa sen käyttöön (`main.rs`, sovittava A09:n kanssa).
- 10 repliikin PNG-vienti 1,50 → 0,26 GB ja 72 s:n MP4 1,51 → 0,26 GB; kaikki tiedostot
  tavu tavulta samat. Mittaukset ja rajaus: [frame-export.md](../frame-export.md).
- `tests/long_export.rs`: yli minuutin MP4 molemmilla poluilla, alku- ja loppumerkkien ero
  0,0 ms; muistiraja 200 MiB (ilman korjausta 1648 MiB). `Export QA` ajaa sen.
- Ei tarkistettu: kuuntelu tai katselu soittimessa, puhuttu vienti oikealla puheella,
  keskeytys pitkän viennin aikana, 300 s ja Intel.

**K23 tekstitysten muokkaus — 29.12.2026**, haara `feat/koeta-k23-tekstityseditori`.

- Vienti-vaiheen "Muokkaa tekstityksiä": rivinvaihdot, puhujien näyttönimet (SRT/WebVTT)
  ja äänikuvaukset, yksi kumousaskel. Sama repliikkisuunnitelma videon tekstityksille ja
  tiedostoille; `.kilsat`-versio 7 vain kun muokkauksia on ([captions.md](../captions.md)).
- Tarkistettu: työtilan testit; FFmpeg luki testin SRT- ja WebVTT-tiedostot.
- Avoin: tiedostoja ei ole avattu mediasoittimessa eikä näkymää kokeiltu ikkunassa, joten
  K23:n hyväksymisehto ei ole vielä täyttynyt.

**K28, vientijono — 30.12.2026**, haara `feat/koeta-k28-eravienti`.

- Useita jaksoprojekteja peräkkäin kohtauskoosteen viennillä; valmiit ja ennallaan
  olevat ohitetaan uudessa ajossa ([batch-export.md](../batch-export.md)).
- Tarkistettu: työtilan testit, mukana keskeytys kesken toisen jakson ja jatko SVG-viennillä.
- Avoin: näkymää ei ole kokeiltu ikkunassa, MP4-jonoa eikä puhuttua jaksoa ei ole ajettu,
  eikä sovelluksen tappamista kesken viennin (testi jäljittelee jäänteet).

**K10, verkoton tarkistus — 30.12.2026**, haara `feat/koeta-k10-offline`.

- `studio-desktop --offline-check` (`apps/studio-desktop/src/offline_check.rs`, muutama rivi
  `main.rs`:ssä, sovittava A09:n kanssa) ja `scripts/offline_check.py`: paketoitu sovellus
  tekee suomen- ja englanninkielisen jakson ja vie sen `sandbox-exec`issä ilman verkkoa,
  ensin tyhjässä väliaikaisessa `HOME`ssa ja sitten uudelleen samassa. Ks.
  [bundled-speech.md](../bundled-speech.md).
- Ajettu Apple Silicon -Macilla paketista, joka koottiin paikallisesta puhepaketista
  (`package_macos.py`, arm64, ad hoc): PNG+WAV pelkillä paketin resursseilla ja MP4
  (h264+aac, 1920x1080) tämän Macin Homebrew-FFmpegillä. Kaikkien repliikkien aikavälit
  ääntä; `codesign --verify --deep --strict` läpi ajojen jälkeen.
- Auki: paikallisessa puhepaketissa ei ole FFmpegiä, joten **MP4 paketin omilla
  resursseilla on todentamatta** (vaatii `build_ffmpeg_bundle.sh`:n lähdelataukset).
  Myös kuuntelu, ikkunan käyttö verkon ollessa poikki, Rhubarb-arvio, universal-paketti,
  Developer ID -allekirjoitus ja puhdas Mac ovat ajamatta. CI ajaa vain apufunktioiden testit.

**K34, 4K-vienti — 2.1.2027**, haara `feat/koeta-k34-uhd`.

- Erillinen `StreamingProfile::uhd_24()` ja `production_export --uhd`; työpöytäsovellus ja
  Full HD -profiili ennallaan. `tests/uhd_export.rs` mittaa muistin, keston ja peruutuksen,
  ja `Export QA` ajaa sen. Pohjana Codexin `de1debc`; aiempi testikohtaus piirsi vain
  taustavärin, joten se vaihdettiin tikku-ukkostudion kohtaukseen ja mittaukset tehtiin
  uudelleen.
- 3840×2160: 65 s vei 414 s, viejän huippumuisti 363 MiB ja FFmpegin 1281 MiB; peruutus
  3–159 ms (5 s ajot). Olosuhteet ja rajaukset: [frame-export.md](../frame-export.md).
- Ei tarkistettu: yli 65 s, pystykuva, puhe ja tekstitykset, katselu soittimessa.
- Tarkistukset (paikallinen macOS): `cargo fmt --all --check`, `cargo check --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings` läpi; `cargo test --workspace`
  2216 läpäisi, 0 epäonnistui, 23 ohitettu.

**Vientijonon lukko — 2.1.2027**, haara `fix/vientijono-lukko`.

- Epävakaat testit ("Toinen vientijono käyttää tätä kansiota") johtuivat tuotevirheestä:
  `flock` vapautui vain tiedoston sulkeutuessa, ja toisen säikeen käynnistämä prosessi pitää
  kahvan kopiota exec-kutsuun asti. Lukko vapautetaan nyt erikseen (`FolderLock`,
  `apps/studio-desktop/src/batch_export.rs`, käyttäjän tehtävänannolla; A09:n alue).
- Mitattu samalla Macilla: ennen 1/7 koko testiajoa ja 2/210 rajattua ajoa
  (`batch_export kokoro_setup runtime_check gpu_check`) kaatui lukkoon; jälkeen 0/11 ja
  0/1076. Uusi testi kaatuu ilman vapautusta.

## Tarkistukset

```sh
cargo fmt --all --check
cargo check --workspace
cargo clippy --workspace --all-targets
cargo test --workspace
```

## Kopioitava tehtävänanto

> Toimi agenttina A10. Lue `AGENTS.md`, `docs/agents/README.md` ja
> `docs/agents/A10-vienti-ci-laatu.md`. Älä väitä testien tai mittausten onnistuneen
> ilman ajoa. Tee tarkistuslistan tehtävät ja päivitä tarkistuslista sekä
> Toteutunut lopputulema.
