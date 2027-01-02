# K40: korjausajan mittaus (ihminen täyttää)

Agentti ei voi mitata ihmisen korjausaikaa. Taulukon editointimäärät (`results.md`)
ovat vain arvio työn määrästä. Tällä lomakkeella mitataan aika.

## Ohje

1. Valitse kuusi tapausta: `fi-02`, `fi-03`, `fi-05`, `en-02`, `en-03`, `en-05`.
2. Tee jokainen kahdella tavalla. **A (säännöt):** liitä `cases.json`-tapauksen teksti
   sovelluksen repliikkilistaan ("Liitä"), korjaa virherivit ja hiljaiset virheet,
   kunnes lista vastaa tapauksen `expected`-kohtaa. **B (malli):** muunna tapauksen
   `model/answers.json`-vastaus riveiksi (esim. `SISU (iloinen): ...`), liitä se ja korjaa
   samoin. Sovelluksessa ei ole mallia, joten B:n muunnos on tehtävä etukäteen
   eikä sitä lasketa aikaan.
3. Käynnistä kello liittämisestä ja pysäytä, kun lista on valmis. Mallin ajoaika
   (`results.md`, sarake "Model s") lisätään B:n aikaan.
4. Vuorottele järjestystä (A ensin parittomissa, B ensin parillisissa), koska toinen
   kerta samalla tekstillä on aina nopeampi. Toiminta-kohtia (`action`) ei voi syöttää
   repliikkilistaan, joten jätä ne pois molemmissa.

| Tapaus | Ensin | A: aika (s) | A: huomaamatta jääneet virheet | B: korjausaika (s) | B: malli (s) | B: huomaamatta jääneet virheet |
|---|---|---|---|---|---|---|
| fi-02 | A | | | | | |
| fi-03 | B | | | | | |
| fi-05 | A | | | | | |
| en-02 | B | | | | | |
| en-03 | A | | | | | |
| en-05 | B | | | | | |

Testaaja: ______  Päivä: ______  Sovelluksen versio: ______
