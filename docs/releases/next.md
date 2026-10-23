# 다음 판에서 달라진 것

<!-- 출시 도구가 다음 출시 때 아래 목록을 docs/releases/vX.Y.Z.md 의 "## 이번 판에서 달라진 것

- 라벨의 문자 간격·요청 언어·글꼴 위치 계산을 반영하고, 작은 면과 구멍·극지 경계의 표시를 보정했습니다." 절로 옮기고 이 파일을 비운다.
     한 줄 = 쓰는 사람이 알아챌 변화 하나("- " 로 시작). **굵게** · `코드` 표시는 사이트에서 떼어 낸다.
     내부 호스트 · IP · 경로 · 계획 번호 · chore/docs/test 류는 적지 않는다(적어도 출시 도구가 뺀다). 비어 있으면 절을 넣지 않는다. -->

## 이번 판에서 달라진 것



- 극지·날짜변경선 부근의 지도 표시와 라벨 글꼴·커닝을 보정하고, 여러 레이어의 반투명 색 합성과 소수 간격 라벨의 충돌 판정을 개선했습니다.
- 반투명 면 경계와 원형 기호의 표시를 보정하고, 일반 선의 양 끝이 같은 위치일 때 닫힌 링으로 처리하던 문제를 수정했습니다.
- GeoTIFF·ArcGrid·WorldImage의 원본 셀 선택과 대체 글꼴·점 기호를 보정했습니다.
- 지도 좌표 축약과 선·면 경계·반투명 색상 계산을 보정하고, 큰 래스터 지도에서 타일 경계를 넘을 때 다른 원본 셀을 선택하던 문제를 수정했습니다.
- SLD 글꼴·라벨 위치·halo와 선 접합 방식을 반영하여 샘플 지도 표시를 개선했습니다.
- 색상표·투명색·이미지 재투영과 복합 스타일 처리를 개선하고, 복잡한 지도에서 불필요한 안티앨리어싱 계산으로 발생하던 렌더링 오류를 수정했습니다.

## What's new [en]

- Corrected label spacing, request language and glyph positioning, and improved rendering of small polygons, holes and polar boundaries.



- Corrected map display near the poles and dateline, label fonts and kerning, translucent layer compositing, and collision checks for labels separated by fractional pixels.
- Corrected translucent polygon edges and circular symbols, and fixed lines with coincident endpoints being treated as closed rings.
- Corrected source-cell selection for GeoTIFF, ArcGrid and WorldImage, fallback fonts and point symbols.

- Corrected map geometry generalization, line and polygon edges, and translucent color calculations; fixed raster reprojection selecting the wrong source cell across tile boundaries.
- Improved sample maps by honoring SLD fonts, label placement, halos and line joins.
- Improved color maps, transparent colors, image reprojection and compound styles, and fixed rendering errors caused by unnecessary antialiasing work on complex maps.

## What's new [ja]

- ラベルの文字間隔・リクエスト言語・字形位置を反映し、小さな面や穴、極地境界の表示を修正しました。



- 極域・日付変更線付近の地図表示、ラベルのフォントとカーニング、半透明レイヤーの合成、サブピクセル間隔のラベル衝突判定を改善しました。
- 半透明ポリゴンの境界と円形記号を補正し、始点と終点が同じ線を閉じたリングとして扱う問題を修正しました。
- GeoTIFF・ArcGrid・WorldImageの元セル選択、代替フォント、ポイント記号を補正しました。

- 地図形状の簡略化、線と面の境界、半透明色の計算を補正し、ラスター再投影でタイル境界を越えると別の元セルを選ぶ問題を修正しました。
- SLDのフォント、ラベル位置、ハロー、線の結合方式を反映し、サンプル地図の表示を改善しました。
- カラーマップ、透過色、画像の再投影、複合スタイルを改善し、複雑な地図で不要なアンチエイリアス計算によって発生する描画エラーを修正しました。

## What's new [zh]

- 修正了标签字距、请求语言和字形定位，并改善了小多边形、孔洞及极地边界的显示。



- 修正了极区和日期变更线附近的地图显示、标签字体和字距、半透明图层合成，以及具有小数像素间距的标签碰撞判定。
- 修正了半透明多边形边缘和圆形符号，并修复了将首尾重合的线误当作闭合环的问题。
- 修正了 GeoTIFF、ArcGrid、WorldImage 的原始像元选择、替代字体和点符号。

- 修正了地图几何简化、线面边缘和半透明颜色计算，并修复了栅格重投影跨越瓦片边界时选错原始像元的问题。
- 遵循 SLD 字体、标签位置、光晕和线连接样式，改进了示例地图显示。
- 改进了色带、透明色、影像重投影和复合样式，并修复了复杂地图中多余抗锯齿计算导致的渲染错误。

## What's new [zh-hant]

- 修正標籤字距、請求語言與字形定位，並改善小多邊形、孔洞及極地邊界的顯示。



- 修正極區與日期變更線附近的地圖顯示、標籤字型與字距、半透明圖層合成，以及具有小數像素間距的標籤碰撞判定。
- 修正半透明多邊形邊緣與圓形符號，並修復將首尾重合的線誤當成封閉環的問題。
- 修正了 GeoTIFF、ArcGrid、WorldImage 的原始像元選擇、替代字型與點符號。

- 修正地圖幾何簡化、線面邊緣與半透明色彩計算，並修復網格重新投影跨越圖磚邊界時選錯原始像元的問題。
- 依照 SLD 字型、標籤位置、光暈與線段接合樣式，改善範例地圖顯示。
- 改善色帶、透明色、影像重投影及複合樣式，並修正複雜地圖因多餘反鋸齒計算而發生的繪製錯誤。

## What's new [de]

- Beschriftungsabstände, Anfragesprache und Glyphenpositionen wurden korrigiert; kleine Polygone, Löcher und Polargrenzen werden genauer dargestellt.



- Kartendarstellung an Polen und Datumsgrenze, Beschriftungsschriften und Kerning, transparente Ebenenüberlagerung und Kollisionsprüfung bei Bruchteilen eines Pixels wurden korrigiert.
- Halbtransparente Polygonkanten und Kreissymbole korrigiert; Linien mit gleichen Endpunkten werden nicht mehr fälschlich als geschlossene Ringe behandelt.
- Quellzellenauswahl für GeoTIFF, ArcGrid und WorldImage sowie Ersatzschriften und Punktsymbole korrigiert.

- Geometrievereinfachung, Linien- und Polygonkanten sowie transparente Farben korrigiert; Raster-Neuprojektion wählt an Kachelgrenzen keine falschen Quellzellen mehr.
- Beispielkarten berücksichtigen jetzt SLD-Schriften, Beschriftungspositionen, Halos und Linienverbindungen.
- Farbtabellen, transparente Farben, Bildreprojektion und kombinierte Stile wurden verbessert. Unnötige Kantenglättungsberechnungen verursachen bei komplexen Karten keine Renderfehler mehr.

## What's new [es]

- Se corrigieron el espaciado de etiquetas, el idioma de la solicitud y la posición de los glifos, así como la representación de polígonos pequeños, huecos y límites polares.



- Se corrigieron los mapas cerca de los polos y la línea de cambio de fecha, las fuentes y el kerning de etiquetas, la composición de capas translúcidas y las colisiones entre etiquetas con separaciones fraccionarias.
- Corregidos los bordes de polígonos translúcidos y los símbolos circulares; las líneas con extremos coincidentes ya no se tratan como anillos cerrados.
- Corregida la selección de celdas de GeoTIFF, ArcGrid y WorldImage, las fuentes alternativas y los símbolos de punto.

- Corregidos la simplificación geométrica, los bordes y los colores translúcidos; la reproyección ráster ya no selecciona celdas de origen incorrectas al cruzar límites de teselas.
- Se mejoraron los mapas de ejemplo respetando las fuentes, la posición de etiquetas, los halos y las uniones de línea de SLD.
- Se mejoraron las tablas de color, los colores transparentes, la reproyección de imágenes y los estilos compuestos, y se corrigieron errores causados por cálculos de suavizado innecesarios en mapas complejos.

## What's new [fr]

- Correction de l’espacement des étiquettes, de la langue de la requête et du positionnement des glyphes, ainsi que du rendu des petits polygones, des trous et des limites polaires.



- Correction des cartes près des pôles et de la ligne de changement de date, des polices et du crénage, de la composition des couches translucides et des collisions entre étiquettes espacées de fractions de pixel.
- Correction des contours translucides et des symboles circulaires ; les lignes aux extrémités confondues ne sont plus traitées comme des anneaux fermés.
- Correction des cellules sources GeoTIFF, ArcGrid et WorldImage, des polices de remplacement et des symboles ponctuels.

- Correction de la simplification géométrique, des contours et des couleurs translucides ; la reprojection raster ne sélectionne plus de mauvaise cellule source aux limites des tuiles.
- Les cartes d’exemple respectent mieux les polices SLD, le placement des étiquettes, les halos et les jointures de lignes.
- Amélioration des palettes, des couleurs transparentes, de la reprojection des images et des styles composés, et correction des erreurs dues aux calculs de lissage inutiles sur les cartes complexes.

## What's new [it]

- Corretti la spaziatura delle etichette, la lingua della richiesta e il posizionamento dei glifi; migliorata la resa di piccoli poligoni, fori e confini polari.



- Corretta la visualizzazione delle mappe vicino ai poli e alla linea del cambio di data, i caratteri e la crenatura delle etichette, la composizione dei livelli traslucidi e i controlli delle collisioni con spazi frazionari.
- Corretti i bordi dei poligoni traslucidi e i simboli circolari; le linee con estremità coincidenti non vengono più trattate come anelli chiusi.
- Corretti la selezione delle celle GeoTIFF, ArcGrid e WorldImage, i caratteri sostitutivi e i simboli puntuali.

- Corretti generalizzazione geometrica, bordi e colori traslucidi; la riproiezione raster non seleziona più celle sorgente errate ai confini delle tessere.
- Migliorate le mappe di esempio rispettando font SLD, posizione delle etichette, aloni e giunzioni delle linee.
- Migliorati mappe colore, colori trasparenti, riproiezione delle immagini e stili composti; corretti gli errori dovuti a calcoli di antialiasing superflui nelle mappe complesse.

## What's new [pt]

- Corrigidos o espaçamento dos rótulos, o idioma da solicitação e o posicionamento dos glifos, além da renderização de pequenos polígonos, buracos e limites polares.



- Corrigidos os mapas perto dos polos e da linha de mudança de data, as fontes e o kerning dos rótulos, a composição de camadas translúcidas e as colisões entre rótulos com espaçamento fracionário.
- Corrigidas as bordas de polígonos translúcidos e os símbolos circulares; linhas com extremidades coincidentes não são mais tratadas como anéis fechados.
- Corrigidas a seleção de células GeoTIFF, ArcGrid e WorldImage, as fontes alternativas e os símbolos de ponto.

- Corrigidos a generalização geométrica, as bordas e as cores translúcidas; a reprojeção raster não seleciona mais células de origem incorretas nos limites dos mosaicos.
- Os mapas de exemplo respeitam as fontes SLD, a posição dos rótulos, os halos e as junções das linhas.
- Melhorados os mapas de cores, as cores transparentes, a reprojeção de imagens e os estilos compostos; corrigidos erros causados por cálculos desnecessários de suavização em mapas complexos.

## What's new [ru]

- Исправлены интервалы подписей, язык запроса и позиции глифов; улучшено отображение небольших полигонов, отверстий и полярных границ.



- Исправлены карты у полюсов и линии перемены дат, шрифты и кернинг подписей, наложение полупрозрачных слоёв и проверка пересечений подписей с дробными интервалами.
- Исправлены края полупрозрачных полигонов и круглые символы; линии с совпадающими концами больше не считаются замкнутыми кольцами.
- Исправлены выбор исходных ячеек GeoTIFF, ArcGrid и WorldImage, подстановка шрифтов и точечные символы.

- Исправлены упрощение геометрии, края линий и полигонов и расчёт полупрозрачных цветов; устранён неверный выбор исходной ячейки растра на границах тайлов.
- Улучшено отображение примеров карт: учитываются шрифты SLD, расположение подписей, ореолы и соединения линий.
- Улучшены цветовые карты, прозрачные цвета, перепроецирование изображений и составные стили. Исправлены ошибки от лишних вычислений сглаживания на сложных картах.

## What's new [nl]

- Labelafstand, aanvraagtaal en glyphposities zijn gecorrigeerd; kleine polygonen, gaten en poolgrenzen worden nauwkeuriger weergegeven.



- Kaartweergave bij de polen en de datumgrens, lettertypen en kerning van labels, het mengen van doorschijnende lagen en botsingscontroles bij fracties van pixels zijn verbeterd.
- Halftransparante polygoonranden en cirkelsymbolen gecorrigeerd; lijnen met samenvallende eindpunten worden niet meer als gesloten ringen behandeld.
- Broncelselectie voor GeoTIFF, ArcGrid en WorldImage, vervangende lettertypen en puntsymbolen gecorrigeerd.

- Geometriegeneralisatie, lijn- en polygoonranden en doorschijnende kleuren gecorrigeerd; rasterherprojectie kiest bij tegelgrenzen geen verkeerde broncellen meer.
- Voorbeeldkaarten houden nu rekening met SLD-lettertypen, labelplaatsing, halo’s en lijnverbindingen.
- Kleurkaarten, transparante kleuren, beeldherprojectie en samengestelde stijlen zijn verbeterd. Onnodige anti-aliasberekeningen veroorzaken geen renderfouten meer bij complexe kaarten.

## What's new [pl]

- Poprawiono odstępy etykiet, język żądania i pozycjonowanie glifów oraz wyświetlanie małych wielokątów, otworów i granic polarnych.



- Poprawiono mapy w pobliżu biegunów i linii zmiany daty, czcionki i kerning etykiet, nakładanie półprzezroczystych warstw oraz wykrywanie kolizji etykiet z odstępami ułamkowymi.
- Poprawiono krawędzie półprzezroczystych wielokątów i okrągłe symbole; linie o pokrywających się końcach nie są już traktowane jak zamknięte pierścienie.
- Poprawiono wybór komórek źródłowych GeoTIFF, ArcGrid i WorldImage, czcionki zastępcze i symbole punktowe.

- Poprawiono generalizację geometrii, krawędzie i kolory półprzezroczyste oraz błędny wybór komórek źródłowych podczas reprojekcji rastra na granicach kafli.
- Poprawiono mapy przykładowe, uwzględniając czcionki SLD, położenie etykiet, obwódki i łączenia linii.
- Ulepszono mapy kolorów, kolory przezroczyste, reprojekcję obrazów i style złożone. Naprawiono błędy powodowane zbędnymi obliczeniami wygładzania na złożonych mapach.

## What's new [uk]

- Виправлено інтервали підписів, мову запиту й позиції гліфів; поліпшено відображення малих полігонів, отворів і полярних меж.



- Виправлено карти біля полюсів і лінії зміни дат, шрифти та кернінг підписів, накладання напівпрозорих шарів і перевірку перетинів підписів із дробовими інтервалами.
- Виправлено краї напівпрозорих полігонів і круглі символи; лінії зі збіжними кінцями більше не вважаються замкненими кільцями.
- Виправлено вибір вихідних комірок GeoTIFF, ArcGrid і WorldImage, підстановку шрифтів і точкові символи.

- Виправлено спрощення геометрії, краї ліній і полігонів та напівпрозорі кольори; усунено вибір хибної вихідної комірки растра на межах тайлів.
- Покращено відображення прикладів карт: враховано шрифти SLD, розташування підписів, ореоли та з’єднання ліній.
- Покращено колірні карти, прозорі кольори, перепроєктування зображень і складені стилі. Виправлено помилки через зайві обчислення згладжування на складних картах.

## What's new [tr]

- Etiket aralığı, istek dili ve glif konumlandırması düzeltildi; küçük çokgenler, delikler ve kutup sınırlarının çizimi iyileştirildi.



- Kutuplar ve tarih değiştirme çizgisi yakınındaki harita görünümü, etiket yazı tipleri ve karakter aralıkları, yarı saydam katman birleştirme ve kesirli piksel aralıklarındaki etiket çakışmaları düzeltildi.
- Yarı saydam çokgen kenarları ve dairesel simgeler düzeltildi; uçları çakışan çizgilerin kapalı halka sayılması giderildi.
- GeoTIFF, ArcGrid ve WorldImage kaynak hücre seçimi, yedek yazı tipleri ve nokta sembolleri düzeltildi.

- Geometri genelleştirmesi, çizgi ve poligon kenarları ile yarı saydam renk hesapları düzeltildi; raster yeniden izdüşümünde karo sınırlarında yanlış kaynak hücre seçimi giderildi.
- SLD yazı tipleri, etiket yerleşimi, haleler ve çizgi birleşimleri uygulanarak örnek haritalar iyileştirildi.
- Renk haritaları, saydam renkler, görüntü yeniden izdüşümü ve birleşik stiller iyileştirildi; karmaşık haritalarda gereksiz kenar yumuşatma hesaplarının yol açtığı çizim hataları giderildi.

## What's new [cs]

- Opraveny rozestupy popisků, jazyk požadavku a pozice glyfů; vylepšeno vykreslování malých polygonů, otvorů a polárních hranic.



- Opraveno zobrazení map u pólů a datové hranice, písma a kerning popisků, skládání průsvitných vrstev a kontroly kolizí popisků s necelými rozestupy pixelů.
- Opraveny hrany průsvitných polygonů a kruhové symboly; čáry se shodnými koncovými body se již nepovažují za uzavřené prstence.
- Opraven výběr zdrojových buněk GeoTIFF, ArcGrid a WorldImage, náhradní písma a bodové symboly.

- Opravena generalizace geometrie, hrany a poloprůhledné barvy i chybný výběr zdrojových buněk při reprojekci rastru na hranicích dlaždic.
- Ukázkové mapy nyní zohledňují písma SLD, umístění popisků, jejich obrysy a spojení čar.
- Vylepšeny barevné mapy, průhledné barvy, převod projekce obrázků a složené styly. Opraveny chyby způsobené zbytečnými výpočty vyhlazování u složitých map.

## What's new [sv]

- Korrigerade etikettavstånd, begärans språk och glyfplacering samt visningen av små polygoner, hål och polargränser.



- Kartvisning vid polerna och datumgränsen, etikettfonter och kerning, blandning av halvgenomskinliga lager och kollisionskontroller vid delar av pixlar har förbättrats.
- Korrigerat halvtransparenta polygonkanter och cirkelsymboler; linjer med sammanfallande ändpunkter behandlas inte längre som slutna ringar.
- Korrigerade källcellsval för GeoTIFF, ArcGrid och WorldImage, reservteckensnitt och punktsymboler.

- Korrigerade geometrigeneralisering, linje- och polygonkanter samt halvgenomskinliga färger; rasteromprojektering väljer inte längre fel källcell vid rutgränser.
- Exempelkartor har förbättrats med stöd för SLD-teckensnitt, etikettplacering, glorior och linjefogar.
- Förbättrade färgkartor, transparenta färger, omprojicering av bilder och sammansatta stilar. Renderingsfel från onödiga kantutjämningsberäkningar på komplexa kartor har åtgärdats.

## What's new [da]

- Rettede etiketafstand, forespørgselssprog og glyfplacering samt visningen af små polygoner, huller og polargrænser.



- Kortvisning ved polerne og datolinjen, etiketskrifttyper og knibning, blanding af halvgennemsigtige lag og kollisionskontrol ved brøkdele af pixels er forbedret.
- Rettet halvgennemsigtige polygonkanter og cirkelsymboler; linjer med sammenfaldende endepunkter behandles ikke længere som lukkede ringe.
- Rettet kildecellevalg for GeoTIFF, ArcGrid og WorldImage, erstatningsskrifter og punktsymboler.

- Rettet geometrigeneralisering, linje- og polygonkanter og halvgennemsigtige farver samt forkert valg af kildeceller ved flisegrænser under rasteromprojektion.
- Eksempelkort respekterer nu SLD-skrifttyper, etiketplacering, haloer og linjesamlinger.
- Forbedrede farvekort, gennemsigtige farver, billedomprojektion og sammensatte typografier. Rettede fejl fra unødvendige antialiasberegninger på komplekse kort.

## What's new [nb]

- Rettet etikettavstand, forespørselsspråk og glyfplassering samt visning av små polygoner, hull og polargrenser.



- Kartvisning ved polene og datolinjen, etikettskrifter og kerning, blanding av halvgjennomsiktige lag og kollisjonskontroll ved brøkdeler av piksler er forbedret.
- Rettet halvtransparente polygonkanter og sirkelsymboler; linjer med sammenfallende endepunkter behandles ikke lenger som lukkede ringer.
- Rettet kildecellevalg for GeoTIFF, ArcGrid og WorldImage, reserveskrifter og punktsymboler.

- Rettet geometrigeneralisering, linje- og polygonkanter og halvtransparente farger samt feil valg av kildeceller ved flisgrenser under rasterreprojeksjon.
- Eksempelkart tar nå hensyn til SLD-skrifter, etikettplassering, haloer og linjeskjøter.
- Forbedret fargekart, gjennomsiktige farger, bildeomprojisering og sammensatte stiler. Rettet tegnefeil fra unødvendige kantutjevningsberegninger på komplekse kart.

## What's new [fi]

- Korjattu nimikkeiden välit, pyynnön kieli ja merkkien sijoittelu sekä pienten monikulmioiden, reikien ja napa-alueiden rajojen piirto.



- Korjattu karttoja napojen ja päivämäärärajan lähellä, nimikkeiden fontteja ja välistystä, läpikuultavien tasojen yhdistämistä sekä nimikkeiden törmäystarkistuksia pikselin murto-osien väleissä.
- Korjattu läpikuultavien monikulmioiden reunat ja ympyräsymbolit; samoihin pisteisiin päättyviä viivoja ei enää käsitellä suljettuina renkaina.
- Korjattu GeoTIFF-, ArcGrid- ja WorldImage-lähdesolujen valinta, varafontit ja pistesymbolit.

- Korjattu geometrian yleistys, viiva- ja monikulmioreunat ja läpikuultavat värit sekä väärän lähdesolun valinta rasterin uudelleenprojisoinnissa laattarajoilla.
- Esimerkkikartat huomioivat nyt SLD-fontit, tekstien sijoittelun, reunukset ja viivojen liitokset.
- Parannettu värikarttoja, läpinäkyviä värejä, kuvien uudelleenprojisointia ja yhdistelmätyylejä. Korjattu monimutkaisten karttojen tarpeettomasta reunojenpehmennyslaskennasta aiheutuvia piirtohäiriöitä.

## What's new [hu]

- Javítottuk a címkék térközét, a kérés nyelvét és a karakterek elhelyezését, valamint a kis sokszögek, lyukak és sarki határok megjelenítését.



- Javult a térkép a sarkok és a dátumválasztó vonal közelében, a feliratok betűtípusa és alávágása, az áttetsző rétegek keverése és a törtpixeles távolságú feliratok ütközésvizsgálata.
- Javítottuk az áttetsző poligonok széleit és a körszimbólumokat; az egybeeső végpontú vonalakat már nem kezeljük zárt gyűrűként.
- Javítottuk a GeoTIFF, ArcGrid és WorldImage forráscellák kiválasztását, a helyettesítő betűtípusokat és a pontjeleket.

- Javítottuk a geometria általánosítását, a vonal- és poligonéleket, az áttetsző színeket, valamint a raszter újravetítésekor a csempehatárokon hibásan kiválasztott forráscellákat.
- A mintatérképek most figyelembe veszik az SLD-betűtípusokat, a címkék elhelyezését, a körvonalakat és a vonalcsatlakozásokat.
- Javultak a színtérképek, az átlátszó színek, a képek újravetítése és az összetett stílusok. Javítva az összetett térképek felesleges élsimítási számításokból eredő megjelenítési hibái.

## What's new [ro]

- Au fost corectate spațierea etichetelor, limba cererii și poziționarea glifelor, precum și afișarea poligoanelor mici, a golurilor și a limitelor polare.



- Au fost corectate hărțile din apropierea polilor și a liniei de schimbare a datei, fonturile și spațierea etichetelor, compunerea straturilor translucide și coliziunile etichetelor cu distanțe fracționare.
- Am corectat marginile poligoanelor translucide și simbolurile circulare; liniile cu capete coincidente nu mai sunt tratate ca inele închise.
- Am corectat selectarea celulelor sursă GeoTIFF, ArcGrid și WorldImage, fonturile de rezervă și simbolurile punctuale.

- Am corectat generalizarea geometriei, marginile și culorile translucide, precum și selectarea greșită a celulelor sursă la limitele dalelor în reproiecția raster.
- Hărțile demonstrative respectă acum fonturile SLD, poziția etichetelor, halourile și îmbinările liniilor.
- Au fost îmbunătățite hărțile de culori, culorile transparente, reproiectarea imaginilor și stilurile compuse. Au fost corectate erorile cauzate de calcule inutile de antialiasing pe hărți complexe.

## What's new [el]

- Διορθώθηκαν τα διαστήματα ετικετών, η γλώσσα αιτήματος και οι θέσεις χαρακτήρων, καθώς και η απόδοση μικρών πολυγώνων, οπών και πολικών ορίων.



- Διορθώθηκαν οι χάρτες κοντά στους πόλους και στη γραμμή αλλαγής ημερομηνίας, οι γραμματοσειρές και το διάστιχο χαρακτήρων των ετικετών, η σύνθεση ημιδιαφανών επιπέδων και οι συγκρούσεις ετικετών με κλασματικά κενά pixel.
- Διορθώθηκαν τα όρια ημιδιαφανών πολυγώνων και τα κυκλικά σύμβολα· οι γραμμές με κοινά άκρα δεν θεωρούνται πλέον κλειστοί δακτύλιοι.
- Διορθώθηκαν η επιλογή κελιών GeoTIFF, ArcGrid και WorldImage, οι εναλλακτικές γραμματοσειρές και τα σύμβολα σημείων.

- Διορθώθηκαν η γενίκευση γεωμετρίας, οι ακμές και τα ημιδιαφανή χρώματα, καθώς και η λανθασμένη επιλογή αρχικού κελιού στα όρια πλακιδίων κατά την επαναπροβολή raster.
- Βελτιώθηκαν οι χάρτες δειγμάτων με εφαρμογή γραμματοσειρών SLD, θέσεων ετικετών, περιγραμμάτων και ενώσεων γραμμών.
- Βελτιώθηκαν οι χρωματικοί χάρτες, τα διαφανή χρώματα, η επαναπροβολή εικόνων και τα σύνθετα στυλ. Διορθώθηκαν σφάλματα από περιττούς υπολογισμούς εξομάλυνσης σε σύνθετους χάρτες.

## What's new [vi]

- Đã sửa khoảng cách nhãn, ngôn ngữ yêu cầu và vị trí ký tự, đồng thời cải thiện hiển thị đa giác nhỏ, lỗ và ranh giới vùng cực.



- Đã sửa hiển thị bản đồ gần các cực và đường đổi ngày, phông chữ và giãn cách ký tự của nhãn, phối lớp bán trong suốt và kiểm tra va chạm giữa các nhãn có khoảng cách dưới một điểm ảnh.
- Đã sửa đường biên đa giác bán trong suốt và ký hiệu tròn; các đường có hai đầu trùng nhau không còn bị coi là vòng khép kín.
- Đã sửa cách chọn ô nguồn GeoTIFF, ArcGrid và WorldImage, phông thay thế và ký hiệu điểm.

- Đã sửa khái quát hóa hình học, cạnh đường và đa giác, màu bán trong suốt và lỗi chọn ô nguồn sai khi tái chiếu raster qua ranh giới ô bản đồ.
- Cải thiện bản đồ mẫu bằng cách áp dụng phông chữ SLD, vị trí nhãn, quầng sáng và kiểu nối đường.
- Cải thiện bảng màu, màu trong suốt, phép chiếu lại ảnh và kiểu kết hợp; sửa lỗi hiển thị do tính toán khử răng cưa không cần thiết trên bản đồ phức tạp.

## What's new [id]

- Memperbaiki jarak label, bahasa permintaan dan posisi glif, serta tampilan poligon kecil, lubang dan batas kutub.



- Memperbaiki tampilan peta dekat kutub dan garis tanggal, font dan kerning label, penggabungan lapisan transparan, serta pemeriksaan benturan label dengan jarak pecahan piksel.
- Memperbaiki tepi poligon semitransparan dan simbol lingkaran; garis dengan titik ujung berimpit tidak lagi dianggap sebagai cincin tertutup.
- Memperbaiki pemilihan sel sumber GeoTIFF, ArcGrid dan WorldImage, font pengganti, serta simbol titik.

- Memperbaiki generalisasi geometri, tepi garis dan poligon, warna tembus cahaya, serta pemilihan sel sumber yang salah pada batas ubin saat reproyeksi raster.
- Peta contoh ditingkatkan dengan mengikuti font SLD, penempatan label, halo, dan sambungan garis.
- Meningkatkan peta warna, warna transparan, proyeksi ulang gambar dan gaya gabungan, serta memperbaiki kesalahan akibat perhitungan antialiasing yang tidak diperlukan pada peta kompleks.
