# Koeta Studio – tuotearvio ja kehityssuunnitelma

[Agenttien työjono ja hyväksymiskokeet K01–K40](../quality/README.md)

[English](product-review.en.md) · 28.12.2026 · Vertailuversio `d27ef5c`

## Päätös ja ensimmäinen työ

Jatka kehitystä. Koetan vahvin käyttötapaus on lyhyen, puhutun animaatiosarjan tekeminen omalla Macilla. Yksin työskentelevä tekijä voi käyttää samoja hahmoja, ääniä ja paikkoja jaksosta toiseen ja korjata automaattista ohjausta käsin. Testaa tämä ensin käsikirjoittajien, videontekijöiden ja opettajien kanssa. Maksuhalukkuudesta ei ole näyttöä.

**Aloita tehtävästä K01.** Tee projekti, tallenna se ja muuta yhtä repliikkiä. Lopeta Dockista, peru lopetus ja varmista, että muutos säilyi. Toista tallentaen ja avaa projekti uudelleen. Kirjaa macOS-versio, laite, sovellusversio sekä odotettu ja toteutunut tulos. Jos ongelma toistuu, rajaa ensimmäinen korjaus lopetuspolkuun ja lisää regressiotesti.

Ensimmäinen tuotetavoite on oma äänellinen MP4 kymmenessä minuutissa valmiiksi asennetulla Macilla. Mittaa puhepaketin asennus erikseen. Avaa jokaisesta alla olevasta tunnuksesta tarvittaessa oma tehtävä. Tarkista ensin [ajantasainen tilanne](../master-progress.md). Taulukot sisältävät ehdotuksia, ja tunnukset vastaavat toisiaan molemmilla kielillä.

## Arvion perusteet

Aiempi laadullinen arvio oli 6,5–7/10. Tekninen perusta sai 9/10, käyttöliittymä 6/10, puheen ja huulisynkan valmius 5/10 ja julkaisuvalmius 4/10. Pisteet kuvaavat arvioijan näkemystä. Aineistona olivat lähdekoodi, dokumentit, käyttöliittymäkuva ja julkiset lähteet. Uusia käyttäjä-, kuuntelu-, laite- tai suorituskykytestejä ei tehty.

- [Tuotantoketju](../production-integration.md) yhdistää MotionScriptin, muokattavan aikajanan, hahmot, kameran ja äänen. Säilytä esikatselun ja viennin yhteinen ajoitus. 1920 × 1080, 24 fps ja 60 s ovat suoratoistavan MP4-profiilin dokumentoidut rajat.
- [Ensikäyttökoe](../first-run-test.md) käytti oletusrepliikkiä ja äänetöntä PNG-vientiä. [Vientikuvassa](../design/screens/no-paths-after-export.png) ääni valmistellaan toisessa näkymässä ja kaksi hahmoa näyttää olevan päällekkäin. Tarkista havainto usealla projektilla.
- [Puhemittauksessa](../lipsync-measurement-2026-12.md) syntyi 40 englanninkielistä lausumaa kahdella äänellä. Mallin omat aikaleimat osoittautuivat epäluotettavaksi vertailukohdaksi. Suomen Piper-esimerkki onnistui komentorivillä. Rhubarbin x86_64-versio jäi kokeilematta ilman Rosettaa.
- [Tekstitys](../captions.md) piirretään kuvaan. [OTIO-vienti](../../crates/motion-export/src/otio.rs) on kirjastossa. Tarkista työpöydän toiminnot ennen uuden toteutuksen suunnittelua. Hyödynnä [31 suomenkielistä ja kolmea englanninkielistä esimerkkiä](../../README.md) vertailussa.

## Kehitystehtävät ja hyväksymiskriteerit

P0 kattaa luotettavuuden ja julkaisun. P1 keskittyy luovaan työhön ja sarjatuotantoon. Valitse P2-tehtävät käyttäjäpalautteen perusteella. Kirjaa jokaisesta kokeesta toteutunut tulos, todiste ja jäljelle jäänyt rajoite.

| ID | Taso | Tehtävä | Hyväksymiskoe |
| --- | --- | --- | --- |
| K01 | P0 | Lopetus | Ikkuna, Cmd+Q ja Dock tarjoavat tallennuksen, hylkäyksen ja perumisen. Tallennusvirhe pitää työn auki. |
| K02 | P0 | Palautus | Keskeytä sovellus testiprojektissa. Palauta muutos ja tarkista, ettei hylätty työ palaa itsestään. |
| K03 | P0 | Suomen puhe | Valitse Piper sovelluksessa. Kuuntele nimet, numerot, pitkät vokaalit ja kaksoiskonsonantit. |
| K04 | P0 | Englannin puhe | Kuuntele kolme Kokoro-ääntä. Puuttuva malli tarjoaa WAV-tuonnin ja selkeän virheen. |
| K05 | P0 | Apple Silicon | Tarkista ajoitus fyysisellä Macilla. Näytä puuttuva riippuvuus ja tarjoa käsisäätö. |
| K06 | P0 | Suun ajoitus | Mittaa 500 vaihtoa 50 lauseesta riippumatonta käsin ajoitettua aineistoa vasten. Raportoi mediaani, p95 ja katseluarvio kielittäin. |
| K07 | P0 | Äänellinen vienti | Valmistele puhe viennistä ilman polkujen kirjoittamista. Tarkista ääni ja kuva ulkoisessa soittimessa. |
| K08 | P0 | Ensikäyttö | Aja alla oleva koe. Kirjaa pysähdykset, avun tarve ja ajat. |
| K09 | P0 | Kuvan laatu | Arvioi keskustelu, fyysinen komedia ja sanaton tunnekohtaus. Kirjaa peittyvät kasvot, jalkojen liukuminen ja epäselvät eleet. |
| K10 | P0 | Offline | Asenna resurssit suostumuksella. Katkaise verkko ja vie molemmat kielet paketoidusta sovelluksesta. |
| K11 | P0 | Lisenssit | Kirjaa jaettavat versiot, ehdot ja ilmoitukset. Ratkaise seurannan seitsemän avointa kohtaa tai rajaa aineistot pois. |
| K12 | P0 | Jakelu | Testaa allekirjoitettu ja notarisoitu paketti puhtaalla Macilla. |
| K13 | P1 | Käsikirjoitus | Kirjoita keskustelu ilman YAMLia. Merkitse tuntematon komento korjattavaksi. |
| K14 | P1 | Ohjaus | Esikatsele sääntöjen alkuperä ja poista ehdotus. Uusinta säilyttää käsikorjaukset. |
| K15 | P1 | Kuuntelu | Kuuntelija reagoi puheenvuoroon ja taukoon ilman toistuvaa nyökkäystä. |
| K16 | P1 | Katse | Katse seuraa puhujaa myös paikan vaihtuessa. |
| K17 | P1 | Ilmeet | Katsojat tunnistavat tunnetilan ilman ääntä. Äänen tuetut säädöt ilmoitetaan erikseen. |
| K18 | P1 | Hahmot | Sama oma hahmo säilyttää mittasuhteet edestä, viistosta ja sivulta. |
| K19 | P1 | Paikat | Käytä huonetta uudessa jaksossa. Iltavalaistus säilyttää kalusteiden sijainnit. |
| K20 | P1 | Sommittelu | Varoita peittyvistä kasvoista ja rajauksen ulkopuolisesta toiminnasta. Kunnioita lukittua kameraa. |
| K21 | P1 | Mikrofoni | Tallenna yksi repliikki, kuuntele ja hyväksy tai hylkää otto. |
| K22 | P1 | Kuvasuhteet | Vie sama kohtaus muodoissa 16:9, 9:16 ja 1:1 ja tarkista tekstitykset. |
| K23 | P1 | Tekstitys | Muokkaa rivijakoa, puhujia ja äänikuvauksia. Avaa SRT ja WebVTT soittimessa. |
| K24 | P1 | Ääntäminen | Korjaa nimi ja valmistele vain muuttuneet repliikit uudelleen. |
| K25 | P1 | PSD ja Fresco | Kokeile tekijän esimerkkitiedostoa. Vertaa tasoja alkuperäiseen ja ilmoita tuettomat piirteet. |
| K26 | P1 | Pitkä vienti | Mittaa yli minuutin viennin muisti ja äänen tahdistus alussa ja lopussa. |
| K27 | P1 | Sarjat | Jaa hahmo, ääni ja paikka kahteen jaksoon. Pidä aiempi versio avattavana. |
| K28 | P2 | Vientijono | Jatka keskeytyksen jälkeen käsittelemättä valmiita jaksoja uudelleen. |
| K29 | P2 | Jatkuvuus | Tunnista vaihtunut asu tai ääni ja salli tarkoituksellinen muutos. |
| K30 | P2 | Uudelleenrajaus | Pidä puhuja kuvassa pystyversiossa käsin lukittuja otoksia muuttamatta. |
| K31 | P2 | Kasvojen seuranta | Esikatsele paikallinen otto ennen hyväksyntää. Hylkäys säilyttää alkuperäisen. |
| K32 | P2 | Ääniraidat | Vie puhe ja tehosteet erikseen samalla alkukohdalla. |
| K33 | P2 | Mikseri | Vertaa mykistystä ja tasoja esikatselussa ja viennissä. |
| K34 | P2 | 4K | Mittaa 3840 × 2160 -viennin muisti, kesto ja peruutus. |
| K35 | P2 | Versiot | Näytä muuttuneet repliikit ja otokset kahden tallennuksen välillä. |
| K36 | P2 | Kommentit | Avaa kommentista oikea ruutu uudelleenkäynnistyksen jälkeen. |
| K37 | P2 | Hyväksyntä | Merkitse muokattu hyväksytty otos uudelleen tarkistettavaksi. |
| K38 | P2 | Leikkaus | Avaa OTIO ulkoisessa editorissa ja tarkista leikkaukset sekä mediaviitteet. |
| K39 | P2 | Vuorovaikutus | Anna esine hahmolta toiselle ilman näkyvää hyppyä. |
| K40 | P2 | Paikallinen kielimalli | Vertaa korjausaikaa sääntöpohjaiseen tulkintaan. Säilytä työnkulku ilman mallia. |

## Kohtaus ja käyttäjäkoe

Aino tulee väsyneenä huoneeseen. Rane huomaa hänet ja kysyy, mikä on vialla. Aino huokaisee ja istuu. Aloita yleiskuvalla, siirrä Ranen katse Ainoon ja leikkaa puolikuvaan. Jätä tauko ennen huokausta. Anna tekijän lukita kuva, muuttaa taukoa ja uusia ohjaus. Tarkista, että korjaukset säilyvät myös viennissä.

Rekrytoi viisi aloittelijaa, viisi videontekijää ja viisi animaattoria tai kuvittajaa. Anna tehtävät ilman käyttöohjeita. Pyydä osallistujaa tekemään vilkutus ja oma repliikki, viemään video, lisäämään keskustelukumppani, vaihtamaan ääni, korjaamaan teksti, lisäämään paikka ja lähikuva sekä avaamaan tallennus uudelleen. Tarkista erikseen näppäimistö, VoiceOver ja kontrasti.

Tavoitteet aloituksesta mitattuina ovat liike alle 2 min, puhe alle 5 min, äänellinen video alle 10 min ja keskustelu alle 15 min. Raportoi onnistujat ryhmittäin ja keskeytysten syyt. Laajemmassa kokeessa tavoittele 90 % itsenäistä onnistumista ja vähintään 4/5 puheen ymmärrettävyydestä, liikkeen luontevuudesta ja tyytyväisyydestä erikseen. Tutki jokainen tietojen menetys ja vientivirhe.

## Vertailukohteet ja lähteet

- [Vyond Go](https://help.vyond.com/hc/en-us/articles/17215758029460-Using-Vyond-Go-Text-to-video) ja [AniMaster](https://arxiv.org/abs/2609.00346) antavat vertailukohdan tekstin muuttamiselle muokattavaksi videoksi. Mittaa ensimmäisen version lisäksi korjaamiseen kuluva aika.
- [Adobe Character Animator](https://helpx.adobe.com/adobe-character-animator/desktop/introduction/keyboard-shortcuts.html), [Cartoon Animator](https://manual.reallusion.com/Cartoon-Animator/) ja [Moho](https://moho.lostmarble.com/products/moho-debut-14) tarjoavat vertailukohdat suun hienosäätöön, hahmotuontiin ja luurankoihin.
- [Storyboard Pro](https://docs.toonboom.com/help/storyboard-pro-24/storyboard/reference/dialogs/export-edl-aaf-xml-window.html), [OpenToonz](https://opentoonz.readthedocs.io/en/latest/working_in_xsheet.html), [Krita](https://docs.krita.org/en/reference_manual/audio_for_animation.html) ja [Blender](https://docs.blender.org/manual/en/latest/grease_pencil/) auttavat arvioimaan leikkaussiirtoa, ajoitusta, ääniviitteitä ja tilankäyttöä.
- [GENEA](https://svito-zar.github.io/papers/yoon2022genea.pdf) auttaa erottamaan luontevuuden ja eleiden sopivuuden puheeseen. KAVIn [kuvakulmat](https://elokuvapolku.kavi.fi/alapolku/kuvakulmat/) ja [ääni](https://elokuvapolku.kavi.fi/alapolku/musiikki-ja-aani/) tukevat kohtausten arviointia.
- [Papunet](https://papunet.net/saavutettavuus/ohjeita-ja-oppaita/saavutettavuuden-arviointi/kayttajatestaaminen/), [Apple Accessibility Inspector](https://developer.apple.com/documentation/accessibility/accessibility-inspector/), [W3C](https://www.w3.org/WAI/media/av/captions/) ja [tekstityssuositukset](https://kieliasiantuntijat.fi/wp/wp-content/uploads/2021/01/Ohjelmatekstitysten_laatusuositukset_web-versio.pdf) tukevat käyttäjäkokeita ja saavutettavuuden arviointia.
- [Julkaisulista](../release-checklist.md) ja [Apple](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution) ohjaavat jakelun tarkistusta.
