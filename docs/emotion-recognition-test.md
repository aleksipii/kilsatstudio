# Ilmeiden tunnistustesti (K17)

Tila: **ihmiskoe tekemättä.** Automaattitesti (`crates/motion-export/tests/emotion_distinct.rs`)
todentaa vain, että viiden tunteen kasvot poikkeavat toisistaan kuvapisteinä. Se ei todenna,
että katsoja nimeää tunteen oikein.

## Järjestäjälle

- Näytä vain [sokkotesti.png](emotion-recognition/sokkotesti.png), ilman ääntä, tekstitystä ja
  hahmojen nimiä. Älä näytä vastausavainta etukäteen.
- Vähintään viisi katsojaa, jotka eivät ole tehneet ilmeitä. Jokainen vastaa yksin.
- Vertaa vastauksia [vastausavaimeen](emotion-recognition/vastausavain.md). Kirjaa jokaisesta
  tunteesta oikeiden osuus ja sekaannukset (aiottu → tunnistettu) erikseen hahmoittain.
- Ehdotus rajaksi, omistaja päättää: jokainen tunne tunnistetaan vähintään 80-prosenttisesti.
- Kuvat ovat pysäytyskuvia täydellä voimakkuudella. Puhuessa suun muodon määräävät äänteet,
  joten liikkuva mykistetty otos pitää kokeilla erikseen. Hattu tai otsatukka voi peittää kulmat.

## Vastauslomake

Vastaaja: ________  Päivä: ________  Näytön koko: ________

Merkitse jokaisesta kuvasta yksi tunne.

| Kuva | neutraali | iloinen | surullinen | yllättynyt | vihainen | en osaa sanoa |
|---|---|---|---|---|---|---|
| 1 |  |  |  |  |  |  |
| 2 |  |  |  |  |  |  |
| 3 |  |  |  |  |  |  |
| 4 |  |  |  |  |  |  |
| 5 |  |  |  |  |  |  |
| 6 |  |  |  |  |  |  |
| 7 |  |  |  |  |  |  |
| 8 |  |  |  |  |  |  |
| 9 |  |  |  |  |  |  |
| 10 |  |  |  |  |  |  |
| 11 |  |  |  |  |  |  |
| 12 |  |  |  |  |  |  |
| 13 |  |  |  |  |  |  |
| 14 |  |  |  |  |  |  |
| 15 |  |  |  |  |  |  |
| 16 |  |  |  |  |  |  |
| 17 |  |  |  |  |  |  |
| 18 |  |  |  |  |  |  |
| 19 |  |  |  |  |  |  |
| 20 |  |  |  |  |  |  |

Mikä kuva oli vaikein ja miksi? ________________________________

## Kuvien tekeminen uudelleen

```sh
cargo run -p motion-export --example emotion_sheet -- UUSI_HAKEMISTO
```

Kopioi `UUSI_HAKEMISTO/sokkotesti.png` hakemistoon `docs/emotion-recognition/`. Järjestys on
kiinteä, joten vastausavain pysyy samana. `emotions.png` ja `faces.png` ovat nimetyt
katselmointikuvat, joita ei näytetä vastaajille.

## Ääni erikseen

Tunne ja voimakkuus muuttavat vain kuvaa. Puheääneen vaikuttavat puhemoottori, ääni, kieli ja
puheen nopeus. Repliikin ilme kulkee Kokorolle metatietona (ja välimuistiavaimeen), mutta se ei
ohjaa äänen ilmaisua, eikä Piper tai macOS-ääni saa sitä lainkaan.

## Automaattikatselmoinnin löydökset (29.12.2026, ei ihmiskoe)

| Hahmo | Ennen | Jälkeen |
|---|---|---|
| Rigitön perushahmo | surullinen ja vihainen samat kuin neutraali | kulmat ja suu molemmille |
| Valmiit tikku-ukot, hattu tai tukka kulmien päällä | vihainen lähes sama kuin neutraali (suu vain ohuempi) | paljastetut hampaat (`grit`) |
| Hahmonrakentaja | vihaisen suu lähes neutraali, ero vain kulmissa | resepti 4: `grit` |

Tallennetut projektit pitävät oman riginsä, joten niiden tikku-ukot ja rakennetut hahmot eivät
muutu; uuden suun saa lisäämällä hahmon uudelleen. Poikkeus: rigittömän hahmon surullinen ja
vihainen ilme piirtyvät nyt myös vanhoissa projekteissa.
