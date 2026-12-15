# Animaation syvyys: tarkistetut puutteet (V2)

Tarkistettu koodista 2026-12-15 (origin/main ff5fe3b). Jousen determinismi on
toisen agentin haarassa `fix/spring-determinism`, eikä sitä käsitellä täällä.
Tila: TODETTU = luettu koodista; ei ajettu käyttöliittymässä.

| Kohta | Löydös | Tila | Toimenpide |
| --- | --- | --- | --- |
| Easing-valinta | Kirjasto ja DSL (`ActorEasing`) tukevat 8 muotoa. Avainruutueditorin pudotusvalikko tarjosi vain 3 (Tasainen, Pehmennetty, Pidä asento). | KORJATTU tässä PR:ssä: valikko tarjoaa nyt myös EaseIn/EaseOut/EaseInOut. `Back` ja `Bezier` vaativat parametrikentät ja jäävät vain käsikirjoitukseen. | Yksikkötesti valikon sisällöstä. Ei hand-run-ikkunatestiä. |
| Vedettävän raajan vapautus | `motion_animation::release_state` ja `ReleaseSample` ovat vain `motion-animation`-crate:n omien testien käytössä (`tests/spring.rs`); mikään `motion-scene`-, `motion-render`- tai `apps`-koodi ei kutsu niitä. | TODETTU: ei kytketty kohtausarviointiin. | Suunnitelma: tallenna vedon näytteet (aika, paikka) projektiin tapahtumaksi, evaluoi vapautus kohtauksen ajasta (`t - t_release`) analyyttisesti, jotta aikahyppy on pure function. Koskee jousen laskentaa, joten odottaa `fix/spring-determinism`-haaran yhdistämistä. |
| Kopioi / liitä / nollaa pose | Ei toteutusta: haku `copy_pose`/`paste_pose`/`reset_pose` ei löydä mitään. `reset` on vain muokkausluonnoksen palautus (`keyframe_editor`, `bone_editor`). | TODETTU: puuttuu. | Pieni toteutus: leikepöytärakenne `PoseClip` (nivelkulmat), liitä avainruutuna soittopäähän, nollaus lisää neutraalin avainruudun; kumoa-integraatio `edit_history`:n kautta. Vaatii UI-kytkennän (`main.rs`), joten odottaa. |
| Leikkeen tallennus/toisto/uudelleenkäyttö | Leikekirjasto (`clip_library.rs`, `motion-library`) on olemassa; kokonaisketjua (tallenna, lataa toiseen projektiin, sama evaluointi) ei ole mitattu. | EI TESTATTU. | Lisää integraatiotesti `motion-library`:iin. |
| Raidan piilotus / lukitus | Ei hakutuloksia `lock`/`mute`/`hidden` aikajanan koodissa (`timeline_edit.rs`, `xsheet_panel.rs`, `main.rs`). | TODETTU: puuttuu. | Mallimuutos (`track.locked`, `track.hidden` versioituun projektiin), evaluointi ohittaa piilotetun, muokkaus hylkää lukitun; UI `main.rs`:ssä. Odottaa. |
| Jalan lukitus | `rig_motion.rs` ja `acting.rs` sisältävät jalan asettelua (`FOOT_SPAN`, `SOLE_DEPTH`); kosketusjakson liikettä ei ole mitattu. | EI TESTATTU. | Mittaustesti AC-4.7:n mukaan. |
| Tapahtumaloki kumoamisen jälkeen | `edit_history.rs`/`project_history.rs` olemassa; lokin ja tilan yhtäpitävyyttä kumoamisen jälkeen ei ole testattu tässä. | EI TESTATTU. | Testi: tee, kumoa, tee uudelleen; vertaa tapahtumalokia. |
| Kaatumaton fuzz | Ei fuzz-/proptest-tiedostoja. | TODETTU: puuttuu. | Siemenpohjainen 1 000 toiminnon testi `edit_history`-rajapintaa vasten. |

Raportti ei väitä mitään korjatuksi lukuun ottamatta easing-valikkoa.
