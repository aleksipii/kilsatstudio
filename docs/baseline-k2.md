# V0 lähtötaso: K2 "Kahvitauko" ja Fresco-tuonnin esitarkistus

Tila: **osittainen lähtötaso.** Mitattu 2026-12-22 `main` `8ecdbe9` + dokumenttihaara, macOS
(Apple Silicon), rustc/cargo 1.100.1. Kuuluu suunnitelmaan
[autonomous-studio-development-plan.md](autonomous-studio-development-plan.md), vaihe V0.
Mikään tässä ei ole käyttöliittymämittaus: **sovellusta ei avattu eikä ihmiskokeita ajettu.**

Kohdeyleisö: studion omistaja ja V1:n toteuttajat.

## 1. Mitä V0:n tehtävistä tehtiin

| Tehtävä | Tila |
| --- | --- |
| (a) K2 nykypolulla: käännösmittaus | **Tehty** (luku 2), vain kääntäjän osuus |
| (a) K2: käyttäjän käsin tekemät askeleet, aika ihmiselle | **Ei tehty**: vaatii oikean ikkunan ja ihmisen |
| (b) 2–3 oikeaa Fresco-hahmotiedostoa | **Ei tehty**: tiedostoja ei ole repossa; tarvitaan käyttäjältä |
| (c) Frescon vientimuodot | **Tehty** hakutuloksista (luku 3), kerrosten säilyminen varmistamatta |
| (d) SVG-tuonti oikealla tiedostolla | **Ei tehty**: ajettu vain repon testifixture (luku 4) |

## 2. K2 käännösmittaus

Syöte: `examples/story/kahvitauko.yaml` (59 riviä, 3 hahmoa, 2 kohtausta, 5 repliikkiä).
Mitattu väliaikaisella ohjelmalla, joka kutsui `motion_script::story::compile_story`
(ei mittausta ja ei mitattua puhetta; ohjelma poistettu, ei commitoitu). Katalogi on
`story_tests.rs`:n testikatalogi (hahmot Stick-studion starterista, setit `kahvila` ja
`toimisto`), ei desktopin oikea katalogi.

| Mittari | Tulos |
| --- | --- |
| Käännös onnistui | Kyllä, 0 virhettä |
| Kääntäjän aika (1 ajo, debug-käännös) | noin 11 ms |
| Kesto | 25,00 s (ajoitus `Estimated`, ei mitattua puhetta) |
| Kuvia (shots) | 11 |
| Repliikkejä | 5 |
| Kääntäjän huomautukset | 1 (VEIKKO väistää SISUa) |
| Leikkaustarkastuksen huomautukset | 0 |
| `unresolved`-osuus | Ei sovellettavissa: syöte on jo rakenteista tarinaformaattia, ei vapaata tekstiä |

Rajaukset:
- Yksi ajo, debug-käännös; 11 ms on suuruusluokka, ei suorituskykymittaus.
- Aika on **arvioitu** (`Estimated`), ei oikeaa puhetta. Puhe ja suun ajoitus eivät
  kuulu tähän mittaukseen.
- Tulos kuvaa vain tarinaformaatin kääntöä. Se ei kerro, kuinka kauan käyttäjältä menee
  kirjoittaa tai korjata tarina, eikä miltä animaatio näyttää.
- `Script Coverage` K2:lle ei ole mielekäs, koska syöte on jo kontrolloitua dataa.
  Mittari alkaa kertoa jotain vasta, kun L2-kontrolloitu proosa on olemassa (V3).

**Tärkein havainto:** K2 on kirjoitettu valmiiseen `kilsat_story`-muotoon (kentät `do`,
`say`, `move_to`, `gait`, `shot`, `camera`). Se ei siis edusta vision lähtökohtaa
("kirjoita tarinasi"), vaan sen jälkeistä vaihetta. Lähtötaso sille, mitä käyttäjä tekee
**ennen** tätä muotoa (kirjoittaa tarinan tai pyytää ulkoista tekoälyä muuntamaan sen),
puuttuu edelleen ja on mitattava ihmisellä.

## 3. Frescon vientimuodot

Lähde: Adoben ohjesivu "Publish, export, and share" (helpx.adobe.com/fresco; hakutulos,
sivua ei avattu kokonaan), ja yhteisökeskustelu. Hakutuloksen mukaan:

- Kuvat voi viedä PNG-, JPG-, PSD- tai PDF-muodossa (Share-työtilan Export image).
- **Natiivia SVG- tai EPS-vientiä ei ole** (tieto yhteisökeskustelusta, ei Adoben
  viralliselta sivulta). Vektorityönkulku kulkee Illustratorin kautta ("Send to Illustrator").
- Animaatiot: GIF, MP4, PNG-sarja ja läpinäkyvä video (ProRes 4444).
- **Ei varmistettu:** säilyttääkö PSD-vienti kerrokset. Tämä ratkaisee, riittääkö PSD
  taiteilijan tasonimiin perustuvaan tuontiin. Se on tarkistettava oikealla tiedostolla
  (käyttäjän Fresco-vienti → tasojen lukumäärä ja nimet).

Seuraus V1:lle: nykyinen SVG-tuonti ei kohtaa Frescon suoraa vientiä. Polku on joko
PSD (jos kerrokset säilyvät, ja tuontia ei ole vielä) tai Illustrator-välivaihe SVG:hen
(lisää työvaiheen käyttäjälle) tai pelkkä PNG (ei tasoja, osajako käsin).

## 4. Nykyinen SVG-tuonti: esitarkistus

- `cargo test -p motion-svg-import`: 13 testiä läpi, 0 virhettä (ajettu paikallisesti).
- `svg_to_puppet` ajettu repon fixtureelle `valid_puppet.svg`: tuotti rigin
  (`valid_puppet.yaml`) ja lepoasennon esikatselun (`valid_puppet-preview.svg`).
  **Esikatselua ei tarkasteltu silmällä tässä mittauksessa**; ajon onnistuminen ei kerro
  taiteellisesta laadusta.
- Tämä on testifixture, ei Fresco- tai Illustrator-tiedosto. Tuonnin toimivuus
  oikeilla taiteilijatiedostoilla on edelleen **tuntematon**.

## 4b. Adoben Character Animator -mallit (haettu 2026-12-22)

Haettu sivulta `pages.adobe.com/character/en/resources` (linkit osoittavat osoitteeseen
`okaysamurai.com`). Ladattu vain `TemplateBlank.zip` (SHA-256
`5c991f39…0ae134`) ja `CHMouthPack.zip` (`1e8b6ded…26410e`) työhakemistoon repon
ulkopuolelle. **Aineistoja ei ole tuotu repoon tai sovellukseen**: sivulla ja paketeissa ei
ole lisenssi- tai käyttöehtoja, joten jakeluoikeus on selvittämättä (`AGENTS.md`).
Sisältö: tyhjät PSD- ja AI-pohjat (Basic, Walking, Head Turns) ja suut (Mouth1, Mouth2).
Pohjissa on Character Animatorin nimeämiskäytäntö (`+Character`, `Head`, `+Mouth`,
`Left Eyeball`, `Left Blink`, suun asennot `Ah`, `Oh`, `W-Oo` jne.), mutta kerrokset ovat
**tyhjiä** (ei pikseleitä). Ne eivät ole Fresco-tiedostoja. Jäsennystulokset:
[psd-import-prestudy.md](psd-import-prestudy.md).

## 5. Avoimet kohdat ja seuraava askel

1. **Tarvitaan käyttäjältä:** 2–3 oikeaa Fresco-hahmoa PSD:nä (tasoineen) ja, jos
   mahdollista, sama Illustratorin kautta SVG:nä. Pelkkä PNG ei riitä.
2. **Ihmismittaus K2:lle:** kellotettu ajo desktopilla ("Luo animaatio käsikirjoituksesta"
   → toisto → vienti), käsin tehtyjen askelten lukumäärä ja korjaukset. Vaatii oikean
   ikkunan; ei tehty tässä.
3. **PSD:n kerrosten säilyminen** tarkistetaan avaamalla käyttäjän vienti (tasojen lukumäärä
   ja nimet).
4. Kun nämä ovat tiedossa, päätetään V1:n tuontipolku: PSD, SVG Illustratorin kautta vai
   rasteri + käsin osajako.

Suunnitelman päätökset #3 (aloitus pystyviipaleella), #4 (ensimmäinen hahmotyyppi) ja #8
(Fresco-tiedostot ja vientimuoto) riippuvat kohdista 1–3.

## 6. Mitä tämä raportti ei väitä

Ei väitä, että K2:n lähtötaso olisi mitattu kokonaan, että SVG-tuonti toimisi
taiteilijatiedostoilla, että PSD säilyttäisi kerrokset, tai että Frescon vientitiedot olisivat
virallisen sivun tarkistamia: SVG-puuttuminen perustuu yhteisökeskusteluun.
