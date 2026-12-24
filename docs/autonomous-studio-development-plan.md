# Kehityssuunnitelma: pystyviipale "Palvelinsalin kissat" ja päätöskerros

Tila: **suunnitelma, ei toteutusta.** *(Vanhentunut rivi 2026-12-23: laadintahetken tila. Sen jälkeen on yhdistetty mm. V3-viipale #250 ja maailmamoottori #255/#263/#265/#267; V1, V2 ja V4–V9 eivät ole aloitettu. Ajantasainen tila: [status-audit-2026-12-23.md](status-audit-2026-12-23.md).)* Laadittu 2026-12-22, `main` `8ecdbe9`. Perustuu
dokumentteihin [procedural-2-5d-studio-audit.md](procedural-2-5d-studio-audit.md) ja
[autonomous-studio-vision-plan.md](autonomous-studio-vision-plan.md); niiden rajaukset,
tilamerkinnät ja avoimet päätökset pätevät tässäkin. Mikään tässä ei ole tehty, ennen kuin
vastaava PR on yhdistetty ja `master-progress.md` päivitetty.

Kohdeyleisö: studion omistaja ja tehtäviä toteuttavat kehittäjät/agentit.

## 1. Periaatteet

1. **Pystyviipale ennen yleistystä.** Kohtaus K1 (kaksi kissaa, palvelinsali) tehdään alusta
   loppuun käyttäjän oikealla piirroksella; yleiset moottorit rakennetaan vasta sen
   mittausten perusteella.
2. **Laajenna, älä kirjoita uudelleen.** Ei uusia crateja ilman konkreettista vastuuta;
   ei kilpailevia jäsentimiä, kelloja tai arvioijia (`AGENTS.md`).
3. **Jokainen vaihe = oma haara ja PR** (`feat/<vaihe>`), pienet loogiset commitit, ei
   force-pushia, ei mergeä ilman lupaa.
4. **Rehellinen raportointi:** toteutus, ajetut tarkistukset ja laite-/laatuhyväksyntä
   erotetaan. Ei "valmis" pelkillä rajapinnoilla tai mockeilla.
5. **Uudet kentät valinnaisia ja versioituja;** vanhat projektit latautuvat ennallaan.

## 2. Kaikille vaiheille yhteiset hyväksymisportit

Työtilan juuresta (`AGENTS.md`): `cargo fmt --all --check`, `cargo check --workspace`,
`cargo clippy --workspace --all-targets`, `cargo test --workspace`. Lisäksi tarvittaessa
`python3 -m unittest discover -s services/kokoro-runtime/tests -v` ja `library-macos`-
vaiheet. UI-muutokset: oikean ikkunan testi macOS:llä (muuten raportoidaan "ei ajettu").
Jokaiselle vaiheelle: determinismitesti (sama syöte+siemen → sama tulos; aikahyppy =
peräkkäistoisto) ja virhepolkutestit (syntaksi / viite / tukematon erotettuina).

## 3. Vaiheet

Omistajaehdotukset viittaavat repon agenttirooleihin (`.claude/agents`); ne ovat
ehdotuksia, eivät sitovia.

### V0 — Lähtötaso (ei koodia)

| | |
| --- | --- |
| Tehtävät | (a) Mittaa K2 (`examples/story/kahvitauko.yaml`) nykypolulla: aika, käsin tehdyt askeleet, `unresolved`-osuus. (b) Hanki 2–3 oikeaa Fresco-hahmotiedostoa. (c) Tarkista Frescon vientimuodot Adoben dokumentaatiosta. (d) Kokeile nykyistä SVG-tuontia oikealla tiedostolla. |
| Riippuvuudet | Käyttäjän tiedostot |
| Hyväksyntä | Raportti `docs/baseline-k2.md`: mitatut luvut, löydetyt puutteet, päätös SVG vs PSD |
| Omistaja | t04-app / käyttäjä |
| Riski | Fresco ei vie kerroksia käyttökelpoisessa muodossa → vaihe 1 muuttuu (rasteri + käsin osajako) |

### V1 — Tuonti ja kissan mallipohja

| | |
| --- | --- |
| Tehtävät | 1. V0:n tuloksen mukainen tuonti: PSD-tason purku (tasot, nimet, siirtymät, peittävyys) tai SVG-tuonnin laajennus rasteriosille. 2. `provenance`/`confidence`-kentät tuonnin tulokselle. 3. Nelijalkaisen (kissa) mallipohja: osaluettelo, nivelrajat, mittasuhteet. 4. "Tarkista päätelmät" -lista (UI) ja käyttäjän korjausten tallennus tuontisäännöiksi. |
| Koodi | `motion-svg-import` (tai uusi tuontikerros vain jos PSD vaatii), `motion-rig`, `apps/studio-desktop` |
| Riippuvuudet | V0, PSD-kirjastojen lisenssitarkistus (`THIRD-PARTY-LICENSES.txt`) |
| Hyväksyntä | Käyttäjän kissapiirros → rig ilman varoituksia; jokainen päätelmä merkitty; testiasennot (raajat 0/90/180°) ilman repeämiä; tuonti deterministinen; ikkunatesti paneelille |
| Omistaja | a05-rig, s01-characters |
| Riskit | Päällekkäiset osat ilman tasoja → `ambiguous`, ei arvausta; lisenssit |

### V2 — Mesh ja riggaus

| | |
| --- | --- |
| Tehtävät | Rasterikuvan kolmiointi, etäisyyspohjaiset skin-painot (1–2 vaikutusta/piste, nykyinen raja), liikerajoitteet, testiasentopatteristo |
| Koodi | `motion-rig`, `motion-render` (SVG/GPU/desktop-pariteetti) |
| Hyväksyntä | Kolme renderöijää tuottaa vastaavan ruudun (nykyiset pariteettitestit laajennettuna); ei käännettyjä kolmioita; suorituskyky mitattu Full HD:ssa |
| Omistaja | a05-rig, a08-render |
| Riski | LBS-artefaktit; rajataan kahteen vaikutukseen, korjausmuodot myöhemmin |

### V3 — Kontrolloitu kieli L2 (suomi tai englanti ensin, päätös #7)

| | |
| --- | --- |
| Tehtävät | Sanasto (K1:n tarvitsema, kymmeniä verbejä), kielioppi `Event {actor, action, target?, manner?, cause?}`, tapahtumagraafi, viittausten ratkaisu (epäselvä = virhe), kytkentä nykyiseen `expand_rules`/`expand_shots`-polkuun. `ScriptIntent`in kytkentä editoriin. |
| Koodi | `motion-script` (`intent.rs`, `story.rs`) |
| Hyväksyntä | Script Coverage K1:lle mitattu ja raportoitu; jokainen ratkaisematon lause näkyy lähdekohdassa; ei uutta rinnakkaista jäsennintä; tuki 1–2 → 3+ hahmolle vasta V8:ssa |
| Omistaja | a02-dsl |
| Riski | Suomen taivutus; rajattu sanasto, englanti etenee nopeammin |

### V4 — K1:n näyttely, ympäristö ja ääni

| | |
| --- | --- |
| Tehtävät | Emotion→kanavataulukko (~10 kanavaa), säikähdys- ja kuuntelu-eleet, kissan korvat/häntä mallipohjassa, palvelinsali-lavaste ja valot, äänitehosteiden kytkentä tapahtumiin, kuiskaus tasolla (ei akustisena tyylinä) |
| Koodi | `motion-animation`, `motion-library`, `motion-art`, `motion-audio` |
| Hyväksyntä | K1 toistettavissa ja vietävissä (MP4) alusta loppuun; ääni- ja vientipolku oikean ikkunan testillä; ihmisarvio (lomake) |
| Omistaja | s03-gestures, s02-backgrounds, s04-sound, a07-audio |
| Riski | Kokoro/Piper-jakelulisenssit auki; suun ajoitus mittaamaton oikealla puheella (mitataan tässä vaiheessa) |

### V5 — Päätöskerros

| | |
| --- | --- |
| Tehtävät | `DecisionRecord` (säännöt, ehdokkaat, pisteet, valinta, lukitus), sääntökerrokset ja perintä, ketjusyvyys + tulitusbudjetti, kuivaajo. **Ennen toteutusta: A03-D1/D2 uudelleenarvio** (päätös #6). |
| Koodi | `motion-script` (`rules.rs`, `event_log.rs`) |
| Hyväksyntä | Päätökset jäljitettäviä; sama syöte+siemen → sama loki; ristiriidat raportoidaan; vanhat säännöt toimivat ennallaan (regressio) |
| Omistaja | a03-rules |
| Riski | Monimutkaistuminen; kiinteät rajat ja selitystietue pakollisia |

### V6 — Laadunvalvonta ja korjausehdotukset

| | |
| --- | --- |
| Tehtävät | Per-ruutu geometriatarkistukset (mesh, ulkona rajoista, kiertosuunta), jalan liuku (AC-4.7), jatkuvuus, korjausehdotukset kumottavina |
| Koodi | `motion-render`, `motion-script/continuity.rs`, `foot_lock.rs` |
| Hyväksyntä | Mitattavat portit ja kynnykset kalibroitu K1/K2:lla; korjaus aina ehdotus ja yksi kumoamisaskel; ei muuta lukittua |
| Omistaja | a10-export-qa, t01-logic |

### V7 — Jatkuva kulma (K5)

| | |
| --- | --- |
| Tehtävät | Yaw-parametri, mesh-morfi näkymien välillä, `inferred`-merkintä oletusnäkymille |
| Hyväksyntä | K5: ei hyppyjä 0→90→180°; puuttuva näkymä merkitty; ihmisarvio kasvoille |
| Omistaja | a08-render, a05-rig |

### V8 — Taso 1 -käyttöliittymä ja taiteelliset ohjeet

| | |
| --- | --- |
| Tehtävät | Kuusi aluetta (Projektit, Hahmot, Ympäristöt, Käsikirjoitus, Tyyli, Esikatselu/Julkaise), taiteelliset ohjeet suljettuna sanastona → rajatut parametrimuutokset, tason 2/3 avaus |
| Hyväksyntä | Oikean ikkunan testit jokaiselle; ihmiskoe Time to First Animation; VoiceOver-tarkistus; ikkunatestaamattomat alueet (ääni, MP4, sääntöeditori) suljettu ennen piilotusta |
| Omistaja | a09-ui, t02-ui, t04-app |

### V9 — Yleistys ja hybridi-arvio

| | |
| --- | --- |
| Tehtävät | 3+ hahmoa (K3), lisää hahmotyyppejä, retargeting, eräajo; mittaa 2.5D-virhe ja päätä, tarvitaanko näkymätöntä 3D:tä |
| Hyväksyntä | Mittarit (luku 4); go/no-go -päätös kirjattuna |

## 4. Mittaus kaikissa vaiheissa

Viisi mittaria (määritelmät vision-planin luvussa 9): Time to First Animation,
Manual Intervention Rate, Reconstruction Fidelity, Script Coverage, Production Quality.
Vertailukohtaukset K1–K6. **Prosenttitavoitteita ei aseteta ennen V0:n lähtötasoa.**
Taiteellinen laatu arvioidaan ihmisellä; koneelliset portit kattavat vain mitattavat
suureet.

## 5. Päätökset, jotka estävät aloituksen

| # | Päätös | Estää |
| --- | --- | --- |
| 1 | Ulkoisen tekoälyn valinnainen käyttö (`story-format.md`) säilyy vai poistuu | V3-rajaus |
| 2 | Hyväksytäänkö kontrolloitu kieli L2 | V3 |
| 3 | Aloitus pystyviipaleella K1 (suositus) | Koko järjestys |
| 4 | Ensimmäinen hahmotyyppi: kissa/nelijalkainen | V1 |
| 5 | Taiteellisen laadun arvioija | V4, V8 |
| 6 | A03-D1/D2 uudelleenavaus | V5 |
| 7 | Suomi vai englanti ensin L2:ssa | V3 |
| 8 | Fresco-tiedostot saatavilla ja vientimuoto | V0 → V1 |

V0 voidaan aloittaa heti; V1 odottaa V0:n tulosta ja päätöksiä 3, 4 ja 8.

## 6. Seurantakäytäntö

Jokaisen yhdistetyn PR:n jälkeen (luvalla) päivitetään `docs/master-progress.md` ja PR:n
kuvaus: tehty työ, ajetut tarkistukset, avoimet kohdat. Laite-, malli- ja taidehyväksyntä
kirjataan erikseen toteutuksesta.

## 7. Mitä tämä suunnitelma ei väitä

Ei väitä, että vaiheet onnistuvat aikataulussa, että mittauskynnykset olisivat oikein
tai että kissakohtaus saavuttaisi tavoitellun visuaalisen laadun. Aikatauluja ei anneta,
koska niitä ei voi arvioida ilman V0:n lähtötasoa.
