# Novetats

## 0.7.6.8

- Targetes GTX 9 i 10: de nit, els llums travessen molt menys les parets. Experimental.
- Les partides desades conserven les tres versions anteriors a la més nova, de manera que una partida malmesa pot tornar a una d'anterior.
- Nous límits de fotogrames per segon: 45 i 50.
- Targetes NVIDIA: el joc demana una sola vegada permís a Windows per ajustar una opció del controlador que necessita; si dius que no, no ho tornarà a demanar.
- Una ordre nova, vodka report, aplega en un fitxer el que cal per demanar ajuda, i els informes d'error ara diuen la versió i la targeta gràfica.

## 0.7.6.7

- Si has passat d'una GTX 9 o 10 a una targeta més nova: el pedaç antic de la GTX 10 que quedava a la carpeta ara s'ignora, amb la seva configuració, en lloc d'alentir o espatllar la targeta nova. El registre ho diu; pots esborrar d3d12.dll i la carpeta meshemu. Experimental.

## 0.7.6.6

- Targetes GTX 9 i 10: la sorra torna a veure's de prop. Experimental.

## 0.7.6.5

- Escalat FSR: s'han acabat els fotogrames que de sobte es veuen massa clars.

## 0.7.6.4

- Menys estrebades petites quan el joc mou dades a la targeta gràfica. Experimental.

## 0.7.6.3

- Menys aturades curtes en escenes carregades. Experimental.

## 0.7.6.2

- Una xarxa de seguretat contra una causa de tancament en entrar al món: el joc anota el problema al registre i continua en lloc de tancar-se. Experimental.

## 0.7.6.1

- Basat en VODKA 0.7.6: conducció ràpida més fluida amb menys textures tardanes, menys bloquejos a GeForce quan apareix un efecte nou, ajustos d'imatge HDR i avisos de rendiment a la pantalla (F11). Es mantenen les decisions pròpies d'aquesta versió. Experimental.
- Targetes amb menys de 12 GB de memòria de vídeo: l'escalat Auto ara renderitza més nítid (Qualitat) i per tant va més lent. Per a la velocitat d'abans, tria Rendiment als ajustos d'escalat.

## 0.7.5.1

- Basat en VODKA 0.7.5: les seves correccions i millores de velocitat, sense les parts que hi trencaven miralls, ombres i sessions llargues. Encara experimental.
- Sessions llargues: el joc ja no va a batzegades després de 15 a 30 minuts quan la memòria de vídeo és plena.

## 0.7.3.16

- Processadors amb nuclis ràpids i lents: el so va pels ràpids, perquè cruixi menys. Experimental.

## 0.7.3.15

- Teclat: el clàxon també funciona a les escenes de cotxe guionitzades.

## 0.7.3.14

- Pantalles amples: la interfície en pantalla manté la mida correcta a cada inici, no només a la majoria.

## 0.7.3.13

- Radeon i Intel Arc: es corregeixen els quadrats negres a la llum del sol. A GeForce no canvia res. Experimental.

## 0.7.3.12

- Alt+Retorn entre finestra i pantalla completa es recupera quan la imatge falla, i Vista + Menú alhora en un comandament obren el menú d'ajustos (F10). Experimental.

## 0.7.3.11

- Teclat i ratolí: al gimnàs, aixecar peses respon als clics de seguida.

## 0.7.3.10

- Els reflexos a terra i a les finestres ja no deixen rastre ni es veuen dobles.

## 0.7.3.9

- El so i la gestió de la memòria fan servir menys el processador. El so en si no canvia.

## 0.7.3.8

- Quan el joc s'atura perquè un dels seus fitxers està malmès o incomplet, el registre ara diu quin fitxer cal tornar a copiar.

## 0.7.3.7

- La pluja que cau torna a veure's on faltava.

## 0.7.3.6

- GeForce GTX 9 i 10: es corregeixen la llum que parpelleja i les cares negres.

## 0.7.3.5

- Conducció més fluida als carrers concorreguts: el joc ja no fa la mateixa feina dues vegades.
- Menys feina per al processador, cosa que ajuda els PC antics o més lents.

## 0.7.3.4

- Primera compatibilitat amb les targetes Intel Arc B570 i B580. Encara experimental.

## 0.7.3.3

- Radeon RX 7000 i 9000: es corregeixen bloquejos del joc.
- Radeon RX 9000: es corregeixen colors estranys a la llum i al fum.
- La memòria de vídeo s'allibera abans, per a sessions llargues més fluides.

## 0.7.3.2

- GeForce RTX 40: es corregeixen els quadrats negres a la imatge.
- Es corregeixen les estrebades que van arribar amb VODKA 0.7.3.
- GeForce GTX 9 i 10: es corregeix la llum incorrecta al voltant dels llums.

## 0.7.3.1

- El joc tria una configuració adequada per a la teva targeta gràfica.
- DLSS, FSR i XeSS es baixen per a tu si la teva targeta els pot fer servir.
