# 다음 판에서 달라진 것

<!-- 출시 도구가 다음 출시 때 아래 목록을 docs/releases/vX.Y.Z.md 의 "## 이번 판에서 달라진 것" 절로 옮기고 이 파일을 비운다.
     한 줄 = 쓰는 사람이 알아챌 변화 하나("- " 로 시작). **굵게** · `코드` 표시는 사이트에서 떼어 낸다.
     내부 호스트 · IP · 경로 · 계획 번호 · chore/docs/test 류는 적지 않는다(적어도 출시 도구가 뺀다). 비어 있으면 절을 넣지 않는다. -->
- 범례의 기호·제목·글꼴 배치와 래스터 색상표를 개선했습니다. 연결·스타일을 바꾸면 이전 범례를 제외하고, 불러오기 실패 후 다시 시도할 수 있습니다.
- GeoServer의 첫 스타일 미리보기와 접두사가 있는 SLD 원문 처리를 개선했습니다.

## 이번 판에서 달라진 것

- WMS 지도·속성 조회·범례에서 기본 워크스페이스와 전역 스타일을 고려해 스타일 이름을 해석하도록 개선했습니다.
- 지도 미리보기에 «레이어 범위로» 이동을 추가해 해당 데이터 위치를 바로 볼 수 있습니다.

## What's new [en]

- WMS maps, feature information and legends now resolve style names consistently using the default workspace and global styles.
- Map preview now offers Zoom to layer extent to show the selected data location.
- Legend symbols, titles, font layout and raster color maps have been improved. Connection and style changes discard stale legends, and failed legends can be retried.
- Improved the first style preview with GeoServer and support for namespace-prefixed SLD documents.

## What's new [ja]

- WMSの地図・地物情報・凡例で、既定のワークスペースとグローバルスタイルを考慮してスタイル名を解決するよう改善しました。
- 地図プレビューに「レイヤー範囲へ」を追加し、選択したデータの位置をすぐ表示できます。
- 凡例の記号・タイトル・文字配置とラスターのカラーマップを改善しました。接続やスタイルを切り替えると古い凡例を除外し、読み込み失敗後に再試行できます。
- GeoServerでの初回スタイルプレビューと、名前空間の接頭辞を含むSLD原文の処理を改善しました。

## What's new [zh]

- WMS地图、要素查询和图例现在会结合默认工作区及全局样式解析样式名称。
- 地图预览新增缩放至图层范围，可直接查看所选数据的位置。
- 改进了图例符号、标题、字体布局和栅格色带。切换连接或样式时会排除旧图例，加载失败后可重试。
- 改进了GeoServer首次样式预览及带命名空间前缀的SLD原文处理。

## What's new [zh-hant]

- WMS地圖、圖徵查詢和圖例現在會結合預設工作區及全域樣式解析樣式名稱。
- 地圖預覽新增縮放至圖層範圍，可直接查看所選資料的位置。
- 改善圖例符號、標題、字型配置與網格色帶。切換連線或樣式時會排除舊圖例，載入失敗後可重試。
- 改善GeoServer首次樣式預覽及含命名空間前綴的SLD原文處理。

## What's new [de]

- WMS-Karten, Objektabfragen und Legenden lösen Stilnamen nun einheitlich anhand des Standardarbeitsbereichs und globaler Stile auf.
- Die Kartenvorschau bietet nun einen Zoom auf die Ebenenausdehnung.
- Legendensymbole, Titel, Schriftanordnung und Rasterfarbskalen wurden verbessert. Beim Wechsel von Verbindung oder Stil werden veraltete Legenden verworfen; fehlgeschlagene Abrufe lassen sich wiederholen.
- Die erste Stilvorschau mit GeoServer und die Verarbeitung von SLD-Dokumenten mit Namensraumpräfix wurden verbessert.

## What's new [es]

- Los mapas WMS, las consultas de entidades y las leyendas resuelven los nombres de estilo usando el espacio de trabajo predeterminado y los estilos globales.
- La vista previa permite acercarse a la extensión de la capa para ver los datos seleccionados.
- Se mejoraron los símbolos, títulos, tipografía y mapas de color ráster de las leyendas. Al cambiar de conexión o estilo se descartan las leyendas anteriores y las cargas fallidas se pueden reintentar.
- Se mejoraron la primera vista previa de estilos con GeoServer y el procesamiento de documentos SLD con prefijos de espacio de nombres.

## What's new [fr]

- Les cartes WMS, les informations des entités et les légendes résolvent les noms de style en tenant compte de l’espace de travail par défaut et des styles globaux.
- L’aperçu permet désormais de zoomer sur l’étendue de la couche sélectionnée.
- Les symboles, titres, polices et palettes raster des légendes ont été améliorés. Les changements de connexion ou de style écartent les anciennes légendes et les chargements échoués peuvent être relancés.
- La première prévisualisation de style avec GeoServer et le traitement des documents SLD avec préfixes d’espace de noms ont été améliorés.

## What's new [it]

- Mappe WMS, informazioni sugli elementi e legende risolvono i nomi degli stili usando l’area di lavoro predefinita e gli stili globali.
- L’anteprima consente ora di zoomare sull’estensione del livello selezionato.
- Migliorati simboli, titoli, disposizione del testo e mappe colore raster delle legende. Cambiando connessione o stile vengono scartate le legende obsolete ed è possibile riprovare i caricamenti non riusciti.
- Migliorate la prima anteprima degli stili con GeoServer e la gestione dei documenti SLD con prefissi di namespace.

## What's new [pt]

- Mapas WMS, consultas de feições e legendas resolvem nomes de estilos considerando o espaço de trabalho padrão e os estilos globais.
- A prévia agora permite ampliar para a extensão da camada selecionada.
- Os símbolos, títulos, disposição do texto e mapas de cores raster das legendas foram melhorados. Alterar a ligação ou o estilo descarta legendas antigas e permite repetir carregamentos falhados.
- Melhoradas a primeira pré-visualização de estilos com GeoServer e a leitura de documentos SLD com prefixos de espaço de nomes.

## What's new [ru]

- Карты WMS, сведения об объектах и легенды теперь разрешают имена стилей с учётом рабочей области по умолчанию и глобальных стилей.
- В предпросмотре карты можно перейти к границам выбранного слоя.
- Улучшены символы, заголовки, размещение текста и растровые цветовые шкалы легенд. При смене подключения или стиля устаревшие легенды исключаются; неудачную загрузку можно повторить.
- Улучшены первый предпросмотр стиля с GeoServer и обработка документов SLD с префиксами пространств имён.

## What's new [nl]

- WMS-kaarten, objectinformatie en legenda’s herkennen stijlnamen nu op basis van de standaardwerkruimte en globale stijlen.
- Het kaartvoorbeeld kan nu inzoomen op de omvang van de geselecteerde laag.
- Symbolen, titels, tekstopmaak en rasterkleurkaarten van legenda’s zijn verbeterd. Bij een andere verbinding of stijl worden oude legenda’s verwijderd en mislukte aanvragen kunnen opnieuw worden geprobeerd.
- De eerste stijlvoorvertoning met GeoServer en de verwerking van SLD-documenten met naamruimtevoorvoegsels zijn verbeterd.

## What's new [pl]

- Mapy WMS, informacje o obiektach i legendy rozpoznają nazwy stylów z uwzględnieniem domyślnego obszaru roboczego i stylów globalnych.
- Podgląd mapy umożliwia teraz przybliżenie do zasięgu wybranej warstwy.
- Poprawiono symbole, tytuły, układ tekstu i rastrowe skale kolorów legend. Zmiana połączenia lub stylu odrzuca nieaktualne legendy, a nieudane ładowanie można ponowić.
- Poprawiono pierwszy podgląd stylu z GeoServer oraz obsługę dokumentów SLD z prefiksami przestrzeni nazw.

## What's new [uk]

- Карти WMS, відомості про об’єкти та легенди тепер визначають імена стилів з урахуванням типової робочої області й глобальних стилів.
- У попередньому перегляді можна перейти до меж вибраного шару.
- Поліпшено символи, заголовки, розміщення тексту та растрові колірні шкали легенд. Зміна підключення або стилю відкидає застарілі легенди; невдале завантаження можна повторити.
- Поліпшено перший перегляд стилю з GeoServer та обробку документів SLD із префіксами просторів імен.

## What's new [tr]

- WMS haritaları, öznitelik sorguları ve lejantlar artık stil adlarını varsayılan çalışma alanını ve genel stilleri dikkate alarak çözümler.
- Harita önizlemesine seçili katmanın kapsamına yakınlaştırma eklendi.
- Lejant simgeleri, başlıkları, yazı düzeni ve raster renk haritaları iyileştirildi. Bağlantı veya stil değiştiğinde eski lejantlar elenir ve başarısız yüklemeler yeniden denenebilir.
- GeoServer ile ilk stil önizlemesi ve ad alanı önekli SLD belgelerinin işlenmesi iyileştirildi.

## What's new [cs]

- Mapy WMS, informace o prvcích a legendy nyní rozpoznávají názvy stylů podle výchozího pracovního prostoru a globálních stylů.
- Náhled mapy nyní umožňuje přiblížení na rozsah vybrané vrstvy.
- Byly vylepšeny symboly, názvy, rozložení textu a rastrové barevné škály legend. Při změně připojení nebo stylu se zastaralé legendy zahodí a neúspěšné načtení lze opakovat.
- Byl vylepšen první náhled stylu s GeoServer a zpracování dokumentů SLD s předponami jmenných prostorů.

## What's new [sv]

- WMS-kartor, objektinformation och teckenförklaringar tolkar nu stilnamn utifrån standardarbetsytan och globala stilar.
- Kartförhandsvisningen kan nu zooma till det valda lagrets utbredning.
- Legenders symboler, titlar, textlayout och rasterfärgskalor har förbättrats. Byte av anslutning eller stil tar bort inaktuella legender och misslyckad hämtning kan försökas igen.
- Den första stilförhandsvisningen med GeoServer och hanteringen av SLD-dokument med namnrymdsprefix har förbättrats.

## What's new [da]

- WMS-kort, objektoplysninger og signaturforklaringer fortolker nu stilnavne ud fra standardarbejdsområdet og globale typografier.
- Kortvisningen kan nu zoome til det valgte lags udstrækning.
- Signaturforklaringens symboler, titler, tekstlayout og rasterfarveskalaer er forbedret. Ved skift af forbindelse eller stil fjernes forældede forklaringer, og mislykket indlæsning kan prøves igen.
- Den første stilforhåndsvisning med GeoServer og håndteringen af SLD-dokumenter med navnerumspræfikser er forbedret.

## What's new [nb]

- WMS-kart, objektinformasjon og tegnforklaringer tolker nå stilnavn ut fra standardarbeidsområdet og globale stiler.
- Kartforhåndsvisningen kan nå zoome til det valgte lagets utstrekning.
- Tegnforklaringens symboler, titler, tekstoppsett og rasterfargeskalaer er forbedret. Bytte av tilkobling eller stil forkaster gamle forklaringer, og mislykket lasting kan prøves på nytt.
- Den første stilforhåndsvisningen med GeoServer og håndteringen av SLD-dokumenter med navneromsprefikser er forbedret.

## What's new [fi]

- WMS-kartat, kohdetiedot ja selitteet tunnistavat tyylinimet nyt oletustyötilan ja yleisten tyylien perusteella.
- Kartan esikatselun voi nyt kohdistaa valitun tason laajuuteen.
- Selitteiden symboleja, otsikoita, tekstin asettelua ja rasterivärikarttoja on parannettu. Yhteyden tai tyylin vaihto hylkää vanhentuneet selitteet, ja epäonnistuneen latauksen voi yrittää uudelleen.
- Ensimmäistä tyylin esikatselua GeoServerin kanssa ja nimiavaruusetuliitteitä sisältävien SLD-asiakirjojen käsittelyä on parannettu.

## What's new [hu]

- A WMS-térképek, elemadatok és jelmagyarázatok most az alapértelmezett munkaterület és a globális stílusok alapján oldják fel a stílusneveket.
- A térkép előnézetében már a kijelölt réteg kiterjedésére lehet nagyítani.
- Javultak a jelmagyarázatok szimbólumai, címei, szövegelrendezése és raszteres színskálái. Kapcsolat- vagy stílusváltáskor a régi jelmagyarázatok elmaradnak, a sikertelen betöltés újrapróbálható.
- Javult az első stíluselőnézet a GeoServerrel, valamint a névtérelőtagos SLD-dokumentumok kezelése.

## What's new [ro]

- Hărțile WMS, informațiile despre obiecte și legendele interpretează acum numele stilurilor folosind spațiul de lucru implicit și stilurile globale.
- Previzualizarea permite acum încadrarea extinderii stratului selectat.
- Au fost îmbunătățite simbolurile, titlurile, aranjarea textului și hărțile de culori raster din legende. Schimbarea conexiunii sau stilului elimină legendele vechi, iar încărcările eșuate pot fi reîncercate.
- Au fost îmbunătățite prima previzualizare a stilului cu GeoServer și procesarea documentelor SLD cu prefixe de spațiu de nume.

## What's new [el]

- Οι χάρτες WMS, οι πληροφορίες στοιχείων και τα υπομνήματα αναγνωρίζουν πλέον τα ονόματα στυλ βάσει του προεπιλεγμένου χώρου εργασίας και των καθολικών στυλ.
- Η προεπισκόπηση χάρτη επιτρέπει πλέον εστίαση στην έκταση του επιλεγμένου επιπέδου.
- Βελτιώθηκαν τα σύμβολα, οι τίτλοι, η διάταξη κειμένου και οι χρωματικές κλίμακες raster των υπομνημάτων. Η αλλαγή σύνδεσης ή στυλ απορρίπτει παλιά υπομνήματα και επιτρέπει νέα προσπάθεια μετά από αποτυχία φόρτωσης.
- Βελτιώθηκαν η πρώτη προεπισκόπηση στυλ με το GeoServer και η επεξεργασία εγγράφων SLD με προθέματα χώρου ονομάτων.

## What's new [vi]

- Bản đồ WMS, thông tin đối tượng và chú giải giờ phân giải tên kiểu dựa trên không gian làm việc mặc định và kiểu toàn cục.
- Bản xem trước bản đồ có thể thu phóng đến phạm vi lớp đã chọn.
- Đã cải thiện ký hiệu, tiêu đề, bố trí chữ và bảng màu raster của chú giải. Khi đổi kết nối hoặc kiểu, chú giải cũ được loại bỏ và có thể thử lại nếu tải thất bại.
- Đã cải thiện lần xem trước kiểu đầu tiên với GeoServer và xử lý tài liệu SLD có tiền tố không gian tên.

## What's new [id]

- Peta WMS, informasi fitur, dan legenda kini menguraikan nama gaya berdasarkan ruang kerja bawaan dan gaya global.
- Pratinjau peta kini dapat memperbesar ke cakupan lapisan yang dipilih.
- Simbol, judul, tata letak teks, dan peta warna raster legenda telah ditingkatkan. Perubahan koneksi atau gaya membuang legenda lama, dan pemuatan yang gagal dapat dicoba lagi.
- Pratinjau gaya pertama dengan GeoServer dan penanganan dokumen SLD berprefiks namespace telah ditingkatkan.
