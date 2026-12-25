# Maailmamoottorin agentit W1–W8 ja orkestroija

Tila: **tehtävänannot ja rekisteri; W1–W6 ja W8 on toteutettu ja yhdistetty mainiin PR:llä #255 (merge-commit `453d6e7`, 2026-12-22); W7 ei ole ajettu. Päivitetty 2026-12-23 (ks. `status-audit-2026-12-23.md`); alla olevat rivit kuvaavat tilaa integrointihetkellä.** Laadittu 2026-12-22,
`main` `adaa951`. Perustuu suunnitelmaan [procedural-world-engine-plan.md](procedural-world-engine-plan.md).
Agenttien olemassaolo ei tarkoita, että ominaisuus olisi toteutettu. Agenttimääritykset:
`.claude/agents/kilsat-w01-model.md` … `kilsat-w08-qc.md` ja `kilsat-world-orchestrator.md`.

Kohdeyleisö: omistaja ja orkestroija-agentti.

## Jako ja omistus

Tiedostopolut ovat **ehdotettuja uusia moduuleja** (tarkistetaan koodista ennen aloitusta);
olemassa olevaan koodiin tehdään vain lyhyt kytkentä. Kaksi agenttia ei muokkaa samaa tiedostoa.

| Agentti | Vaihe | Haara | Uudet moduulit (ehdotus) | Riippuu | Portti (tiivistelmä) |
| --- | --- | --- | --- | --- | --- |
| W1 `kilsat-w01-model` | Maailmamalli | `feat/world-model-v0` | `crates/motion-library/src/world/{model,view,validate}.rs` | – | Vanhat projektit byte-identtisiä; vakaat id:t |
| W2 `kilsat-w02-interior` | Sisätilat K1 | `feat/world-interior` | `…/world/{program,placement,nav}.rs` | W1 | Rakennetestit 1000 siemenellä; reitit |
| W3 `kilsat-w03-astronomy` | Astronomia ja valo | `feat/world-astronomy` | `crates/motion-art/src/astronomy.rs` | W1 (ympäristötyyppi) | Vertailutaulukkotestit |
| W4 `kilsat-w04-weather` | Sää | `feat/world-weather` | `crates/motion-art/src/weather.rs` | W1, W3 | Seek = peräkkäistoisto |
| W5 `kilsat-w05-buildings` | Rakennukset | `feat/world-buildings` | `…/world/{plan,envelope,stairs}.rs` | W1, W2 | Rakenne- ja ristiriitatestit |
| W6 `kilsat-w06-nature` | Luonto | `feat/world-nature` | `…/world/{terrain,flora,water,wear}.rs` | W1 | Determinismi; ihmisarvio |
| W7 `kilsat-w07-fresco` | Fresco-ympäristö | `feat/world-fresco-import` | `…/world/import.rs` | W1; V0/V1-päätös | Oikea Fresco-tiedosto |
| W8 `kilsat-w08-qc` | Laadunvalvonta | `feat/world-qc` | `…/world/{checks,repair}.rs` | W1, W2 | Tahalliset viat löytyvät |
| WORK `kilsat-world-orchestrator` | Integraatio | `feat/world-engine` | `docs/world-engine-agents.md`, integraatiotestit | – | Koko työtilan tarkistukset vihreinä |

## Ajojärjestys

1. **W1** yksin (omistaa jaetun `WorldModel`-sopimuksen).
2. **W2** ja **W3** rinnakkain W1:n integroinnin jälkeen.
3. **W4** (W3:n jälkeen), **W5** ja **W8** (W2:n jälkeen), **W6** (W1:n jälkeen) rinnakkain.
4. **W7** vasta, kun tuontipäätös (PSD vai SVG) on kirjattu [psd-import-prestudy.md](psd-import-prestudy.md):hen.

## Orkestroijan työnkulku

1. Tarkista `git fetch origin`, `gh pr list`, `git worktree list`.
2. Luo integraatiohaara `feat/world-engine` `origin/main`ista.
3. Käynnistä agentti omaan worktreehensä; vahvista rajapinta ja omistus ensin.
4. Kun agentin PR on vihreä ja katselmoitu: yhdistä se **integraatiohaaraan** (merge-commit),
   ratkaise konfliktit, aja koko työtilan tarkistukset, ja lisää integraatiotesti (W1→W2→W3-ketju
   yhdellä siemenellä: sama tulos seekillä ja peräkkäin).
5. Avaa integraatiohaarasta PR mainia vasten. **Mainiin vain käyttäjän luvalla ja vihreällä CI:llä.**
6. Merkitse tila tähän tiedostoon ja `master-progress.md`:hen vasta vahvistetun yhdistämisen jälkeen.

## Tila

| Agentti | Tila |
| --- | --- |
| W1 | Toteutettu PR #254:ssä (`feat/world-model-v0`, `crates/motion-library/src/world/`), yhdistetty integraatiohaaraan `feat/world-engine`; **mainissa** integraatiohaaran PR #255:n kautta (`453d6e7`). Integraatiohaarassa ajettu: fmt, check, clippy (0 varoitusta), `cargo test --workspace` (1816 läpi, 0 kaatunutta). W1:n CI ei vielä vahvistettu tässä. |
| W2 | Toteutettu PR #257:ssä (`feat/world-interior`: `world/{program,placement,nav}.rs`), yhdistetty integraatiohaaraan; **mainissa** PR #255:n kautta (`453d6e7`). Integraatiohaarassa (W2 yksin) ajettu: fmt, check, clippy (0 varoitusta), `cargo test --workspace` (1826 läpi, 0 kaatunutta). Vain rakennetestit (1000 siementä); ei taiteellista laatua eikä laitetestiä. |
| W3 | Toteutettu PR #256:ssa (`feat/world-astronomy`: `motion-art/src/astronomy.rs`), yhdistetty integraatiohaaraan; **mainissa** PR #255:n kautta (`453d6e7`). Integraatiohaarassa (W2+W3) ajettu: fmt, check, clippy (0 varoitusta), `cargo test --workspace` (1844 läpi, 0 kaatunutta). USNO-taulukko haettu; Meeus-esimerkkiarvot muistista (ks. PR #256). Likiarvot; taivasgradientti ja CCT eivät ole taidehyväksyttyjä. Työpöytäsovelluksen `world_panel.rs` (#283) tuo maailman valot kohtaukseen; tähtitieteen taivasgradienttia ei ole kytketty renderöintiin (ei varmistettu muualta). |
| W4 | Toteutettu PR #260:ssä (`motion-art/src/weather.rs`), merge-commit integraatiohaarassa; **mainissa** PR #255:n kautta (`453d6e7`). Seek-determinismi testattu; sää ei ole kytketty renderöintiin (`world_panel.rs` jättää sään pois: artwork-`Document`illa ei ole aikamuuttuvaa kenttää eikä renderöijällä säälpassia) eikä taidehyväksytty. |
| W6 | Toteutettu PR #259:ssä (`world/{terrain,flora,water,wear}.rs`), merge-commit integraatiohaarassa; **mainissa** PR #255:n kautta (`453d6e7`). Vain rakenne- ja determinismitestit; ihmisarvio puuttuu. |
| W5 | Toteutettu PR #261:ssä (`world/{plan,envelope,stairs}.rs`), merge-commit integraatiohaarassa; **mainissa** PR #255:n kautta (`453d6e7`). Rakennetestit; ei taidehyväksyntää. |
| W8 | Toteutettu PR #258:ssa (`world/{checks,repair}.rs`), merge-commit integraatiohaarassa; **mainissa** PR #255:n kautta (`453d6e7`). PR #258:n oma CI (rust ubuntu/macos) epäonnistui ennen integrointia; syytä ei ole selvitetty tässä (paikallisesti `cargo test -p motion-export` ja `-p motion-library` läpi). |
| W7 | Ei ajettu (odottaa V0/V1-tuontipäätöstä) |
| WORK | Integraatiohaara `feat/world-engine`, PR #255 yhdistetty mainiin (`453d6e7`); sen jälkeen mainiin on tullut #263 (renderöinti), #265 (`Manifest.world`) ja #267 (esimerkkipaketti). Integraatiotesti `crates/motion-library/tests/world_engine_chain.rs` (W1→W2→W3 sekä world→rakennus→QC (korjaus + undo)→sää, yksi siemen, determinismi, seek = peräkkäin; reittitesti käyttää kahta eri pistettä) lisätty ja ajettu paikallisesti. CI vahvistamatta. |

W1-huomiot W2–W8:lle: geometria kvantisoidaan 1/64-yksikköön (serde_json ei takaa f64-kierrosta); `RoomSpec`-muunnos ei tuota kehys-/jalkalistataidetta; `Manifest.world` on kytketty kirjastomanifestiin (#265) ja työpöytäsovelluksen world-paneeli (#283, `apps/studio-desktop/src/world_panel.rs`) lisää sen johdetut valot kohtauksen artworkiin yhtenä kumottavana muutoksena; sää, rakennukset, huoneet ja QC-korjaus eivät ole käyttöliittymässä (paneelin lähdekommentin ja tiedostolistan perusteella; muuta UI-kytkentää ei etsitty tyhjentävästi).

## Avoimet W1-sopimuspyynnöt (ei tehty, vaatii käyttäjän hyväksynnän)

- Fog vs Atmosphere -käsittely (W4 `Fog` on erillinen `WorldModel.environment`ista).
- Kerros-/korkeuskenttä (storey/elevation) entiteeteille ja vyöhykkeille (W5).
- `ZoneKind`- ja `EntityKind`-laajennukset (W5/W6).
- Lukkokenttä (W8 käyttää toistaiseksi `QcOptions.locked`-joukkoa).

## Rajaukset

- Rekisteri ei todista ominaisuuksia; ajantasainen tilannekuva on [status-audit-2026-12-23.md](status-audit-2026-12-23.md). W1–W6 ja W8 ovat mainissa rakenteellisesti toteutettuina (vain rakenne- ja determinismitestit), W7 ei ole aloitettu.
- Moduulipolut ja riippuvuudet ovat ehdotuksia; ensimmäinen agentti vahvistaa ne koodista.
- Taiteellista laatua, laitetestejä ja lisenssejä ei voi merkitä hyväksytyiksi tämän rekisterin
  perusteella.
