# 다음 판에서 달라진 것

<!-- 출시 도구가 다음 출시 때 아래 목록을 docs/releases/vX.Y.Z.md 의 "## 이번 판에서 달라진 것" 절로 옮기고 이 파일을 비운다.
     한 줄 = 쓰는 사람이 알아챌 변화 하나("- " 로 시작). **굵게** · `코드` 표시는 사이트에서 떼어 낸다.
     내부 호스트 · IP · 경로 · 계획 번호 · chore/docs/test 류는 적지 않는다(적어도 출시 도구가 뺀다). 비어 있으면 절을 넣지 않는다. -->

## 이번 판에서 달라진 것

- GeoTIFF PixelIsPoint 데이터의 지도 위치와 클릭 조회 값을 반 픽셀 지리참조에 맞게 수정했습니다.

- PostGIS 연결·인증 대기와 연결 중 요청 취소 처리를 개선하고, DB 재시작 후 스키마 타입 정보를 유지합니다. 프로세스 전용 CA 파일로 인증서 교체를 지원합니다.

## What's new [en]

- Corrected map positioning and click query values for GeoTIFF PixelIsPoint data using half-pixel georeferencing.

- Improved PostGIS connection and authentication deadlines, cancellation while connecting, and schema type metadata after database restarts. A process-local CA file supports certificate rotation.

## What's new [ja]

- GeoTIFF PixelIsPointデータの地図位置とクリック照会値を、半ピクセルの地理参照に合わせて修正しました。

- PostGISの接続・認証の待機制限と接続中のキャンセルを改善し、DB再起動後もスキーマ型情報を保持します。プロセス専用CAファイルによる証明書更新をサポートします。

## What's new [zh]

- 修正 GeoTIFF PixelIsPoint 数据的半像素地理配准，使地图位置和点击查询值正确。

- 改进 PostGIS 连接和认证超时及连接期间的取消处理，数据库重启后保留模式类型信息。支持使用进程专用 CA 文件轮换证书。

## What's new [zh-hant]

- 修正 GeoTIFF PixelIsPoint 資料的半像素地理定位，讓地圖位置與點選查詢值正確。

- 改善 PostGIS 連線與驗證逾時及連線期間的取消處理，資料庫重新啟動後保留結構型別資訊。支援使用程序專用 CA 檔案輪替憑證。

## What's new [de]

- Kartenposition und Klickabfragen für GeoTIFF-PixelIsPoint-Daten berücksichtigen jetzt die Georeferenzierung um einen halben Pixel.

- Verbesserte Zeitlimits und Abbruchbehandlung bei PostGIS-Verbindungen und Anmeldung; Schematypen bleiben nach Datenbankneustarts verfügbar. Eine prozesslokale CA-Datei unterstützt den Zertifikatswechsel.

## What's new [fr]

- Correction du positionnement et des valeurs interrogées par clic pour les données GeoTIFF PixelIsPoint avec géoréférencement au demi-pixel.

- Amélioration des délais de connexion et d’authentification PostGIS et de leur annulation ; les types du schéma restent disponibles après redémarrage. Un fichier CA propre au processus permet la rotation des certificats.

## What's new [es]

- Corregidas la posición del mapa y las consultas por clic de datos GeoTIFF PixelIsPoint con georreferenciación de medio píxel.

- Mejorados los plazos de conexión y autenticación PostGIS y la cancelación durante la conexión. Se conservan los tipos del esquema tras reiniciar la base de datos y se admite rotar certificados con un archivo CA del proceso.

## What's new [pt]

- Corrigidos o posicionamento no mapa e os valores consultados por clique em dados GeoTIFF PixelIsPoint com georreferenciamento de meio pixel.

- Melhorados os limites de conexão e autenticação PostGIS e o cancelamento durante a conexão. Os tipos do esquema são preservados após reiniciar o banco, com rotação de certificados por arquivo CA do processo.

## What's new [it]

- Corretti la posizione sulla mappa e i valori delle interrogazioni con clic per i dati GeoTIFF PixelIsPoint con georeferenziazione di mezzo pixel.

- Migliorati i limiti di connessione e autenticazione PostGIS e l’annullamento durante la connessione. I tipi dello schema restano disponibili dopo il riavvio del database; un file CA del processo consente la rotazione dei certificati.

## What's new [nl]

- Kaartposities en klikresultaten voor GeoTIFF PixelIsPoint gebruiken nu de juiste georeferentie met een halve pixel.

- Verbeterde termijnen voor PostGIS-verbindingen en authenticatie en annulering tijdens het verbinden. Schematypen blijven na databaseherstarts beschikbaar; een CA-bestand per proces ondersteunt certificaatrotatie.

## What's new [sv]

- Kartposition och klickfrågevärden för GeoTIFF PixelIsPoint har korrigerats med georeferering på en halv pixel.

- Förbättrade tidsgränser för PostGIS-anslutning och autentisering samt avbrott under anslutning. Schematyper bevaras efter databasomstart; en processlokal CA-fil stöder certifikatbyte.

## What's new [da]

- Kortplacering og klikforespørgsler for GeoTIFF PixelIsPoint er rettet med georeferering på en halv pixel.

- Forbedrede tidsgrænser for PostGIS-forbindelse og godkendelse samt annullering under forbindelsen. Skematyper bevares efter databasegenstart; en processpecifik CA-fil understøtter certifikatskift.

## What's new [fi]

- GeoTIFF PixelIsPoint -aineiston karttasijainti ja napsautuskyselyjen arvot on korjattu puolen pikselin georeferoinnilla.

- Parannettu PostGIS-yhteyden ja tunnistautumisen aikarajoja sekä yhdistämisen peruutusta. Skeeman tyyppitiedot säilyvät tietokannan käynnistyessä uudelleen; prosessikohtainen CA-tiedosto tukee varmenteiden vaihtoa.

## What's new [nb]

- Kartplassering og klikkoppslag for GeoTIFF PixelIsPoint er rettet med georeferering på en halv piksel.

- Forbedrede tidsgrenser for PostGIS-tilkobling og autentisering og avbrudd under tilkobling. Skjematyper bevares etter omstart av databasen; en prosesslokal CA-fil støtter sertifikatbytte.

## What's new [pl]

- Poprawiono położenie mapy i wartości zapytań po kliknięciu dla danych GeoTIFF PixelIsPoint, uwzględniając georeferencję o pół piksela.

- Ulepszono limity czasu połączenia i uwierzytelniania PostGIS oraz anulowanie podczas łączenia. Typy schematu są zachowywane po restarcie bazy; plik CA procesu umożliwia wymianę certyfikatów.

## What's new [cs]

- Opraveno umístění mapy a hodnoty dotazů po kliknutí pro data GeoTIFF PixelIsPoint pomocí georeference o půl pixelu.

- Vylepšeny časové limity připojení a ověřování PostGIS a rušení během připojování. Typy schématu zůstávají dostupné po restartu databáze; soubor CA procesu podporuje výměnu certifikátů.

## What's new [hu]

- Javítottuk a GeoTIFF PixelIsPoint adatok térképi helyzetét és kattintásos lekérdezési értékeit a félpixeles georeferencia alapján.

- Javultak a PostGIS kapcsolódási és hitelesítési időkorlátai és a kapcsolódás megszakítása. Az adatbázis újraindítása után megmaradnak a séma típusadatai; folyamatonkénti CA-fájl támogatja a tanúsítványcserét.

## What's new [ro]

- Am corectat poziționarea pe hartă și valorile interogate prin clic pentru datele GeoTIFF PixelIsPoint folosind georeferențierea de jumătate de pixel.

- Limite de timp și anulare îmbunătățite pentru conectarea și autentificarea PostGIS. Tipurile schemei se păstrează după repornirea bazei, iar un fișier CA al procesului permite rotația certificatelor.

## What's new [el]

- Διορθώθηκαν η θέση στον χάρτη και οι τιμές αναζήτησης με κλικ για δεδομένα GeoTIFF PixelIsPoint με γεωαναφορά μισού εικονοστοιχείου.

- Βελτιώθηκαν τα χρονικά όρια σύνδεσης και ελέγχου ταυτότητας PostGIS και η ακύρωση κατά τη σύνδεση. Οι τύποι σχήματος διατηρούνται μετά την επανεκκίνηση της βάσης και υποστηρίζεται εναλλαγή πιστοποιητικών με αρχείο CA της διεργασίας.

## What's new [ru]

- Исправлены положение на карте и значения запросов по щелчку для данных GeoTIFF PixelIsPoint с учётом геопривязки на половину пикселя.

- Улучшены ограничения времени подключения и аутентификации PostGIS и отмена при подключении. Типы схемы сохраняются после перезапуска БД; файл CA процесса поддерживает смену сертификатов.

## What's new [tr]

- GeoTIFF PixelIsPoint verilerinin harita konumu ve tıklama sorgusu değerleri, yarım piksel coğrafi referansına göre düzeltildi.

- PostGIS bağlantı ve kimlik doğrulama zaman sınırları ile bağlantı sırasında iptal iyileştirildi. Veritabanı yeniden başlatıldığında şema türleri korunur; sürece özel CA dosyası sertifika değişimini destekler.

## What's new [uk]

- Виправлено положення на карті та значення запитів за клацанням для даних GeoTIFF PixelIsPoint з урахуванням геоприв’язки на половину пікселя.

- Поліпшено обмеження часу підключення й автентифікації PostGIS та скасування під час підключення. Типи схеми зберігаються після перезапуску БД; файл CA процесу підтримує зміну сертифікатів.

## What's new [id]

- Memperbaiki posisi peta dan nilai kueri klik data GeoTIFF PixelIsPoint dengan georeferensi setengah piksel.

- Batas waktu koneksi dan autentikasi PostGIS serta pembatalan saat menghubungkan ditingkatkan. Jenis skema dipertahankan setelah basis data dimulai ulang; berkas CA khusus proses mendukung rotasi sertifikat.

## What's new [vi]

- Đã sửa vị trí trên bản đồ và giá trị truy vấn khi nhấp cho dữ liệu GeoTIFF PixelIsPoint theo tham chiếu địa lý nửa pixel.

- Cải thiện thời hạn kết nối, xác thực PostGIS và hủy khi đang kết nối. Giữ thông tin kiểu lược đồ sau khi khởi động lại cơ sở dữ liệu; tệp CA riêng của tiến trình hỗ trợ luân chuyển chứng chỉ.
