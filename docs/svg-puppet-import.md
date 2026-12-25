# SVG-tuonti nukeksi

Kerroksellinen SVG-kuvitus tuodaan nukkeluonnokseksi crate `motion-svg-import`illa.
Tuloksena on tavallinen `motion_rig::RigDefinition` (sama muoto kuin hahmonrakentajan
tuottama), joten sitä voi esikatsella, tallentaa YAMLina ja muokata kuten muita
rigejä. Tuonti lukee vain annetun tiedoston: ei verkkoa, ei ulkoisia tiedostoja,
tulos on deterministinen. PSD-tuontia ei ole.

```sh
cargo run -p motion-svg-import --example svg_to_puppet -- hahmo.svg ulos/
```

Komento kirjoittaa `ulos/hahmo.yaml` (rig) ja `ulos/hahmo-preview.svg` (lepoasennon
esikatselu) ja tulostaa varoitukset. Kirjastosta: `import_svg`, `import_svg_file`,
`PuppetDraft::to_yaml`, `PuppetDraft::preview_svg`.

## Nimeämissäännöt

Ryhmän nimi luetaan järjestyksessä: Inkscapen `inkscape:label`, `data-name`
(Illustrator, Figma) ja `id`. Nimestä tehdään pienet kirjaimet, `ä`, `ö`, `å`
muutetaan `a`, `o`, `a` ja välilyönti, `-` ja `.` muutetaan `_`:ksi. Puoli
kirjoitetaan nimen loppuun tai alkuun: vasen `l`, `left`, `vasen`, `v`; oikea
`r`, `right`, `oikea`, `o` (esim. `arm_l`, `käsi vasen`, `left_arm`).

| Osa | Nimet | Rigissä |
| --- | --- | --- |
| Pää (pakollinen) | `head`, `pää` | osa `head`, liitos `head` |
| Vartalo (pakollinen) | `body`, `torso`, `vartalo`, `keho`, `runko` | osa `body`, liitos `torso` |
| Hiukset | `hair`, `hiukset`, `tukka` | `hair` |
| Kaula, nenä, hattu, lasit | `neck`/`kaula`, `nose`/`nenä`, `hat`/`hattu`/`lakki`, `glasses`/`silmälasit`/`lasit` | omat osansa pään liitoksessa |
| Silmä | `eye_l`, `eye_r`, `silmä_vasen`, `silmä_oikea` | `eye_l`, `eye_r` |
| Silmän sulkeutuminen | alaryhmä `closed`, `kiinni`, `blink`, `sulje`, `suljettu` silmäryhmän sisällä | silmän variantti `blink`, räpäytys |
| Pupilli | `pupil_l`, `pupil_r`, `pupilli_vasen`, ... | `pupil_l`, `pupil_r`, katseen seuranta |
| Kulmakarva | `brow_l`, `eyebrow_r`, `kulma_vasen`, ... | `brow_l`, `brow_r` |
| Käsi | `arm_l`, `arm_r`, `käsi_vasen`, `kasivarsi_oikea` | `upper_arm_*`, `forearm_*`, `hand_*` |
| Jalka | `leg_l`, `leg_r`, `jalka_vasen`, ... | `thigh_*`, `shin_*`, `foot_*` |
| Suu | `mouth`, `suu` (suun perusmuoto) | osa `mouth` |
| Suun muoto | `mouth/<muoto>`, `mouth_<muoto>`, `suu/<muoto>`, tai alaryhmä `<muoto>` suuryhmän sisällä | `mouth`-osan variantti ja `visemes`-kartta |

Raajan alaryhmät: käsi `upper`/`yla`/`olkavarsi`, `lower`/`ala`/`kyynarvarsi`,
`hand`/`kämmen`; jalka `thigh`/`reisi`, `shin`/`sääri`, `foot`/`jalkaterä`. Myös
`upper_arm_l`, `forearm_r`, `hand_l`, `thigh_l`, `shin_r`, `foot_r` toimivat
ylätasolla. Jos raajaryhmässä on vain muotoja suoraan, ne kiinnitetään
yläosaan ja välinivelet (kyynärpää, ranne) sijoitetaan raajan korkeudelle 55 % ja
90 %, jotta ketju `torso → upper_arm → forearm → hand` on täydellinen.
`kasi` tarkoittaa käsivartta; erillinen käsi on `hand`/`kämmen`.

Suun muodot (viseemit): `rest`/`lepo`/`neutral`, `closed`/`kiinni`/`mbp`/`m`/`b`/`p`,
`teeth_lip`/`fv`/`f`/`v`, `tongue_teeth`/`th`, `tongue_up`/`l`/`kieli`,
`sibilant`/`s`/`z`, `sh`/`ch`/`j`, `r`, `a`, `e`, `i`, `o`, `u` (`ä` luetaan
`a`:ksi ja `ö` `o`:ksi). Perusmuoto on `mouth`-ryhmän omat muodot, muuten `rest`,
muuten `closed`; muut muodot ovat variantteja. Yksi muoto saa olla vain yksi
suljettu polku.

Editorien tuottamat nimet (`g123`, `Layer 1`, `taso 2`, `path45`, `nukke`,
`character`) ovat läpinäkyviä: niiden sisältö luetaan sen ryhmän osaksi, jossa
ne ovat. Ryhmiä voi sisäkkäistää, esim. silmät ja suu `head`-ryhmän sisään.
Piirtojärjestys on SVG:n dokumenttijärjestys.

## Muodot ja tyylit

Tuetaan `path` (kaaret ja käyrät litistetään), `rect`, `circle`, `ellipse`,
`polygon`, `polyline` ja `transform`-muunnokset sekä `viewBox`-origon siirto.
Täyttö ja läpinäkyvyys (`fill`, `fill-opacity`, `opacity`) luetaan attribuuteista
ja `style`-attribuutista. Viiva tuodaan ääriviivaksi (`outline`). Koordinaatit
ovat SVG:n käyttäjäyksiköitä ja pyöristetään tuhannesosiin. Polun pisteitä saa
olla enintään 400 ja osia enintään 128. Vain polun ensimmäinen osapolku
käytetään.

## Virheet ja varoitukset

Jokaisella viestillä on tyyppi (`Code`), vakavuus ja suomenkielinen ohje.
Virhe hylkää tuonnin, varoitus ei.

Virheet: ulkoinen viittaus (`href`, `url(...)` muualle kuin `#tunnus`),
`<script>` tai `<foreignObject>`, ei-äärellinen luku (NaN, inf, ylivuoto),
virheellinen polku tai muunnos, alle kolmen pisteen tai nollapinta-alan muoto,
liian monta pistettä, tuntematon ryhmän nimi, muoto ilman nimettyä ryhmää,
kaksi samaa osaa tarkoittavaa ryhmää (myös eri kielillä, esim. `head` ja
`pää`), puuttuva `head` tai `body`, suun muodot ilman perusmuotoa, suun muoto
useasta polusta, rigin hylkäämä (esim. itseään leikkaava) muoto. Liian suuri tiedosto
(oletus 2 MB) hylätään ennen jäsentämistä, ja XML:n DTD-/entiteettimäärittelyt
hylätään.

Varoitukset (sisältö ohitetaan tai arvioidaan, aina ilmoitettuna): upotettu
rasterikuva, teksti, `<use>`, suodatin, maski, leikkaus, kuvio, CSS-lohko,
SVG-animaatio, piilotettu ryhmä, liukuväri (käytetään ensimmäistä väriä), viiva
ilman täyttöä, puuttuva raaja (IK ja kädessä pidettävät esineet eivät toimi),
puuttuva suu (puhe käyttää pään johdettua suuta), tyhjä ryhmä.
`ImportOptions::unknown_groups = SkipWithWarning` muuttaa tuntemattomat ryhmät
virheistä varoituksiksi.

## Rajoitukset

- Lukija käyttää `roxmltree`- ja `svgtypes`-kirjastoja (samoja, joiden päälle
  `usvg` on rakennettu), koska `usvg` hävittää ryhmien nimet yksinkertaistaessaan
  puuta.
- Luonnos on lepoasento: ilmeet (`expressions`), käsimuodot, idle ja dangle-liikkeet
  lisätään rigiin käsin. Luu- ja liitospaikat johdetaan ryhmien rajalaatikoista
  (olkapää yläreunasta, leuka pään alareunasta, lantio vartalon alareunasta).
- Työpöytäsovelluksessa on tuontipaneeli ("Tuo SVG nukeksi…",
  `apps/studio-desktop/src/svg_import_panel.rs`): se lukee ja rasteroi esikatselun
  taustasäikeessä ja lisää nuken yhtenä kumottavana lähdemuutoksena. Natiivi
  tiedostovalitsin on vain macOS:lla; paneelia ei kokeiltu käsin tässä päivityksessä.
  Tuonti on myös kirjasto ja esimerkkikomento.
- Tuontia ei ole mitattu taiteilijan oikeilla tiedostoilla Inkscapesta,
  Illustratorista tai Figmasta; testit käyttävät pieniä käsin kirjoitettuja SVG:itä.
