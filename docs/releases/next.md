# 다음 판에서 달라진 것

<!-- 출시 도구가 다음 출시 때 아래 목록을 docs/releases/vX.Y.Z.md 의 "## 이번 판에서 달라진 것" 절로 옮기고 이 파일을 비운다.
     한 줄 = 쓰는 사람이 알아챌 변화 하나("- " 로 시작). **굵게** · `코드` 표시는 사이트에서 떼어 낸다.
     내부 호스트 · IP · 경로 · 계획 번호 · chore/docs/test 류는 적지 않는다(적어도 출시 도구가 뺀다). 비어 있으면 절을 넣지 않는다. -->

## 이번 판에서 달라진 것

- Apple Silicon Mac(macOS 14 이상)용 설치 파일(dmg)을 제공합니다. 앱을 열면 서버와 관리 콘솔이 함께 시작되고, 처음 실행할 때 필요한 설정이 만들어집니다.
- 기본 키가 없는 PostGIS 테이블과 뷰도 지도와 피처 조회로 제공합니다. 이런 레이어는 편집할 수 없습니다.
- 읽지 못해 빠졌던 PostGIS 레이어는 테이블이나 권한을 고치면 서버를 다시 시작하지 않아도 자동으로 나타납니다.

## What's new [en]

- An installer (dmg) for Apple Silicon Macs (macOS 14 or later) is now available. Opening the app starts the server and the admin console together and creates the settings on first launch.
- PostGIS tables and views without a primary key are now served as maps and features. These layers cannot be edited.
- PostGIS layers left out because their table could not be read return automatically once the table or its permissions are fixed, without a server restart.

## What's new [ja]

- Apple Silicon 搭載 Mac(macOS 14 以降)用のインストーラー(dmg)を提供します。アプリを開くとサーバーと管理コンソールが一緒に起動し、初回起動時に必要な設定が作成されます。
- 主キーのない PostGIS のテーブルとビューも、地図とフィーチャとして提供します。これらのレイヤーは編集できません。
- 読み取れずに除外されていた PostGIS レイヤーは、テーブルや権限を修正すると、サーバーを再起動しなくても自動的に表示されます。

## What's new [zh]

- 现在提供适用于 Apple Silicon Mac(macOS 14 或更高版本)的安装文件(dmg)。打开应用会同时启动服务器和管理控制台,并在首次启动时创建所需设置。
- 没有主键的 PostGIS 表和视图现在也可以作为地图和要素提供。这些图层不能编辑。
- 因无法读取而被排除的 PostGIS 图层，在修复表或权限后会自动恢复，无需重新启动服务器。

## What's new [zh-hant]

- 現在提供適用於 Apple Silicon Mac(macOS 14 或以上版本)的安裝檔(dmg)。開啟應用程式會同時啟動伺服器和管理主控台,並在首次啟動時建立所需設定。
- 沒有主鍵的 PostGIS 資料表和檢視表現在也能以地圖和圖徵提供。這些圖層無法編輯。
- 因無法讀取而被排除的 PostGIS 圖層，在修正資料表或權限後會自動恢復，不需重新啟動伺服器。

## What's new [de]

- Für Macs mit Apple Silicon (ab macOS 14) gibt es jetzt eine Installationsdatei (dmg). Beim Öffnen der App starten Server und Verwaltungskonsole gemeinsam; beim ersten Start werden die Einstellungen angelegt.
- PostGIS-Tabellen und -Sichten ohne Primärschlüssel werden jetzt als Karten und Features bereitgestellt. Diese Layer können nicht bearbeitet werden.
- PostGIS-Layer, deren Tabelle nicht lesbar war, erscheinen nach Korrektur der Tabelle oder der Berechtigungen automatisch wieder, ohne Neustart des Servers.

## What's new [fr]

- Un fichier d’installation (dmg) est désormais disponible pour les Mac Apple Silicon (macOS 14 ou ultérieur). L’ouverture de l’app démarre le serveur et la console d’administration, et crée les réglages au premier lancement.
- Les tables et vues PostGIS sans clé primaire sont désormais proposées sous forme de cartes et d’entités. Ces couches ne sont pas modifiables.
- Les couches PostGIS écartées faute de pouvoir lire leur table reviennent automatiquement une fois la table ou ses droits corrigés, sans redémarrer le serveur.

## What's new [es]

- Ya hay un instalador (dmg) para Mac con Apple Silicon (macOS 14 o posterior). Al abrir la aplicación se inician juntos el servidor y la consola de administración, y en el primer inicio se crean los ajustes.
- Las tablas y vistas de PostGIS sin clave primaria ahora se ofrecen como mapas y entidades. Estas capas no se pueden editar.
- Las capas de PostGIS excluidas porque no se podía leer su tabla vuelven automáticamente al corregir la tabla o sus permisos, sin reiniciar el servidor.

## What's new [pt]

- Já existe um instalador (dmg) para Macs com Apple Silicon (macOS 14 ou posterior). Ao abrir o aplicativo, o servidor e o console de administração iniciam juntos, e as configurações são criadas na primeira execução.
- As tabelas e vistas PostGIS sem chave primária passam a estar disponíveis como mapas e entidades. Estas camadas não podem ser editadas.
- As camadas PostGIS excluídas por não ser possível ler a tabela voltam automaticamente depois de corrigir a tabela ou as permissões, sem reiniciar o servidor.

## What's new [it]

- È disponibile un file di installazione (dmg) per i Mac con Apple Silicon (macOS 14 o successivo). Aprendo l’app si avviano insieme il server e la console di amministrazione; al primo avvio vengono create le impostazioni.
- Le tabelle e le viste PostGIS senza chiave primaria sono ora disponibili come mappe ed elementi. Questi layer non sono modificabili.
- I layer PostGIS esclusi perché la tabella non era leggibile tornano automaticamente dopo la correzione della tabella o dei permessi, senza riavviare il server.

## What's new [ru]

- Доступен установочный файл (dmg) для Mac с Apple Silicon (macOS 14 и новее). При открытии приложения вместе запускаются сервер и консоль управления, а при первом запуске создаются настройки.
- Таблицы и представления PostGIS без первичного ключа теперь доступны как карты и объекты. Редактировать такие слои нельзя.
- Слои PostGIS, исключённые из-за нечитаемой таблицы, появляются автоматически после исправления таблицы или прав доступа, без перезапуска сервера.

## What's new [uk]

- Доступний інсталяційний файл (dmg) для Mac з Apple Silicon (macOS 14 або новіша). Під час відкриття програми разом запускаються сервер і консоль керування, а під час першого запуску створюються налаштування.
- Таблиці та подання PostGIS без первинного ключа тепер доступні як карти й об’єкти. Редагувати такі шари не можна.
- Шари PostGIS, вилучені через неможливість прочитати таблицю, з’являються автоматично після виправлення таблиці або прав доступу, без перезапуску сервера.

## What's new [pl]

- Dostępny jest plik instalacyjny (dmg) dla komputerów Mac z Apple Silicon (macOS 14 lub nowszy). Otwarcie aplikacji uruchamia razem serwer i konsolę administracyjną, a przy pierwszym uruchomieniu tworzone są ustawienia.
- Tabele i widoki PostGIS bez klucza głównego są teraz udostępniane jako mapy i obiekty. Tych warstw nie można edytować.
- Warstwy PostGIS pominięte z powodu nieczytelnej tabeli wracają automatycznie po naprawieniu tabeli lub uprawnień, bez ponownego uruchamiania serwera.

## What's new [cs]

- K dispozici je instalační soubor (dmg) pro počítače Mac s Apple Silicon (macOS 14 nebo novější). Po otevření aplikace se společně spustí server i konzole pro správu a při prvním spuštění se vytvoří nastavení.
- Tabulky a pohledy PostGIS bez primárního klíče jsou nyní dostupné jako mapy a prvky. Tyto vrstvy nelze upravovat.
- Vrstvy PostGIS vynechané kvůli nečitelné tabulce se po opravě tabulky nebo oprávnění vrátí automaticky, bez restartu serveru.

## What's new [hu]

- Elérhető a telepítőfájl (dmg) Apple Silicon Mac gépekhez (macOS 14 vagy újabb). Az alkalmazás megnyitásakor együtt indul a kiszolgáló és a felügyeleti konzol, az első indításkor pedig létrejönnek a beállítások.
- Az elsődleges kulcs nélküli PostGIS-táblák és -nézetek mostantól térképként és elemként is elérhetők. Ezek a rétegek nem szerkeszthetők.
- Az olvashatatlan tábla miatt kihagyott PostGIS-rétegek a tábla vagy a jogosultságok javítása után automatikusan visszatérnek, a kiszolgáló újraindítása nélkül.

## What's new [ro]

- Este disponibil un fișier de instalare (dmg) pentru Mac-uri cu Apple Silicon (macOS 14 sau mai nou). La deschiderea aplicației pornesc împreună serverul și consola de administrare, iar la prima pornire se creează setările.
- Tabelele și vizualizările PostGIS fără cheie primară sunt acum oferite ca hărți și entități. Aceste straturi nu pot fi editate.
- Straturile PostGIS omise deoarece tabelul nu putea fi citit revin automat după corectarea tabelului sau a permisiunilor, fără repornirea serverului.

## What's new [nl]

- Er is nu een installatiebestand (dmg) voor Macs met Apple Silicon (macOS 14 of nieuwer). Bij het openen van de app starten de server en de beheerconsole samen; bij de eerste start worden de instellingen aangemaakt.
- PostGIS-tabellen en -weergaven zonder primaire sleutel worden nu aangeboden als kaarten en objecten. Deze lagen kunnen niet worden bewerkt.
- PostGIS-lagen die ontbraken omdat hun tabel niet leesbaar was, komen automatisch terug zodra de tabel of de rechten zijn hersteld, zonder de server opnieuw te starten.

## What's new [sv]

- Nu finns en installationsfil (dmg) för Mac med Apple Silicon (macOS 14 eller senare). När appen öppnas startar servern och administrationskonsolen tillsammans, och vid första starten skapas inställningarna.
- PostGIS-tabeller och vyer utan primärnyckel tillhandahålls nu som kartor och objekt. Dessa lager kan inte redigeras.
- PostGIS-lager som utelämnats för att tabellen inte kunde läsas kommer tillbaka automatiskt när tabellen eller behörigheterna har rättats, utan att servern startas om.

## What's new [da]

- Der er nu en installationsfil (dmg) til Mac med Apple Silicon (macOS 14 eller nyere). Når appen åbnes, starter serveren og administrationskonsollen sammen, og ved første start oprettes indstillingerne.
- PostGIS-tabeller og -visninger uden primærnøgle leveres nu som kort og objekter. Disse lag kan ikke redigeres.
- PostGIS-lag, der var udeladt, fordi tabellen ikke kunne læses, vender automatisk tilbage, når tabellen eller rettighederne er rettet, uden genstart af serveren.

## What's new [nb]

- Det finnes nå en installasjonsfil (dmg) for Mac med Apple Silicon (macOS 14 eller nyere). Når appen åpnes, starter serveren og administrasjonskonsollen sammen, og innstillingene opprettes ved første oppstart.
- PostGIS-tabeller og -visninger uten primærnøkkel leveres nå som kart og objekter. Disse lagene kan ikke redigeres.
- PostGIS-lag som var utelatt fordi tabellen ikke kunne leses, kommer automatisk tilbake når tabellen eller rettighetene er rettet, uten omstart av serveren.

## What's new [fi]

- Apple Silicon -Maceille (macOS 14 tai uudempi) on nyt asennustiedosto (dmg). Sovelluksen avaaminen käynnistää palvelimen ja hallintakonsolin yhdessä, ja asetukset luodaan ensimmäisellä käynnistyksellä.
- PostGIS-taulut ja -näkymät, joilla ei ole perusavainta, tarjotaan nyt karttoina ja kohteina. Näitä tasoja ei voi muokata.
- PostGIS-tasot, jotka puuttuivat lukukelvottoman taulun vuoksi, palaavat automaattisesti, kun taulu tai sen oikeudet on korjattu, ilman palvelimen uudelleenkäynnistystä.

## What's new [el]

- Διατίθεται αρχείο εγκατάστασης (dmg) για Mac με Apple Silicon (macOS 14 ή νεότερο). Με το άνοιγμα της εφαρμογής ξεκινούν μαζί ο διακομιστής και η κονσόλα διαχείρισης, ενώ στην πρώτη εκκίνηση δημιουργούνται οι ρυθμίσεις.
- Οι πίνακες και οι προβολές PostGIS χωρίς πρωτεύον κλειδί παρέχονται πλέον ως χάρτες και οντότητες. Αυτά τα επίπεδα δεν είναι επεξεργάσιμα.
- Τα επίπεδα PostGIS που παραλείφθηκαν επειδή ο πίνακας δεν διαβαζόταν επανέρχονται αυτόματα μόλις διορθωθεί ο πίνακας ή τα δικαιώματα, χωρίς επανεκκίνηση του διακομιστή.

## What's new [tr]

- Apple Silicon Mac’ler (macOS 14 veya üzeri) için kurulum dosyası (dmg) artık sunuluyor. Uygulama açıldığında sunucu ve yönetim konsolu birlikte başlar, ilk açılışta gerekli ayarlar oluşturulur.
- Birincil anahtarı olmayan PostGIS tabloları ve görünümleri artık harita ve detay olarak sunuluyor. Bu katmanlar düzenlenemez.
- Tablosu okunamadığı için dışarıda kalan PostGIS katmanları, tablo veya izinler düzeltildiğinde sunucu yeniden başlatılmadan otomatik olarak geri gelir.

## What's new [id]

- Kini tersedia berkas instalasi (dmg) untuk Mac Apple Silicon (macOS 14 atau lebih baru). Membuka aplikasi akan menjalankan server dan konsol admin bersamaan, dan pengaturan dibuat saat pertama kali dijalankan.
- Tabel dan view PostGIS tanpa kunci utama kini disajikan sebagai peta dan fitur. Layer ini tidak dapat diedit.
- Layer PostGIS yang dilewati karena tabelnya tidak dapat dibaca akan muncul kembali secara otomatis setelah tabel atau izinnya diperbaiki, tanpa memulai ulang server.

## What's new [vi]

- Đã có tệp cài đặt (dmg) cho máy Mac dùng Apple Silicon (macOS 14 trở lên). Khi mở ứng dụng, máy chủ và bảng điều khiển quản trị cùng khởi động, và các thiết lập được tạo trong lần chạy đầu tiên.
- Các bảng và khung nhìn PostGIS không có khóa chính nay được cung cấp dưới dạng bản đồ và đối tượng. Không thể chỉnh sửa các lớp này.
- Các lớp PostGIS bị loại vì không đọc được bảng sẽ tự động xuất hiện lại sau khi sửa bảng hoặc quyền truy cập, không cần khởi động lại máy chủ.
