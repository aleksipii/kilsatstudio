# PSD-tuonnin esitutkimus (V0)

Tila: **esitutkimus, ei toteutusta.** Tehty 2026-12-22, `main` `8ecdbe9` + dokumenttihaara.
Liittyy suunnitelman vaiheeseen V0/V1
([development plan](autonomous-studio-development-plan.md), [baseline-k2](baseline-k2.md)).
Repon lähdekoodia ei muutettu; koekoodi oli repon ulkopuolella (työhakemisto, ei commitoitu).

Kohdeyleisö: studion omistaja ja V1:n toteuttaja, jotka päättävät tuontipolusta.

## 1. Kysymys ja rajaus

Voidaanko taiteilijan kerroksellinen PSD (Fresco vie PSD:n, kerrosten säilyminen
varmistamatta) tuoda Rustilla nukeksi, ja mitä nykyisellä SVG-polulla jo saadaan?
Tässä testattiin **oma yksinkertainen hahmo** ja **Adoben tyhjät mallit**. Oikeaa Fresco-
tiedostoa ei ollut, joten **Frescon PSD:n kerrosten säilyminen on edelleen tuntematon.**

## 2. Koe

Koehahmo (generoitu skriptillä, 200×400): 2 jalkaa, vartalo, 2 kättä, `head`-ryhmä
(pää, 2 silmää, 2 pupillia, suu). Sama hahmo kahtena tiedostona:

| Tiedosto | Muoto | Huomio |
| --- | --- | --- |
| `char.svg` | SVG, nimetyt ryhmät (`leg_l`, `body`, `head`, `mouth` …) | Repon SVG-nimeämissäännöt |
| `char.psd` | Kerroksellinen PSD, 11 kerrosta + ryhmä `head` | **Käsin kirjoitettu**, pakkaamaton (raw), ei Photoshopin tuottama |

Skripti ja tuotokset ovat väliaikaisessa työhakemistossa
(`…/scratchpad/v0char/`), eivät repossa; ne katoavat siivouksessa.

### 2.1 Nykyinen SVG-polku (`motion-svg-import`)

`svg_to_puppet char.svg` tuotti rigin (15 niveltä: root, torso, head, kädet ja jalat
kolmiosaisina) ja esikatselun ilman varoituksia tai virheitä. Esikatselun
(`qlmanage`-renderöinti) katsoin silmällä: pää, silmät, pupillit, suu, vartalo, kädet ja
jalat ovat oikeilla paikoilla ja värit oikein. **Tämä oli yksinkertainen geometria, ei
piirrostyyliä, eikä sillä todisteta toimivuutta oikeilla taiteilijatiedostoilla.**

### 2.2 PSD-jäsennys (kirjasto `psd` 0.3.5, MIT/Apache-2.0)

Koe-ohjelma luki molemmat tiedostot ja tulosti kerrokset, ryhmät, rajat ja pikselit.

| Aineisto | Tulos |
| --- | --- |
| Oma PSD | Luettu: 11 kerrosta, 1 ryhmä (`head`), jokaisen kerroksen nimi, ryhmäkuuluvuus ja rajat oikein; läpinäkymättömien pikselien määrä vastaa muotoa (esim. suorakulmio 18×115 = 2070 ✓.) |
| Adobe Basic/Walking | Luettu: 25 kerrosta, 6/10 ryhmää, hierarkia oikein (`+Character` → `Head` → `+Mouth` → 13 suuta); **kerrokset tyhjiä** (rajat 0, 0 pikseliä) |

Havaintoja:
- **Ryhmähierarkia ja nimet luetaan oikein**, myös Adoben `+`-etuliitteiset ryhmät.
  Nimiin perustuva osien tunnistus on siis mahdollista PSD:stä.
- Kirjasto palautti rajat inklusiivisina (oikea/alareuna −1); otettava huomioon.
- **`visible()` palautti epätosi kaikille** kerroksille ja ryhmille, myös omilleni ja
  Adoben tyhjille. Syy on todennäköisesti kirjaston tulkinta lippubitistä 1 (se lukee sen
  "näkyvä", käytännössä bitti tarkoittaa piilotettua), mutta **en verrannut Photoshopiin**.
  Näkyvyyttä ei pidä luottaa sellaisenaan.
- Pikselidekoodauksesta testattu vain **pakkaamaton** data. Kirjastossa on RLE-tuki
  koodissa, mutta **RLE:tä ja ZIP-pakkausta ei ajettu oikealla tiedostolla.** Fresco/
  Photoshop käyttävät todennäköisesti RLE:tä tai ZIP:iä; tämä on testattava oikealla
  Fresco-viennillä.

## 2.3 Käyttäjän toimittamat PSD:t (2026-12-22)

Kaksi kerroksellista PSD:tä (`~/Downloads/Cartoon1`, `Cartoon2`; tiedostonimet numeerisia).
**Ne eivät näytä Fresco-vienneiltä** (nimet viittaavat valmiisiin aineistopaketteihin) ja
niiden lähde ja käyttöoikeudet ovat tuntemattomia; niitä ei ole tuotu repoon.
Jäsennetty samalla koe-ohjelmalla (vain luku).

| Tiedosto | Koko | Sisältö | Tulos |
| --- | --- | --- | --- |
| Cartoon1 | 2000×2000, RGB 8 bit | Litteä 2D-hahmo; 21 kerrosta, 3 ryhmää (`Young Person`, `OBJECTS`, `BACKGROUND`) | Luettu, pikselit dekoodattu (esim. `Head` 24 129 peittävää pikseliä) |
| Cartoon2 | 4000×2800, RGB 8 bit | 3D-renderöity hahmo; 10 kerrosta, 4 ryhmää | Luettu, pikselit dekoodattu |

Cartoon1: osat `Hair Front/Back`, `Head`, `Jacket Front/Back`, `Shirt`, `Hands`,
`Trousers`, `Shoes`; lisäksi tyhjiä `Change the color here` -kerroksia. **Kasvonpiirteet
(silmät, suu) ovat osa `Head`-kerrosta, kädet yhdessä `Hands`-kerroksessa, molemmat
jalat yhdessä `Trousers`-kerroksessa.** Hahmoa ei voi rigata nivelittäin ilman
lisäpilkontaa; suun viseemit ja räpäytys puuttuvat. Cartoon2: koko hahmo on yksi
`Design`-kerros (+ `Shape1–7`, `Shadow`, `Background`); renderöity 3D-kuva, ei
piirretty tyyli eikä pilkottavissa osiin.

Johtopäätökset:
- Jäsennin selviää oikeista, Photoshop-tyyppisistä tiedostoista (ryhmät, nimet,
  rajat, pikselit). Käytetty pakkaus ei selvinnyt (kirjasto ei kerro); ZIP-/RLE-tuki
  on edelleen varmistamatta nimenomaan.
- **Käyttökelpoisuus riippuu taiteilijan kerrosjaosta, ei jäsentimestä.** Cartoon1:ssä
  olisi 5–6 käyttökelpoista osaa, mutta raajat ja kasvot vaativat jakamista
  (päätelty, `inferred`); Cartoon2 ei sovi.
- `visible()` palautti taas epätosi kaikille kerroksille, joten kirjaston näkyvyystietoa
  ei pidä käyttää.
- Tämä ei vastaa kysymykseen, säilyttääkö **Frescon** PSD-vienti kerrokset.

## 3. Mitä tästä seuraa

1. **Tekninen toteutettavuus on uskottava**: PSD:n kerrosrakenne ja nimet ovat luettavissa
   Rustilla ilman ulkoista ohjelmaa; lisenssi (MIT/Apache) on yhteensopiva repon MIT:n
   kanssa. Täysi lisenssiauditointi (riippuvuuspuu) puuttuu.
2. **Suurin tuntematon on Frescon vienti**, ei jäsennin: säilyvätkö kerrokset ja
   nimet, millä pakkauksella pikselit on tallennettu, onko ryhmiä.
3. **Rasteri, ei vektori.** PSD tuo pikseleitä; nykyinen rigi odottaa polkuja. V1 vaatii
   joko rasteriosien tekstuurituen rigiin (`motion-rig`-tekstuuriosat ovat olemassa,
   testattu `rig_texture_tests.rs`:ssä) tai rasteri→polku-muunnoksen (muuttaa
   piirrostyyliä, ei suositella oletukseksi).
4. **Nimeämiskäytäntö:** Adoben `+Mouth`/`Left Eyeball` -nimet ja repon
   SVG-nimeämissäännöt ovat samankaltaisia. Yksi yhteinen nimikartta (`Left Eyeball` →
   `eye_l`) palvelisi molempia ja Character Animator -pohjia.

## 4. Suositus V1:lle (ehdotus, päätös omistajalla)

| Vaihtoehto | Plussat | Miinukset |
| --- | --- | --- |
| A. PSD (`psd`-kirjasto) + rasteritekstuuriosat | Suoraan Frescosta; tasonimet käyttöön | Vaatii PSD:n kerrosten säilymisen; rasteri vaatii tekstuurituen laajennusta |
| B. Fresco → Illustrator → SVG | Nykyinen SVG-polku toimii | Lisää työvaiheen; vektoroituminen muuttaa tyyliä |
| C. PNG + käsin osajako | Toimii aina | Ei automaatiota |

Suositus: **tee A:n pieni piikki heti, kun saat oikean Fresco-PSD:n**, ja pidä B
varavaihtoehtona. Päätös tehdään, kun Fresco-tiedosto on avattu.

## 5. Mitä ei tehty / ei väitetä

- Ei oikeaa Fresco- tai Photoshop-PSD:tä; oma PSD on käsin kirjoitettu eikä todista
  yhteensopivuutta todellisten tiedostojen kanssa.
- RLE/ZIP, 16-bittiset kuvat, sekoitustilat, maskit ja leikkausmaskit testaamatta.
- Rigin muodostusta PSD:stä ei toteutettu; vain jäsennys ja vertailu SVG-polkuun.
- Adoben aineistojen käyttöoikeudet selvittämättä; niitä ei ole repossa.
