# Taustakonseptit (vaihe 1, luonnoksia)

Kolme omaa taustaa, 1920 x 1080, hahmojen maataso y = 940. Nämä ovat
konseptipiirroksia: niitä **ei ole tuotu sovellukseen eikä kokeiltu sen
renderöijällä**.

`python3 draw.py` kirjoittaa SVG:t. PNG:t tehtiin komennolla
`sips -s format png X.svg --out png/X.png`. Tiedostot `png/check-*.png` sisältävät
harmaat 620 px ja 480 px koeukot mittakaavan tarkistamiseen; ne eivät ole taidetta
eivätkä ole SVG-tiedostoissa.

## Taustat ja esineet

| Tausta | Esineet (`<g id="kerros.nimi">`) |
| --- | --- |
| **Olohuone**: vihreä seinä, ikkuna kerrostaloihin ja koivuihin | verhot, räsymatto, kirjahylly, kello, taulu, levylipasto, kaakeliuuni, nojatuoli, lattiavalaisin; edessä viherkasvi ja sohvapöytä |
| **Varikkobaari**: vanha raitiovaunuvarikko, kaari-ikkunat yöhön | linjakyltti, pullohylly, tiski, hana, lasit, jakkarat, pöytäryhmä, lamput; edessä tynnyri |
| **Katu**: leipomo, asuintalot ja puistoaukko | johdot, pysäkki, kioski, polkupyörä; edessä postilaatikko ja kukkaruukku |

## Kerrokset

Ryhmät `sky`, `far`, `mid`, `ground`, `item`, `front` vastaavat
`motion_art::background::Band`-nimiä (`crates/motion-art/src/background.rs`) ja
piirretään tässä järjestyksessä. Parallaksikertoimet ovat 0 / 0.3 / 0.6 / 1 / 1 / 1.25.
`front` kuuluu hahmojen eteen (`Plane::Foreground`), muut taakse.

Seinät, lattia ja julkisivut ovat `ground`-kerroksessa, jotta kalusteet eivät
liu'u niihin nähden. Ikkuna-aukot on rakennettu seinäpaloista, ja näkymä
(`sky`/`far`/`mid`) on piirretty aukkoa suuremmaksi.

## Kuvakoot

Arvot ovat kameran `x`, `y`, `zoom` (`CameraPose`). Tiedostonimi on
`<tausta>-<rajaus>.svg`. Lähemmissä rajauksissa jokainen kerros on muunnettu
`docs/parallax.md`:n kaavalla (siirto `x*p, y*p`, zoom `1 + (zoom-1)*p`), mukailtuna
SVG-muunnoksiksi, ei sovelluksen koodilla laskettuna.

| Tausta | laaja | kaksikko | lahikuva |
| --- | --- | --- | --- |
| olohuone | 0, 0, 1 | 160, 30, 1.45 | 460, 60, 2.1 |
| varikkobaari | 0, 0, 1 | 160, 30, 1.45 | -140, -40, 2.1 |
| katu | 0, 0, 1 | 160, 30, 1.45 | 460, 60, 2.1 |

Lähikuva olettaa hahmon kohtaan x = 1420 (baarissa x = 820).

## Mitä sovelluksen formaatit kantavat

- Tausta on tavallisia `motion_art::Layer`-tasoja. Muodot ovat suorakaide, ellipsi,
  vedos (murtoviiva) ja PNG/JPEG-kuva (`crates/motion-art/src/lib.rs`, `Content`).
- Monikulmiota ei ole omana sisältönään; se onnistuu suorakaiteella, jolla on
  `ClipShape::Polygon`. Ellipsillä tai suorakaiteella ei ole ääriviivaa, joten
  ääriviiva on erillinen suljettu vedos.
- Ei käyriä, liukuvärejä, pyöristettyjä kulmia eikä tekstiä. Piirrokset
  käyttävät vain näitä vastaavia muotoja.
- **SVG-taustan tuontia ei ole.** `motion-svg-import` tekee vain nukkeja, ja
  kuvalataaja hyväksyy vain PNG/JPEG:n (`docs/art-format.md`). Vaihtoehdot: (1) pieni
  muunnin näille viidelle SVG-elementille, (2) PNG-kuva per kerros, jolloin tasoja ei
  voi muokata eikä sävyttää utuun.
- Parallaksi luetaan tason tunnuksesta `bgb<N>_<kerros>_<i>`. Muunnetun taustan
  tunnusten pitää noudattaa sitä.
- Nykyinen Taustarakentaja tekee paikkatyypeistä omat piirroksensa, eikä siihen
  voi lisätä valmista käsin piirrettyä lavastetta ilman uutta koodia.
- Projektin raja on 1024 tasoa ja 4 MiB. Arvio täytöt ja ääriviivat erikseen
  laskien: olohuone 296, varikkobaari 420, katu 403. Kaikki kolme samassa projektissa
  ovat noin 1119 tasoa ja **ylittävät rajan**. Ennen tuotantoa on karsittava
  (pullot ja ikkunat), yhdistettävä ääriviivoja tai rasteroitava staattiset kerrokset.

## Huomiot

- Ääriviiva on `#4a4552`, 4 px: hahmojen `#1c1a22` 6 px erottuu siitä.
- Lähikuvassa ääriviivat paksunevat zoomin mukana.
- Vuorokaudenaikaversioita ei piirretty.
