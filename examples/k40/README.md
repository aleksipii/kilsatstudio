# K40: paikallinen kielimalli vai sääntöpohjainen tulkinta

Toistettava offline-vertailu samoilla teksteillä. **Sovelluksen oletus pysyy
mallittomana**: mallia ei ole kytketty työpöytäsovellukseen, eikä CI tarvitse sitä.

## Mitä verrataan

- **Aineisto** `cases.json`: 14 tätä varten kirjoitettua tekstiä (7 suomeksi, 7
  englanniksi) ja niiden odotettu rakenne (kohtaus, repliikki, tauko, toiminta).
- **Säännöt**: nykyinen `dialogue::parse_rows` koko tekstille. Se ottaa kaikki
  rivit tai ei mitään, joten sen nimeämät rivit tyhjennetään, kunnes loppu kelpaa.
  Englannin hylätylle riville vielä `controlled_language::interpret_en`. Tämä on sääntöjen
  hyväksi: sovelluksessa nämä ovat erillisiä kenttiä.
- **Malli**: `prompt.txt` ja JSON-kaaviolla rajattu vastaus (`run_model.py`),
  lämpötila 0. Kehotetta ei säädetty tulosten perusteella.
- Kummankin tulos käännetään nykyisellä `story::compile_story`lla ja tarkistetaan
  MotionScript-jäsentimellä. Uutta jäsennintä, kelloa tai arvioijaa ei ole.
- **Edits** = puuttuvat + ylimääräiset kohdat + väärät kentät. Se on korjaustyön
  sijaismitta. Ihmisen aikaa ei ole mitattu: [human-time-sheet.md](human-time-sheet.md).

## Sääntöjen laajennus (suosituksen kohta 1 toteutettu)

`parse_rows` lukee nyt myös nimen omalla rivillään, viiva- ja lainausmuodon, jossa
puhuja nimetään, kohtausotsikot, taukofraasit ja tunnesanojen taivutuksia.
Samat 14 tekstiä, sama pisteytys:

| | Säännöt ennen | Säännöt nyt |
|---|---|---|
| Edits yhteensä (suomi / englanti) | 46 (25 / 21) | 16 (10 / 6) |
| Näkyvästi merkityt rivit | 52 | 12 |
| Tekstit ilman yhtään korjausta | 3 | 5 |
| Säännöt, malli vain jos rivejä merkitään | 20 | 17 |

Aineisto oli tiedossa sääntöjä laajennettaessa, joten nämä luvut ovat sääntöjen
eduksi. Muut syötteet testataan `crates/motion-script/tests/dialogue_layouts.rs`:ssä.
Jäljelle jäävät erot: kerronta ja liikerivit, jotka repliikkilista ei tue, vapaat
tunnekuvaukset (”completely taken aback”), `NIMI: – repliikki` säilyttää viivan
(aiemmin hyväksytyt syötteet luetaan ennallaan) ja tuntematon hahmo.

Alla oleva K40-vertailu ja suositus kuvaavat tilannetta ennen laajennusta;
`results.md` on ajettu nykyisillä säännöillä.

## Tulokset ennen laajennusta

Nykyiset taulukot ja ajon tiedot: [results.md](results.md). 14 tekstiä, 71 odotettua kohtaa:

| | Säännöt | Malli | Säännöt, malli vain jos rivejä merkitään |
|---|---|---|---|
| Edits yhteensä (suomi / englanti) | 46 (25 / 21) | 25 (12 / 13) | 20 (10 / 10) |
| Tekstit ilman yhtään korjausta | 3 | 2 | ei laskettu |

- **Siistissä muodossa säännöt voittavat**: `NIMI (tunne): repliikki` ja hallittu
  englanti menivät säännöillä virheettä (0 edits). Malli jätti samoista teksteistä
  sulkeissa annetut tunteet pois (2 edits kummassakin siistissä tapauksessa).
- **Malli voittaa, kun muoto ei ole sääntöjen**: nimi omalla rivillään, lainaukset
  proosassa, ajatusviivat ja vapaat tunnesanat.
- **Virheiden näkyvyys eroaa.** Säännöt merkitsivät 52 riviä, jotka käyttäjä näkee
  (huomaamatta jää silti esimerkiksi repliikkiin jäänyt ajatusviiva). Malli ei
  merkitse mitään: validaattori pysäytti 3 tapausta (tuntematon hahmo kahdesti,
  0 sekunnin tauko), muut virheet pitää löytää lukemalla. Esimerkiksi kertojan sanat
  ”vastaa iloisesti” päätyivät repliikiksi (`fi-05`, `en-05`).
- Kolmessa malliajossa samalla koneella vastaukset olivat merkki merkiltä samat.

### Aika ja muisti (MacBook, Apple A18 Pro, 8 GiB, macOS 27.2.1, Metal, 36/36 kerrosta)

- Vastausaika tekstiä kohti 5,4–11,5 s (kolme ajoa, 113–184 tuotettua merkkiyksikköä);
  viimeisen ajon summa 130,5 s. Säännöt ovat käytännössä välittömät; koko testi,
  jossa ovat myös kääntäminen ja validointi molemmille, kesti 3,7 s.
- Palvelimen käynnistys 3,6–21,8 s (pisin ensimmäisellä kerralla).
- Muisti viimeisessä ajossa: suurin RSS 1,93 Gt; koko järjestelmän kiinnitetty
  (wired) muisti nousi 1,74 → 3,49 Gt; `time -l`:n ”peak memory footprint” 0,32 Gt
  ei sisällä Metal-puskureita eikä kuvaa mallin todellista muistitarvetta.
- Koneella oli ajojen aikana muutakin työtä (myös toisen tehtävän Rust-käännöksiä
  ja testejä), joten ajat ja järjestelmän muistiluvut ovat suuntaa antavia.

## Suositus

**Mallia ei kytketä nyt työpöytäsovellukseen.** Mallittomuus pysyy oletuksena.
Edits-määrä puolittui, mutta hinta on 2,8 Gt:n lataus, noin 2 Gt muistia 8 Gt:n
koneella, sekunteja jokaisesta lyhyestäkin tekstistä ja virheet, joista käyttäjä ei
saa ilmoitusta. Ehdotus (ei toteutettu):

1. Laajenna ensin `dialogue::parse_rows`: nimi omalla rivillään ja sulkuohje,
   `(pause 2)`, repliikin alun ajatusviiva ja muutama tunnesanan taivutus. Nämä
   ovat deterministisiä. Aja tämä vertailu uudelleen.
2. Jos proosa on käyttäjille yhä yleistä, kokeile valinnaista ”ehdota rivit”
   -toimintoa: vain sääntöjen hylkäämä teksti mallille, tulos repliikkilistan
   luonnokseen tarkistettavaksi, ei koskaan suoraan projektiin, ja jokaisen
   repliikin on löydyttävä sanatarkasti syötteestä.
3. Päätös vasta, kun ihmisen korjausaika on mitattu ([lomake](human-time-sheet.md)).

## Malli ja ajoympäristö

Ladattu kerran 2.1.2027, säilytetään Gitin ulkopuolella (`~/KoetaStudio-local/k40/`).

| | Tarkka versio | Koko | SHA-256 | Lisenssi |
|---|---|---|---|---|
| Malli | [`ggml-org/gemma-4-E2B-it-GGUF`](https://huggingface.co/ggml-org/gemma-4-E2B-it-GGUF) revisio `2a8538c2e2d4687953a86c422c7c623cfd022880`, `gemma-4-E2B-it-Q4_0.gguf` (pohja `google/gemma-4-E2B-it`) | 2 841 481 184 tavua | `8e30dff3ac4c8434c49a7036fa15564bdbb6044e42bf04550bf1a096ad7e6a52` | Apache-2.0 (mallikortti ja pohjamallin kortti) |
| Ajoympäristö | `ggml-org/llama.cpp` julkaisu `b13865`, `llama-b13865-bin-macos-arm64.tar.gz` | 17 997 488 tavua | `3c66f81d553a1727965b95798ad859924db0d38866ffb41ff2f146b4b2aee408` | MIT (repon `LICENSE`) |

Mallia eikä ajoympäristöä jaella Koetan mukana. Jakelu vaatisi oman
lisenssiarvion (ks. `AGENTS.md`).

## Toisto

```sh
# pisteytys ilman mallia (sama kuin CI)
cargo test -p motion-script --test k40_eval

# uusi malliajo, sen jälkeen tulostiedoston uudelleenkirjoitus
python3 -I examples/k40/run_model.py \
  --server ~/KoetaStudio-local/k40/runtime/llama-b13865/llama-server \
  --model ~/KoetaStudio-local/k40/model/gemma-4-E2B-it-Q4_0.gguf \
  --out examples/k40/model
K40_WRITE=1 cargo test -p motion-script --test k40_eval
```

`run_model.py` käynnistää palvelimen osoitteeseen 127.0.0.1 (`--offline`) ja
pysäyttää sen ajon lopuksi.

## Rajaukset

- Aineisto on pieni ja vertailun tekijän kirjoittama; se tuntee sääntöjen muodon.
  Luvut eivät kerro, kuinka usein käyttäjät kirjoittavat mitäkin muotoa.
- Yksi malli, yksi kvantisointi, yksi kone, yksi kehote. Suomea osaavampia tai
  pienempiä malleja ei verrattu.
- Sovellus näyttää virheet riveittäin ja lisää liitetyn tekstin vasta, kun kaikki
  rivit ovat kelvollisia.
- Puhetta, ajoitusta ja kuvan laatua ei arvioitu.
