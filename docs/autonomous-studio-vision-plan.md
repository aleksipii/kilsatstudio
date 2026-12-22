# Autonominen animaatiokääntäjä: visio, nykytila ja toteutussuunnitelma

Tila: **tutkimus ja suunnitelma, ei toteutusta.** Lähdekoodia ei muutettu. Tarkastettu
2026-12-22, `main` `8ecdbe9`. Täydentää dokumenttia
[procedural-2-5d-studio-audit.md](procedural-2-5d-studio-audit.md): se käsittelee
tekniikkavalinnan (2.5D, mesh, kulmat) ja 26 järjestelmän arvion; tämä dokumentti
käsittelee **käyttäjäkokemuksen, käsikirjoituksen tulkinnan, näyttelyn, mittarit ja
vertailukohtaukset**. Älä lue tätä toteutuneena ominaisuutena.

Kohdeyleisö: studion omistaja ja jatkokehittäjät, jotka päättävät seuraavista
työvaiheista.

Merkinnät: **LUETTU** = nähty koodissa/dokumentissa tässä auditoinnissa;
**DOKUMENTOITU** = väitetty, ei verrattu koodiin; **PUUTTUU**; **EHDOTUS**.
Auditointi on valikoiva: en ajanut testejä enkä sovellusta.

## 1. Tiivistelmä

1. **Visio on arkkitehtuurin kanssa linjassa.** Studiolla on jo "kääntäjän" selkäranka:
   käsikirjoitus (MotionScript YAML) → validointi → kääntäjä → aikajana → deterministinen
   kohtausarviointi → renderöinti/vienti, jaetulla näytekellolla (LUETTU:
   `AGENTS.md`, `motion-script`, `motion-scene`). Ehdotettu muutos ei ole uusi
   arkkitehtuuri vaan **uusi etupää** (piirros ja kirjoitettu tarina sisään) ja
   **päätöskerros** (ohjaus, näyttely, kamera) kääntäjän sisään.
2. **Suurin ero vision ja nykytilan välillä on käsikirjoituksen tulkinta.** Nykyinen
   `ScriptIntent v1` hyväksyy 1–2 hahmoa, 30–60 s, aikaleimatut rivit ja **kolme**
   toimintalausetta (`katsoo`, `näyttää puhelimen`, `Tauko`); kaikki muu toiminta menee
   `unresolved`-listaan (LUETTU: `docs/script-intent.md`). Luvun 3 esimerkki ("Noki
   pysähtyy ja säikähtää. Luna lähestyy palvelinkaappia varovasti.") ei nykyisellä
   tulkinnalla toteutuisi, vaan päätyisi lähes kokonaan `unresolved`-listaan.
3. **Toinen suuri ero on tuonti.** PSD-tuontia ei ole; SVG-tuonti on olemassa mutta
   kokeilematta oikeilla taiteilijatiedostoilla (LUETTU: `docs/svg-puppet-import.md`).
4. **"Virheetön automaatio" ei ole rehellinen tavoite.** Tavoite on: erittäin luotettava
   tuetuilla hahmo- ja kohtaustyypeillä, epävarmuuden näkyvä merkintä ja kumottava
   korjaus. Prosenttitavoitteet (luku 8) ovat hypoteeseja, ei lupauksia.
5. **Suositus: tee ensin yksi pystyviipale** ("palvelinsalin kissat"-kohtaus alusta loppuun
   käyttäjän omalla piirroksella) ennen kuin rakennetaan yleisiä moottoreita. Se estää
   näennäisiä ominaisuuksia (toimeksiannon vaatimus) ja antaa ensimmäiset mittaukset.

## 2. Käyttäjäkokemus

### 2.1 Nykytila (LUETTU: `docs/ui-workspace.md`, `docs/story-format.md`)

Työpöytä on työkalupaneelipohjainen editori (projekti, MotionScript-editori, inspektori,
aikajana) ja sen päällä "Luo animaatio käsikirjoituksesta" -työnkulku. Viimeksi mainittu
**kopioi ohjeen ulkoiselle tekoälylle (Claude/ChatGPT)** ja liittää vastauksen takaisin
(`story-format.md`). Tämä on käyttäjän oma, näkyvä valinta studion ulkopuolella, mutta se
on ristiriidassa periaatteen "ei generatiivisia tekoälymalleja tuotannon päätöksenteossa"
kanssa, jos periaate luetaan koskemaan koko tuotantoketjua. **Avoin päätös (luku 11, #1):**
säilyykö tämä valinnaisena apuna vai poistuuko se tavoitearkkitehtuurista?

### 2.2 Tavoite: neljä tehtävää, asteittain avautuva kerrostus

Käyttäjän tehtävät: **tuo hahmot, tuo/valitse ympäristöt, kirjoita tarina,
hyväksy/muokkaa.** Käyttöliittymä jaetaan kolmeen tasoon (olemassa olevan
tasolähestymistavan mukaisesti, `A09`):

| Taso | Sisältö | Oletus |
| --- | --- | --- |
| 1. Tuottaja | Hahmot, Maailma, Käsikirjoitus, Tyyli, Esikatselu, Julkaise; päätelmien hyväksyntälista; taiteelliset ohjeet (luku 6) | Näkyvissä |
| 2. Ohjaaja | Kuvalista, leikkaukset, näyttelyvalinnat, päätösloki, lukitukset | Avautuu pyynnöstä |
| 3. Animaattori | Nykyinen aikajana, avainruudut, rig, käyrät, sääntöeditori | Nykyiset työkalut säilyvät |

Perusteet: (a) nykyinen editori ei poistu, vaan siitä tulee taso 3; (b) taso 1 ei saa
piilottaa virheitä, vaan näyttää ne (periaate: epäselvyyttä ei arvata); (c) jokainen
tason 1 toiminto tuottaa tavallista MotionScriptiä, joka on avattavissa tasolla 3
("mitään ei piiloteta erilliseen ajonaikaiseen malliin", `story-format.md`).

Rajoite: uusi taso 1 -käyttöliittymä on suuri egui-työ; jokainen uusi paneeli vaatii
oikean ikkunan testin (nykyinen käytäntö, `HANDOFF-CODEX.md`). Ikkunatestaamattomat
alueet (ääni, MP4-vienti, sääntöeditori) pitää sulkea ennen kuin ne piilotetaan
"automaation" taakse.

## 3. Käsikirjoituksen tulkinta (Semantic Script Compiler)

### 3.1 Nykytila

| Osa | Tila |
| --- | --- |
| Rakenteinen MotionScript (YAML) | LUETTU, toimii; syntaksi-, viite- ja tukemattomat komennot erotetaan |
| Tarinaformaatti `kilsat_story: 1` | LUETTU: hahmot, set, kuvakoot, puhe, katseet, eleet, kävelyt, esineet, tekstitykset; kirjoittajana ihminen tai ulkoinen tekoäly |
| `ScriptIntent v1` | LUETTU, kirjastomoduuli ja CLI; **ei kytketty editoriin**; 1–2 hahmoa; kolme toimintalausetta; loput `unresolved` |
| `auto_direction` | LUETTU: kahden hahmon keskusteluohjaus, ≤16 riviä, ≤60 s, kytketty desktopiin (`direction_worker.rs`); ajoitus `Estimated` tai toimitetuista näytteistä |
| Vapaa luonnollinen kieli | PUUTTUU eikä ole tavoite ilman kielimallia |

### 3.2 Kontrolloidun kielen tasot (EHDOTUS)

| Taso | Muoto | Tulkinta | Tila |
| --- | --- | --- | --- |
| L0 | Rakenteinen YAML | täysi | Olemassa |
| L1 | Aikaleimatut rivit + `NIMI:`-repliikit + 3 toimintalausetta | täysi | Olemassa (`ScriptIntent`) |
| L2 | Kontrolloitu proosa: yksi lause = yksi tapahtuma; sanasto + kielioppi (suomi ja englanti) | tapahtumagraafi | **Uusi, pääkehitys** |
| L3 | Vapaa proosa | ei tulkintaa ilman kielimallia; palauttaa `unresolved` + ehdotuksen | Ei toteuteta (tai vain valinnainen ulkoinen apu, ks. 2.1) |

L2-esimerkki: *"Noki pysähtyy ja säikähtää."* → tapahtumagraafi
`[Stop(Noki)] → [Emotion(Noki, fear, intensity=0.7, cause=Sound)]`. Rakenne:

1. **Lekseemi** (verbi, adverbi, paikka, tunne) suomen ja englannin taivutusmuotoineen
   (taivutus on suomessa suurin työ: partitiivi, illatiivi, adessiivi jne.). Suomen
   morfologia tehdään **sääntö- ja sanakirjapohjaisesti rajatulla sanastolla**, ei
   yleisellä analysaattorilla.
2. **Kielioppi**: lause → `Event {actor, action, target?, manner?, cause?, time_rel}`.
3. **Tapahtumagraafi**: tapahtumat järjestetään ajassa (`sitten`, `yhtäkkiä`,
   `samalla`), viittaukset ratkaistaan (`toinen`, `hän`) kontekstisäännöin; epäselvä
   viittaus on virhe, ei arvaus (kuten nykyinen "ambiguous, not guessed").
4. **Tulkinta → sääntöjen syöte**: graafi muuttuu MotionScript-aikajanaksi nykyisen
   `expand_rules`/`expand_shots`-polun kautta, ei rinnakkaisella kääntäjällä
   (`AGENTS.md`: ei kilpailevia jäsentimiä).

Kattavuusmittari (luku 9): `Script Coverage = ratkaistut lauseet / kaikki lauseet`, ja
jokainen ratkaisematon lause näytetään lähdekohdassa.

**Realistinen odotus:** L2 voi kattaa rajatun, tyylitellyn sanaston (kymmeniä verbejä,
satoja lekseemejä) hyvin. Se ei "ymmärrä" tarinaa; käyttäjän kirjoitustyyli joutuu
mukautumaan sanastoon, ja tuntemattomat sanat näytetään. Tämä on kompromissi
offline-ensin- ja ei-kielimallia -periaatteiden kanssa.

### 3.3 Mitä esimerkkikohtaus vaatisi

| Käsikirjoituksen osa | Vaatii | Nykytila |
| --- | --- | --- |
| "kävelee hämärässä palvelinsalissa" | `walk` + sijainti + valaistus `dim` | Kävely: LUETTU; palvelinsali-set: PUUTTUU (13 paketin lavastetta, ei palvelinsalia); `dim`-valaistus: osittain (`lighting.rs`) |
| "outo ääni palvelinkaapista" | Äänitehoste + suunta + kohteena oleva esine | Äänitehosteraita: DOKUMENTOITU (A07/S04); semanttinen ääni → reaktio: PUUTTUU |
| "pysähtyy ja säikähtää" | `stop` + emotion `fear` + startle-ele | Emotion/gesture-pohja: LUETTU; "säikähdys" reaktio-ele: tarkistettava |
| "lähestyy varovasti" | `move_to` + `sneak`/`tiptoe` | LUETTU (gait `sneak`, `tiptoe`, `move_to`) |
| "kuiskaa" | Puhetyyli (matala voimakkuus) | **Kokoro-tyylin ohjaus ei ole akustinen ehto**; `AGENTS.md` kieltää esittämästä sitä sellaisena; voidaan toteuttaa tasolla/ducking-tasolla, ei äänenlaadun muutoksena |
| "kääntyy hitaasti" | `face` + `pace` | `face`, `turn`: LUETTU; "hitaasti" → `pace`-kerroin: osittain |
| Kasvojen animaatio ja katse | Silmät, korvat, häntä | Silmät/katse: LUETTU; **korvat ja häntä kissan osina: PUUTTUU** (ei eläinmallipohjaa) |

Johtopäätös: ennen kuin esimerkkikohtaus toimii, tarvitaan (1) kissahahmo (tuonnin kautta
tai mallipohjana), (2) palvelinsali-lavaste ja valot, (3) L2-tulkinta, (4) säikähdys- ja
kuuntelu-eleet, (5) äänitehosteiden semanttinen kytkentä.

## 4. Automaattinen piirrosten mallintaminen

Vastaa suurelta osin edellisen dokumentin lukuja 3.2 ja 4. Tässä vain lisäykset visiosta:

- **Tuetut hahmotyypit** (humanoidi, nelijalkainen, robotti, fantasia, abstrakti)
  toteutetaan **mallipohjina** (`anatomy.template`), joissa on osaluettelo, nivelrajat,
  mittasuhteet ja oletusliikkeet. Ensimmäinen mallipohja on se, jota pystyviipale
  tarvitsee (**nelijalkainen eläin: kissa**); muut lisätään tarpeen mukaan. Ei
  "yleistä anatomiakirjastoa" etukäteen.
- **Hahmon ja piirroksen "tunnistus"** rajataan: ensisijainen lähde on taiteilijan
  tasonimet; geometrinen tunnistus on lisä, ei korvike. "Virheetön" tunnistus ei ole
  tavoite; tavoite on, että jokainen päätelmä on merkitty (`inferred`, `confidence`) ja
  hyväksyttävissä yhdellä klikkauksella.
- **Hiukset/turkki/vaatteet:** jousifysiikka (hiukset, huivit, vaatteet) on yhdistetty
  (LUETTU: `HANDOFF-CODEX.md`, #211) mutta **jousi päällä/pois -vertailua ei ole tehty**.
  Turkkirenderöinti ei ole ehdotus; käytetään ääriviivasiirtymää ja jousiketjuja.
- **Liikekirjaston mukauttaminen** hahmoon: nykyiset klipit on tehty stick-mittasuhteille
  (reisi 70, sääri 62; LUETTU: `master-progress.md`, locomotion). Mukauttaminen
  (retargeting) vaatii mittasuhdenormalisoinnin; **se on uusi ja merkittävä työ**.

## 5. Autonominen näyttelijäntyö

### 5.1 Nykytila (LUETTU: `docs/acting-profiles.md`)

Näyttelijäprofiili (`posture`, `energy`, `expressiveness`, `tempo`) ja esiasetukset
(`calm`, `lively`, `nervous`, `proud`, `tired`), tunneasento, ryhti, eleen koko,
tunnepohjaiset kävelytyylit (surullinen laahaa, vihainen tömistelee), hengitys,
katseenseuranta, kulmakarvat. Kaikki on tavallista, determinististä MotionScriptiä.

### 5.2 Suunnitelma

- **Sisäinen tila** = pieni, jatkuva vektori, ei satoja muuttujia:
  `valence`, `arousal`, `tension`, `attention` + nimetty perustunne (diskreetti, nykyinen
  `emotion`). Lisäksi persoonallisuus (3–6 vakiota) ja suhdematriisi hahmoille.
- **Kuvaus parametreiksi taulukkona** (data, ei koodia): jokainen tilamuuttuja → joukko
  animaatiokanavia (liikkeen nopeus, eleen koko, lihasjännitys → ryhti, katseen
  aktiivisuus, hengityksen voimakkuus, räpytystiheys). Aloita **noin kymmenellä
  kanavalla**, joille on jo olemassa toteutus; "satoja parametreja" ei lisätä
  etukäteen.
- **Päätös**: Utility-pisteytys eleen ja reaktion valintaan; Behavior Tree vain, kun
  tilojen määrä sitä vaatii; siemen = hash(projekti, kohtaus, hahmo, päätöspiste), joten
  vaihtelu on toistettavaa.
- **Mikroilmeet/räpyttely/katseet:** siemenpohjaiset ajastukset; ne on erotettava
  taiteilijan käsin asettamista avaimista (lukitus).
- **Rajoitus:** "tunne ohjaa kaikkea" toimii vain, jos kanavilla on laadukkaat
  animaatiot. Algoritmi ei tuota laatua puuttuvista klipeistä.

## 6. Taiteelliset ohjeet → sääntöpohjaiset muutokset

Käyttäjä sanoo "tee hahmosta surullisempi". Toteutus (EHDOTUS):

1. Ohjeet ovat **suljettu sanasto** (verbi + kohde + voimakkuus), ei vapaata kieltä:
   `lisää: jännitystä | hitaus | pehmeyttä`, `tee: surullisemmaksi | luonnollisemmaksi`.
2. Jokainen ohje on **sääntöperhe**, joka tuottaa rajatun parametrimuutoksen
   (delta): esim. `surullisempi(actor, +0.2)` → `valence −0.2`, `tempo ×0.9`,
   `posture −0.15`, `energy ×0.9`, jokainen rajattuna alueisiin, jotka
   `acting.rs` jo validoi.
3. Muutos tallennetaan **kumottavana, merkittynä päätöksenä** (`DecisionRecord`) ja
   näytetään eroina ("tempo 1.00 → 0.90"), ei piilossa.
4. **Ohje ei koskaan ylikirjoita lukittua päätöstä.** Ristiriidassa näytetään kysymys.
5. **Rajoite:** "tee eleistä luonnollisempia" on **epämääräinen** eikä tuota
   yksikäsitteistä muutosta; sellaiset ohjeet toteutetaan vain, jos ne voidaan määritellä
   mitattavina muutoksina (esim. eleiden amplitudin vaihtelu ±10 %), muuten järjestelmä
   ehdottaa 2–3 vaihtoehtoa esikatseltavaksi.

## 7. Moottorien kartoitus (34 vastuualuetta)

Toimeksianto: vältä uusia crateja, jos nykyiset riittävät. Suositus: **ei yhtään uutta
cratea ennen kuin vastuulle on konkreettinen koodi ja testit**; vastuualueet ovat
loogisia moduuleja olemassa olevissa crateissa. Mahdolliset poikkeukset: PSD-tuonti
(`motion-svg-import`in rinnalle tai laajennukseksi) ja mahdollisesti päätösloki.

| Vastuualue (vision nimi) | Koti nykyisessä rakenteessa | Tila |
| --- | --- | --- |
| Artwork, Reconstruction, Anatomy, Rigging, Deformation, View | `motion-svg-import`, `motion-rig`, `motion-art` | Osittain; ks. edellinen dokumentti |
| Script, Story | `motion-script` (`intent.rs`, `story.rs`) | L1 olemassa, L2 puuttuu |
| Emotion, Personality, Memory | `motion-animation/acting.rs`, `motion-script/acting.rs` | Tunne ja profiili olemassa; muisti puuttuu |
| Acting, Gesture, Expression, Gaze | `motion-animation`, `motion-rig/hand_shapes.rs`, `motion-scene` | Olemassa; päätöskerros puuttuu |
| Locomotion, Interaction | `motion-animation`, `foot_lock.rs`, `prop_cues.rs` | Olemassa; jalan liuku mittaamatta |
| Physics | `motion-animation/spring.rs` | Jouset; vedettävän raajan vapautus ei kytketty (`animation-depth-gaps.md`) |
| Environment, Perspective | `motion-art`, `motion-library`, `parallax.rs` | Osittain |
| Lighting, Shadow, Style | `motion-art/lighting.rs`, tyylipresetit | Osittain |
| Director, Camera, Editing | `auto_direction`, `shots.rs`, `camera_presets.rs`, OTIO | Rajattu versio olemassa |
| Voice, Lip Sync, Sound | `motion-tts`, `motion-lipsync`, `motion-voice`, `motion-audio` | Olemassa; suun ajoitusta ei mitattu |
| Continuity, Quality, Repair | `continuity.rs`, `staging.rs`, `model_sheet` | Varoituksia; ei korjausta |
| Production, Render | `motion-jobs`, `motion-export`, `motion-render` | Olemassa; wgpu-polku valinnainen |

Huomio: nämä ovat vastuualueita, eivät moottoreita, joilla olisi omat tilansa.
Yhteinen **päätöksentekopinta** (`DecisionRecord`, sääntökerrokset, rajoiteratkaisija) on
ainoa aidosti uusi poikkileikkaava osa.

## 8. Automaatiotavoitteet: miten ne tulee lukea

Ehdotetut prosentit (esim. riggaus 95 %, kamera 90 %, näyttely 90 %) ovat
**pitkän aikavälin hypoteeseja rajatulle, hyvin tuetulle tyylille**, eivät
nykytilan arvioita. Suosittelen **olemaan hyväksymättä niitä sellaisenaan** ennen
mittausta, koska:

- Mittayksikköä ei ole määritelty ("95 % riggauksesta" voi tarkoittaa mitä tahansa).
- Taiteellisen päätöksen automaatioasteen mittaaminen on vaikeaa ilman
  ihmisarvioijaa.
- Luku voidaan saavuttaa piilottamalla työ, jolloin käyttäjän aika ei vähene.

Korvaava mittausmalli: jokaiselle vaiheelle **Manual Intervention Rate**
(käyttäjän muutokset / vaihe) ja **aika korjaukseen** vertailukohtauksissa (luku 9).
Tavoiteluvut asetetaan vasta, kun nykyinen lähtötaso on mitattu.

## 9. Mittarit ja vertailukohtaukset

### 9.1 Viisi mittaria: määritelmät

| Mittari | Määritelmä (EHDOTUS) | Miten mitataan |
| --- | --- | --- |
| Time to First Animation | Aika "tuo piirros" → ensimmäinen toistettava esikatselu | Kellotettu ihmiskoe + automaattinen osa (työkalun aika erikseen) |
| Manual Intervention Rate | Käyttäjän hyväksyntää vaativien/muokattujen päätösten osuus ja lukumäärä / minuutti valmista animaatiota | Päätöslokista (`DecisionRecord`) |
| Reconstruction Fidelity | Alkuperäisen piirroksen ja rekonstruoidun lepoasennon ero: siluetin IoU, värien keskipoikkeama | Automaattinen vertailu + silmämääräinen tarkistus |
| Script Coverage | Ratkaistut lauseet / kaikki lauseet; ratkaisemattomat lueteltu | Automaattinen |
| Production Quality | Taiteellinen laatu | **Ihmisarvio, ei laskettava**; koneelliset portit kattavat vain mitattavat osat (`AGENTS.md`) |

### 9.2 Vertailukohtaukset (EHDOTUS)

1. **K1 Palvelinsalin kissat** (luvun 3 esimerkki; kaksi hahmoa, reaktio, kuiskaus).
2. **K2 Kahvitauko** (nykyinen `examples/story/kahvitauko.yaml`; lähtötason mittaus
   nykyiselle polulle).
3. **K3 Kolme hahmoa, riita** (testaa yli kahden hahmon ohjausta; nykyinen raja on 2).
4. **K4 Kävely-puhe pitkä kuva** (jalan liuku, tasapaino).
5. **K5 Kulmanvaihto** (hahmo kääntyy 0→90→180°; näkymien jatkuvuus).
6. **K6 Uusi hahmo** (piirros → animaatio; mittaa tuontia ja riggausta).

Kullekin: syötteet (piirrokset/käsikirjoitus), odotettu tulos, mitattavat portit,
ihmisarvioijan lomake, ja **nykyisen polun lähtötaso** ennen muutoksia. K2 voidaan
mitata heti; K1, K5 ja K6 vaativat uutta työtä.

## 10. Laadunvalvonta ja korjaus

| Virhetyyppi | Nyt | Ehdotus |
| --- | --- | --- |
| Jatkuvuus (180°, jump cut) | Varoitukset (LUETTU) | Päätösloki + ehdotettu korjaus |
| Kehykset ulkona, esineet ilman omistajaa | Osittain (validointi) | Per-ruutu tarkistus |
| Syvyysjärjestys | `depth_sort` koko hahmolle | Osatason maskit |
| Jalan liuku | Jalan lukitus on; **liikettä ei mitattu** | Mittaustesti |
| Anatomia/rigi/mesh | Mallilehden hajautetesti, siluetti | Testiasentopatteristo |
| Huulisynkka | Rakenteellinen tarkistus; **mittaamaton oikealla puheella** | Mittaus oikealla äänellä |
| Valaistus | Ei tarkistusta | Kontrasti-/arvorakenne (osittain P05) |
| Renderöinti/resurssit | Käännösaikainen validointi | Valmiustarkistus ennen ajoa |

Korjaussäännöt: ehdotus oletuksena; korjaus kumottavissa yhdellä askeleella;
**ei koskaan muuta lukittua tai taiteilijan asettamaa arvoa** ilman hyväksyntää;
"havaitse → korjaa → validoi uudelleen" -silmukalla on kiinteä kierrosmäärä (esim. 3),
jonka jälkeen jäljelle jäänyt virhe raportoidaan eikä piiloteta.

## 11. Riskit

1. **Laajuus.** Visio kattaa koko animaatiotuotannon. Ilman pystyviipaletta riskinä on
   laaja, matala-asteinen "kaikki vähän" -toteutus ja näennäisiä toimintoja.
2. **Suomen kielioppi.** L2-tulkinta suomeksi on huomattavasti vaikeampi kuin englanniksi
   (taivutus). Aloita rajatulla sanastolla ja `unresolved`-raportoinnilla; englanti voi
   edetä nopeammin.
3. **Ääni.** Suomenkielinen puhe ja suun ajoitus on mittaamaton oikealla puheella;
   Kokoro/Piper-jakeluoikeudet ovat auki. Kuiskaus ei ole akustinen tyyli ilman tukea.
4. **Ihmisarvion puute.** Laatu on taiteellinen; ilman vertailukohtauksia ja ihmisarvioita
   automaatiolukuja ei voi tulkita.
5. **Kumulatiivinen hyväksymisvelka.** Jo nyt ääni, MP4-vienti, sääntö-/klippieditori ja
   VoiceOver ovat ikkunatestaamattomia; piilottaminen taso 1:n taakse ei poista tarvetta.
6. **Päätöskerroksen monimutkaisuus.** Hierarkkiset säännöt + rajoiteratkaisija +
   pisteytys voivat tuottaa vaikeasti debugattavia tuloksia; ketjusyvyys, tulitusbudjetti
   ja selitystietue ovat pakollisia.
7. **Sääntöjen uudelleenavaus.** Nykyiset päätökset A03-D1 (ei prioriteettikenttää) ja
   A03-D2 (ei ketjutusta) on avattava harkiten.
8. **Lisenssit/aineistot.** PSD- ja morfologiakirjastot, ääniaineistot ja
   `THIRD-PARTY-LICENSES.txt`. Storytold-rajoitus pysyy voimassa.

## 12. Priorisoitu roadmap (yhdistetty edelliseen)

Periaate: pystyviipale ensin, yleistys vasta mittausten jälkeen. Jokainen vaihe on oma
haara/PR, ja raportti erottaa toteutuksen ja laite-/laatuhyväksynnän.

| Vaihe | Sisältö | Tulos / portti |
| --- | --- | --- |
| **0. Lähtötaso** | Mittaa K2 nykypolulla (aika, käsin tehtävät askeleet, `unresolved`-osuus); hanki 2–3 oikeaa Fresco-tiedostoa; tarkista Frescon vientimuodot dokumentaatiosta | Lähtötasoraportti; ei koodia |
| **1. Pystyviipale K1: tuonti** | PSD/SVG-tuonti + hyväksymislista + kissan (nelijalkainen) mallipohja | Kissahahmo animoitavissa, päätelmät merkitty |
| **2. Pystyviipale K1: tulkinta** | L2-sanasto ja kielioppi vain K1:n tarvitsemalle sanastolle, tapahtumagraafi, kytkentä `expand_rules`iin | Script Coverage K1:lle mitattu |
| **3. Pystyviipale K1: näyttely, kamera, valo, ääni** | Emotion→kanavataulukko, säikähdys/kuuntelu-eleet, palvelinsali-lavaste, äänitehosteet, ohjaus 2 hahmolle (olemassa oleva `auto_direction`) | K1 toistettavissa alusta loppuun; ihmisarvio |
| **4. Päätöskerros** | `DecisionRecord`, sääntökerrokset, ratkaisija, kuivaajo, lukitus | Päätökset jäljitettäviä; K1 ja K2 samalla koneella |
| **5. QC + korjaus** | Per-ruutu geometria, jalan liuku, mesh, jatkuvuus; ehdotukset | Mitattavat portit; ei automaattista korjausta ilman hyväksyntää |
| **6. Jatkuva kulma (K5)** | Yaw-parametri ja mesh-morfi | K5 mitattu |
| **7. Taso 1 -käyttöliittymä** | Kuusi aluetta, päätelmälista, taiteelliset ohjeet (luku 6) | Oikean ikkunan testit; ihmiskoe Time to First Animation |
| **8. Yleistys** | Kolme+ hahmoa (K3), lisää hahmotyyppejä, retargeting, eräajo | Mittarit |
| **9. Hybridi-arvio** | Näkymätön 3D vain, jos 2.5D-virhe ylittää kriteerit | Go/no-go (edellinen dokumentti, luku 2) |

## 13. Avoimet päätökset omistajalle

1. Säilyykö ulkoisen tekoälyn käyttö valinnaisena apuna (`story-format.md`-työnkulku),
   vai rajataanko tuotanto täysin kielimallittomaksi?
2. Hyväksytäänkö **kontrolloitu kieli (L2)** tuotteen kirjoitustavaksi, vaikka se vaatii
   käyttäjältä sanaston noudattamista?
3. Aloitetaanko pystyviipaleella K1 (suositus) vai yleisillä moottoreilla?
4. Mikä on ensimmäinen tuettu hahmotyyppi (kissa/nelijalkainen ehdotettu)?
5. Kuka arvioi taiteellisen laadun (vertailukohtaukset, ihmisarvio)?
6. Saako A03-D1/D2 avata uudelleen?
7. Suomi vai englanti ensin L2-tulkinnassa (englanti on teknisesti helpompi, suomi on
   käyttäjän äidinkieli ja kirjoitettu esimerkki)?
8. Aloitetaanko lähtötason mittauksella (vaihe 0), ennen kuin prosenttitavoitteita
   asetetaan?

## 14. Mitä tämä dokumentti ei väitä

Ei väitä, että ehdotetut järjestelmät toimisivat, että prosenttitavoitteet olisivat
saavutettavissa, että Frescon vientimuodot, lisenssit tai suomen kielioppi olisi
tutkittu, tai että visuaalinen laatu yltäisi mihinkään vertailuteokseen. Käyttöliittymä-
konseptikuvat ja vertailuteokset toimeksiannossa ovat havainnollistuksia, eivät
mittapuita. Nykyinen studio ei vielä täytä tämän visiota: käsikirjoituksen tulkinta,
automaattinen piirrosten mallinnus, laaja ohjaus ja yhtenäinen laadunvalvonta ovat
joko puutteellisia tai puuttuvat.
