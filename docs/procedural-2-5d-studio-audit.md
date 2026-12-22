# Proseduraalinen 2.5D-studio: tekninen auditointi ja kehityssuunnitelma

Tila: **tutkimus ja suunnitelma, ei toteutusta.** Lähdekoodia ei muutettu. Tarkastettu
2026-12-22, `main` `8ecdbe9`. Tämä dokumentti on ehdotus, ei hyväksytty päätös; sen
jokainen vaihe vaatii oman tehtävänsä, haaransa ja PR:nsä (`AGENTS.md`).

Kohdeyleisö: studion omistaja ja jatkokehittäjät (ihmiset ja agentit), jotka päättävät
seuraavista työvaiheista.

## 0. Tämän auditoinnin rajat (lue ensin)

Auditointi perustuu repon dokumentteihin ja valikoituun koodin lukuun: `motion-script`
(säännöt, `auto_direction`, `continuity`, `staging`, `intent`), `motion-rig`
(`definition.rs`, skin-painot), `motion-scene` (`CameraAngle`, suun deformaatio),
`motion-animation` (jouset), `motion-art` (valaistus) ja `motion-svg-import`. **En lukenut
jokaista moduulia, enkä ajanut testejä tai sovellusta tätä dokumenttia varten.** Tilamerkinnät:

- **LUETTU**: nähty koodissa tai dokumentissa tässä auditoinnissa.
- **DOKUMENTOITU**: väitetty dokumentissa; koodia ei verrattu.
- **PUUTTUU**: haku ei löytänyt toteutusta tai dokumentti sanoo sen puuttuvan.
- **EHDOTUS**: uutta, ei vielä olemassa.

Aiempi vastaukseni (kysymys 20: "automaattista ohjaajaa ei ole") oli liian jyrkkä. Koodissa
on rajattu automaattiohjaus (`crates/motion-script/src/auto_direction/`, noin 1460 riviä,
kytketty desktopiin tiedostossa `apps/studio-desktop/src/direction_worker.rs`): se
tuottaa kahden hahmon keskustelukohtauksesta muokattavan kuvalistan. Rajat: enintään 16
repliikkiä, 60 s, ajoitus `Estimated` tai toimitetuista näytteistä. Se on konservatiivinen
luonnos eikä laatusertifikaatti (moduulin oma kommentti). Se ei ole yleinen ohjaaja.

## 1. Tiivistelmä ja suositus

1. **Todellista 3D:tä ei tarvita** studion tavoitteelle (piirretty tyyli, sääntöpohjaisuus,
   offline, yhden tekijän tuotanto). Nykyinen arkkitehtuuri tukee jo suurinta osaa
   2.5D-pohjasta: luurankoon sidotut osat, **vertex-skin-painot** (LUETTU:
   `motion-rig/src/definition.rs`, `skin: Vec<Vec<VertexWeight>>`), `FaceView`
   (front/three_quarter/side/back), `CameraAngle` (front/reverse/high/low), parallaksi,
   IK, jouset, deterministinen arviointi ja EventLog.
2. **Suositus: "Procedural 2.5D" -polku**, jossa mesh-deformaatio ja kerroskohtaiset
   näkymäpiirrokset ovat ensisijaiset ja näkymätön 3D-apugeometria jää myöhäiseksi,
   mitattuun tarpeeseen sidotuksi valinnaiseksi vaiheeksi.
3. **Suurin arvo ei ole uusi renderöinti vaan tuonti ja ohjaus.** Suurimmat aukot ovat
   (a) Fresco-/rasteritiedostojen tuonti (PSD-tuontia ei ole; SVG-tuonti on olemassa mutta
   kokeilematta oikeilla tiedostoilla), (b) yleistetty päätöksentekokerros nykyisen
   rajatun säännöstön päälle ja (c) laadunvalvonta, joka mittaa, ei vain varoita.
4. **Rehellinen raja:** yhdestä piirroksesta ei voi varmasti rekonstruoida näkymättömiä
   yksityiskohtia. Järjestelmän tulee merkitä jokainen päätelty piirre `inferred`-tilaksi
   ja pyytää hyväksyntä (luku 5).
5. **Uusi sääntömoottori ei saa rikkoa nykyisiä päätöksiä** A03-D1 (ei prioriteettikenttää,
   nimijärjestys) ja A03-D2 (ei ketjutusta). Laajennus vaatii nämä päätökset uudelleen
   avaavan, perustellun muutoksen ja ketjutusrajan (luku 3.1).

## 2. Vaihtoehtojen vertailu

Asteikko 1 (heikko) – 5 (vahva). Pisteet ovat **arvioni, eivät mittauksia**.

| Kriteeri | A. Nykyisen 2D:n laajennus | B. Proseduraalinen 2.5D | C. Mesh-deformaatiohahmot | D. Moninäkymäiset parametriset | E. Hybridi (näkymätön 3D) | F. Täysi 3D |
| --- | --- | --- | --- | --- | --- | --- |
| Visuaalinen laatu (piirretty tyyli) | 3 | 4 | 4 | 4 | 4 | 3 (tyyli vaatii shader-työn) |
| Automaatio | 3 | 4 | 4 | 3 | 4 | 4 |
| Toteutettavuus | 5 | 4 | 3 | 3 | 2 | 1 |
| Suorituskyky | 5 | 4 | 4 | 4 | 3 | 3 |
| Ylläpidettävyys | 5 | 4 | 3 | 3 | 2 | 1 |
| Taiteellinen kontrolli | 5 | 4 | 4 | 5 | 3 | 3 |
| Yhteensopivuus nykyiseen | 5 | 4 | 4 | 4 | 2 | 1 |
| Kuvakulmien vapaus | 2 | 3 | 3 | 4 | 5 | 5 |

Perustelut:

- **A** on jo olemassa ja toimii; sen raja on kulmat (4 diskreettiä kulmaa, kolme
  näkymää hahmo-osissa) ja se, että tuonti vaatii nimettyä SVG:tä.
- **B = C + D + syvyyskenttä + matemaattinen perspektiivi.** Tämä on suositeltu tavoite.
- **E** lisää toisen geometriamaailman (kaksi koordinaatistoa, kaksi piirtopolkua) ja rikkoo
  "yksi arvioija, yksi kello" -periaatetta (`AGENTS.md`: ei kilpailevia toteutuksia).
  Perusteltu vain, jos mitattu virhe (luku 4) osoittaa, ettei B riitä.
- **F** vaatisi uuden renderöijän, rigin, tuonnin ja tyylijärjestelmän; Frescon
  piirrostyyli ei säily ilman toonisuutta ja ääriviivashadereita. Ei suositella.

**Milloin 2.5D ei enää riitä** (siirtymäkriteerit E:hen, mitattavat):
1. Kamera kiertää hahmon ympäri yli ±60° jatkuvasti, ja kulmakohtaisten piirrosten
   interpolointi tuottaa näkyviä repeämiä, joita korjausmuodot eivät poista.
2. Hahmon ja esineen peittyminen vaihtuu kesken liikkeen tavalla, jota syvyysjärjestys
   (z + juuri-y) ei ratkaise.
3. Samaa hahmoa tarvitaan niin monesta uudesta kulmasta, ettei käsinpiirrettyjen
   näkymien määrä ole enää kohtuullinen.

## 3. Järjestelmäkohtainen arvio (26 järjestelmää)

Jokaisessa: **Nyt** = tila repossa, **Pohja** = uudelleenkäytettävät osat, **Menetelmä** =
deterministiset algoritmit (ei generatiivista tekoälyä), **Rajoite** = todellinen raja.
Yhteiset periaatteet kaikille: kaikki päätökset kirjataan versioituun, jäljitettävään
lokiin (`EventLog`-tyylinen), kaikki satunnaisuus on siemenpohjaista (`splitmix`-hash
on jo `motion-art/src/lighting.rs`:ssä), taiteilija voi ohittaa tai lukita jokaisen
päätöksen, ja uudet kentät ovat valinnaisia (vanhat projektit latautuvat ennallaan).

### 3.1 Päätöskerros

| # | Järjestelmä | Nyt | Pohja | Menetelmä | Rajoite |
| --- | --- | --- | --- | --- | --- |
| 1 | Universal Rule Engine | LUETTU: `rules.rs`; laukaisimet emotion/speak/gesture/move/time/key, ehdot, vaikutus clip/camera; ei ketjutusta; prioriteetti nimijärjestyksellä | Rule expansion, EventLog | Datalog-tyylinen vaiheittainen arviointi kiinteällä ketjusyvyydellä ja tulitusbudjetilla; kerrokset Universal→Production→World→Character→Scene→Shot→Frame | A03-D1/D2 on avattava; sääntöjen ristiriidat on tehtävä näkyviksi (nyt vain `Conflict`-virhe kameralle) |
| 2 | Rule Compiler | PUUTTUU erillisenä; laajennus tapahtuu `expand_rules`-polussa | `motion-script` compiler | Sääntöjen tyyppitarkistus, kiertotarkistus (topologinen lajittelu), perinnän litistys käännösaikana | Ei suoritusaikaista skriptausta; kieli pysyy dataa |
| 3 | Constraint Solver | PUUTTUU yleisenä; IK on, jalan lukitus on (`foot_lock.rs`) | `motion-animation` IK, `foot_lock` | Kovat rajoitteet (suodatus), pehmeät tavoitteet (painotettu pistemäärä), deterministinen tasapeli (nimi/ID-järjestys) | Globaali optimointi voi räjähtää; rajattava ehdokasmäärä |
| 4 | Decision Engine | EHDOTUS; `auto_direction` on suppea esiaste | `auto_direction`, `shots.rs` | Utility-pisteytys + `explain`-tietue jokaisesta valinnasta (ehdokkaat, pisteet, voittaja, syy) | "Selitettävyys" tarkoittaa pistetaulukkoa, ei ymmärrystä |

### 3.2 Tuonti ja hahmon rakentaminen

| # | Järjestelmä | Nyt | Pohja | Menetelmä | Rajoite |
| --- | --- | --- | --- | --- | --- |
| 5 | Adobe Fresco Import Engine | PUUTTUU. PSD-tuontia ei ole (`svg-puppet-import.md` sanoo sen). SVG-tuonti: LUETTU, vaatii nimetyt ryhmät, ei kokeiltu oikeilla tiedostoilla | `motion-svg-import`, `motion-art` | PSD-tason purku (tasot, nimet, siirtymät, peittävyys, sekoitustilat) Rustilla; rasterit säilytetään sellaisenaan | **Frescon vientimuodot on tarkistettava Adoben dokumentaatiosta ennen suunnittelua** (en verrannut tässä); PSD-kirjastojen lisenssit ja kattavuus tarkistettava |
| 6 | Anatomical Segmentation | PUUTTUU. Nimeämispohjainen osien tunnistus on (SVG) | SVG-nimeämissäännöt | Ensisijaisesti **taiteilijan tasonimet**; toissijaisesti liitoskomponenttianalyysi, ääriviivat (marching squares), värialueet | Päällekkäisiä rasterikehonosia ei voi erottaa varmasti ilman tasoja; epäselvä alue → merkitään `ambiguous`, ei arvata |
| 7 | Procedural Character Reconstruction | PUUTTUU | – | Peittyneiden alueiden täydennys vain **geometrisesti** (jatke, peilaus, oletusmuoto); ei piirrä uutta sisältöä | Täydennys on aina `inferred`; ei väitetä todelliseksi |
| 8 | Parametric Anatomy | OSITTAIN: hahmonrakentajan parametrit (pituus, pään koko), stick-mittasuhteet; mallilehti, siluettitarkistus | `motion-rig`, `model_sheet` | Mallipohjat (humanoidi, nelijalkainen) mittasuhdetaulukoilla ja nivelrajoilla | Muut olennot (kissa, koira, fantasia) vaativat omat mallipohjat; ei yleispätevää tunnistusta |
| 9 | Automatic Rigging | OSITTAIN: SVG-nimistä rig, ei siluetista | `motion-rig`, skin-painot | Nivelet nimetyistä osista tai mallipohjan maamerkeistä; painot etäisyyspohjaisesti (geodeettinen/bounded biharmonic vain jos lisenssi/monimutkaisuus sallii; aloita lineaarisella etäisyyspainolla) | Siluetista rigaus on arvaus; vaatii käyttäjän hyväksynnän; testattava testiasennoilla |
| 10 | Mesh Deformation | OSITTAIN LUETTU: skinatut osat (1–2 vaikutusta/piste), rasteritekstuurien vääntö testattu (`rig_texture_tests.rs`); ei kolmioverkkoa kuvalle | skin-painot, tekstuuriosat | Rasterikuvan kolmiointi (Delaunay rajoitteilla), lineaarinen blend skinning, laatuparametri | LBS:n "candy wrapper" -virheet; rajoitettu kahteen vaikutukseen/piste nyt |
| 11 | Procedural View Synthesis | OSITTAIN: kolme käsin piirrettyä näkymää/osa (`views`), automaattinen kasvojen käännös (`procedural_face`), peilaus reverse-kulmalle | `FaceView`, `Layer::mirrored_x` | Jatkuva kääntökulma yaw ∈ [-90°, 90°]: leveyden skaalaus cos(yaw), piirteiden siirtymä, näkymäpiirrosten ristiinhäivytys mesh-morfilla; puuttuva näkymä → anatominen oletus, merkitty `inferred` | **Ei voi keksiä oikeaa sivuprofiilia piirroksesta**; kasvot (nenä, leuka) vaativat käsinpiirretyn näkymän tai kelvollisen oletuksen |
| 12 | Character Expression | OSITTAIN: viseemit, A–H/X-suukartta, kulmakarvat, silmät, tunnepose | `motion-lipsync`, `motion-scene/mouth.rs` | Ilmeet blend shape -tyylisesti (parametrisarja), mikroilmeet siemenpohjaisella ajoituksella | Taiteilijalta tarvitaan avainilmeet; automaattinen muodostus vain mesh-siirtymistä |

### 3.3 Näyttely ja ympäristö

| # | Järjestelmä | Nyt | Pohja | Menetelmä | Rajoite |
| --- | --- | --- | --- | --- | --- |
| 13 | Autonomous Acting | OSITTAIN: `auto_direction/acting.rs` (233 r), näyttelijäprofiilit (`acting:` posture/energy/expressiveness/tempo), tunneasento, kävelytyylit | `acting-profiles.md` | Utility AI eleiden valintaan; hallitseva tunne jatkuvana muuttujana; Behavior Tree vain jos tilat kasvavat; siemen per hahmo+kohtaus | Laatu = taulukoiden laatu; vaatii perusklippien riittävän määrän; ei "ymmärrä" dialogia, vain rakenteiset merkinnät |
| 14 | Character Memory & Personality | PUUTTUU (profiili on staattinen) | profiilit | Persoonallisuus 0–1-vektorina, suhdematriisi (hahmo×hahmo), tapahtumahistoria EventLogissa; vaikutus vain pisteytyksen painoihin | Muisti = deterministinen funktio lokista; ei opi |
| 15 | Procedural Environment | OSITTAIN: kerrokselliset vektoritaustat, 4+9 näyttämöä, vuorokaudenaika, valo | `motion-art`, `motion-library` | Semanttiset alueet (lattia, seinä, ovi, istuin) taiteilijan merkitsemänä tai tasonimestä; navigointiverkko lattiapolygonista | Automaattinen tunnistus rasteritaustasta epäluotettava → ensisijaisesti merkinnät |
| 16 | Depth & Occlusion | OSITTAIN: parallaksi/multiplane, `depth_sort` (koko hahmo, ei osat), ilmaperspektiivi | `motion-render/parallax.rs` | Syvyyskenttä (taso → z), peittomaskit per kerros, järjestys piirtohetkellä | Osatason peittyminen (esim. käsi tuolin selkänojan takana) vaatii kerrosjaon taiteilijalta |
| 17 | Interaction | OSITTAIN: esineen pito, luovutus, laskeminen, istuminen, IK-veto | `prop_cues.rs`, IK | Kosketuspisteet (liitos→ankkuri), rajoitepohjainen tartunta | Ei fysiikkasimulaatiota; "törmäys" = geometriatesti, ei dynamiikka |
| 18 | Procedural Lighting | OSITTAIN: `motion-art/src/lighting.rs`, yövalo, kontaktivarjo ei varmistettu | `lighting.rs` | Varjot ellipseinä lattiatasossa, valonlähdekohtainen sävytys | Sävytys ≠ geometrinen valaistus; reunavalo vaatii normaalikarttoja (ei nyt) |
| 19 | Visual Style | OSITTAIN: tyylipresetit, hahmotyylit, tyylin tarkistus (value structure) | P08, `model_sheet` | Keskitetty paletti, ääriviivaprofiili, tyyliprofiili versioituna dataa | Tyylipoikkeaman havaitseminen vain mitattavista suureista (väri, viivan paksuus) |

### 3.4 Ohjaus, leikkaus, laatu, orkestrointi

| # | Järjestelmä | Nyt | Pohja | Menetelmä | Rajoite |
| --- | --- | --- | --- | --- | --- |
| 20 | Autonomous Director | OSITTAIN: `auto_direction` (2 hahmoa, ≤16 riviä), kuvalista, staging-vihjeet | `shots.rs`, `staging.rs`, `shot_list.rs` | Rajoitepohjainen kuvavalinta: ehdokaskuvat × pistemäärä (kuvakoko, akselisääntö, rytmi) | Laajennus >2 hahmoon ja toimintaan on iso työ; ei makua, vain säännöt |
| 21 | Cinematic Camera | OSITTAIN: presetit (push_in, pull_out, pan), kameraavaimet, kulmat, ruutuun rajaus | `camera_presets.rs` | Sommittelupisteet (kolmasosat, katseen tila, päänylitila) | Laskennallinen sommittelu on heuristiikka |
| 22 | Automatic Editing | OSITTAIN: shot lists, cut rules, OTIO-vienti | `continuity.rs`, OTIO | Leikkausrytmi dialogin ja tapahtumien aikaleimoista | Ilman mitattua rytmiarviota "hyvä leikkaus" on mielipide |
| 23 | Continuity | OSITTAIN: 180°, jump cut, cut-on-action -varoitukset (vain luku) | `continuity.rs` | Tilan seuranta (asento, esine, vaatteet) kuvasta kuvaan, sarjatason ID:t | Vain varoitukset; ei korjaa |
| 24 | Quality Control | OSITTAIN: mallilehden hajautetesti, siluetti, value structure, staging, käännösaikaiset virheet | `model_sheet`, `parallax` | Per-ruutu geometriatarkistukset (mesh-repeämä, kolmion kiertosuunta, ulkona rajoista, jalan liuku) | **Rakenteellinen tarkistus ei ole havainnollinen laatu** (`AGENTS.md`); mittaukset vain mitattaville suureille |
| 25 | Automatic Repair | PUUTTUU | – | Korjausehdotukset sääntöinä (minimimuutos), kumottava yksi askel, aina hyväksyntä ensin | Korjaus voi rikkoa taiteellisen tarkoituksen; oletus on ehdotus, ei muutos |
| 26 | Production Orchestration | OSITTAIN: `motion-jobs` (rajattu jono), `scripts`, kausirunneri | `motion-jobs`, kausirunneri | Riippuvuusverkko (DAG) tehtävistä, sisältöosoitteinen välimuisti, uudelleenajo vain muuttuneelle | Pitkä erä vaatii edistymisen ja palautuvat virheet; ei koskaan työpöydän tapahtumasilmukassa |

## 4. Fresco-lähtöinen työnkulku (piirrä kerran)

Tavoite: taiteilija piirtää hahmon Frescolla kerran; studio pilkkoo, rigaa, deformoi ja
tuottaa kulmia. Erotus **varmasti tunnistettavan** ja **päätellyn** välillä:

| Ominaisuus | Tila | Peruste |
| --- | --- | --- |
| Tason nimi, järjestys, peittävyys, siirtymä | **Varma** (jos PSD/tasoformaatti) | Tiedostosta luettu |
| Osa = taso (taiteilijan jako) | **Varma** | Taiteilijan nimeämä |
| Osan tyyppi nimen perusteella (`head`, `arm_l`) | **Säännöllä, tarkistettava** | Nimeämissäännöt; väärä nimi → varoitus |
| Raajan jako ylä-/alaosaan | **Päätelty** | Mittasuhdesääntö; vaatii hyväksynnän |
| Nivelen sijainti | **Päätelty** | Osien rajapinta/mallipohja |
| Skin-painot | **Päätelty** | Etäisyyspainot |
| Peittyneen osan jatke | **Päätelty** | Geometrinen täydennys |
| Sivu-/takanäkymä ilman piirrosta | **Päätelty, matala luotettavuus** | Oletusmuoto; kasvot erityisen epävarmat |
| Piirteiden siirtymä käännöksessä | **Laskettu** | Kaava, mutta lopputulos arvio |

Käyttäjän hyväksymisprosessi: jokaiselle päätellylle piirteelle `confidence` ja
`provenance` (`artist`, `rule:<id>`, `default`), yksi käyttöliittymän "tarkista
päätelmät" -lista, hyväksytyt päätelmät lukitaan, ja **käyttäjän korjaus tallennetaan
tuontisäännöksi** projektiin (esim. "taso nimeltä X on `arm_l`"). Kaikki toimii
paikallisesti. Vektoriksi muuttamista (rasteri → polku) ei ehdoteta oletukseksi, koska se
muuttaa piirrostyyliä; rasteri säilytetään tekstuurina ja deformoidaan meshillä.

## 5. Ehdotettu tietomalli ja MotionScript-integraatio

Kaikki uusi on **valinnaista ja versioitua** (`project-format.md`), vanhat projektit
latautuvat ennallaan; tuntematon kenttä on edelleen syntaksivirhe.

```yaml
# EHDOTUS, ei toimiva komento
characters:
  CAT:
    anatomy: {template: feline, representation: deformable_2_5d}
    personality: {curiosity: 0.85, courage: 0.35, impulsiveness: 0.6}
    acting: {preset: cautious}          # nykyinen kenttä säilyy
scenes:
  - id: server_room
    objective: investigate_noise
    mood: suspense
    director: {mode: assisted, style: cinematic, continuity: strict, lock: [shot_3]}
    constraints: {preserve_art_style: true, avoid_foot_sliding: true}
```

Periaatteet: (1) `mode: assisted` tuottaa ehdotuksen, joka tallennetaan tavallisena,
muokattavana MotionScriptinä; vasta tällä tasolla ei `autonomous`; (2) `explain`-loki
jokaisesta päätöksestä; (3) `lock` estää ajon uudelleenkirjoittamasta hyväksyttyä;
(4) kaikki päätökset ovat funktioita (syöte, siemen) → tulos, joten aikahyppy ja vienti
tuottavat saman ruudun (sama determinismisopimus kuin nyt).

## 6. Determinismi, jäljitettävyys, ristiriidat

- **Determinismi:** ei kellon, kohinan eikä hash-iteraatiojärjestyksen riippuvuutta;
  `BTreeMap`/lajiteltu järjestys; siemen = hash(projekti, kohtaus, hahmo, päätöskohta).
- **Jäljitettävyys:** `DecisionRecord {id, rule, inputs_hash, candidates[], scores[], chosen, locked}`.
- **Ristiriidat:** kova rajoite voittaa pehmeän; sama taso → nimi/ID-järjestys; ristiriita
  näytetään, ei piiloteta; taiteilijan lukitus voittaa kaiken paitsi kovan fysikaalisen
  rajan (esim. ulos rajoista).
- **Simulointi ennen käyttöönottoa:** "kuivaajo" tuottaa päätöslokin ja eron nykyiseen
  kohtaukseen ilman, että mitään kirjoitetaan projektiin.

## 7. Validointi ja hyväksymiskriteerit

Mitattavat kriteerit (kynnykset **ovat ehdotuksia**; ne on kalibroitava oikeilla
esimerkeillä ennen kuin niitä käytetään portteina):

| Alue | Kriteeri | Mittaus |
| --- | --- | --- |
| Determinismi | Sama syöte+siemen → bitti-identtinen ruutu/loki, aikahyppy = peräkkäistoisto | Olemassa olevat determinismitestit laajennettuna |
| Tuonti | Taiteilijan nimetty PSD/SVG tuottaa rigin ilman varoituksia; epäselvä merkitään | Oikeat Fresco-tiedostot (pitää hankkia käyttäjältä) |
| Rigaus | Testiasennot (raajat 0°/90°/180°) eivät repeä meshiä; ei käännettyjä kolmioita | Geometriatesti |
| Näkymät | Käännös 0→90° ilman hyppyjä (jatkuvuus); puuttuva näkymä merkitty `inferred` | Numeerinen jatkuvuus + silmämääräinen katselmointi |
| Jalan liuku | Kosketusjakson liuku < kynnys | AC-4.7 (`animation-depth-gaps.md` merkitsee testaamattomaksi) |
| Ohjaus | 180°-sääntö ja jump cut -varoitukset 0 hyväksytyssä kuvalistassa | `continuity` |
| Suu | Suun ajoitus mitattu oikeaa puhetta vastaan | **Ei tehty nyt**; vaatii oikean äänen |
| Laatu (havainnollinen) | Ihmisen katselmointi | Ei korvattavissa koneellisella portilla |
| Käyttöliittymä | Oikean ikkunan testi kullekin uudelle paneelille | Nykyinen käytäntö (`HANDOFF-CODEX.md`) |

## 8. Riskit

1. **Tuonnin luotettavuus.** Jos taiteilijan tasot eivät noudata nimeämistä, "automaattinen"
   pilkkominen jää arvaukseksi. Lievennys: hyväksyntälista ja opittavat tuontisäännöt.
2. **Mesh-artefaktit** (LBS, tekstuurin venyminen). Lievennys: kaksi vaikutusta/piste alkuun,
   QC-tarkistukset ja korjausmuodot.
3. **Laajuus.** 26 järjestelmää on enemmän kuin yksi tekijä ehtii; monet jaetaan
   (ohje: ei tyhjiä arkkitehtuurirunkoja, `AGENTS.md`). Vain konkreettisen vastuun crate.
4. **Sääntömoottorin monimutkaistuminen.** Ketjutus ja periytyminen vaikeuttavat
   debuggausta; ketjusyvyys ja tulitusbudjetti pakollisia.
5. **Näennäinen automaatio.** Pisteytys voi näyttää älykkäältä mutta tuottaa keskinkertaista
   ohjausta; vaatii taiteellisen katselmoinnin, jota tämä dokumentti ei korvaa.
6. **Lisenssit.** PSD-/geometriakirjastot, Kokoro/Piper-jakelu (auki jo nyt) ja
   `THIRD-PARTY-LICENSES.txt` on päivitettävä. Storytold-rajoitus on voimassa: ei lähdekoodia,
   riippuvuuksia eikä sovitinkerrosta.
7. **Hyväksymisvelka.** Nykyiset ikkunatestaamattomat alueet (ääni, MP4-vienti, sääntö- ja
   klippieditorit) kasvattavat riskiä; uusi työ ei saa kasvattaa velkaa.

## 9. Priorisoitu roadmap

Periaate: ensin se, mikä poistaa suurimman riskin pienimmällä uudelleenkirjoituksella.
Jokainen vaihe: oma tehtävähaara ja PR, mitatut tarkistukset, rehellinen tilaraportti.

| Vaihe | Sisältö | Miksi tässä kohdassa | Ulos |
| --- | --- | --- | --- |
| **0. Pohjan varmistus** | Fresco-vientikokeilu: pyydä 2–3 oikeaa hahmotiedostoa, tarkista Frescon vientimuodot dokumentaatiosta, kokeile nykyistä SVG-tuontia | Kaikki muu riippuu tuonnista; ei vielä koodia | Raportti: mitä toimii, mitä puuttuu |
| **1. Tuonti** | PSD-tason purku (tasot, nimet, siirtymät), rasteriosien tuonti nukeksi, hyväksymislista, `provenance`/`confidence`-kentät | Suurin automaatioaukko | PSD→rig-luonnos, päätelmälista |
| **2. Mesh + riggaus** | Rasterikolmiointi, skin-painojen laskenta etäisyydellä, liikerajoitteet, testiasentopatteristo | Tekee tuodusta hahmosta animoitavan | Rig ilman repeämiä testiasennoissa |
| **3. QC-perusta** | Per-ruutu geometriatarkistukset ja päätösloki-tietotyyppi (`DecisionRecord`) | Tarvitaan ennen kuin automaatiota voi luottaa; tukee kaikkia seuraavia | Mittaava QC, ei vain varoituksia |
| **4. Jatkuva kulma** | Yaw-parametri, mesh-morfi näkymien välillä, `inferred`-merkintä, oletusnäkymät | Täyttää nykyisen neljän kulman aukon | Jatkuva käännös, mitattu |
| **5. Sääntökerrokset** | A03-D1/D2 uudelleenarviointi, ketjusyvyys, perintä, ristiriitaraportti, kuivaajo | Päätöskerros vasta kun QC mittaa | Universal Rule Engine v1 |
| **6. Näyttely + persoonallisuus** | Utility-eleiden valinta, persoonallisuusvektori, suhteet, siemenvaihtelu | Käyttää sääntökerroksia | Näyttelyn variaatiot, deterministisesti |
| **7. Ohjaaja + leikkaus** | `auto_direction` yleistys >2 hahmoon, kuvapisteytys, leikkausrytmi, lukitus | Käyttää 3, 5, 6 | Muokattava ohjausehdotus |
| **8. Ympäristö, syvyys, valo, tyyli** | Semanttiset alueet, navigointiverkko, osatason peittomaskit, proseduraalinen varjo, keskitetty tyyli | Rinnakkainen, ei estä muita | Eheämpi kuva |
| **9. Orkestrointi ja automaattikorjaus** | DAG, sisältövälimuisti, eräajo, korjausehdotukset | Vasta kun QC ja ohjaus ovat luotettavia | Jakson eräajo |
| **10. Hybridi-arvio** | Mittaa virhe luvun 2 kriteereillä; päätä, onko näkymätön 3D tarpeen | Päätös tiedon pohjalta | Go/no-go |

Reunaehdot: ei suuria uudelleenkirjoituksia (laajennetaan `motion-rig`, `motion-svg-import`,
`motion-script`), uusi crate vain konkreettiselle vastuulle (esim. `motion-import` PSD:lle),
ei kilpailevia jäsentimiä, kelloja tai arvioijia.

## 10. Avoimet päätökset omistajalle

1. Ovatko Frescon vientitiedostot saatavilla kokeiluun (vaihe 0)? Pidetäänkö
   Fresco ensisijaisena vai riittääkö nimetty SVG/PSD mistä tahansa työkalusta?
2. Hyväksytäänkö, että päätellyt piirteet tarvitsevat aina käyttäjän hyväksynnän?
3. Saako A03-D1/D2 (ei prioriteettikenttää, ei ketjutusta) avata uudelleen?
4. Mikä on tavoitelaatu (vertailuteos)? Tämä päätös ohjaa, riittääkö B vai pitääkö E arvioida.
5. Kuinka monta hahmotyyppiä (vain humanoidi vai myös eläimet) on vaiheessa 2?

## 11. Mitä tämä dokumentti ei väitä

Ei väitä, että ehdotetut järjestelmät toimisivat, että pisteet olisivat mitattuja, että
lisenssit olisi tarkistettu, että Frescon vientimuodot olisi varmistettu, tai että
visuaalinen laatu yltäisi mihinkään vertailuteokseen. Nämä ovat vaiheen 0 ja
myöhempien vaiheiden hyväksyntäkokeita.
