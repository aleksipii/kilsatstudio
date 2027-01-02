# A08 — Renderöinti, kamera ja taustat

> **Status: päivitetty 2026-12-26.** PR #116, #128 ja #131 on yhdistetty. Tarkistettu 2026-12-26 `git log`-historiasta; testejä ei ajettu.

Tila: **KS-003c done** (alun perin ready; palautus ORK-G2-02, kohta 1: puhelin kädessä G2-kohtaukseen, rajaustesti ja vertailukuvat; sopimus, syvyys ja rajaus yhdistetty PR #116 `9c69902`; tiedostot [ORK-G2-01](00-orkestroija.md#ork-g2-01--g2n-tiedostoalueet-a05-a06-ja-a08-27102026)) · Portti: G2 · Tehtävä: KS-003 · Lähtö: commit `496a8a4`

## Tavoite

Kirjata ja täydentää renderöintisopimus: kohtausgraafi, syvyysjärjestys, laaja- ja
lähikuvat sekä yhtenäiset taustat tikku-ukkotyyliin; tuottaa vertailukuvat, joissa
sommittelu ja käteen kiinnitetty puhelin toimivat eri kuvakulmissa.

## Lähtötiedot

- `crates/motion-render/src/lib.rs`, `scene_commands.rs`, `gpu.rs`, `gpu_scene.rs`
- `crates/motion-art/src/lib.rs` (tasot, taso-järjestys, tausta/etualue), `lighting.rs`
- `crates/motion-scene/src/lib.rs` (`CameraPose`), `motion-script/src/camera_presets.rs`, `shots.rs`
- `apps/studio-desktop/src/camera_framing.rs`
- [composition.md](../composition.md), [camera-presets.md](../camera-presets.md),
  [shot-library.md](../shot-library.md), [gpu-parity.md](../gpu-parity.md),
  [stick-studio-art-direction.md](../stick-studio-art-direction.md)

## Nykytila (koodista)

- CPU/SVG-renderöinti ja valinnainen wgpu/Metal-polku; GPU-pariteettitestit `motion-export`issa.
- Kamera-asennot, esiasetukset ja otoslista ovat olemassa.
- Neljä taustaa ja 14 esinettä stick studio -paketissa (PR #98).
- Raportin `tween.wgsl` ja 100 000 entiteetin väite eivät ole nykyistä toteutusta.

## Sallittu muutosalue

Tarkka jako: [ORK-G2-01](00-orkestroija.md#ork-g2-01--g2n-tiedostoalueet-a05-a06-ja-a08-27102026).

- `crates/motion-render/**`, `crates/motion-art/**` ja testit
- `docs/composition.md`, `docs/camera-presets.md`, `docs/art-rendering.md`, uusi `docs/render-contract.md`
- Vertailukuvat `docs/evidence/g2-render/`, testikohtaus `examples/g2-minimal-scene/`
- Ei `examples/stick-studio/**`, `motion-export`ia (A10) eikä `motion-scene`ä (pyynnöt A04:lle)
- Kameran rajausapu `camera_framing.rs` vain A09:n kanssa sovitusti.

## Riippuvuudet

- Edeltää: A04 (`EvaluatedScene`), A05 (tartuntapiste), A07 (suun tila).
- Kuluttajat: A09 (esikatselu), A10 (vienti, vertailukuvat).

## Tehtävät — tarkistuslista

- [x] Kirjaa renderöintisopimus: syöte `EvaluatedScene` → piirtokomennot; ei omaa kelloa.
      → `docs/render-contract.md`, `motion_render::contract`.
- [x] Syvyysjärjestys: tausta → hahmot → esineet → etuala; tasatilanteen järjestys
      dokumentoitu ja testattu. → `contract::paint_order`, `depth_violations` + testit.
- [x] Laaja- ja lähikuvan rajaussäännöt (esim. kasvot/käsi kuvan sisällä marginaalilla).
      → `motion_render::framing` (`WIDE` 4 %, `CLOSE_UP` 8 % + kasvot ≥ 20 %).
- [x] Testikohtaus: kaksi tikku-ukkoa, tausta, puhelin kädessä, kameravaihto laajasta lähikuvaan.
      → `examples/g2-minimal-scene/`; puhelin `attach_hand_prop`-sopimuksella VEIKKOn `hand_r`:ään (28.10.2026).
- [ ] Vertailukuvat (PNG) kummastakin kuvakulmasta; tallenna hash ja renderöijä/alusta.
      → `docs/evidence/g2-render/` puhelimen kanssa (28.10.2026).
- [x] CPU/GPU-ero: kirjaa toleranssi; älä väitä pikselipariteettia ilman ajoa (ADR-A01-04).
      → `docs/render-contract.md` § CPU and GPU; G2-kohtausta ei ajettu GPU:lla.
- [x] Taustojen yhtenäinen tyyli: värit ja viivanpaksuus tikku-ukkotyylin ohjeen mukaan.
      → `motion_art::style::check_background`; neljä taustaa + G2-kohtaus läpäisevät.

### ORK-LIB-01 — ankkuroitu asset-kirjasto (A08:n osuus)

- [x] `crates/motion-library`: manifesti v1 (`deny_unknown_fields`), `AssetId`, validointi typed-virheinä.
- [x] `Library::load` (järjestys, tiedostonimi/hakemisto, viittaukset, rajat, symlinkit), `Policy`, `search`.
- [x] Levitettävyysportti transitiivisesti (Authoring → varoitus, Distribution → virhe).
- [x] CAS `ContentStore` (atominen kirjoitus, korruptoitunut poistetaan, Missing, kokoraja).
- [x] Kokoaja `assemble_location`/`assemble_set` (far/mid/near, deterministiset id:t, paletit, ankkuri- ja merkkimuunnokset); `rig_project`/`blob` → `UnsupportedGeometry`.
- [x] Huonegeneraattori + `day/evening/rain/messy`; jokainen location × variantti läpäisee `check_background` (scale 1.0).
- [x] Sisältö: 4 taustaa migroitu + 3 uutta, 18 locationia, 18 setiä; `validate_library`- ja `generate_stick_library`-esimerkit; `docs/asset-library.md`.
- [ ] MotionScript-kytkentä (set → kamera-avaimet/merkit) — A02:n alue, avoin.
- [ ] Taidekatselmointi renderöidyistä kuvista (vain SVG-luonnokset katsottu).

### PR #130 -katselmoinnin jatko — näytön kirkkaus ja hehku (A08) + KS-003d (A04)

- [x] `ScreenCue.brightness` / `glow` / `glow_radius` (serde-oletukset, ohitetaan oletusarvoisina, validointi) → `ScreenLight` → `EvaluatedTexture::{brightness, glow}`.
- [x] SVG- ja GPU-polku piirtävät samat luvut (`TextureGlow::ellipse`/`paint`); `off` ei hehku.
- [x] Testit: validointi, serde, SVG-pikselit (kirkkaampi kuva, hehku lasin ulkopuolella pimeässä, ei mitään kun off/musta), GPU-komentojen vastaavuus, GPU-kattavuusfixture (mitattu Metalilla).
- [x] KS-003d: G2-kohtaus näyttövihjeillä, aikahyppy ≡ ruuduittainen toisto sekunti- ja 24 kHz -kellolla (`crates/motion-render/tests/g2_screen_seek.rs`).
- [ ] Hehku ei valaise hahmoa itseään (piirretään hahmon taakse); havainnollinen taidekatselmointi.

## Hyväksymisehdot

- Puhelin pysyy kädessä ja kuvassa molemmissa kuvakulmissa (testi + vertailukuva).
- Syvyysjärjestys on deterministinen (testi).
- Nykyiset render- ja export-testit läpäisevät.

## Lopputulema

Odotettu: renderöintisopimus, rajaussäännöt, testikohtaus, vertailukuvat hasheineen.

### Toteutunut lopputulema

### Näytön kirkkaus ja hehku + KS-003d (A08/A04) — 29.10.2026, haara `feat/screen-glow-seek`
- Tehty: `ScreenCue.brightness`/`glow`/`glow_radius` (oletukset, validointi, serde-ohitus),
  `motion-rig` `ScreenLight` → `EvaluatedTexture::{brightness, glow}`; SVG-renderöijä ja
  GPU-komentorakentaja piirtävät samat luvut, `off`-näyttö ei hehku. KS-003d:
  `crates/motion-render/tests/g2_screen_seek.rs` — G2-kohtaus näyttövihjeillä, aikahyppy ≡
  ruuduittainen toisto sekunti- ja 24 kHz -kellolla.
- Tarkistettu: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked`,
  `cargo test --workspace --locked` mainin (#137, #138) kanssa yhdistettynä:
  fmt ok, clippy 0 varoitusta, 1092 läpi / 0 epäonnistui / 11 ohitettu.
  GPU-kattavuusfixture mitattu Metalilla agentin ajossa.
- Työpöytä: A09:n näyttövihje-editori (#137) muokkaa nyt kirkkautta, hehkua ja hehkun sädettä;
  `off`-vihjeeltä ne pudotetaan (yksikkötesti `screen_cues.rs`). Ei kokeiltu käsin GUI:ssa.
- Tekemättä: hehku ei valaise hahmoa (piirretään hahmon taakse); havainnollinen taidekatselmointi.

### ORK-LIB-01 (A08) — 28.10.2026, haara `feat/asset-library`
- Tila: yhdistetty (alun perin review; PR #131)
- Tehty: uusi crate `crates/motion-library` (`manifest`, `library`, `store`, `assemble`,
  `room`), esimerkit `validate_library` (myös `--preview-svg`) ja `generate_stick_library`,
  testit `tests/library.rs` + `store`-yksikkötestit; juuren `Cargo.toml` members, `Cargo.lock`;
  sisältö `examples/stick-studio/library/{backgrounds,locations,sets}/`; `docs/asset-library.md`.
  Migraatiossa hautausmaan puunrungon viiva 28 → 18 px (tyyliportti actor scale 1).
- Tarkistettu: `cargo fmt --all --check` ok; `cargo clippy -p motion-library --all-targets --locked`
  0 varoitusta; `cargo test -p motion-library --locked` 16 läpi / 0 epäonnistui;
  `cargo check --workspace --locked` ok; `validate_library examples/stick-studio --distribution`
  exit 0: backgrounds 7, props 101 (A05), locations 18, sets 18, ankkurit 182 (159 ilmoitettu +
  23 huonegeneroitua), 84 kokoonpanoa, 0 varoitusta. Generaattori tuottaa tavulleen saman
  tuloksen kahdesti. SVG-luonnokset katsottu silmämääräisesti (qlmanage), ei tuotantorenderöijää.
- Tekemättä: MotionScript-kytkentä (A02); parallaksin renderöinti; taidekatselmointi; koko
  työtilan `cargo test --workspace` ajamatta tässä tehtävässä.
- Estot ja riskit: sijoittelu lukee A05:n props-manifestit — props-muutosten jälkeen
  generaattori ajettava uudelleen; `rig_project`-esineitä ei voi kitbashata.
- Seuraavaksi: ORK integroi ja commitoi; A02 päättää set-viittauksesta MotionScriptissä.

### KS-003c (A08) — 27.10.2026, haara `feat/a08-render-camera`
- Tila: yhdistetty (alun perin review; PR #116; puhelinosuus PR #128)
- Tehty: renderöintisopimus (`docs/render-contract.md`); `motion_render::contract`
  (`DepthBand`, `paint_order`, `depth_violations`); `motion_render::framing`
  (`Subject`, `FramingRule::{WIDE, CLOSE_UP}`, `check_framing`);
  `motion_art::style::check_background`; testikohtaus `examples/g2-minimal-scene/`
  (VEIKKO + KIPINA, pysäkkitausta, etualan tolppa, kova leikkaus 2,0 s laajasta
  lähikuvaan, generaattori toistaa tiedoston tavulleen); vertailukuvat ja hashit
  `docs/evidence/g2-render/`; viittaukset `docs/composition.md`, `docs/camera-presets.md`.
  Renderöijän tuloste ei muuttunut (vanhat golden-testit ennallaan).
- Tarkistettu: `cargo fmt --all --check`, `cargo check --workspace`,
  `cargo clippy --workspace --all-targets` (0 varoitusta) ja
  `cargo test --workspace --no-fail-fast`: 923 testiä läpi, 0 epäonnistui; yhteisen
  target-kansion kilpailutilanne kaatoi `motion-export`in doctest-käännöksen (E0463),
  joka läpäisi erikseen ajettuna (0 doctestiä). Ennen ajoa `cargo clean -p motion-render`
  ja `-p motion-art`. PNG:t tuotettu `motion-export`in `render_scene`-esimerkillä (resvg 0.45.1, CPU).
- Tekemättä: puhelin kädessä -testikohtaus, puhelimen rajaustesti ja -vertailukuvat
  (KS-003a `grip`); GPU-ajo G2-kohtauksesta; havainnollinen taidekatselmointi.
- Estot ja riskit: puhelin odottaa A05:tä (KS-003a). Hahmojen tasatilanne nojaa
  `motion-scene`n vakaaseen lajitteluun ID-järjestetyn kartan päällä (A04); testi
  vartioi sitä. `stick-studio.kilsat` sisältää vanhat leivotut `heldprop_*`-osat; G2
  käyttää hahmoarkkeja ilman niitä.
- Seuraavaksi: KS-003a:n yhdistämisen jälkeen A08 sitoo puhelimen `grip`illä
  VEIKKOn `hand_r`:ään, lisää sen `Subject`iksi molempiin kuvakulmiin ja päivittää kuvat.

### KS-003c puhelin (A08, ORK-G2-02 kohta 1) — 28.10.2026, haara `feat/a08-g2-phone`
- Tila: yhdistetty (alun perin review; PR #128)
- Tehty: G2-kohtauksen generaattori kiinnittää katalogin `puhelin`-esineen VEIKKOn
  `hand_r`:ään (sijoitus x 0, y 0, kierto 180°, skaala 1; kohotettu kyynärvarsi osoittaa
  ylös ja taakse, joten puolikierros nostaa puhelimen pystyyn). Uusi rajauskohde
  `Subject::HeldProp(actor, Hand)` (`motion_render::framing`). Testit
  (`crates/motion-render/tests/g2_minimal_scene.rs`):
  `phone_is_the_catalog_item_attached_to_veikkos_right_hand` (osat = A05:n
  `attach_hand_prop` samalla sijoituksella, toleranssi 1e-9),
  `phone_is_drawn_over_the_hand_that_holds_it` (puhelin piirtyy käsivarren, käden ja
  kasvojen jälkeen, sormet kuoren päälle), `phone_stays_in_frame_on_every_frame_of_both_shots`
  (kaikki 96 ruutua, WIDE 0–47 ja CLOSE_UP 48–95), puhelin lisätty molempien kuvakulmien
  rajaustesteihin. SVG-hashit, PNG-vertailukuvat ja `docs/evidence/g2-render/README.md`
  päivitetty; A10:n G2-tiivisteet (`crates/motion-export/tests/support/g2.rs`) päivitetty
  samassa PR:ssä A10:n sääntöjen mukaan.
- Poikkeama ORK-G2-02:sta: katalogin puhelin on hahmon rigin osa, joten se piirtyy
  `Characters`-kaistan VEIKKO-kohteen sisällä, ei `Props`-kaistalla (joka on toimijaan
  liitetyille etualan taidekerroksille). Syvyystesti tarkistaa piirtojärjestyksen rigin
  osien tasolla. Kirjattu `docs/render-contract.md`:hen.
- Tarkistettu: ks. PR. Vertailukuvat katsottu silmämääräisesti (ei havainnollista
  taidekatselmusta): puhelin pystyssä pään vieressä, kyynärvarsi jatkuu käteen, sormet
  puhelimen alaosan ympärillä; puhelin peittää lippalakin lipan oikean reunan.
- Tekemättä: GPU-ajo G2-kohtauksesta; havainnollinen taidekatselmointi.

### K20 kameran lukitus — 29.12.2026, haara `feat/koeta-k20-kameralukko`
- Tehty: `composition.camera_lock` (koko kohtauksen kameraraita), projektimuoto 6, kuvakoko- ja
  asetusmuokkausten esto, sääntökameran ohitus, lukitun kameran säilytys uudessa
  animaatiossa tai näkyvä kieltäytyminen, painikkeet "Lukitse kamera" / "Avaa kameran lukitus".
  Yhteiset tyypit `motion-script`- ja `motion-project`-crateissa sekä `apps/studio-desktop`
  muutettiin K20-toimeksiannon nojalla.
- Tarkistettu: työtilan tarkistukset ja niiden lukumäärät on kirjattu PR:ään.
- Tekemättä: otoskohtainen lukitus kohtauksen sisällä; painikkeiden kokeilu käsin käyttöliittymässä.

### K30 puhujan rajaus pysty- ja neliökuvaan — 30.12.2026, haara `feat/koeta-k30-rajaus`
- Tehty: **Pidä puhuja kuvassa** (`apps/studio-desktop/src/speaker_framing.rs`, K30-toimeksiannon
  nojalla työpöydän puolella): leveys ≤ korkeus; kameran avainruudut vain jaksoihin, joissa
  puhujan kasvot leikkautuvat; lukittua kameraa ei kirjoiteta; yksi kumottava muutos; suomenkielinen
  luettelo rajaamatta jääneistä. Sama jaettu arvioija ja `render::framing`, ei omaa kelloa.
- Tarkistettu: yksikkötestit `speaker_framing_tests.rs`; työtilan tarkistusten tulokset PR:ssä.
- Tekemättä: painikkeen kokeilu käsin, esikatselun ja viedyn videon silmämääräinen vertailu;
  repliikin todellista kestoa ei tunneta (puhuja pysyy kohteena seuraavaan repliikkiin asti).

### K09 kuvan laadun esitarkastus — 2.1.2027, haara `feat/koeta-k09-visuaalinen`
- Tehty: kolmen kohtauksen toistettava aineisto `examples/k09-visual-review/` (pohjana
  haaran `feat/koeta-k09-codex` commit), koko ruutusarjan renderöinti
  `motion-export/examples/review_sequence.rs` ja havaintoloki. Korjaus: tunteen suu
  näkyy nyt puhumattomana hetkenä (`motion-rig` `evaluate_acting_swapped`; A05:n
  alue, muutettu K09-toimeksiannon nojalla) ja regressiotesti `motion-scene`ssa.
- Tarkistettu: työtilan tarkistukset ja niiden lukumäärät on kirjattu PR:ään.
- Tekemättä: katsojan arvio normaalinopeudella (K09:n hyväksymisehto ei täyty);
  havaintolokin avoimet löydökset 2–12.

## Kopioitava tehtävänanto

> Toimi agenttina A08. Lue `AGENTS.md`, `docs/agents/README.md` ja
> `docs/agents/A08-renderointi-kamera.md`. Säilytä tikku-ukkotyyli. Tee tarkistuslistan
> tehtävät, aja työtilan tarkistukset ja päivitä tarkistuslista sekä Toteutunut lopputulema.
