# K09 · Kuvan laadun toistettava katselmointi

Tämä kansio on A08:n K09-katselmoinnin kiinteä aineisto: kolme kohtausta, joista
arvioidaan keskustelu, fyysinen komedia ja sanaton tunne. Katselmointi toistetaan
samalla tarinatiedostolla, samoilla tarkistuskohdilla ja samalla lokipohjalla, jotta
eri versioiden tuloksia voi verrata.

| Tiedosto | Sisältö |
| --- | --- |
| [`k09-katselmointi.yaml`](k09-katselmointi.yaml) | Tarina (`kilsat_story: 1`), kolme kohtausta, vain Tikku-ukkostudion hahmoja ja lavasteita |
| [`katselmointiloki.md`](katselmointiloki.md) | Kopioitava lokipohja yhdelle katselmointikierrokselle |

Tarinamuoto: [docs/story-format.md](../../docs/story-format.md). Otoslista ja
kuvakäsikirjoitus: [docs/storyboard-animatic.md](../../docs/storyboard-animatic.md).
Rajaussäännöt: [docs/render-contract.md](../../docs/render-contract.md).

## Mitä katselmointi on ja mitä se ei ole

- Katselmointi on **ihmisen** tekemä arvio renderöidystä kuvasta ja liikkeestä.
  Automaattiset kokeet (leikkaustarkastus, rajausvaroitukset, testit) kirjataan
  erikseen eivätkä ne korvaa katsojaa.
- Kuvan katsominen agentin tai skriptin avulla on esitarkastus, ei hyväksyntä.
  Kirjaa se lokiin kohtaan *Automaattinen esitarkastus*.
- K09:n hyväksymisehto täyttyy vasta, kun nimetty katsoja on arvioinut kaikki kolme
  kohtausta normaalinopeudella ja kirjannut peittyvät kasvot, jalkojen liukumisen ja
  epäselvät eleet (myös silloin, kun niitä ei löytynyt).
- Aineistoa ei säädetä katselmoinnin läpäisemiseksi. Jos tarinaa muutetaan, kirjaa
  uusi SHA-256 lokiin; eri tarinatiivisteiden tuloksia ei verrata suoraan.

## Kohtaukset

Ajat ovat luonnoksen (ilman puhetta) arvioajoitusta, joten ne riippuvat
sovellusversiosta. Kirjaa todelliset ajat otoslistasta. Tarkistuskohdat on
nimetty beatin mukaan, jotta ne löytyvät ajasta riippumatta.

### 1. `k09_keskustelu` – keskustelu (kahvila, päivä)

VEIKKO (vasen, kahvikuppi kädessä) ja KIPINA (oikea) vaihtavat neljä repliikkiä.
Mukana kuulijan reaktiot, puheen aikaiset eleet, puoliskuva, vastakuva
(`angle: reverse`) ja olan yli -kuva.

| Kohta | Beat | Katso erityisesti |
| --- | --- | --- |
| K1 | VEIKKO ottaa kupin | Kuppi kädessä, ei kasvojen päällä; käsi ja kuppi samassa kohdassa joka ruudussa |
| K2 | KIPINA: *Sinä lupasit…* + `point`, VEIKKOn reaktio | Osoittaako ele selvästi kuulijaa; näkyvätkö kuulijan kasvot reaktion aikana |
| K3 | VEIKKO: *Minulla on jo kuppi…* + `shrug` | Kohautus kupin kanssa: peittääkö kuppi kasvot tai suun |
| K4 | KIPINA: *Se on eilinen kuppi.* (vastakuva) | Puolet vaihtuvat loogisesti; katseet kohtaavat leikkauksen yli; `arms_crossed` luettava |
| K5 | VEIKKO: *Hyvä on…* (olan yli) + KIPINAn `thumbs_up` | Edessä olevan hahmon pää/olka ei peitä puhujan kasvoja; peukku erottuu |
| K6 | Loppu, kaksoiskuva | Molemmat kasvot kuvassa, jalat lattialla |

### 2. `k09_komedia` – fyysinen komedia (toimisto, päivä)

PASMA juoksee sisään, kompastuu, kaatuu ja nousee, loikkaa ja pinkaisee ulos SISUn
ohi. SISU reagoi. Mukana kiihdytys ja jarrutus, kaatuminen lattialle, kameran
tärähdys, väistäminen ja lähikuva lopussa.

| Kohta | Beat | Katso erityisesti |
| --- | --- | --- |
| C1 | PASMA hölkkää keskelle | Jarrutuksessa jalat eivät liu'u; askelrytmi seuraa vauhtia |
| C2 | `stumble` | Kompastuksen ennakointi ja horjahdus luettavissa ilman ääntä |
| C3 | `pose: fall` + `camera: shake` | Keho osuu lattiaan eikä mene sen alle; tärähdys ei vie hahmoa rajauksen ulkopuolelle |
| C4 | SISU `facepalm` | Käsi kasvoilla tarkoituksella, mutta ele on tunnistettava |
| C5 | Pito laajana, PASMA nousee | Nousu lattiasta: jalat paikallaan, ei hyppäystä tai liukumista |
| C6 | PASMA: *Tämä ei kuulu raporttiin.* + `shake_head` | Pään pudistus luettava laajassa kuvassa |
| C7 | `leap` (kaari 0,3) | Ponnistus- ja alastulojalka maassa; alastulo ei liu'u |
| C8 | `sprint` ulos SISUn ohi | SISU väistää; ohituksessa kasvot ja raajat eivät sekoitu epäselväksi |
| C9 | SISU `shrug`, lähikuva | Kasvot ja kädet rajauksen sisällä |

### 3. `k09_sanaton` – sanaton tunne (pysäkki, ilta)

Ei repliikkejä. VEIKKO odottaa; suru kasvaa kolmella voimakkuudella (0,3 → 0,6 →
1,0), hän istuu. KIPINA saapuu, vilkuttaa, ja VEIKKOn ilme kääntyy iloiseksi (0,6).
Tunteen on välityttävä asennosta, katseesta ja ilmeestä.

| Kohta | Beat | Katso erityisesti |
| --- | --- | --- |
| S1 | Suru 0,3, katse oikealle (KIPINA vielä ruudun ulkopuolella) | Vihje näkyy asennossa, vaikka kasvot ovat neutraalit |
| S2 | Suru 0,6, kääntyy oikealle | Profiilissa ilme ja asento yhä luettavissa |
| S3 | Istuu, suru 1,0, lähikuva | Istuminen ilman liukumista; lähikuvassa kasvot eivät rajaudu |
| S4 | KIPINA kävelee (`stroll`) oikealle | Jalat maan tahdissa; iltavalo ei hukuta hahmoja |
| S5 | KIPINA vilkuttaa, ilo 0,3 | Pieni ele erottuu laajassa kuvassa |
| S6 | VEIKKO kääntyy eteen, ilo 0,6 | Tunteen muutos ymmärrettävä ilman sanoja |
| S7 | Loppu, kaksoiskuva | Katsoja osaa kertoa, mitä tapahtui (kysy tämä lokiin) |

Tunnettu rajoitus: `pose: sit` lisää aina toimistotuolin, myös pysäkille
([story-format.md § Rajoitukset](../../docs/story-format.md#rajoitukset)). Kirjaa se
lokiin vain, jos se haittaa luettavuutta.

## Vertailukuvat ilman käyttöliittymää

Aja repositorion juuressa. Komennot luovat uuden väliaikaisen hakemiston,
kääntävät tarinan työpöytäsovelluksen tuontipolulla ja vievät otoskuvat.
Säilytä tuloskansio katselmointia varten.

```sh
review=$(mktemp -d)
KOETA_K09_DIR="$review/project" cargo test -p studio-desktop k09_write_review_project -- --ignored
cargo run -p motion-export --example storyboard -- "$review/project/k09.kilsat" "$review"
echo "$review/storyboard"
```

## Katselmoinnin vaiheet

Kaikki vaiheet toimivat ilman verkkoa ja ilman puhesynteesiä. Älä lataa malleja.

1. **Projekti.** Avaa työpöytäsovellus, valitse uusi projektikansio repositorion
   ulkopuolelta ja avaa **Luo animaatio käsikirjoituksesta**. Liitä
   `k09-katselmointi.yaml` sellaisenaan ja valitse **Luonnos ilman puhetta**.
   Tallenna nimellä `k09-katselmointi.kilsat`.
2. **Automaattiset havainnot.** Kopioi luonnin jälkeen näkyvä **Leikkaustarkastus**
   ja mahdolliset käännöksen huomautukset (esim. väistöt) lokiin sellaisenaan.
3. **Otoslista.** Avaa **Otokset ja tilat** -osio ja kirjaa jokaisen otoksen tunnus,
   alku, loppu, kuvakoko ja kulma lokin otostaulukkoon.
4. **Vertailukuvat.** Valmistele kooste ja vie kuvakäsikirjoitus uuteen kansioon
   (vaihe 4 Vienti → **Koko projekti / kohtauskooste → Kuvakäsikirjoitus (HTML)**)
   tai komentoriviltä repositorion juuressa:

   ```sh
   cargo run --release -p motion-export --example storyboard -- \
     /polku/k09-katselmointi.kilsat /uusi/kansio/k09-vertailu
   ```

   Kirjaa `storyboard.json`:n ja jokaisen `panels/*.png`:n SHA-256
   (`shasum -a 256 panels/*.png`). Paneelit ovat yksi kuva otosta kohden
   paneelihetkestä; ne eivät näytä liikettä.
5. **Normaalinopeus.** Vie kaikki kolme kohtausta MP4:ksi (vaihe 4 Vienti → **Koko
   projekti / kohtauskooste**, MP4; ilman ääntä riittää äänetön liike) ja avaa
   tiedosto ulkoisessa soittimessa. Katso jokainen kohtaus kerran keskeyttämättä 1× nopeudella ja kirjaa
   ensivaikutelma ennen kuin luet tarkistuskohtia. Sanattomasta kohtauksesta kirjaa
   katsojan oma kuvaus tapahtumista ennen tarinan yhteenvedon lukemista.
6. **Ruutu ruudulta.** Käy tarkistuskohdat K1–K6, C1–C9 ja S1–S7 läpi esikatselussa
   tai soittimessa ruutu kerrallaan. Kirjaa jokainen löydös aikakoodilla ja otoksen
   tunnuksella. Tallenna kuvakaappaukset paikallisesti; liitä PR:ään vain itse tehtyjä
   kuvia.
7. **Vertailu esikatseluun.** Valitse kustakin kohtauksesta yksi löydös tai
   tarkistuskohta ja vertaa sovelluksen esikatselua ja MP4:ää samassa ruudussa.
   Eroavat kuvat ovat oma löydöksensä.
8. **Yhteenveto.** Täytä lokin yhteenveto: luokkien määrät, vakavin löydös
   kohtauksittain ja katsojan arvio. Jätä hyväksyntä tyhjäksi, jos katsojaa ei ollut.

## Löydösluokat

| Luokka | Tunnus | Määritelmä |
| --- | --- | --- |
| Peittyvät kasvot | `kasvot` | Puhujan tai reagoivan hahmon kasvot (silmät tai suu) ovat esineen, raajan, toisen hahmon, etualan tai rajauksen peitossa, kun niiden pitäisi näkyä |
| Jalkojen liukuminen | `jalat` | Tukijalka liikkuu maata vasten, vaikka sen pitäisi olla paikallaan, tai jalka on lattian alla tai ilmassa ilman syytä |
| Epäselvä ele | `ele` | Katsoja ei tunnista elettä tai sen kohdetta normaalinopeudella, tai ele hukkuu kuvakokoon, kulmaan tai toiseen liikkeeseen |
| Tunne ei välity | `tunne` | Sanaton tila tai sen muutos ei välity ilman sanoja |
| Rajaus | `rajaus` | Olennainen toiminta tai hahmo rajautuu pois (K20:n varoitukset kirjataan erikseen) |
| Muu | `muu` | Muu kuvan virhe: syvyysjärjestys, välkyntä, väärä kulma, tekstitys kasvojen päällä |

Vakavuus: **3** estää ymmärtämisen, **2** näkyy selvästi normaalinopeudella, **1**
näkyy vain ruutu ruudulta.

## Rajaus

- Tuontitesti tarkistaa kohtausjärjestyksen, liikkeen ja sanattoman lopun. Löydökset
  korjataan omissa tehtävissään (esim. rajaus K20, jalkalukitus A05/S03) ja sama
  katselmointi toistetaan korjauksen jälkeen.
- Aineisto ei arvioi puhetta, huulisynkkaa eikä ääntä (A07).

## Kuvatarkistuksen havaintoja 30.12.2026

Työpöydän tuontitesti ja storyboard-esimerkki tuottivat 23 otoskuvaa
versiosta 0032735 ja tämän haaran K09-aineistosta. Alla on kolme
esitarkastuksen havaintoa. Ajat ovat kohtauksen sisäisiä otosvälejä.

| Otos | Aika (s) | Tarkista liikkeessä |
| --- | --- | --- |
| k09_keskustelu/020 | 1,92–4,04 | Osoittava hahmo pitää työkalua. Erottuuko osoitusele työkalun liikkeestä? |
| k09_komedia/040 | 6,29–8,54 | Kaatuneen hahmon pää rajautuu alhaalta ja toinen hahmo seisoo sen edessä. Tarkista kasvojen näkyminen ja kepin kulku kasvojen yli. |
| k09_sanaton/040 | 7,96–12,21 | Istujan kädessä oleva puhelin ja toimistotuoli näkyvät pysäkillä. Arvioi, välittyykö tunnetila ilman selitystä. |

Tarinan SHA-256 on `d5cf06e0406c3c5d0d80a35334d323935dd5fc9cdba131843dc7cf1402b5ae27`.
Yksittäisistä kuvista ei voi arvioida jalkojen liukumista tai ajoitusta.
Normaalinopeuden katselmus ja katsojan hyväksyntä ovat avoimia.
