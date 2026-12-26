# 다음 판에서 달라진 것

<!-- 출시 도구가 다음 출시 때 아래 목록을 docs/releases/vX.Y.Z.md 의 "## 이번 판에서 달라진 것" 절로 옮기고 이 파일을 비운다.
     한 줄 = 쓰는 사람이 알아챌 변화 하나("- " 로 시작). **굵게** · `코드` 표시는 사이트에서 떼어 낸다.
     내부 호스트 · IP · 경로 · 계획 번호 · chore/docs/test 류는 적지 않는다(적어도 출시 도구가 뺀다). 비어 있으면 절을 넣지 않는다. -->

## 이번 판에서 달라진 것

- 스타일 색상표에 -9999 같은 음수 값이 있는 래스터 레이어가 지도에 그려집니다. 전에는 오류가 났습니다.
- 색상표가 없는 실수형 래스터를 GeoServer처럼 보이는 범위의 최소값과 최대값에 맞춰 회색조로 그립니다. 전에는 모두 흰색이었습니다.
- 좌표계 코드가 없는 GeoTIFF와 저장소 종류가 적히지 않은 Shapefile 저장소도 GeoServer 데이터 폴더에서 가져옵니다.
- OGC API Features에서 좌표계(crs, bbox-crs), 기간(datetime), 정렬(sortby)을 지정하고, 조회할 수 있는 속성과 API 정의 문서를 받을 수 있습니다.
- PNG나 JPEG 조각으로 된 ImageMosaic 저장소와 위치 정보를 .meta 파일에 둔 이미지도 GeoServer에서 가져와 그립니다.

## What's new [en]

- Raster layers whose color map contains negative values such as -9999 are now drawn. They used to return an error.
- Floating-point rasters without a color map are drawn in gray between the lowest and highest visible values, as in GeoServer. They used to be all white.
- GeoTIFF files without a CRS code and Shapefile stores without a store type are now imported from a GeoServer data directory.
- OGC API Features accepts a CRS (crs, bbox-crs), a period (datetime) and sorting (sortby), and provides queryable properties and an API definition.
- ImageMosaic stores made of PNG or JPEG tiles, and images whose position is in a .meta file, are now imported from GeoServer and drawn.

## What's new [ja]

- スタイルのカラーマップに -9999 などの負の値があるラスターレイヤーも地図に描画されます。以前はエラーになっていました。
- カラーマップのない浮動小数点ラスターを、GeoServer と同じく表示範囲の最小値と最大値に合わせてグレースケールで描画します。以前はすべて白でした。
- 座標系コードのない GeoTIFF と、種類が記載されていない Shapefile ストアも GeoServer のデータフォルダーから取り込みます。
- OGC API Features で座標系(crs、bbox-crs)、期間(datetime)、並べ替え(sortby)を指定でき、検索可能な属性と API 定義も取得できます。
- PNG や JPEG のタイルで構成された ImageMosaic ストアと、位置情報が .meta ファイルにある画像も GeoServer から取り込んで描画します。

## What's new [zh]

- 样式色表中含有 -9999 等负值的栅格图层现在可以正常绘制,以前会报错。
- 没有色表的浮点栅格会像 GeoServer 一样,按可见范围的最小值和最大值以灰度绘制,以前全部显示为白色。
- 没有坐标系代码的 GeoTIFF 和未注明存储类型的 Shapefile 存储,现在也能从 GeoServer 数据目录导入。
- OGC API Features 可指定坐标系(crs、bbox-crs)、时间段(datetime)和排序(sortby),并提供可查询属性和 API 定义文档。
- 由 PNG 或 JPEG 图块组成的 ImageMosaic 存储,以及位置信息保存在 .meta 文件中的图像,现在也能从 GeoServer 导入并绘制。

## What's new [zh-hant]

- 樣式色表中含有 -9999 等負值的網格圖層現在可以正常繪製,以前會出現錯誤。
- 沒有色表的浮點網格會像 GeoServer 一樣,依可見範圍的最小值和最大值以灰階繪製,以前全部顯示為白色。
- 沒有座標系代碼的 GeoTIFF 和未註明儲存類型的 Shapefile 儲存區,現在也能從 GeoServer 資料目錄匯入。
- OGC API Features 可指定座標系(crs、bbox-crs)、期間(datetime)和排序(sortby),並提供可查詢屬性和 API 定義文件。
- 由 PNG 或 JPEG 圖磚組成的 ImageMosaic 儲存庫,以及位置資訊存放在 .meta 檔案中的影像,現在也能從 GeoServer 匯入並繪製。

## What's new [de]

- Rasterlayer, deren Farbtabelle negative Werte wie -9999 enthält, werden jetzt gezeichnet. Bisher kam es zu einem Fehler.
- Gleitkomma-Raster ohne Farbtabelle werden wie in GeoServer in Graustufen zwischen dem kleinsten und größten sichtbaren Wert gezeichnet. Bisher waren sie ganz weiß.
- GeoTIFF-Dateien ohne CRS-Code und Shapefile-Speicher ohne Typangabe werden jetzt aus einem GeoServer-Datenverzeichnis übernommen.
- OGC API Features unterstützt Koordinatensystem (crs, bbox-crs), Zeitraum (datetime) und Sortierung (sortby) und liefert abfragbare Eigenschaften und eine API-Definition.
- ImageMosaic-Speicher aus PNG- oder JPEG-Kacheln und Bilder mit Lageangaben in einer .meta-Datei werden jetzt aus GeoServer importiert und gezeichnet.

## What's new [fr]

- Les couches raster dont la palette contient des valeurs négatives comme -9999 sont désormais dessinées. Elles renvoyaient une erreur.
- Les rasters à virgule flottante sans palette sont dessinés en gris entre les valeurs visibles minimale et maximale, comme dans GeoServer. Ils étaient tout blancs.
- Les GeoTIFF sans code CRS et les entrepôts Shapefile sans type indiqué sont désormais importés depuis un répertoire de données GeoServer.
- OGC API Features accepte un CRS (crs, bbox-crs), une période (datetime) et un tri (sortby), et fournit les propriétés interrogeables et une définition de l’API.
- Les entrepôts ImageMosaic composés de tuiles PNG ou JPEG et les images dont la position figure dans un fichier .meta sont désormais importés de GeoServer et affichés.

## What's new [es]

- Las capas ráster cuyo mapa de colores contiene valores negativos como -9999 ya se dibujan. Antes devolvían un error.
- Los rásteres de coma flotante sin mapa de colores se dibujan en gris entre los valores visibles mínimo y máximo, como en GeoServer. Antes salían en blanco.
- Los GeoTIFF sin código de CRS y los almacenes Shapefile sin tipo indicado ya se importan desde un directorio de datos de GeoServer.
- OGC API Features admite CRS (crs, bbox-crs), periodo (datetime) y orden (sortby), y ofrece las propiedades consultables y una definición de la API.
- Los almacenes ImageMosaic formados por teselas PNG o JPEG y las imágenes cuya posición está en un archivo .meta ahora se importan de GeoServer y se dibujan.

## What's new [pt]

- As camadas raster cujo mapa de cores contém valores negativos, como -9999, agora são desenhadas. Antes retornavam um erro.
- Rasters de ponto flutuante sem mapa de cores são desenhados em cinza entre os valores visíveis mínimo e máximo, como no GeoServer. Antes ficavam todos brancos.
- Arquivos GeoTIFF sem código de CRS e repositórios Shapefile sem tipo indicado agora são importados de um diretório de dados do GeoServer.
- O OGC API Features aceita CRS (crs, bbox-crs), período (datetime) e ordenação (sortby), e fornece as propriedades consultáveis e a definição da API.
- Os repositórios ImageMosaic compostos por blocos PNG ou JPEG e as imagens cuja posição está num ficheiro .meta são agora importados do GeoServer e desenhados.

## What's new [it]

- I layer raster la cui mappa colori contiene valori negativi come -9999 ora vengono disegnati. Prima restituivano un errore.
- I raster in virgola mobile senza mappa colori sono disegnati in grigio tra i valori visibili minimo e massimo, come in GeoServer. Prima erano tutti bianchi.
- I GeoTIFF senza codice CRS e gli archivi Shapefile senza tipo indicato ora vengono importati da una cartella dati di GeoServer.
- OGC API Features accetta CRS (crs, bbox-crs), periodo (datetime) e ordinamento (sortby) e fornisce le proprietà interrogabili e la definizione dell’API.
- Gli archivi ImageMosaic composti da riquadri PNG o JPEG e le immagini con la posizione in un file .meta vengono ora importati da GeoServer e disegnati.

## What's new [ru]

- Растровые слои с отрицательными значениями в цветовой карте, например -9999, теперь отображаются. Раньше возникала ошибка.
- Растры с плавающей точкой без цветовой карты рисуются серым между минимальным и максимальным видимыми значениями, как в GeoServer. Раньше они были белыми.
- GeoTIFF без кода системы координат и хранилища Shapefile без указания типа теперь импортируются из каталога данных GeoServer.
- OGC API Features поддерживает систему координат (crs, bbox-crs), период (datetime) и сортировку (sortby), а также выдаёт запрашиваемые свойства и описание API.
- Хранилища ImageMosaic из фрагментов PNG или JPEG и изображения, положение которых задано в файле .meta, теперь импортируются из GeoServer и отображаются.

## What's new [uk]

- Растрові шари з від’ємними значеннями в карті кольорів, наприклад -9999, тепер відображаються. Раніше виникала помилка.
- Растри з рухомою комою без карти кольорів малюються сірим між найменшим і найбільшим видимими значеннями, як у GeoServer. Раніше вони були білими.
- GeoTIFF без коду системи координат і сховища Shapefile без зазначеного типу тепер імпортуються з каталогу даних GeoServer.
- OGC API Features підтримує систему координат (crs, bbox-crs), період (datetime) і сортування (sortby), а також надає властивості для запитів і опис API.
- Сховища ImageMosaic із фрагментів PNG або JPEG та зображення, розташування яких задано у файлі .meta, тепер імпортуються з GeoServer і відображаються.

## What's new [pl]

- Warstwy rastrowe, których mapa kolorów zawiera wartości ujemne, np. -9999, są teraz rysowane. Wcześniej zwracały błąd.
- Rastry zmiennoprzecinkowe bez mapy kolorów są rysowane w szarości między najmniejszą a największą widoczną wartością, jak w GeoServerze. Wcześniej były całe białe.
- Pliki GeoTIFF bez kodu układu współrzędnych i magazyny Shapefile bez podanego typu są teraz importowane z katalogu danych GeoServera.
- OGC API Features obsługuje układ współrzędnych (crs, bbox-crs), okres (datetime) i sortowanie (sortby) oraz udostępnia właściwości do zapytań i definicję API.
- Magazyny ImageMosaic złożone z kafelków PNG lub JPEG oraz obrazy z położeniem zapisanym w pliku .meta są teraz importowane z GeoServera i rysowane.

## What's new [cs]

- Rastrové vrstvy, jejichž barevná mapa obsahuje záporné hodnoty, například -9999, se nyní vykreslí. Dříve vracely chybu.
- Rastry s plovoucí čárkou bez barevné mapy se vykreslují šedě mezi nejmenší a největší viditelnou hodnotou jako v GeoServeru. Dříve byly celé bílé.
- Soubory GeoTIFF bez kódu souřadnicového systému a úložiště Shapefile bez uvedeného typu se nyní importují z datového adresáře GeoServeru.
- OGC API Features podporuje souřadnicový systém (crs, bbox-crs), období (datetime) a řazení (sortby) a poskytuje dotazovatelné vlastnosti a definici API.
- Úložiště ImageMosaic složená z dlaždic PNG nebo JPEG a obrázky s polohou uloženou v souboru .meta se nyní importují z GeoServeru a vykreslují.

## What's new [hu]

- A negatív értékeket, például -9999-et tartalmazó színtáblájú raszterrétegek most már megjelennek. Korábban hibát adtak.
- A színtábla nélküli lebegőpontos raszterek a GeoServerhez hasonlóan szürkében, a látható legkisebb és legnagyobb érték között jelennek meg. Korábban teljesen fehérek voltak.
- A koordináta-rendszer kódja nélküli GeoTIFF fájlok és a típus nélküli Shapefile-tárolók is importálhatók a GeoServer adatkönyvtárából.
- Az OGC API Features kezeli a koordináta-rendszert (crs, bbox-crs), az időszakot (datetime) és a rendezést (sortby), valamint megadja a lekérdezhető tulajdonságokat és az API leírását.
- A PNG- vagy JPEG-csempékből álló ImageMosaic-tárolók és a .meta fájlban megadott helyzetű képek mostantól importálhatók a GeoServerből, és megjelennek.

## What's new [ro]

- Straturile raster a căror hartă de culori conține valori negative, precum -9999, sunt acum desenate. Înainte returnau o eroare.
- Rasterele în virgulă mobilă fără hartă de culori sunt desenate în gri între valorile vizibile minimă și maximă, ca în GeoServer. Înainte erau complet albe.
- Fișierele GeoTIFF fără cod CRS și depozitele Shapefile fără tip indicat sunt acum importate dintr-un director de date GeoServer.
- OGC API Features acceptă CRS (crs, bbox-crs), perioadă (datetime) și sortare (sortby) și oferă proprietățile interogabile și definiția API.
- Depozitele ImageMosaic formate din dale PNG sau JPEG și imaginile a căror poziție se află într-un fișier .meta sunt acum importate din GeoServer și desenate.

## What's new [nl]

- Rasterlagen met negatieve waarden zoals -9999 in de kleurentabel worden nu getekend. Voorheen gaven ze een fout.
- Rasters met drijvende komma zonder kleurentabel worden net als in GeoServer in grijs getekend tussen de laagste en hoogste zichtbare waarde. Voorheen waren ze helemaal wit.
- GeoTIFF-bestanden zonder CRS-code en Shapefile-opslag zonder vermeld type worden nu uit een GeoServer-gegevensmap geïmporteerd.
- OGC API Features ondersteunt een CRS (crs, bbox-crs), periode (datetime) en sortering (sortby) en levert opvraagbare eigenschappen en een API-definitie.
- ImageMosaic-opslag met PNG- of JPEG-tegels en afbeeldingen waarvan de positie in een .meta-bestand staat, worden nu uit GeoServer geïmporteerd en getekend.

## What's new [sv]

- Rasterlager vars färgkarta innehåller negativa värden som -9999 ritas nu. Tidigare gav de ett fel.
- Flyttalsraster utan färgkarta ritas i gråskala mellan lägsta och högsta synliga värde, som i GeoServer. Tidigare blev de helt vita.
- GeoTIFF-filer utan CRS-kod och Shapefile-lager utan angiven typ importeras nu från en GeoServer-datakatalog.
- OGC API Features stöder CRS (crs, bbox-crs), period (datetime) och sortering (sortby) och ger sökbara egenskaper och en API-definition.
- ImageMosaic-lager med PNG- eller JPEG-rutor och bilder vars läge anges i en .meta-fil importeras nu från GeoServer och ritas.

## What's new [da]

- Rasterlag, hvis farvekort indeholder negative værdier som -9999, tegnes nu. Tidligere gav de en fejl.
- Rastere med flydende komma uden farvekort tegnes i gråtoner mellem laveste og højeste synlige værdi, som i GeoServer. Tidligere var de helt hvide.
- GeoTIFF-filer uden CRS-kode og Shapefile-lagre uden angivet type importeres nu fra en GeoServer-datamappe.
- OGC API Features understøtter CRS (crs, bbox-crs), periode (datetime) og sortering (sortby) og leverer søgbare egenskaber og en API-definition.
- ImageMosaic-lagre med PNG- eller JPEG-fliser og billeder, hvis placering står i en .meta-fil, importeres nu fra GeoServer og tegnes.

## What's new [nb]

- Rasterlag der fargekartet inneholder negative verdier som -9999, tegnes nå. Tidligere ga de en feil.
- Flyttallsrastere uten fargekart tegnes i gråtoner mellom laveste og høyeste synlige verdi, som i GeoServer. Tidligere ble de helt hvite.
- GeoTIFF-filer uten CRS-kode og Shapefile-lagre uten angitt type importeres nå fra en GeoServer-datamappe.
- OGC API Features støtter CRS (crs, bbox-crs), periode (datetime) og sortering (sortby) og gir søkbare egenskaper og en API-definisjon.
- ImageMosaic-lagre med PNG- eller JPEG-fliser og bilder med posisjonen i en .meta-fil importeres nå fra GeoServer og tegnes.

## What's new [fi]

- Rasteritasot, joiden värikartassa on negatiivisia arvoja kuten -9999, piirretään nyt. Aiemmin ne palauttivat virheen.
- Liukulukurasterit ilman värikarttaa piirretään harmaasävyinä pienimmän ja suurimman näkyvän arvon välillä kuten GeoServerissä. Aiemmin ne olivat kokonaan valkoisia.
- GeoTIFF-tiedostot ilman koordinaattijärjestelmän koodia ja Shapefile-varastot ilman tyyppiä tuodaan nyt GeoServerin datahakemistosta.
- OGC API Features tukee koordinaattijärjestelmää (crs, bbox-crs), ajanjaksoa (datetime) ja lajittelua (sortby) sekä antaa kyseltävät ominaisuudet ja API-määrittelyn.
- PNG- tai JPEG-ruuduista koostuvat ImageMosaic-tietovarastot ja kuvat, joiden sijainti on .meta-tiedostossa, tuodaan nyt GeoServeristä ja piirretään.

## What's new [el]

- Τα επίπεδα ράστερ με αρνητικές τιμές στον χρωματικό χάρτη, όπως -9999, σχεδιάζονται πλέον. Πριν επέστρεφαν σφάλμα.
- Τα ράστερ κινητής υποδιαστολής χωρίς χρωματικό χάρτη σχεδιάζονται σε γκρι μεταξύ της ελάχιστης και της μέγιστης ορατής τιμής, όπως στο GeoServer. Πριν ήταν ολόλευκα.
- Αρχεία GeoTIFF χωρίς κωδικό CRS και αποθήκες Shapefile χωρίς δηλωμένο τύπο εισάγονται πλέον από κατάλογο δεδομένων του GeoServer.
- Το OGC API Features δέχεται CRS (crs, bbox-crs), περίοδο (datetime) και ταξινόμηση (sortby) και παρέχει τις ιδιότητες αναζήτησης και τον ορισμό του API.
- Οι αποθήκες ImageMosaic από πλακίδια PNG ή JPEG και οι εικόνες με τη θέση τους σε αρχείο .meta εισάγονται πλέον από τον GeoServer και σχεδιάζονται.

## What's new [tr]

- Renk haritasında -9999 gibi negatif değerler bulunan raster katmanlar artık çiziliyor. Önceden hata veriyordu.
- Renk haritası olmayan kayan noktalı rasterler, GeoServer’daki gibi görünen en düşük ve en yüksek değer arasında gri tonlarla çiziliyor. Önceden tamamen beyazdı.
- CRS kodu olmayan GeoTIFF dosyaları ve türü belirtilmemiş Shapefile depoları artık GeoServer veri dizininden içe aktarılıyor.
- OGC API Features; CRS (crs, bbox-crs), dönem (datetime) ve sıralama (sortby) kabul ediyor, sorgulanabilir özellikleri ve API tanımını sunuyor.
- PNG veya JPEG karolarından oluşan ImageMosaic depoları ve konumu .meta dosyasında bulunan görüntüler artık GeoServer'dan içe aktarılıp çiziliyor.

## What's new [id]

- Lapisan raster dengan nilai negatif seperti -9999 pada peta warnanya kini digambar. Sebelumnya menghasilkan galat.
- Raster bilangan pecahan tanpa peta warna digambar dalam skala abu-abu antara nilai terlihat terendah dan tertinggi, seperti di GeoServer. Sebelumnya semuanya putih.
- Berkas GeoTIFF tanpa kode CRS dan penyimpanan Shapefile tanpa jenis kini diimpor dari direktori data GeoServer.
- OGC API Features menerima CRS (crs, bbox-crs), periode (datetime), dan pengurutan (sortby), serta menyediakan properti yang dapat dikueri dan definisi API.
- Penyimpanan ImageMosaic dari petak PNG atau JPEG dan gambar yang posisinya ada di berkas .meta kini diimpor dari GeoServer dan digambar.

## What's new [vi]

- Lớp raster có giá trị âm như -9999 trong bảng màu nay đã được vẽ. Trước đây chúng báo lỗi.
- Raster số thực không có bảng màu được vẽ theo thang xám giữa giá trị nhỏ nhất và lớn nhất đang hiển thị, giống GeoServer. Trước đây chúng trắng hoàn toàn.
- Tệp GeoTIFF không có mã CRS và kho Shapefile không ghi loại nay được nhập từ thư mục dữ liệu GeoServer.
- OGC API Features nhận CRS (crs, bbox-crs), khoảng thời gian (datetime) và sắp xếp (sortby), đồng thời cung cấp các thuộc tính truy vấn được và định nghĩa API.
- Kho ImageMosaic gồm các ô PNG hoặc JPEG và ảnh có vị trí nằm trong tệp .meta nay được nhập từ GeoServer và hiển thị.
