# Proseduraalinen maailma- ja ympäristömoottori: tutkimus ja suunnitelma

> **Päivitys 2026-12-26:** tämä on alkuperäinen suunnitelma. Maailmamoottorin moduulit ovat sittemmin toteutettu (`crates/motion-library/src/world/`, `motion-art` astronomy/weather); nykytila ja agenttijako: [world-engine-agents.md](world-engine-agents.md). Alla oleva "ei toteutusta" kuvaa dokumentin kirjoitushetkeä.

Tila: **tutkimus ja suunnitelma, ei toteutusta.** Lähdekoodia ei muutettu. Tarkastettu
2026-12-22, `main` `f0a3d01`. Täydentää dokumentteja
[procedural-2-5d-studio-audit.md](procedural-2-5d-studio-audit.md),
[autonomous-studio-vision-plan.md](autonomous-studio-vision-plan.md) ja
[autonomous-studio-development-plan.md](autonomous-studio-development-plan.md).

Kohdeyleisö: studion omistaja ja jatkokehittäjät, jotka päättävät ympäristöjen
kehityssuunnasta.

**Syötteen katkos:** toimeksianto päättyi kesken lauseen luvun 4 lopussa ("Kaikkien
näkym…"). Tulkitsin sen vaatimukseksi, että kaikki näkymät johdetaan samasta maailmasta
johdonmukaisesti. Jos tarkoitus oli jokin muu, kerro; luvut 5–9 eivät riipu siitä.

Merkinnät: **LUETTU** = nähty koodissa/dokumentissa tässä auditoinnissa;
**DOKUMENTOITU** = väitetty, ei verrattu koodiin; **PUUTTUU**; **EHDOTUS**. Auditointi on
valikoiva: en ajanut testejä enkä sovellusta. Kaikki numerot ja menetelmävalinnat uuden
osalta ovat ehdotuksia, eivät mittauksia.

## 1. Tiivistelmä

1. **Maailmamalli puuttuu.** Studiossa on taustoja, kerroksia, ankkureita ja valoja, mutta
   ei pysyvää semanttista maailmaa, josta kuvakulmat ja olosuhteet johdettaisiin. Haku ei
   löytänyt kulkualueita, navigointia, auringon sijaintia tai säätä (PUUTTUU). Nykyiset
   taustat ovat valmiiksi piirrettyjä tai parametrisesti koottuja kerroksia
   (`motion-art`, `motion-library`).
2. **Suositus: kerrosmalli.** Pysyvä, versioitu **`WorldModel`** (semanttinen graafi +
   yksinkertainen näkymätön geometria) ja siitä **johdetut näkymät**, jotka tuottavat
   nykyisiä `motion_art::Document`-kerroksia, ankkureita ja valoja. Renderöijät eivät
   muutu: ne saavat edelleen tavallista taidetta. Näin mikään nykyinen renderöinti-,
   parallaksi- tai vientikoodi ei kirjoitu uusiksi.
3. **Todellista 3D-renderöintiä ei tarvita.** Tarvitaan yksinkertaista tilavuusgeometriaa
   (suorakulmioita, prismoja, korkeuskenttä), josta lasketaan sivukuva, ylänäkymä,
   varjot ja peittyminen analyyttisesti. Se ei ole 3D-malli eikä sitä renderöidä.
4. **Suurin riski on taiteellinen laatu**, ei algoritmit. Proseduraalinen tulos on
   rakenteellisesti johdonmukainen mutta helposti geneerinen; nykyiset sisäänrakennetut
   taustat on piirretty käsin ja ovat laadun vertailukohta.
5. **Aloitus pienestä:** laajenna nykyistä huonegeneraattoria (`room.rs`) maailmamalliksi
   yhdelle huonetyypille (palvelinsali, kohtaus K1) ennen rakennus-, maasto- ja
   säägeneraattoreita.

## 2. Nykytila (LUETTU)

| Alue | Mitä on | Lähde |
| --- | --- | --- |
| Taidedokumentti | Kerrokset (vektori/kuva), tasot, ryhmät, sekoitustilat, kulma (`angle`), liittäminen hahmoon | `motion-art/src/lib.rs` |
| Taustarakentaja | Paikkatyyppi, kerrosvalinnat, esineet, paletti, vuorokaudenaika → kerrokset; horisontti 0,62; ≤24 esinettä; syvyys koodattu kerroksen id:hen | `motion-art/src/background.rs` |
| Huonegeneraattori | `RoomSpec` → taka-seinä, lattia, jalkalista, saumat, ovi, 0–6 ikkunaa; ankkurit `ground`, `doorway`; ikkunoille ei ankkuria; vaihtoehdot `day`, `evening`, `rain`, `messy` (paletti + lisäkerrokset) | `motion-library/src/room.rs` |
| Kirjasto | Ankkurit, syvyys (`far`/`mid`/`near`), `parallax`, `atmosphere`; 9 kaupunkinäyttämöä × 4 kulmaa, 22 kaupunkiesinettä (generoitu Pythonilla) | `motion-library`, `scripts/generate_city_library.py` |
| Valaistus | `ambient`, `vignette`, `radial`; välkkyminen; `behind_actors`; siemenpohjainen hajautus (`splitmix`) | `motion-art/src/lighting.rs` |
| Vuorokaudenaika | 4 esiasetusta (day, morning, evening, night): ambient-sävy + vinjetti | `motion-art/src/time_of_day.rs` |
| Parallaksi | Multiplane, ilmaperspektiivi (`Atmosphere`), arvorakenteen tarkistus; SVG, GPU ja desktop jakavat saman säännön | `motion-render/src/parallax.rs` |
| Kulmat | `front`, `reverse` (peilaus), `high`, `low` (valitsevat piirretyt kerrokset) | `motion-scene`, `docs/camera-angles.md` |

Johtopäätös: **geometria ja esitys ovat nyt yhtä.** Huone on kerroslista, ei malli, jolla
olisi mitat ja sisältö. Ikkunan paikka tiedetään vain generaattorin sisällä
(`RoomArt::windows`), ei pysyvänä tietona. Siksi esimerkiksi varjo, kulkureitti tai
toinen kuvakulma ei voi kysyä "missä lattia on" ilman ankkureita.

## 3. Vastaukset maailman mallintamisen kysymyksiin

| Kysymys | Vastaus |
| --- | --- |
| Voidaanko `motion-scene`/`art`/`library`/`render` laajentaa yhteiseksi maailmamalliksi? | **Kyllä, lisäämällä uusi kerros, ei kirjoittamalla uudelleen.** Maailmamalli on dataa; `motion-art`:n `Document` säilyy renderöinnin syötteenä. Sijainti: aluksi moduuli `motion-library`ssa (siellä on jo generaattori ja manifesti); jos `motion-scene` tarvitsee kulkualueet, jaetut tyypit siirretään kapeimpaan sopivaan crateen (avoin päätös 1). |
| Voidaanko toteuttaa semanttinen kohtausgraafi? | **Kyllä.** Solmut: paikka, rakennus, kerros, huone, aukko (ovi/ikkuna), alue (lattia, seinä, istuin, kulkualue), esine, maasto. Kaaret: sisältää, rajoittuu, yhdistää (ovi), tukee (esine lattialla), näkyy (valonlähde). Vakaat id:t (`AGENTS.md`). |
| Voidaanko geometria erottaa esityksestä? | **Kyllä, tämä on suunnitelman ydin:** geometria ja semantiikka maailmamallissa, tyyli (paletti, viivanpaksuus, kerrosmaalaus) erillisenä tyyliprofiilina (P08-pohja). |
| Näkymätön 3D-geometria ilman 3D-renderöintiä? | **Kyllä.** Tilavuudet (laatikot, prismat, korkeuskenttä) riittävät analyyttisiin sivu-/ylänäkymiin, varjoihin ja peittymiseen. Ei kolmioverkkoja eikä 3D-rasterointia. |
| 2D-, 2.5D- ja 3D-näkymät samasta maailmasta? | **2D ja 2.5D kyllä** (sivukuva, ylänäkymä, parallaksikerrokset). **3D vain valinnaisena vientinä** (esim. tilavuuksien vienti muodossa OBJ muille työkaluille), ei renderöintinä. |

## 4. Proseduraalinen arkkitehtuuri

### 4.1 Menetelmävalinnat

| Menetelmä | Käyttö | Huomio |
| --- | --- | --- |
| Shape grammar | Julkisivut, rakennusmassat, ikkuna-/oviryhmät | Säännöt dataa, siemen valitsee haaran |
| Graph grammar | Huoneohjelma (huonetyypit ja vierekkäisyys), kaupunkikorttelit | Tuottaa vierekkäisyysgraafin ennen geometriaa |
| Constraint solving | Kalusteiden sijoitus, aukkojen paikat | Kovat rajoitteet (suodatus), pehmeät tavoitteet (pisteytys), deterministinen tasapeli |
| Laskennallinen geometria | Polygonien leikkaus, offset (seinän paksuus), BSP/treemap-jako, näkyvyysgraafi | Kirjastovalinta ja lisenssit tarkistettava |
| Proseduraalinen mallinnus | Maasto, kasvillisuus, tiet | Siemenpohjainen kohina; kaikki puhtaita funktioita (siemen, parametrit) → tulos |

### 4.2 Rakennusten ja sisätilojen generointi

| Vaihe | Menetelmä (EHDOTUS) | Nyt | Rajoite |
| --- | --- | --- | --- |
| Pohjapiirros | Tontti → BSP/treemap-jako huonetyypeittäin; vierekkäisyysgraafi rajoitteena | PUUTTUU (`RoomSpec` on yksi huone) | Realistinen pohjapiirros vaatii sääntökirjaston; aloita 1–6 huonetta |
| Massoitus, seinät, lattiat, katot | Polygonin offset seinän paksuudelle; ulkokuori; katto: tasakatto ja harjakatto ensin | Osittain: huone (seinä, lattia, jalkalista) | Monimutkaiset katot (suora luuranko) myöhemmin |
| Ovet ja ikkunat | Ovi: jaetulle seinälle, vierekkäisyysgraafin kaarta kohden; ikkuna: ulkoseinälle, tasavälein, ei kalusteen takana; vähimmäisväli (nyt `MIN_WINDOW_SLOT` 80) | Osittain: `RoomSpec` (ovi, 0–6 ikkunaa); **ikkunoille ei pysyvää tietoa** | Säännöt vain geometrisia ja toiminnallisia, ei tyylillisiä |
| Portaat, kerrokset | Nousu/askel-rajoitteet; porras yhdistää kerrokset; aukko lattiassa | PUUTTUU | Vain sivukuvassa leikkauksena; sisäpuolen perspektiivi ei kuulu tähän |
| Huoneiden käyttötarkoitus | Ohjelmataulukko (huonetyyppi → pakolliset/valinnaiset kalusteet, koko, vierekkäisyys) | PUUTTUU | Taulukon laatu = tuloksen laatu |
| Kalusteet | Seinä-affiniteetti, vapaa tila, polttopiste (esim. sohva → televisio); sijoitus ankkureihin | Osittain: esineet ja ankkurit (`ground`, `screen`) | Rajoiteratkaisija rajattava ehdokasmäärään |
| Kulkureitit | Kulkualue = lattia − kalusteet (polygoni); näkyvyysgraafi + A*; tasapeli id-järjestyksellä | PUUTTUU (hahmot liikkuvat sijaintinimillä, ei reiteillä) | Palauttaa reitin hahmon `move_to`:lle; ei fysiikkaa |
| Ristiriidat | Päällekkäisyys, saavuttamaton huone, tukittu ovi, liian matala/kapea väylä | PUUTTUU | Raportoidaan ensin; korjaus vain ehdotuksena |
| Korjaus | Minimimuutos (siirrä pienin määrä, ensin kalusteet, sitten aukot), kumottava yksi askel | PUUTTUU | Ei saa muuttaa lukittua tai käyttäjän asettamaa |

### 4.3 Luonnolliset ympäristöt

Sivukuvasta ja ylänäkymästä riittää 1D/2D-esitys; 3D-maasto ei ole tarpeen.

| Aihe | Menetelmä (EHDOTUS) | Käytettävä nykyinen osa | Rajoite |
| --- | --- | --- | --- |
| Maasto | Siemenpohjainen 1D-harjuprofiili kerroksittain (fraktaalikohina, esim. diamond-square 1D); jokainen kerros = syvyyskaista | Parallaksikerrokset, ilmaperspektiivi | Ei todellista 3D-korkeuskenttää; ylänäkymä 2D-korkeuskartasta |
| Metsä, kasvillisuus | Poisson-levyotanta syvyyskaistoittain; lajisäännöt (koko, tiheys, väri); siemen | Taustarakentajan esineet | Vektorityylin rajat; laatu riippuu kasvimallipohjista |
| Vesi | Vaakakaistat + peilattu heijastuskerros (opasiteetti, aaltosiirtymä ajan funktiona) | Kerrokset, sekoitustilat | Ei fysikaalista heijastusta |
| Vuoret, maisemat | Päällekkäiset harjuprofiilit + ilmaperspektiivi | `Atmosphere` | Taiteellinen laatu |
| Kaupungit, kadut | Katuverkko graafina (ruudukko/säteittäinen), korttelit shape grammarilla; sivukuvassa julkisivukerrokset | 9 kaupunkinäyttämöä (käsin generoitu) | Verkko → sivukuva vaatii kameran suunnan |
| Vaihtelu | Siemen + parametrit (kasvillisuus, korkeus, väri) | `splitmix`-hajautus | Toistettavuus sama binääri, ks. 5.4 |
| Kuluminen, ikääntyminen | Materiaaliparametri `age` 0–1 → paletin haalistus, tahrakerrokset, halkeamat siemenpohjaisesti | Paletti, kerrokset | Sääntöpohjainen ulkoasu, ei fysikaalinen |

## 5. Astronomia, sää ja valaistus

### 5.1 Auringon ja kuun sijainti

- **Aurinko:** deterministinen funktio (leveysaste, pituusaste, päivämäärä, kellonaika,
  aikavyöhyke) → korkeus ja atsimuutti. Menetelmä: NOAA/Meeus-tyylinen
  matalan tarkkuuden aurinkoalgoritmi (deklinaatio, aika-yhtälö, tuntikulma). Tarkkuus
  riittää kohtauksiin (kymmenesosa-aste tasoa); **tätä ei ole vielä verrattu
  vertailutauluun**, ja hyväksyntä vaatii taulukkovertailun (luku 8).
- **Auringonnousu/-lasku:** korkeus −0,833° (säteilytaite ja kiekon koko) ratkaistaan
  puolituksella; napayö ja keskiyön aurinko palautetaan erikseen (ei virhettä).
- **Kuu:** matalan tarkkuuden sijainti (Meeus-ensimmäiset termit) ja **vaihe** synodisesta
  kuukaudesta (valaistu osuus = (1 − cos elongaatio) / 2). Tarkkuus kuun sijainnille
  muutamia kymmenesosa-asteita, riittää visuaaliseen käyttöön, ei almanakkaan.
- **Vuodenajat:** päiväyksestä ja leveysasteesta (deklinaatio, päivän pituus); paletti- ja
  kasvillisuusparametrit taulukkona.

### 5.2 Valo, väri ja varjot

| Aihe | Menetelmä (EHDOTUS) | Rajoite |
| --- | --- | --- |
| Valon suunta | Auringon korkeus/atsimuutti → 2D-valovektori ja varjon pituus `korkeus / tan(korkeus_kulma)` | Sivukuvan 2.5D-projektio, ei raytracing |
| Värilämpötila | Aurinkokorkeus → CCT-taulukko (noin 2000 K horisontissa, noin 6500 K korkealla) → RGB; **dokumentoitu likiarvo** | Ei fysikaalinen taivasmalli |
| Taivas | 3-pisteinen gradientti auringon korkeuden funktiona; tähdet yöllä siemenpohjaisesti, kuun vaihe näkyy | Ei Preetham/Hosek-mallia ensin |
| Heittovarjot | Esineen jalanjälki projisoidaan lattiatasolle valon suuntaan (analyyttinen monikulmio) | Vain tasainen maa; monimutkainen peittyminen ei |
| Kontaktivarjot | Ellipsi esineen alle, pehmeys etäisyyden funktiona | Nyt ei varmistettu (`lighting-props.md`) |
| Keinovalo | Olemassa: `radial`, `ambient`, `vignette`, välke | Laajennus: valonlähde maailmamallin esineenä (lamppu) |
| Heijastukset | Märkä lattia: peilattu kerros | Ei oikeaa heijastusta |
| Ilmaperspektiivi | Olemassa (`Atmosphere`) | – |

### 5.3 Sää

| Ilmiö | Menetelmä (EHDOTUS) | Seek-turvallisuus |
| --- | --- | --- |
| Pilvet | Siemenpohjaiset pehmeät kerrokset; siirtymä = tuuli · t | Funktio ajasta, ei tilaa |
| Sade, lumi | Hiukkaset: sijainti = hash(siemen, i) + nopeus · t (modulo ruutu); ei simulaatiota | Sama ruutu seekillä ja peräkkäin |
| Sumu | `Atmosphere.strength` kasvaa syvyyden mukana (olemassa) | – |
| Tuuli | Parametri → pilvien siirtymä, kasvillisuuden heilunta, jousiketjut (olemassa: hiukset, vaatteet) | Funktio ajasta |

### 5.4 Determinismi

Kaikki yllä on **puhtaita funktioita** (ei kelloa, ei kuvakohtaista tilaa), joten esikatselu ja
vienti tuottavat saman ruudun (sama sopimus kuin nyt). **Huomio:** trigonometria ja
liukuluvut voivat erota viimeisessä bitissä eri alustoilla; siksi maailmamallin tulokset
kvantisoidaan (esim. 1e-6) ennen kuin ne vaikuttavat kerrosgeometriaan. Tämä on testattava,
ei oletettava.

## 6. Integraatio

### 6.1 MotionScript ja tarinaformaatti (EHDOTUS)

```yaml
# EHDOTUS, ei toimiva komento
world:
  id: server_hall
  generate: {kind: interior, program: server_room, seed: 7}   # yhdellä painalluksella
  location: {lat: 60.17, lon: 24.94, date: 2026-12-22, time: "22:30"}
  weather: {type: clear}
  age: 0.3
scenes:
  - id: noise
    world: server_hall
    view: {angle: front}
```

Kontrolloitu kieli (V3) voi tuottaa saman: `Set: server room` tai `Location: Helsinki,
night, rain` → `world:`-lohko. Vapaa kuvaus ("hämärä palvelinsali, jossa humisee")
tulkitaan vain sanaston osalta; tuntemattomat sanat raportoidaan.

### 6.2 Adobe Fresco -ympäristöt

Käyttäjän piirtämä tausta on rasteri- tai vektorikerroksia. Maailmamalliin se liitetään
**merkinnöillä**, ei automaattisella tunnistuksella: käyttäjä (tai tasonimet) merkitsee
lattialinjan, horisontin, syvyyskaistat ja semanttiset alueet (lattia, seinä, ovi, istuin).
Siitä johdetaan kulkualueet, parallaksikerrokset ja varjojen tasot. Automaattinen
pakopistetunnistus ja syvyyskerrosjako ovat tutkimusta, joiden luotettavuutta ei ole
osoitettu; ehdotus: ne ovat vain ehdotuksia hyväksyttäväksi. Tuonti riippuu V0/V1:n
tuloksesta (PSD vai SVG).

### 6.3 Nykyisten osien rooli

| Osa | Rooli uudessa mallissa |
| --- | --- |
| `motion-art::Document` | Johdetun näkymän tulos; renderöinnin syöte (ennallaan) |
| `motion-library` ankkurit | Maailmamallin alueista johdettu; säilyy yhteensopivuutena |
| `RoomSpec` | Ensimmäinen generaattori; laajennetaan `WorldModel`-tuottajaksi |
| TimeOfDay-esiasetukset | Säilyvät kirjoitettuina ohituksina; jatkuva aika tulee astronomiasta |
| `parallax`/`Atmosphere` | Syvyyskaistat ja sumu maailmamallista |
| `motion-render` | Ei muutoksia ensimmäisessä vaiheessa |

## 7. Tietomalli (EHDOTUS)

```
WorldModel { version, id, seed, entities: Map<Id, Entity>, edges: Vec<Edge>,
             style: StyleRef, environment: Environment }
Entity     = Site | Building | Floor | Room | Opening | Region | Prop | Terrain
Region     { kind: floor|wall|seat|walkable|ceiling, polygon, height_range }
Opening    { kind: door|window, wall: Id, offset, width, height, connects: [Id;2]? }
Environment{ location, datetime, weather, age }
DerivedView{ angle, projection: elevation|plan, layers: Vec<Layer>, anchors, lights }
```

Vakaat id:t, valinnaiset kentät, versioitu projektimuoto; vanhat projektit (ilman
`world`) renderöityvät ennallaan. Päätökset kirjataan `DecisionRecord`-tietueeseen
(ks. kehityssuunnitelman V5).

## 8. Validointi ja hyväksymiskriteerit (EHDOTUKSET, kynnykset kalibroitava)

| Alue | Kriteeri | Mittaus |
| --- | --- | --- |
| Determinismi | Sama maailma + siemen → sama `Document` (tavu) ja sama ruutu seekillä ja peräkkäin | Olemassa olevat determinismitestit laajennettuna |
| Rakenne | Ei päällekkäisiä kalusteita; jokainen huone saavutettavissa; ovet eivät ole tukittuja; aukot seinällä | Geometriatesti, 1000 siementä |
| Reitit | A* löytää reitin, kun se on olemassa; sama reitti samalla syötteellä | Yksikkötestit |
| Aurinko | Poikkeama vertailutaulukkoon (esim. NOAA-laskuri) alle sovitun kynnyksen 10 sijainnille ja 12 kuukaudelle | Vertailutesti |
| Kuun vaihe | Täysikuu/uusikuu päivämäärät oikein tunnetuille vuosille | Vertailutesti |
| Varjot | Varjon pituus = korkeus / tan(korkeus_kulma) | Geometriatesti |
| Kulmat | Sama maailma `front`/`reverse`/`high`/`low` ilman rakenneristiriitaa | Vertailukuvat, ihmisarvio |
| Suorituskyky | Generointi + johdettu näkymä Full HD:ssa budjetin sisällä, ei työpöydän tapahtumasilmukassa | `motion-jobs`, mittaus |
| Laatu | Taiteellinen: ihmisarvio verrattuna käsin piirrettyihin taustoihin | Lomake (ei laskettava) |

## 9. Riskit

1. **Taiteellinen laatu.** Geneerisyys; laadun vertailukohta on käsin piirretty tausta.
2. **Laajuus.** Rakennukset, maasto, kaupungit, astronomia ja sää ovat kukin oma projektinsa;
   yksi tekijä ei tee kaikkea yhtä aikaa. Priorisointi luvussa 10.
3. **Kuilu geometrian ja tyylin välillä.** Tilavuusgeometriasta piirretty kuva voi näyttää
   mekaaniselta; tyyliprofiili ja käsinpiirretyt moduulit tarvitaan.
4. **Fresco-ympäristöjen merkintätyö** voi viedä enemmän aikaa kuin käsin piirtäminen,
   jos automaattinen tunnistus ei toimi.
5. **Alustakohtainen liukulukuero** (luku 5.4).
6. **Lisenssit.** Geometria-, kohina- ja astronomiakirjastot; mieluiten pieni oma
   toteutus julkisista kaavoista, jolloin tarvitaan lähdeviitteet ja testit.
7. **Hyväksymisvelka.** Uudet paneelit vaativat oikean ikkunan testin; nykyiset
   testaamattomat alueet (ääni, MP4, sääntöeditori) ovat yhä auki.
8. **Storytold-rajoitus** pysyy voimassa: ei lähdekoodia, riippuvuuksia eikä sovittimia.

## 10. Priorisoitu roadmap (W0–W8)

Periaate: kapea pystyviipale ensin (K1: palvelinsali), koska se tuottaa sekä
ympäristön että ensimmäiset mittaukset; yleistys vasta sen jälkeen.

| Vaihe | Sisältö | Portti |
| --- | --- | --- |
| **W0. Lähtötaso** | Mittaa nykyisten taustojen generointi (taustarakentaja, `RoomSpec`): aika, käsin tehtävät askeleet, taiteellinen vertailukuva-arvio | Raportti, ei koodia |
| **W1. Maailmamalli v0** | `WorldModel`-tyypit, vakaat id:t, version, yhteensopivuustesti; `RoomSpec` tuottaa myös semanttiset alueet ja aukot | Vanhat projektit ennallaan; determinismi |
| **W2. Palvelinsali (K1)** | Huoneohjelma `server_room`: kaapit, kaapelit, valot; kalusteiden sijoitus rajoitteilla; kulkualue ja reitit; ankkurit johdetaan alueista | Rakennetestit 1000 siemenellä; reitti hahmolle |
| **W3. Astronomia ja valo** | Aurinko/kuu/vaihe puhtaina funktioina; CCT ja taivasgradientti; heittovarjot; TimeOfDay-esiasetukset ohitettavina | Vertailutaulukkotestit |
| **W4. Sää** | Pilvet, sade, lumi (funktio ajasta); sumu; tuuli | Seek = peräkkäistoisto |
| **W5. Rakennukset** | Pohjapiirros (BSP + vierekkäisyys), ovet/ikkunat sääntöjen mukaan, portaat leikkauskuvassa | Rakenne- ja ristiriitatestit |
| **W6. Luonto** | Harjuprofiilit, metsä, vesi, kuluminen | Ihmisarvio, determinismi |
| **W7. Fresco-ympäristö** | Merkintöihin perustuva tuonti (lattialinja, horisontti, alueet) | Riippuu V0/V1:stä |
| **W8. Laadunvalvonta ja korjaus** | Ristiriitojen tunnistus, korjausehdotukset, kumottavuus | Mitattavat portit |

Reunaehdot: ei uusia crateja ilman konkreettista vastuuta; ei kilpailevia renderöijiä;
jokainen vaihe oma haara ja PR; hyväksyntä erotetaan laite- ja taidehyväksynnästä.

## 11. Avoimet päätökset omistajalle

1. Mihin crateen `WorldModel` sijoitetaan (`motion-library` aluksi vai jaettu tyyppi
   `motion-art`/`motion-scene`-tasolle, jos kulkualueet tarvitaan kohtausarvioinnissa)?
2. Tuetaanko ylänäkymä ja sivukuva vain (suositus) vai myös jatkuva perspektiivi?
3. Onko 3D-vienti (OBJ) tavoite vai ei? (Suositus: ei ensimmäisessä vaiheessa.)
4. Mikä on ensimmäinen ympäristötyyppi (suositus: palvelinsali K1:tä varten)?
5. Käytetäänkö ulkoisia geometria-/kohinakirjastoja vai pieniä omia toteutuksia?
6. Kuka arvioi taiteellisen laadun?
7. Ovatko vuodenajat ja sää tarpeen ennen kuin ensimmäinen sisäympäristö on valmis?

## 12. Mitä tämä dokumentti ei väitä

Ei väitä, että ehdotetut generaattorit toimisivat, että tulos olisi visuaalisesti
ammattitasoa, että astronomian tarkkuus olisi todennettu, että Fresco-ympäristöjen
tunnistus onnistuisi automaattisesti tai että lisenssit olisi tarkistettu. Nykyinen
studio ei sisällä maailmamallia, kulkureittejä, astronomiaa eikä säätä; ne ovat tässä
ehdotuksia.
