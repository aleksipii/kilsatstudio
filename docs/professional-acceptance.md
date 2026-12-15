# Ammattitason hyväksymiskriteerit

Tämä dokumentti määrittelee mitattavat ja toistettavat kriteerit, joiden täytyttyä
Koeta Studiota voi perustellusti kutsua ammattitasoiseksi animaatiotyökaluksi.
Nykytila on omassa tiedostossaan
[professional-acceptance-status.md](professional-acceptance-status.md), jota
päivitetään työn edetessä. Tämä tiedosto kuvaa vain kriteerit.

## Käyttö ja säännöt

- Tila on aina yksi kolmesta: **LÄPI** (mittaus ajettu ja raja ylitetty hyvin),
  **KAATUI** (mittaus ajettu, raja ei täyty) tai **EI TESTATTU** (syy kirjataan).
  Rakennettu rajapinta, mock tai synteettinen testi ei ole mittaus oikeaa kohdetta
  vastaan.
- AGENTS.md: huulisynkkaa, kuvanlaatua tai saavutettavuutta ei kutsuta
  validoiduksi ennen kuin vastaava mittaus tai ihmisen tarkistus on oikeasti tehty.
  Rakenteellinen aikaleimojen validointi ei ole havaintolaadun validointi.
- Ihmisen tarkistus kirjataan erikseen sarakkeeseen "Ihminen". Automaattinen
  mittaus ei korvaa korvakuuntelua, VoiceOver-ajoa tai silmämääräistä katselmusta.
- Raja-arvot ovat ehdotuksia, jotka käyttäjä voi muuttaa. Muutokset tehdään tähän
  tiedostoon omassa PR:ssä, ei hiljaa testeissä.
- Mittauksissa ei käytetä verkkoa eikä ladata malleja ilman käyttäjän suostumusta.
  Äänitesteissä ei toisteta ääntä kaiuttimista; offline-renderöinti ja tiedostot
  riittävät.

Testilaite: macOS, Apple Silicon (vähintään M1), ikkunat 1280x720 ja 1408x778 pt.
Linux-CI ei osoita macOS-grafiikan, äänilaitteen tai Apple Siliconin toimivuutta.

## Alue 1: Ääniketju (puhe, TTS, huulisynkka)

Perustelu huulisynkan rajalle: audiovisuaalisen synkronian havaintokynnyksen
tutkimuksissa ääni voi edeltää kuvaa noin 40-50 ms ja viivästyä kuvasta noin
100-120 ms ennen kuin useimmat katsojat huomaavat eron. Suositus ITU-R BT.1359-1
asettaa havaittavuuskynnyksen noin 45 ms (ääni etuajassa) ja 125 ms (ääni
myöhässä), hyväksyttävyysrajan noin 90 ms ja 185 ms. EBU R37 antaa lähetyksille
vastaavan toleranssin +40 / -60 ms. Siksi suun asennon vaihtumisen virheen
p95-raja asetetaan vaativampaan päähän: |virhe| ≤ 80 ms ja mediaani |virhe| ≤
40 ms. Lähteet: ITU-R BT.1359-1 (1998), EBU R37 (2007). Viitteiden tarkka sanamuoto
on tarkistettava ennen kuin lukuja siteerataan ulkoisesti; tässä ne ovat
perusteena rajan järjestysluvulle, eivät todisteena.

| Tunniste | Mitä tarkistetaan | Miten mitataan | Läpäisyraja | Omistaja (testi / lista) | Ihminen |
| --- | --- | --- | --- | --- | --- |
| AC-1.1 | Oikea paikallinen Kokoro-puhe syntyy offline ja vastaa tekstiä | `services/kokoro-runtime/smoke_macos.py --allow-local-inference` korpuksella (vähintään 10 lausetta, 3 ääntä), WAV 24 kHz mono, hash ja kesto raporttiin | 10/10 lausetta tuottaa WAV:n; kesto 0,3-30 s; ei verkkopyyntöjä (tarkistus kehotelokista) | `docs/speech-acceptance.md`, smoke-raportit | Korvakuuntelu: ymmärrettävyys |
| AC-1.2 | Suomen Piper-puhe (`fi_FI-harri-medium`) syntyy offline | Sama menetelmä, suomenkielinen korpus 10 lausetta | 10/10 tuottaa WAV:n; kesto 0,3-30 s | `docs/finnish-speech.md` | Korvakuuntelu |
| AC-1.3 | Mallien puuttuminen antaa selkeän virheen ja sallii tuodun WAV:n | Käynnistys ilman malleja; `cargo test -p motion-tts -p motion-voice` | Virhe suomeksi, ei paniikkia, WAV-tuonti toimii | motion-tts-testit | - |
| AC-1.4 | Pakotettu kohdistus (forced alignment) oikeaa puhetta vastaan | `scripts/measure_lipsync_quality.py` ja `crates/motion-lipsync/examples/lipsync_compare.rs`: oikea WAV, sama transkriptio, Rhubarb tai muu aligner, vertailu referenssileikkeisiin | Raportti sisältää provenance-tunnisteen (manuaalinen / arvioitu / pakotettu) jokaiselle rivinä | `docs/viseme-quality.md` | Referenssin käsin merkintä |
| AC-1.5 | Suun asennon vaihtohetken virhe (sovelluksen viseemi vs. referenssi), 24 kHz:n näytekellolla | Vähintään 50 lausetta, vähintään 500 viseemin vaihtoa; virhe ms = sovelluksen vaihtoaika - referenssi; p50, p95, max | p50 ≤ 40 ms ja p95 ≤ 80 ms; max raportoidaan | `measure_lipsync_quality.py` + raportti | Silmämääräinen katselu vientivideosta |
| AC-1.6 | Dialogin sijoittelu, trimmaus, seek, pause ja kohtausrajat näytetarkasti | `cargo test -p motion-audio -p motion-lipsync -p motion-voice` | 0 näytteen poikkeama kaikissa sijoitustesteissä; sama näytekello suulle, miksaukselle ja viennille | yksikkötestit crateissa | - |
| AC-1.7 | WAV-tuonti: virheelliset, tyhjät ja eri näytetaajuudet | Yksikkötestit + 5 käsin valittua WAV:ia (8, 16, 22,05, 44,1, 48 kHz) | Kaikki joko tuodaan oikein tai hylätään typed-virheellä; 0 paniikkia | motion-audio-testit | - |
| AC-1.8 | Äänen synkka MP4-viennissä | Vie 24 fps, `ffprobe -show_streams` ja äänen alkuhetken mittaus tunnetusta piippauksesta | Äänen ja kuvan alkuero ≤ 1 ruutu (≤ 42 ms); kesto-ero ≤ 1 ruutu | `scripts/tests`, motion-export-testi (ffmpeg) | Katselu |
| AC-1.9 | Kokoro-aikaleimat eivät ole oletettuja | Tarkistus, että käyttöliittymä näyttää alignmentin lähteen (manuaalinen / arvioitu / pakotettu) | Jokaisella viseemiraidalla näkyvä lähdemerkintä | desktop-testi | - |

## Alue 2: Käytettävyys

| Tunniste | Mitä tarkistetaan | Miten mitataan | Läpäisyraja | Omistaja | Ihminen |
| --- | --- | --- | --- | --- | --- |
| AC-2.1 | Uusi käyttäjä: käsikirjoituksesta vientiin ilman ohjetta | Moderoitu kokeilu: 5 henkilöä, jotka eivät ole nähneet sovellusta; tehtävä "kirjoita 2 repliikkiä, toista, vie MP4" | ≥ 4/5 onnistuu ≤ 5 minuutissa ilman ohjetta | `docs/usability-trial.md` (luodaan) | Kyllä, osallistujat |
| AC-2.2 | Ei leikkautumista pienillä ikkunoilla | Ikkunatesti 1280x720 ja 1408x778 pt: kuvakaappaus, vientipainike näkyvissä ilman vieritystä | Näyttämö ≥ 800x450 pt tai ≥ 40 % ikkunan pinta-alasta; Vie video näkyvissä; 0 leikkautunutta kontrollia (AX-puun frame ikkunan sisällä) | ikkunatesti (drv) | Katselmus |
| AC-2.3 | Tekstikoko ja zoom | Zoom 90 %, 100 %, 150 %, 200 % | Ei leikkautumista, ei päällekkäisyyttä, kohdealueet ≥ 24 pt jokaisella zoomilla | ikkunatesti + AX-puutesti | Katselmus |
| AC-2.4 | Kaikki käyttäjälle näkyvät merkkijonot suomeksi | Testi käy accesskit-puun labelit ja help-tekstit läpi englanti-sanalistaa vasten; virheviestien käännöstaulukko | 0 englanninkielistä näkyvää merkkijonoa (poikkeuslista dokumentoitu: tuotenimet, tiedostopäätteet) | uusi merkkijonotesti | Kielentarkistus |
| AC-2.5 | Virheviestit suomeksi ja toimintaan ohjaavia | Käydään läpi kaikki UI:hin pääsevät typed-virheet | 100 % kuvattu käännöstaulukossa; jokainen kertoo mitä tapahtui ja mitä tehdä | UI-kerroksen käännöstesti | - |
| AC-2.6 | About, versio, virheraportti offline | Valikko Tietoja: versio, commit, lisenssit; "Tallenna virheraportti" kirjoittaa tiedoston, ei lähetä | Tiedosto syntyy; ei verkkopyyntöä; ei henkilötietoja polkuja lukuun ottamatta | uusi testi | - |
| AC-2.7 | Ensikäynnistyksen opastus | Käynnistys tyhjällä HOME:lla | Opastus näkyy kerran; ohitettavissa; palautettavissa Ohjeet-valikosta | ikkunatesti | Katselmus |
| AC-2.8 | Tallentamattomien muutosten suoja | Sulkeminen muutosten jälkeen | Tallenna-vaihtoehto olemassa ja toimii; Esc peruu | desktop-testi | - |

## Alue 3: Saavutettavuus

| Tunniste | Mitä tarkistetaan | Miten mitataan | Läpäisyraja | Omistaja | Ihminen |
| --- | --- | --- | --- | --- | --- |
| AC-3.1 | Tekstin kontrasti | Laskenta väri-vakioista kaikissa teemoissa (testi) | ≥ 4,5:1 tavalliselle tekstille, ≥ 3:1 suurelle tekstille | kontrastitesti (teema) | - |
| AC-3.2 | Ei-tekstimäisten reunojen kontrasti | Sama laskenta kenttien ja painikkeiden reunoille | ≥ 3:1 | kontrastitesti | - |
| AC-3.3 | Näppäimistökäyttö: kaikki toiminnot ilman hiirtä | accesskit-puutesti: jokainen painike/kenttä saavutettavissa Tab-järjestyksessä; ikkunatesti drv:llä | 100 % toiminnoista saavutettavissa; 0 näppäinloukkua (Tab kiertää takaisin alkuun ≤ 200 Tabilla) | uusi testi | Käsin: 30 min käyttö vain näppäimistöllä |
| AC-3.4 | Näkyvä kohdistus | Kuvakaappaus jokaisesta kohdistettavasta kontrollista | Kehys kontrasti ≥ 3:1 taustaan | ikkunatesti | Katselmus |
| AC-3.5 | AX-roolit | AX-puun tarkistus | Välilehdet Tab-rooli, valitsimet Radio, painikkeet Button, kaikilla nimi | AX-puutesti | VoiceOver |
| AC-3.6 | VoiceOver-ajo | `docs/voiceover-checklist.md` | Kaikki listan kohdat läpi | tarkistuslista | Kyllä, aina |
| AC-3.7 | Värisokeus: tila ei vain värillä | Machado-simulaatio (protan, deutan, tritan) ja koodikatselmus | Jokaisella värikoodatulla tilalla toinen kanava (muoto, teksti tai kuvio) | teematesti | Katselmus |
| AC-3.8 | Vähennetty liike | Asetus ja järjestelmän asetuksen noudatus | Animaatiot pois asetuksella | desktop-testi | - |

## Alue 4: Animaation syvyys

| Tunniste | Mitä tarkistetaan | Miten mitataan | Läpäisyraja | Omistaja | Ihminen |
| --- | --- | --- | --- | --- | --- |
| AC-4.1 | Vedettävän raajan vapautus kytketty kohtausarviointiin | Testi: vapautus, aikahyppy ja kaksi ajoa | Sama aika → sama pose (0 poikkeamaa); preview = vienti | motion-animation / motion-scene-testi | - |
| AC-4.2 | Jousen determinismi | Toistettu evaluointi, eri hyppyjärjestykset | Bittitarkka tulos 1 000 satunnaisella aikahypyllä | haara `fix/spring-determinism` (toinen agentti) | - |
| AC-4.3 | Easing-valinta | Käyttöliittymässä valittavissa; testi evaluoinnille | Vähintään lineaarinen, ease-in, ease-out, ease-in-out, pito; jokainen testattu | testi | Katselmus |
| AC-4.4 | Kopioi, liitä, nollaa pose | Ikkunatesti + yksikkötesti | Liittämisen jälkeen pose identtinen; kumoaminen palauttaa | testi | - |
| AC-4.5 | Leike: tallennus, toisto, uudelleenkäyttö | Tallenna leike, lataa uuteen projektiin, toista | Sama evaluointi molemmissa; leikkeen versio tallessa | motion-library-testi | - |
| AC-4.6 | Raidan piilotus ja lukitus | Ikkunatesti | Lukittu raita ei muutu muokkauksessa; piilotettu ei renderöidy | testi | - |
| AC-4.7 | Jalan lukitus (foot lock) | Mittaus: jalan pisteen liike kosketuksen aikana | ≤ 0,5 px/ruutu 1080p:ssä kosketusjaksolla | testi | Katselmus |
| AC-4.8 | Tapahtumaloki kumoamisen jälkeen | Tee, kumoa, tee uudelleen | Loki vastaa tilaa; toistettava | testi | - |
| AC-4.9 | Kaatumaton satunnaisfuzz | 1 000 satunnaista toimintoa (lisäys, poisto, siirto, kumoa, tallenna, lataa) kolmella siemenellä | 0 paniikkia, 0 virheellistä tallennetta; ajo ≤ 60 s | uusi fuzz-testi | - |

## Alue 5: Laajuus (Adobe-tiekartta 7-11)

Tutkimusdokumentti: `~/Desktop/Koeta-demo/tutkimus-character-animator-animate.md`
(paikallinen, ei Gitissä). Jokaiselle ominaisuudelle ensin suunnitelma `docs/`-tiedostoon.

| Tunniste | Mitä tarkistetaan | Miten mitataan | Läpäisyraja | Omistaja | Ihminen |
| --- | --- | --- | --- | --- | --- |
| AC-5.1 | Puheesta johdettu pään liike | Determinismitesti, sama WAV → sama liike; amplitudiraja | Liike ≤ määritelty kulma (esim. ±8°); 0 NaN | uusi testi | Katselmus |
| AC-5.2 | Kerrossyvyys ja kameraan kiinnitetyt kerrokset | Evaluointitesti kameran liikkeellä | Kiinnitetty kerros pysyy ruudulla ± 0,5 px | testi | - |
| AC-5.3 | Warp-mesh | Suunnitelma + pienin toteutus | Dokumentoitu; toteutus vain testein | docs | - |
| AC-5.4 | GIF-vienti | motion-export, ffmpeg-polun ja lisenssin tarkistus | Tiedosto avautuu, ruutumäärä = kesto × fps | motion-export-testi | Katselu |
| AC-5.5 | WebM-vienti | Sama | Tiedosto avautuu; ffprobe kesto-ero ≤ 1 ruutu | motion-export-testi | Katselu |
| AC-5.6 | Otot (takes) | Tallenna, vaihda, palauta | Otto säilyy tallennuksessa ja evaluoituu identtisesti | testi | - |

## Alue 6: Suorituskyky, vakaus ja julkaisu

| Tunniste | Mitä tarkistetaan | Miten mitataan | Läpäisyraja | Omistaja | Ihminen |
| --- | --- | --- | --- | --- | --- |
| AC-6.1 | Sama aika → sama kuva, preview vs. vienti | Renderöi 50 satunnaista aikaa molemmilla poluilla, vertaa RGBA-tavuja | 0 poikkeavaa pikseliä (bittitarkka) samalla laitteella | render-pariteettitesti | - |
| AC-6.2 | Vientiaikabudjetti | 1080p24 30 s kohtaus M1:llä | ≤ 3 × kohtauksen pituus (≤ 90 s) | `scripts/benchmark_animation_pipeline.py` | - |
| AC-6.3 | Muistinkäyttö | Huippu-RSS 1080p24 viennissä 60 s | ≤ 2 GiB; ei kasvua > 10 % kahden peräkkäisen viennin välillä | benchmark | - |
| AC-6.4 | Esikatselun sujuvuus | Toisto 60 s | ≥ 24 fps keskiarvo; p95 ruutuaika ≤ 50 ms | benchmark | Katselu |
| AC-6.5 | Täysi CI | `cargo fmt --all --check`, `cargo check --workspace`, `cargo clippy --workspace --all-targets`, `cargo test --workspace`, Python-testit | Kaikki vihreitä | CI | - |
| AC-6.6 | Allekirjoitus ja notarisointi | `codesign --verify --deep --strict`, `spctl -a -vv`, `xcrun stapler validate` | Kaikki läpi | julkaisulista | Kyllä (Developer ID) |
| AC-6.7 | Lisenssit ja GPL-lähdetarjous | `docs/release-license-report.md` | Kaikki tarjoukset ja tiedotteet paketissa | julkaisulista | Kyllä |
| AC-6.8 | v1.0.0-tagi | - | Vain käyttäjän nimenomaisella luvalla | - | Kyllä |

## Muutokset

Kriteerien lisäys tai raja-arvon muutto tehdään PR:nä; nykytila päivitetään
tiedostoon [professional-acceptance-status.md](professional-acceptance-status.md)
vasta, kun mittaus on ajettu.
