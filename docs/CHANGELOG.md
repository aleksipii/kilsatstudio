# Muutosloki

Koottu yhdistetyistä pull requesteista (`gh pr list --state merged`, PR #1–#293, 2026-10-15 ... 2026-12-25; kohdat #281–#293 lisätty 2026-12-26 `git log --merges`- ja `gh pr list` -tietojen perusteella).
Ryhmittely on alueittain; numero viittaa GitHub-PR:ään. Loki kertoo, mitä on yhdistetty, ei että se on
hyväksytty: laite-, mallilisenssi- ja taidehyväksynnät ovat erikseen ([release-checklist.md](release-checklist.md)).
`v1.0.0`-tagia ei ole luotu. Päivämäärät ovat yhdistämispäiviä.

## MotionScript, kääntäjä ja aikajana
- Versioitu kääntäjä, seq/par/stagger, tyypitetyt diagnostiikat (#105); EventLog (#106, #113); TrackSpec ja seek-ekvivalenssi (#107, #114).
- Uudelleenkäytettävät ja ehdolliset säännöt (#64); ScriptIntent (#134); jatkuvuusvaroitukset (#146); YAML-työkalut (#183).
- Tarinakäsikirjoitus ja Story studio (#141, #142); liikekomennot (#155); kamerakulmat (#156).
- Kontrolloitu englanti, V3-viipale (#250; ei vielä työpöydällä).
- Näytekello: yksi aika-näyte-sääntö (#271); jäsennyksen 1 MiB:n raja (#272).

## Hahmot, rigit ja animaatio
- Proseduraaliset rigit, ääriviivat ja pyöristetyt muodot (#18, #89); IK ja kiinnitykset (#117); jouset ja dangle (#115, #120, #211, #235).
- Luurankoeditori, leikekirjasto ja sekoitus (#30, #37, #38, #40, #41, #45, #57); mukautetut rigit, tekstuurit ja skinning (#50, #61, #67).
- Animaatioperiaatteet, easingit ja eleet (#151, #145, #164, #192, #237); hahmonrakentaja ja Hahmot v2 (#195, #205, #207).
- Paperileike-hahmot (#162); kolmen neljänneksen kuvat ja kulmat (#153, #159, #160); SVG-tuonti nukeksi (#221, #226).
- Näyttelijäprofiilit, tunteet ja käsimuodot (#167); IK-vedot (#210); swap-triggerit ja otot (#214, #218).

## Ääni, puhe ja huulisynkka
- Offline Kokoro-perusta, asennus ja CPU-testi (#2, #10, #21, #27, #87); paketoitu puhe ja FFmpeg (#163, #190).
- Huulisynkka: viseemit, mittaus ja kaikki nuket (#73, #79, #88, #147, #208, #212); mittaus oikeaa Kokoro-puhetta vastaan (#238).
- Äänidata ja miksaus: cue-raidat, mikseri, ducking (#63, #193); tekstitykset (#72, #78); suomalaiset hahmoäänet (#170).

## Renderöinti, kamera ja taide
- Yhteinen kohtauskoostaminen, maskit, GPU-polku ja pariteettimittaus (#31, #48, #49, #53, #54, #58, #60, #68); valot ja rekvisiitta (#75).
- Moniulotteinen parallaksi (#150); renderöintisopimus (#116); taustarakentaja (#194).
- Puhelimen ruutupaikat ja video (#130, #133, #137, #138, #139); esimerkkijakso The Live Demo (#135).

## Kirjasto ja maailmamoottori
- Ankkuroitu esinekirjasto (#131, #182); tikkuukkostudio ja kaupunki (#98, #99, #165); näyttämön kirjasto (#74).
- Maailmamoottori: suunnitelma (#252), agentit (#253), W1–W6 ja W8 integraatiolla (#254–#261, PR #255); renderöinti (#263); `Manifest.world` (#265); esimerkkipaketti (#267).
- Maailmamoottorin moduuleista suurin osa ei ole kytketty työpöytään ([status-audit-2026-12-23.md](status-audit-2026-12-23.md) kohta 2).

## Työpöytäsovellus ja käytettävyys
- Natiivi työtila, Inspector, aikajana, kumoa/tee uudelleen (#12–#20); aikajanan zoom ja monivalinta (#206).
- Yksinkertaistettu käyttöliittymä ja suomalainen opas (#93); onboarding (#246); Tietoja-ikkuna ja virheiden suomennos (#239, #244).
- Hukkaamaton työ: palautuskopio ja turvalliset tallennuskohteet (#198); Tallenna nimellä (#229); UX-aallot (#231, #233, #243, #245).
- Saavutettavuus: AccessKit, kontrasti, näppäimistö (#199, #201); QA-korjaukset (#197, #202–#204, #209, #215, #216, #220).
- Tarinan tuonti ja auto-ohjaus pois UI-säikeeltä (#273).

## Vienti
- PNG/MP4/SVG-sarjat ja sekvenssit (#11, #18, #28, #29, #33); virtaava Full HD -vienti (#181); ammattivienti OTIO/ProRes (#149).
- Storyboard ja animatic (#168); GIF ja WebM (#236, #240, #242).

## iPad
- Vaiheet 1–4: avaus ja toisto, kuvat ja ääni, käsikirjoituseditori ja MP4-vienti, kosketusaikajana (#174, #176, #180, #185); CI-käännös (#186).

## Julkaisu, CI ja repositorio
- Julkaisu 1.0.0 -paketti (#136); universaali Mac -sovellus (#173); julkaisuaukkojen sulkeminen (#188).
- macOS-esikatselupaketti ja CI-työnkulut (#8, #83, #92, #123, #131).
- Repon hygienia: `.gitignore` ja Dependabot (#270); riippuvuudet: `serde` 1.0.230 (#280).
- Dokumentit ja kirjanpito: tilakatsaus (#269), edistymismerkinnät (#274 ja aiemmat), arkkitehtuuri ja agentit (#100–#104, #111, #112).

## Päivitys: PR #275–#293 (2026-12-24 ... 2026-12-25)
- Käyttöliittymä: world-paneeli, vain valot, sää jätetty pois (#283); spring-editorin nimet (saavutettavuus) ja Cmd+Q/Dock-poistumisen tilan dokumentointi (#284).
- Luotettavuus: käyttäjän saavutettavissa olevien paniikkien poisto, erillinen "tukematon komento" -virhe ja tarinatyön peruutus työläisessä (#285).
- Vienti: kestoon skaalautuva koodauksen aikaraja ja FFmpegin edistymisen luku (#286).
- Työkaluketju: `rust-toolchain.toml` pinnaa 1.100.1 (#282) ja sen Apple-käännöskohteet (#291); clippy 1.101 -korjaus (#289).
- CI: tarpeettomien ja päällekkäisten macOS-ajojen karsinta, jaettu Rust-välimuisti ja CI-opas (#288).
- Riippuvuudet: actions/cache 6 (#275), setup-python 7 (#277), upload-artifact 7 (#278), svgtypes 0.16.2 (#279); lisenssien uudelleengenerointi serde 1.0.230:n jälkeen (#287); resvg-nousut ohitetaan Dependabotissa (#293). #276 (resvg 0.51.0) suljettiin yhdistämättä.
- Dokumentit: julkaisudokumenttien päivitys (#281) ja edistymiskirjanpito (#290, #292).
