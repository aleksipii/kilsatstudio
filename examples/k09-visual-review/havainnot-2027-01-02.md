# K09-havainnot 2027-01-02 (agentin esitarkastus)

**Tämä ei ole K09:n hyväksyntä.** Agentti renderöi tarinan ja katsoi still-kuvia ja
ruutusarjoja. Kukaan ei ole katsonut kohtauksia normaalinopeudella. Lokipohjan
([katselmointiloki.md](katselmointiloki.md)) kohdat *Katsoja* ja *Normaalinopeus*
ovat avoimia.

## Ajo

| Kenttä | Arvo |
| --- | --- |
| Tarinan SHA-256 | `d5cf06e0406c3c5d0d80a35334d323935dd5fc9cdba131843dc7cf1402b5ae27` |
| Pohja | `origin/main` `7da0c8b` + tämä haara |
| Renderöijä | `motion-export` CPU (`review_sequence`), 1920×1080, 24 ruutua/s, 1225 ruutua |
| Puhe | ei puhetta (luonnosajoitus); huulisynkkaa ei arvioitu |
| Katsottu | joka 12. ruutu koko ajalta; tiheämmin juoksu, kaatuminen ja nousu, loikka ja poistuminen |

Ruutunumerot ovat koko jakson numeroita (`frame-NNNNNN.png`). Kohtaukset alkavat
ruuduista 0, 342 ja 787. Toisto-ohje on [README.md](README.md):ssä.

## Korjattu tällä kierroksella

| # | Ruudut | Luokka, vakavuus | Havainto |
| --- | --- | --- | --- |
| 1 | mm. 108, 636, 960, 1140 | `tunne`, 3 | Tunteen suu (hymy, surusuu, `o`, irvistys) ei näkynyt missään ruudussa: suu oli aina suora viiva, myös surussa 1,0 ja ilossa. Syy: puhumattomana hetkenä hahmon piirretty `rest`-suu korvasi tunteen valitseman suun. Koski esikatselua ja vientiä (sama `apply_speech`) ja kaikkia hahmoja, joiden `visemes.map` sisältää `rest`-muodon. Korjattu `motion-rig`issa; regressiotesti `silence_keeps_the_emotion_mouth_of_a_rig_that_draws_rest`. Korjauksen jälkeen samoissa ruuduissa näkyvät eri suut. |

## Avoimet löydökset

| # | Ruudut | Luokka, vakavuus | Havainto | Ehdotettu jatko |
| --- | --- | --- | --- | --- |
| 2 | 192–311 | `kasvot`, 3 | `angle: reverse` ja olan yli -kuva näyttävät puhujan takaapäin: KIPINAn vihainen repliikki, VEIKKOn vastaus ja KIPINAn ilo ja peukku ovat kokonaan ilman kasvoja. Käytös on dokumentoitu ([camera-angles.md](../../docs/camera-angles.md)), mutta tässä kohtauksessa se peittää olennaisen. | Tuotepäätös: kolmen neljäsosan vastakuva tai varoitus, kun puhujan kasvot eivät näy (K20). |
| 3 | 60–84 | `ele`, 2 | `point` osoittaa ikkunaan, poispäin VEIKKOsta, vaikka `look: VEIKKO`. | Osoita katseen kohteen puolelle (A05/S03; huomioi kädessä oleva esine). |
| 4 | 276–300 | `ele`, 2 | Jakoavain on samassa kädessä kuin `thumbs_up`: ele näyttää avaimella osoittamiselta, peukkua ei erotu. | Ele vapaalla kädellä tai esine pois eleen ajaksi. |
| 5 | 500–520 | `kasvot`, `ele`, 2 | SISUn `facepalm` tehdään keppikädellä: keppi kulkee vaakasuorassa kasvojen yli, ele näyttää lasien tökkäämiseltä. | Sama korjaus kuin 4. |
| 6 | 480–547, 579 | `kasvot`, `rajaus`, 2 | Kaatuneen PASMAn pää leikkautuu puolikuvan alareunasta ja SISUn jalat piirtyvät kasvojen yli. | Rajaus kaatumisen mukaan ja sivuaskel; nyt rajaus olettaa seisovan pään. |
| 7 | 787–920 | `muu`, 2 | Toimistotuoli on pysäkillä jo kohtauksen alussa, ja seisova VEIKKO näyttää seisovan sen päällä. `pose: sit` lisää tuolin koko kohtaukseen. | Tuoli näkyviin vasta istumisesta tai lavasteen oma penkki. |
| 8 | 1116–1224 | `ele`, 2 | Kun istuva VEIKKO kääntyy eteen, jalat ja tuolin jalusta muodostavat kolmion, jota ei lue istumiseksi. | Etuistuma-asento (A05). |
| 9 | kaikki VEIKKOn ruudut | `tunne`, 2 | VEIKKOn kulmakarvat jäävät lippalakin alle (lakki peittää y −55…−17, kulmat y −21…−18), joten hänen tunteensa nojaa pelkkään suuhun. Surusuu on laajassa kuvassa hyvin pieni. | Nosta lakkia tai piirrä kulmat sen päälle (hahmopaketin generaattori). |
| 10 | 924–972 | `rajaus`, 1 | Lähikuva istumisen jälkeen: pää on kuvan alaosassa ja vartalo jää ulos, yläpuolella on tyhjää. | Lähikuva istuvan pään korkeudelle (K20/K30). |
| 11 | 703–708 | `muu`, 1 | `sprint` ulos kulkee SISUn läpi; väistöä ei erotu. | Suurempi väistö tai syvyysero. |
| 12 | 424, 678, 688, 1116 | `muu`, 1 | Kääntyminen litistää hahmon ohueksi viipaleeksi ruudun tai kahden ajaksi. Vaikutus liikkeessä: katsojan arvioitava. | Vain jos häiritsee 1× nopeudella. |

## Jalkojen liukuminen

Ruutusarjoissa ja kohtausarvioinnista lasketuissa säärten alapäissä (kertaluonteinen
apuohjelma, ei repositoriossa) ei löytynyt selvää liukumista näkyvillä olevalta
tukijalalta. Suurimmat siirtymät osuivat käännösruutuihin (löydös 12) ja kuvan
ulkopuolelle. Still-kuvat eivät riitä askelrytmin, jarrutuksen tai loikan
alastulon arviointiin: **katsojan arvio puuttuu**.

## Tarkistettava normaalinopeudella

- SISUn yllättynyt ilme jää päälle PASMAn repliikin ajaksi (636) ja VEIKKOn
  yllättynyt ilme hänen repliikkiinsä (144). Tarina ei vaihda tunnetta; näkyy
  vasta suun korjauksen jälkeen.
- Välittyykö sanaton kohtaus ilman selitystä (S1–S7)? Still-kuvissa surun
  asteita 0,3 → 1,0 ei erota toisistaan.
- Erottuuko `shake_head` (C6) ja `stumble` (C2) liikkeessä?
