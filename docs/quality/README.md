# Koeta Studio – jatkuva kehitys kohti 10/10-laatua

[Tuotearvio suomeksi](../research/product-review.fi.md) · [English acceptance criteria](../research/product-review.en.md) · [Edistyminen](../master-progress.md) · [Näyttö](evidence.md)

## Ensimmäinen tavoite

Uusi käyttäjä kirjoittaa kaksi puheenvuoroa, tekee jakson, korjaa yhden sanan ja vie puhutun MP4:n alle kymmenessä minuutissa valmiiksi asennetulla Macilla. Tarkista sama työnkulku myöhemmin viiden minuutin jaksolla. Pidä projektin palautus, puheen ymmärrettävyys ja kuvan luettavuus mukana arvioinnissa.

## Työjono

1. Tarkista tietojen säilyminen K01–K02 ja vie kymmenen repliikin kohtaus K07. Tarkista ensin #334 ja #335. Jos vientikorjaus on avoin, etsi siitä puuttuva rajatapaus. Vältä rinnakkaista toteutusta.
2. Jatka P0-tehtäviin K03–K06 ja K08–K12. Valmistele kuuntelu- ja käyttäjäkokeet, vaikka arvioijat puuttuisivat. Korjaa havaittu vika ensin.
3. Priorisoi P1-ryhmässä K26, K13–K16, K20, K22–K24, sitten loput P1-tehtävät. K20 edeltää K30:tä. K27:n tunnisteet tukevat K29:ää. Vertaa K32 ja K33 samalla ääniaineistolla.
4. Etene P2-tehtäviin, kun tärkeämpi vapaa työ loppuu. Siirry esteen kohdalla seuraavaan riippumattomaan tehtävään. Palaa estyneeseen tehtävään, kun sen edellytys muuttuu.

## Vastuut

| Agentti | Alue | Tehtävät |
|---|---|---|
| [A01](A01.md) | arkkitehtuuri riippuvuudet | K11, K27, K35 |
| [A02](A02.md) | dsl kaantaja | K13, K40 |
| [A03](A03.md) | saannot tapahtumat | K14, K15, K29 |
| [A04](A04.md) | aikajana determinismi | K36, K37 |
| [A05](A05.md) | riggaus ik esineet | K16, K17, K18, K25 |
| [A06](A06.md) | fysiikka vedettavat | K31, K39 |
| [A07](A07.md) | aani fi en | K03, K04, K05, K06, K21, K24, K32, K33 |
| [A08](A08.md) | renderointi kamera | K09, K19, K20, K30 |
| [A09](A09.md) | macos kayttoliittyma | K01, K02, K08 |
| [A10](A10.md) | vienti ci laatu | K07, K10, K12, K22, K23, K26, K28, K34, K38 |

## Yhden kierroksen ohje

- Lue [AGENTS.md](../../AGENTS.md). Tarkista oletushaara, työpuut, paikalliset muutokset, viimeisimmät yhdistämiset, avoimet PR:t ja edellisen ajon tulos. Käytä näitä korttien lähtötietoja uudempana näyttönä.
- Yksi koordinoija jakaa työn. Jatka ensin omaa keskeneräistä haaraa. Varaa uusi tehtävä omalla työpuulla ja haaralla `feat/koeta-kNN-kuvaus` tuoreesta origin/mainista. Tarkista muutkin haaranimet ja PR-kuvaukset. Älä vaihda käyttäjän työpuun haaraa. Jos edellinen ajo työskentelee edelleen, jätä sen työ rauhaan.
- Sovi ennen rinnakkaistyötä tehtävät, tiedostot, rajapinnat ja hyväksymiskoe. Käytä enintään kahta toteuttajaa kerralla eri tiedostoissa. A09 kokoaa yhteiset main.rs-muutokset, A01 koordinoi projektimuodon, A10 koordinoi vientiä ja CI:tä. Aja raskaat työtilatestit peräkkäin.
- Toista ongelma, tee pienin hyödyllinen korjaus ja lisää regressiotesti. Jos ominaisuus jo toimii, täydennä puuttuvaa näyttöä. Säilytä toimiva offline-polku ja käyttäjän käsin tekemät muutokset.
- Tee rajattu commit, puske oma haara aleksipii/kilsatstudio-repoon ja avaa tai päivitä PR oletushaaraan. Otsikoi K-tunnuksella. Toteuttajat jättävät yhdistämisen erilliselle yhdistämisagentille. Ei pakotettua puskua, julkaisua tai suojausasetusten muutoksia.
- Kirjaa PR:ään näyttö ja seuraava täsmällinen työ. Jos verkko estää, säilytä paikallinen commit ja kerro este. Noudata yhdistämisen jälkeen repon seurantaohjetta. Vältä tyhjiä PR:iä ja samojen esteraporttien toistamista.

## Yhdistämisagentti

Käyttäjän lupa koskee PR:iä #334–336 ja tämän kehitysohjelman omia K01–K40-töitä. Varmista tekijä, lähdehaara, kohde main, muutosten sisältö, riippuvuudet ja katselmoinnit. Odota korjauksia, jos PR on luonnos, ristiriitainen tai sisältää ratkaisemattomia muutospyyntöjä. Koodille vaaditaan onnistuneet tarkistukset nykyisellä commitilla. Jos pelkille Markdown-muutoksille ei käynnisty CI:tä, tarkista sisältö, linkit ja diff paikallisesti.

Yhdistä yksi työ kerrallaan tarkistettuun head-tunnisteeseen sidottuna. Varmista tulos GitHubista ja seuraa mainin tarkistuksia. Jätä epäselvä työ käyttäjälle. Käyttäjä päättää julkaisuista.

## Mitä 10/10 tarkoittaa

Arvioi jokainen kohta erikseen [alkuperäisten kriteerien](../research/product-review.en.md) perusteella. Kymmenen osa-aluetta ovat tuoteidea, arkkitehtuuri, käsikirjoitus, ominaisuudet, käyttöliittymä, ensikäyttö, puhe, visuaalinen laatu, tuotanto ja julkaisu. Kirjaa kullekin vahvin näyttö ja suurin avoin puute. Tuoteidean arvo vaatii käyttäjäpalautetta. Arkkitehtuurissa tarkista yhteinen ajoitus, toistettavuus ja resurssirajat.

Tavoite saavutetaan vasta, kun jokaisen tehtävän hyväksymisehto on todennettu yhdistetyllä versiolla, koko tuotantokoe toimii ja käyttäjä hyväksyy laadun. Mittaa myös saavutettavuus ja offline-toiminta. Jos työtä ei ole jäljellä, raportoi se ilman keinotekoisia muutoksia.
