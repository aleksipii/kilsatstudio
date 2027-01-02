# A04 — Aikajana ja determinismi

> **Status: päivitetty 2026-12-26.** PR #107, #114 ja #139 on yhdistetty. Tarkistettu 2026-12-26 `git log`-historiasta; testejä ei ajettu.

Tila: **done G1-osalta** (PR #107 `10135ad`) · KS-002g **done** (PR #114 `3551257`) · G2 KS-003d **done** (aikahyppytesti ruuduilla PR #139; alkuperäinen ORK-G2-02 kohta 3: G2-kohtauksen aikahyppy ≡ ruuduittainen toisto) · Portit: G1–G2 · Tehtävät: KS-002, KS-003 · Lähtö: commit `496a8a4`

## Tavoite

Ratkaista raitamäärittelyt (TrackSpec) konkreettisiksi raidoiksi, päällekkäisyydet,
suhteelliset/absoluuttiset/palautus-arvot (Rel/Abs/Revert) ja ajan satunnaishaku niin,
että `scene_at_time` on puhdas ajan funktio.

## Lähtötiedot

- `crates/motion-scene/src/lib.rs` — `evaluate(scene_index, time_seconds)`,
  `EvaluatedScene`, `CameraPose`, `frame_count`
- `crates/motion-scene/src/editable_timeline.rs`, `sequence.rs`, `tests/`
- `crates/motion-animation/src/lib.rs` — `PoseTrack`, `blend_pose`, easing
- [editable-timeline.md](../editable-timeline.md), [scene-sequences.md](../scene-sequences.md),
  [workstreams/animation.md](../workstreams/animation.md)

## Nykytila (koodista)

- Arviointi ottaa eksplisiittisen ajan; esikatselu ja vienti käyttävät samaa arvioijaa.
- `PoseTrack`-arvot korvaavat paikalliset muunnokset (ei kumulatiivisia offsetteja).
- Rel/Abs/Revert-käsitteitä ei ole nimetty; raportin kumulatiivinen kaava
  `Pos_base + ΣΔPos_prior + lerp(...)` ei ole nykyinen semantiikka.

## Sallittu muutosalue

- `crates/motion-scene/src/**` ja testit; `docs/editable-timeline.md`
- `motion-animation`-muutokset vain sovitusti A05/A06:n kanssa.
- Ei toista kelloa tai arvioijaa (AGENTS.md).

## Riippuvuudet

- Edeltää: A01, A02 (SceneSpec), A03 (EventLog).
- Kuluttajat: A05, A06, A07 (näytekello), A08, A09, A10.

## Tehtävät — tarkistuslista

- [x] Kirjaa TrackSpec-sopimus: miten nykyiset tapahtumat ja klipit vastaavat
      Abs- ja Rel-raitoja; määritä Revert (paluu perustilaan) eksplisiittisesti.
      → [editable-timeline.md § TrackSpec](../editable-timeline.md#trackspec-overlap-order-and-time-conversion-a04),
      `TrackTarget::{Abs, Rel, Revert}`; Revert = raidan perusarvo.
- [x] Rel-raitojen ratkaisu käännösvaiheessa konkreettisiksi `{from, to}`-väleiksi
      (entiteetti, ominaisuus) -pareittain, jotta toistossa vain interpoloidaan.
      → `ResolvedTrack::resolve` valmisteluvaiheessa; `Event::Move` käyttää sitä arvioijassa.
- [x] Päällekkäiset raidat samalle ominaisuudelle: määritä järjestys (esim. myöhempi alku
      voittaa, tasatilanteessa kirjoitusjärjestys) ja testaa.
      → myöhempi alku voittaa, tasatilanteessa myöhemmin kirjoitettu; nykyisten
      ominaisuuksien säännöt taulukoitu ja testattu.
- [x] Kirjaa ajan muunnokset: sekunnit ↔ 24 kHz:n näytekello ↔ ruutu (`t = frame / fps`),
      pyöristyssääntö ja kohtausoffsetit. → `motion_scene::time`; sama kaava kuin
      `motion-export`issa (testattu).
- [x] Ekvivalenssitesti: suora aikahyppy `t` vs. peräkkäinen toisto ruuduittain samaan `t`:hen
      → sama `EvaluatedScene` (bitti-identtinen tai kirjattu toleranssi). → bitti-identtinen.
- [x] Rajatapaukset: `t` = 0, kohtauksen loppu, kohtausraja, negatiivinen ja ei-äärellinen `t`.
      → myös `-0.0` (normalisoidaan) ja kohtauksen ulkopuolinen näyte.
- [x] Erottele determinismin tasot (ADR-A01-04): tila / pikselit / pakattu video.
      → vain tila testattu A04:ssä; pikselit ja video A08/A10.
- [x] KS-002g (ORK-G1-A04, ehto 1): `motion_scene::time` delegoi `motion_audio::clock`iin;
      toinen kellototeutus poistettu, julkinen rajapinta ennallaan, yhtäläisyystesti.

## Hyväksymisehdot

- Aikahypyn ja normaalin toiston tulos vastaa toisiaan sovitulla toleranssilla (testi).
- Rel/Abs/Revert ja päällekkäisyyssäännöt ovat dokumentoitu ja testattu.
- Nykyiset motion-scene- ja motion-export-testit läpäisevät.

## Lopputulema

Odotettu: dokumentoitu `scene_at_time`-rajapinta, TrackSpec-sopimus, ekvivalenssi- ja
rajatapaustestit sekä ajan muunnossäännöt A07/A10:lle.

### Toteutunut lopputulema

### A04 / kävelyn lopun raajahyppy — 2.1.2027
- Tila: review
- Omistaja: A04
- Tehty: haara `fix/kavely-kasi-hyppy`. Askelluskerros poistui kesken syklin, kun liike
  päättyi, joten kädet, jalat ja vartalo siirtyivät yhdessä näytteessä lepoasentoon.
  Uusi `crates/motion-scene/src/gait_blend.rs` häivyttää kävelypainon nollaan liikkeen
  lopussa ja sisäänrakennetulla hahmolla myös alussa (muut askellukset kuin `walk`).
  Sopimus: [editable-timeline.md](../editable-timeline.md).
- Tarkistettu (macOS, paikallisesti): uusi `tests/gait_ends.rs` epäonnistui ennen korjausta ja
  läpäisee sen jälkeen; `cargo fmt --all --check`, `cargo check --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings` ok;
  `cargo test --workspace --no-fail-fast` 2174 läpäisi, 0 epäonnistui, 20 ohitettu.
- Tekemättä: `foot_lock`-kävelyssä polvet siirtyvät yhä noin 3 px, kun IK ottaa jalat
  haltuun ja vapauttaa ne (lepoasennon polvet osoittavat eri suuntiin).
  Liikettä ei ole katsottu sovelluksessa.

### A04 / KS-002g — 27.10.2026
- Tila: yhdistetty (alun perin review; PR #114)
- Omistaja: A04
- Tehty: haara `fix/a04-scene-clock-delegation` (`origin/main` `60c7310`:n päällä); vain
  `crates/motion-scene` ja tuotettu `Cargo.lock`-rivi.
  - `motion-scene` riippuu suoraan `motion-audio`sta (oli jo epäsuorasti `motion-lipsync`in
    kautta; ei syklejä).
  - `src/time.rs` ei enää laske itse: jokainen funktio kutsuu `motion_audio::clock`ia ja vain
    muuntaa `ClockError`in (`InvalidTime` → `Error::InvalidTime`, `InvalidFrameRate` →
    `Error::InvalidFrameClock`, `Overflow` → `Error::FrameBudget`).
    `SEQUENCE_SAMPLE_RATE = clock::DIALOGUE_SAMPLE_RATE`. Funktioiden nimet, allekirjoitukset,
    virhetyypit ja `motion_scene::SEQUENCE_SAMPLE_RATE` ennallaan, joten kuluttajia
    (`sequence.rs`, `tracks.rs`, `lib.rs`, `motion-export`in testituki) ei tarvinnut muuttaa.
  - Uusi testi `time::tests::scene_and_audio_clock_paths_are_identical`: molemmat polut
    antavat samat näytteet, samat `f64`-bitit ja vastaavat virhelajit (sekunnit mm. puolikkaat,
    `-0.0`, NaN, ±∞, 1e300; fps 0, 1, 7, 24, 25, 29, 30, 60, 24 000, `u32::MAX`; ruudut ja
    näytteet 0–2 999 sekä `u64::MAX`-rajat). Aiemmat 4 testiä pidetty ja virhelajit tarkennettu.
- Tarkistettu (macOS, paikallisesti, yhteinen `CARGO_TARGET_DIR`): `cargo fmt --all --check` ok;
  `cargo check --workspace` ok; `cargo clippy --workspace --all-targets` 0 varoitusta;
  `cargo test --workspace --no-fail-fast` ok (46 testijoukkoa, 907 läpäisi, 0 epäonnistui,
  8 ohitettu). Ensimmäinen `cargo test --workspace` -ajo kaatui `motion-export`in doctestiin
  (E0463, rlib puuttui yhteisestä target-kansiosta muiden agenttien rinnakkaisen käännöksen
  aikana); uusintaajo läpäisi muutoksitta. CI: ks. PR.
- Tekemättä: KS-002g:n muut osat eivät kuulu A04:lle: `auto_direction::SAMPLE_RATE`
  (A02, motion-script) ja `motion-export`in testituen omat kaavat (A10).
- Estot ja riskit: ei estoja. `Error`illä ei ole `PartialEq`ia, joten testi vertaa virhelajeja
  `std::mem::discriminant`illa.
- Seuraavaksi: käyttäjän katselmus ja yhdistämislupa; A02 ja A10 voivat delegoida omat
  kopionsa samaan `motion_audio::clock`iin.

### A04 / KS-002c — 27.10.2026
- Tila: yhdistetty (alun perin review; PR #107)
- Omistaja: A04
- Tehty: haara `feat/a04-timeline` (`main` `40b6cd5`:n päällä), vain `crates/motion-scene`
  ja `docs/editable-timeline.md`.
  - Uusi `src/tracks.rs`: `TrackTarget::{Abs, Rel, Revert}`, `AuthoredSpan`, `ResolvedSpan`
    (`from`/`to`, alku- ja loppunäyte), `ResolvedTrack::{resolve, active, value_at}`,
    `resolve_moves`, `MAX_TRACK_SPANS`. Päällekkäisyys: myöhempi alku voittaa ja keskeyttää,
    tasatilanteessa myöhemmin kirjoitettu; valmis väli pitää tarkan `to`-arvon.
  - Arvioija: `Event::Move` ratkaistaan kerran `PreparedAnimation`issa; arviointi vain
    interpoloi (ei enää ketjutusta joka kutsulla). Liikkeiden loppupisteet ovat nyt tarkkoja;
    vanhaan ketjuun verrattuna ero on enintään pyöristys (testi ≤ 1e-9).
    `-0.0` normalisoidaan `0.0`:ksi. Uusi `ValidatedScript::evaluate_sample`.
  - Uusi `src/time.rs`: `seconds_to_sample`, `sample_to_seconds`, `frame_to_sample`,
    `frame_to_seconds`, `sample_to_frame`; `SEQUENCE_SAMPLE_RATE` siirretty sinne
    (julkinen polku `motion_scene::SEQUENCE_SAMPLE_RATE` ennallaan). `sequence.rs` käyttää
    samaa pyöristystä. Uutta kelloa tai arvioijaa ei luotu.
  - Testit: `tests/timeline_determinism.rs` (6), `time.rs` (4), `tracks.rs` (4).
  - Kelvollinen ja virheellinen esimerkki (G1-ehto e): `examples/trackspec-v1/`
    (`valid.yaml`, `invalid-overlap.yaml`), joita testit lukevat.
  - Sopimus, kuvaustaulukko, muunnossäännöt ja determinismin tasot:
    [editable-timeline.md](../editable-timeline.md#trackspec-overlap-order-and-time-conversion-a04).
- Tarkistettu (macOS, paikallisesti): `cargo fmt --all --check` ok; `cargo check --workspace` ok;
  `cargo clippy --workspace --all-targets` 0 varoitusta; `cargo test --workspace` ok
  (884 läpäisi, 0 epäonnistui, 8 ohitettu). Nykyiset motion-scene- ja motion-export-testit
  läpäisevät muuttumattomina. CI: ks. PR.
- Tekemättä: kirjoitettu `Rel`/`Revert`-liike puuttuu MotionScriptistä (skeemapyyntö A02:lle);
  muut ominaisuudet (tunteet, taustat, kamera, eleet, klipit) käyttävät omia arvioijiaan,
  joiden säännöt on kirjattu ja testattu, mutta joita ei ole siirretty `ResolvedTrack`iin;
  pikseli- ja videotason determinismi (A08/A10).
- Estot ja riskit: ORK-G1-04:n mukaan kanoninen kello kuuluu `motion-audio`on (A07);
  `motion_scene::time` siirretään delegoimaan siihen, kun A07:n kello on yhdistetty.
  Ruutuaika lasketaan näytekellon kautta (`floor`); jos fps ei jaa 24 000:ta, ruutuaika
  poikkeaa arvosta `frame / fps` alle yhden näytteen verran.
- Seuraavaksi: käyttäjän katselmus ja yhdistämislupa; ORK:n G1-katselmus (KS-002c);
  A07 (kello `motion-audio`on, AudioTimeline v1) voi edetä rinnakkain.

## K36 – ruutuun sidottu kommentti

- Tehty: `production.comments` (kohtaus, ruutu, kirjoitushetken fps, teksti),
  projektimuoto 8 vain kun kommentteja on; Esikatselun Kommentit-osio, jossa
  lisäys, siirtyminen ruutuun, poisto ja viimeisimmän poiston palautus.
- Tarkistettu: `cargo test --workspace`; testit kirjoittavat kommentit oikean
  ikkunan kautta, tallentavat, avaavat uudessa studiossa ja siirtyvät ruutuun.
- Tekemättä: merkit aikajanalla, kommentin muokkaus paikallaan, käyttäjän
  kokeilu näkyvässä sovelluksessa.

## Kopioitava tehtävänanto

> Toimi agenttina A04. Lue `AGENTS.md`, `docs/agents/README.md` ja
> `docs/agents/A04-aikajana-determinismi.md`. Älä luo toista kelloa tai arvioijaa.
> Tee tarkistuslistan tehtävät, aja työtilan tarkistukset ja päivitä tarkistuslista
> sekä Toteutunut lopputulema.
