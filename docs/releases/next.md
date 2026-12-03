# 다음 판에서 달라진 것

<!-- 출시 도구가 다음 출시 때 아래 목록을 docs/releases/vX.Y.Z.md 의 "## 이번 판에서 달라진 것" 절로 옮기고 이 파일을 비운다.
     한 줄 = 쓰는 사람이 알아챌 변화 하나("- " 로 시작). **굵게** · `코드` 표시는 사이트에서 떼어 낸다.
     내부 호스트 · IP · 경로 · 계획 번호 · chore/docs/test 류는 적지 않는다(적어도 출시 도구가 뺀다). 비어 있으면 절을 넣지 않는다. -->

## 이번 판에서 달라진 것

- 데이터 폴더에 64 MiB보다 큰 파일이 있으면 서버가 다시 시작되지 않던 문제를 수정했습니다.
- GeoServer 전환 마법사가 ImageMosaic과 JPEG WorldImage, 4 GiB까지의 파일을 옮기고, 레이어의 제목·설명·키워드·범위·투명색도 그대로 옮깁니다.
- 지도에 레이어마다 피처를 1만 개까지만 그려 도형이 빠지던 문제를 수정했습니다. 이제 10만 개까지 그리며 한도를 조정할 수 있습니다.
- 큰 GeoPackage를 열고 범위로 조회하는 속도를 크게 높였고, 100만 건을 넘는 레이어의 전체 건수를 정확히 표시합니다.
- 축소본이 없는 큰 영상도 전체 보기로 그립니다.
- 자기 교차 다각형이 있는 GeoPackage·PostGIS 레이어가 오류 없이 열립니다.
- 지도나 큰 WFS 요청이 몰려도 관리 콘솔과 REST, 다른 서비스가 제때 응답합니다. 상태 확인은 동시 요청 한도를 기다리지 않습니다.
- 백업 · 복원에 요청 제한 규칙이 포함됩니다.
- CSW 레코드를 ISO 19139 형식으로도 제공합니다.
- 워크스페이스 하나의 레이어만 제공하는 CSW 주소(/워크스페이스/csw)를 추가했습니다.

## What's new [en]

- Fixed the server failing to restart when the data folder contains a file larger than 64 MiB.
- The GeoServer migration wizard now moves ImageMosaic, JPEG WorldImage and files up to 4 GiB, and keeps layer titles, descriptions, keywords, bounds and transparent colors.
- Fixed maps drawing only 10,000 features per layer and leaving shapes out. Up to 100,000 are now drawn, and the limit can be adjusted.
- Opening large GeoPackages and querying them by area is much faster, and layers with more than one million features report their exact count.
- Large images without overviews can be shown at full extent.
- GeoPackage and PostGIS layers containing self-intersecting polygons open without errors.
- The admin console, REST and other services keep responding promptly under bursts of map or large WFS requests. Health checks no longer wait for the concurrency limit.
- Backup and restore now include the request limit rules.
- CSW records are now also available in ISO 19139 format.
- Added CSW addresses that offer the layers of a single workspace (/workspace/csw).

## What's new [ja]

- データフォルダーに 64 MiB を超えるファイルがあるとサーバーが再起動できない問題を修正しました。
- GeoServer 移行ウィザードが ImageMosaic、JPEG の WorldImage、4 GiB までのファイルを移行し、レイヤーのタイトル・説明・キーワード・範囲・透明色もそのまま引き継ぎます。
- 地図がレイヤーごとに 1 万件までしか描画せず図形が欠ける問題を修正しました。10 万件まで描画し、上限を調整できます。
- 大きな GeoPackage を開く速度と範囲検索の速度を大幅に向上し、100 万件を超えるレイヤーの件数を正確に表示します。
- 縮小画像のない大きな画像も全体表示で描画します。
- 自己交差するポリゴンを含む GeoPackage・PostGIS レイヤーをエラーなく開けます。
- 地図や大きな WFS リクエストが集中しても、管理コンソール・REST・他のサービスが遅れずに応答します。ヘルスチェックは同時リクエスト上限を待ちません。
- バックアップと復元にリクエスト制限のルールが含まれます。
- CSW レコードを ISO 19139 形式でも提供します。
- 1 つのワークスペースのレイヤーだけを提供する CSW アドレス（/ワークスペース/csw）を追加しました。

## What's new [zh]

- 修复了数据文件夹中存在大于 64 MiB 的文件时服务器无法重新启动的问题。
- GeoServer 迁移向导现在可以迁移 ImageMosaic、JPEG WorldImage 以及最大 4 GiB 的文件，并保留图层的标题、描述、关键字、范围和透明色。
- 修复了地图每个图层只绘制 1 万个要素而导致图形缺失的问题。现在最多绘制 10 万个，并可调整上限。
- 大幅提高了打开大型 GeoPackage 和按范围查询的速度，并准确显示超过 100 万个要素的图层总数。
- 没有概览的大型影像也可以全图显示。
- 包含自相交多边形的 GeoPackage 和 PostGIS 图层可以正常打开。
- 即使地图或大型 WFS 请求集中到来，管理控制台、REST 和其他服务也能及时响应。健康检查不再等待并发上限。
- 备份与恢复现在包含请求限制规则。
- CSW 记录现在也可以 ISO 19139 格式提供。
- 新增只提供单个工作区图层的 CSW 地址（/工作区/csw）。

## What's new [zh-hant]

- 修正了資料夾中有大於 64 MiB 的檔案時伺服器無法重新啟動的問題。
- GeoServer 移轉精靈現在可以移轉 ImageMosaic、JPEG WorldImage 以及最大 4 GiB 的檔案，並保留圖層的標題、描述、關鍵字、範圍和透明色。
- 修正了地圖每個圖層只繪製 1 萬個圖徵而導致圖形缺漏的問題。現在最多繪製 10 萬個，並可調整上限。
- 大幅提升開啟大型 GeoPackage 和依範圍查詢的速度，並準確顯示超過 100 萬個圖徵的圖層總數。
- 沒有概觀的大型影像也可以全圖顯示。
- 包含自相交多邊形的 GeoPackage 和 PostGIS 圖層可以正常開啟。
- 即使地圖或大型 WFS 請求集中湧入，管理主控台、REST 和其他服務也能及時回應。健康檢查不再等待同時請求上限。
- 備份與還原現在包含請求限制規則。
- CSW 記錄現在也可以 ISO 19139 格式提供。
- 新增只提供單一工作區圖層的 CSW 位址（/工作區/csw）。

## What's new [de]

- Behoben: Der Server startete nicht neu, wenn der Datenordner eine Datei über 64 MiB enthielt.
- Der GeoServer-Migrationsassistent überträgt jetzt ImageMosaic, JPEG-WorldImage und Dateien bis 4 GiB und übernimmt Titel, Beschreibungen, Schlüsselwörter, Ausdehnungen und transparente Farben der Layer.
- Behoben: Karten zeichneten nur 10.000 Objekte je Layer, sodass Formen fehlten. Jetzt werden bis zu 100.000 gezeichnet; die Grenze ist anpassbar.
- Große GeoPackages öffnen sich deutlich schneller und lassen sich schneller nach Gebiet abfragen; Layer mit mehr als einer Million Objekten zeigen die genaue Anzahl.
- Große Bilder ohne Übersichten lassen sich in voller Ausdehnung anzeigen.
- GeoPackage- und PostGIS-Layer mit sich selbst schneidenden Polygonen öffnen sich ohne Fehler.
- Verwaltungskonsole, REST und andere Dienste antworten auch bei vielen gleichzeitigen Karten- oder großen WFS-Anfragen zügig. Zustandsprüfungen warten nicht mehr auf das Limit gleichzeitiger Anfragen.
- Sicherung und Wiederherstellung enthalten jetzt die Regeln der Anfragelimits.
- CSW-Datensätze stehen jetzt auch im Format ISO 19139 bereit.
- CSW-Adressen hinzugefügt, die nur die Layer eines Arbeitsbereichs anbieten (/Arbeitsbereich/csw).

## What's new [fr]

- Correction : le serveur ne redémarrait pas si le dossier de données contenait un fichier de plus de 64 Mio.
- L’assistant de migration GeoServer transfère désormais ImageMosaic, WorldImage JPEG et les fichiers jusqu’à 4 Gio, et conserve titres, descriptions, mots-clés, emprises et couleurs transparentes des couches.
- Correction : les cartes ne dessinaient que 10 000 entités par couche et des formes manquaient. Jusqu’à 100 000 sont désormais dessinées ; la limite est réglable.
- L’ouverture des grands GeoPackages et leur interrogation par zone sont bien plus rapides, et les couches de plus d’un million d’entités affichent leur nombre exact.
- Les grandes images sans aperçus peuvent être affichées en entier.
- Les couches GeoPackage et PostGIS contenant des polygones auto-intersectants s’ouvrent sans erreur.
- La console d’administration, REST et les autres services continuent de répondre rapidement lors d’un afflux de requêtes de cartes ou de grandes requêtes WFS. Les contrôles d’état n’attendent plus la limite de requêtes simultanées.
- La sauvegarde et la restauration incluent désormais les règles de limites de requêtes.
- Les enregistrements CSW sont désormais aussi disponibles au format ISO 19139.
- Ajout d’adresses CSW proposant les couches d’un seul espace de travail (/espace/csw).

## What's new [es]

- Se corrigió que el servidor no se reiniciara cuando la carpeta de datos contenía un archivo de más de 64 MiB.
- El asistente de migración de GeoServer ahora traslada ImageMosaic, WorldImage JPEG y archivos de hasta 4 GiB, y conserva títulos, descripciones, palabras clave, extensiones y colores transparentes de las capas.
- Se corrigió que los mapas dibujaran solo 10 000 entidades por capa y faltaran formas. Ahora se dibujan hasta 100 000 y el límite se puede ajustar.
- Abrir GeoPackages grandes y consultarlos por zona es mucho más rápido, y las capas con más de un millón de entidades muestran su número exacto.
- Las imágenes grandes sin vistas generales se pueden mostrar completas.
- Las capas de GeoPackage y PostGIS con polígonos que se cruzan a sí mismos se abren sin errores.
- La consola de administración, REST y los demás servicios siguen respondiendo con rapidez ante picos de solicitudes de mapas o de WFS grandes. Las comprobaciones de estado ya no esperan al límite de solicitudes simultáneas.
- La copia de seguridad y la restauración incluyen ahora las reglas de límites de solicitudes.
- Los registros CSW ahora también están disponibles en formato ISO 19139.
- Se han añadido direcciones CSW que ofrecen las capas de un solo espacio de trabajo (/espacio/csw).

## What's new [pt]

- Corrigido o problema que impedia o servidor de reiniciar quando a pasta de dados continha um ficheiro com mais de 64 MiB.
- O assistente de migração do GeoServer passa a mover ImageMosaic, WorldImage JPEG e ficheiros até 4 GiB, e mantém títulos, descrições, palavras-chave, limites e cores transparentes das camadas.
- Corrigido o problema em que os mapas desenhavam só 10 000 elementos por camada e faltavam formas. São agora desenhados até 100 000 e o limite é ajustável.
- Abrir GeoPackages grandes e consultá-los por área é muito mais rápido, e as camadas com mais de um milhão de elementos indicam o número exato.
- As imagens grandes sem vistas gerais podem ser mostradas na totalidade.
- As camadas GeoPackage e PostGIS com polígonos que se intersetam a si próprios abrem sem erros.
- A consola de administração, o REST e os outros serviços continuam a responder rapidamente durante picos de pedidos de mapas ou de WFS grandes. As verificações de estado já não esperam pelo limite de pedidos simultâneos.
- A cópia de segurança e o restauro incluem agora as regras de limites de pedidos.
- Os registos CSW estão agora também disponíveis no formato ISO 19139.
- Adicionados endereços CSW que oferecem as camadas de um único espaço de trabalho (/espaço/csw).

## What's new [it]

- Corretto il mancato riavvio del server quando la cartella dati contiene un file più grande di 64 MiB.
- La procedura guidata di migrazione da GeoServer ora trasferisce ImageMosaic, WorldImage JPEG e file fino a 4 GiB e conserva titoli, descrizioni, parole chiave, estensioni e colori trasparenti dei layer.
- Corrette le mappe che disegnavano solo 10.000 elementi per layer lasciando forme mancanti. Ora se ne disegnano fino a 100.000 e il limite è regolabile.
- L’apertura di GeoPackage di grandi dimensioni e le interrogazioni per area sono molto più veloci, e i layer con oltre un milione di elementi mostrano il numero esatto.
- Le immagini grandi senza panoramiche possono essere mostrate per intero.
- I layer GeoPackage e PostGIS con poligoni autointersecanti si aprono senza errori.
- La console di amministrazione, REST e gli altri servizi continuano a rispondere prontamente anche con picchi di richieste di mappe o WFS di grandi dimensioni. I controlli di stato non attendono più il limite di richieste simultanee.
- Backup e ripristino includono ora le regole dei limiti di richieste.
- I record CSW sono ora disponibili anche in formato ISO 19139.
- Aggiunti indirizzi CSW che offrono i livelli di una sola area di lavoro (/area/csw).

## What's new [ru]

- Исправлено: сервер не перезапускался, если в папке данных был файл больше 64 МиБ.
- Мастер перехода с GeoServer теперь переносит ImageMosaic, WorldImage в формате JPEG и файлы до 4 ГиБ и сохраняет названия, описания, ключевые слова, границы и прозрачные цвета слоёв.
- Исправлено: карты рисовали только 10 000 объектов на слой, и часть фигур пропадала. Теперь рисуется до 100 000, предел можно изменить.
- Открытие больших GeoPackage и запросы по области стали намного быстрее, а слои с более чем миллионом объектов показывают точное количество.
- Большие изображения без обзорных уровней можно показывать целиком.
- Слои GeoPackage и PostGIS с самопересекающимися полигонами открываются без ошибок.
- Консоль администрирования, REST и другие службы своевременно отвечают даже при наплыве запросов карт или больших запросов WFS. Проверки состояния больше не ждут лимита одновременных запросов.
- Резервное копирование и восстановление теперь включают правила ограничений запросов.
- Записи CSW теперь доступны и в формате ISO 19139.
- Добавлены адреса CSW, предоставляющие слои одной рабочей области (/область/csw).

## What's new [uk]

- Виправлено: сервер не перезапускався, якщо в папці даних був файл понад 64 МіБ.
- Майстер переходу з GeoServer тепер переносить ImageMosaic, WorldImage у форматі JPEG і файли до 4 ГіБ та зберігає назви, описи, ключові слова, межі й прозорі кольори шарів.
- Виправлено: карти малювали лише 10 000 об’єктів на шар, і частина фігур зникала. Тепер малюється до 100 000, межу можна змінити.
- Відкриття великих GeoPackage і запити за областю стали значно швидшими, а шари з понад мільйоном об’єктів показують точну кількість.
- Великі зображення без оглядових рівнів можна показувати повністю.
- Шари GeoPackage і PostGIS із самоперетинними полігонами відкриваються без помилок.
- Консоль адміністрування, REST та інші служби вчасно відповідають навіть під час напливу запитів карт або великих запитів WFS. Перевірки стану більше не чекають на ліміт одночасних запитів.
- Резервне копіювання та відновлення тепер містять правила обмежень запитів.
- Записи CSW тепер доступні й у форматі ISO 19139.
- Додано адреси CSW, що надають шари однієї робочої області (/область/csw).

## What's new [pl]

- Naprawiono brak ponownego uruchomienia serwera, gdy folder danych zawierał plik większy niż 64 MiB.
- Kreator migracji z GeoServera przenosi teraz ImageMosaic, WorldImage JPEG i pliki do 4 GiB oraz zachowuje tytuły, opisy, słowa kluczowe, zasięgi i przezroczyste kolory warstw.
- Naprawiono mapy rysujące tylko 10 000 obiektów na warstwę, przez co brakowało kształtów. Teraz rysowanych jest do 100 000, a limit można zmienić.
- Otwieranie dużych plików GeoPackage i zapytania o obszar są znacznie szybsze, a warstwy z ponad milionem obiektów pokazują dokładną liczbę.
- Duże obrazy bez podglądów można wyświetlać w całości.
- Warstwy GeoPackage i PostGIS z samoprzecinającymi się wielokątami otwierają się bez błędów.
- Konsola administracyjna, REST i inne usługi odpowiadają na czas nawet przy natłoku żądań map lub dużych żądań WFS. Kontrole stanu nie czekają już na limit równoczesnych żądań.
- Kopia zapasowa i przywracanie obejmują teraz reguły limitów żądań.
- Rekordy CSW są teraz dostępne także w formacie ISO 19139.
- Dodano adresy CSW udostępniające warstwy jednego obszaru roboczego (/obszar/csw).

## What's new [cs]

- Opraveno: server se znovu nespustil, když datová složka obsahovala soubor větší než 64 MiB.
- Průvodce přechodem z GeoServeru nyní přenáší ImageMosaic, WorldImage ve formátu JPEG a soubory do 4 GiB a zachovává názvy, popisy, klíčová slova, rozsahy a průhledné barvy vrstev.
- Opraveno: mapy kreslily jen 10 000 prvků na vrstvu a některé tvary chyběly. Nyní se kreslí až 100 000 a limit lze upravit.
- Otevírání velkých souborů GeoPackage a dotazy podle oblasti jsou mnohem rychlejší a vrstvy s více než milionem prvků ukazují přesný počet.
- Velké snímky bez přehledů lze zobrazit celé.
- Vrstvy GeoPackage a PostGIS s polygony protínajícími samy sebe se otevírají bez chyb.
- Konzole pro správu, REST a další služby odpovídají včas i při náporu požadavků na mapy nebo velkých požadavků WFS. Kontroly stavu už nečekají na limit souběžných požadavků.
- Zálohování a obnovení nyní zahrnuje pravidla limitů požadavků.
- Záznamy CSW jsou nyní k dispozici i ve formátu ISO 19139.
- Přidány adresy CSW nabízející vrstvy jediného pracovního prostoru (/prostor/csw).

## What's new [hu]

- Javítva: a kiszolgáló nem indult újra, ha az adatmappában 64 MiB-nál nagyobb fájl volt.
- A GeoServer-áttérési varázsló már ImageMosaic, JPEG WorldImage és legfeljebb 4 GiB méretű fájlokat is áthelyez, és megőrzi a rétegek címét, leírását, kulcsszavait, kiterjedését és átlátszó színét.
- Javítva: a térképek rétegenként csak 10 000 elemet rajzoltak ki, ezért alakzatok hiányoztak. Most legfeljebb 100 000 jelenik meg, és a korlát állítható.
- A nagy GeoPackage fájlok megnyitása és terület szerinti lekérdezése sokkal gyorsabb, az egymilliónál több elemet tartalmazó rétegek pontos darabszámot mutatnak.
- Az áttekintő képek nélküli nagy képek teljes kiterjedésükben is megjeleníthetők.
- Az önmagukat metsző sokszögeket tartalmazó GeoPackage- és PostGIS-rétegek hiba nélkül megnyílnak.
- A felügyeleti konzol, a REST és a többi szolgáltatás akkor is időben válaszol, ha egyszerre sok térkép- vagy nagy WFS-kérés érkezik. Az állapotellenőrzés már nem vár az egyidejű kérések korlátjára.
- A biztonsági mentés és visszaállítás mostantól a kéréskorlátok szabályait is tartalmazza.
- A CSW-rekordok mostantól ISO 19139 formátumban is elérhetők.
- Új CSW-címek, amelyek egyetlen munkaterület rétegeit kínálják (/munkaterület/csw).

## What's new [ro]

- S-a remediat problema prin care serverul nu repornea dacă dosarul de date conținea un fișier mai mare de 64 MiB.
- Asistentul de migrare din GeoServer mută acum ImageMosaic, WorldImage JPEG și fișiere de până la 4 GiB și păstrează titlurile, descrierile, cuvintele-cheie, întinderile și culorile transparente ale straturilor.
- S-a remediat problema hărților care desenau doar 10.000 de entități pe strat, lipsind forme. Acum se desenează până la 100.000, iar limita poate fi ajustată.
- Deschiderea fișierelor GeoPackage mari și interogarea lor după zonă sunt mult mai rapide, iar straturile cu peste un milion de entități arată numărul exact.
- Imaginile mari fără imagini de ansamblu pot fi afișate integral.
- Straturile GeoPackage și PostGIS cu poligoane care se autointersectează se deschid fără erori.
- Consola de administrare, REST și celelalte servicii răspund prompt chiar și la valuri de cereri de hărți sau cereri WFS mari. Verificările de stare nu mai așteaptă limita de cereri simultane.
- Copia de rezervă și restaurarea includ acum regulile limitelor de cereri.
- Înregistrările CSW sunt acum disponibile și în format ISO 19139.
- Au fost adăugate adrese CSW care oferă straturile unui singur spațiu de lucru (/spațiu/csw).

## What's new [nl]

- Opgelost: de server startte niet opnieuw als de gegevensmap een bestand groter dan 64 MiB bevatte.
- De GeoServer-migratiewizard verplaatst nu ook ImageMosaic, JPEG-WorldImage en bestanden tot 4 GiB, en behoudt titels, beschrijvingen, trefwoorden, begrenzingen en transparante kleuren van lagen.
- Opgelost: kaarten tekenden slechts 10.000 objecten per laag, waardoor vormen ontbraken. Nu worden er tot 100.000 getekend en de limiet is instelbaar.
- Grote GeoPackages openen en per gebied opvragen gaat veel sneller, en lagen met meer dan een miljoen objecten tonen het exacte aantal.
- Grote afbeeldingen zonder overzichten kunnen volledig worden getoond.
- GeoPackage- en PostGIS-lagen met zichzelf snijdende polygonen openen zonder fouten.
- De beheerconsole, REST en andere services blijven vlot reageren bij pieken in kaart- of grote WFS-verzoeken. Statuscontroles wachten niet meer op de limiet voor gelijktijdige verzoeken.
- Back-up en herstel bevatten nu de regels voor verzoeklimieten.
- CSW-records zijn nu ook beschikbaar in ISO 19139-indeling.
- CSW-adressen toegevoegd die de lagen van één werkruimte aanbieden (/werkruimte/csw).

## What's new [sv]

- Åtgärdat: servern startade inte om när datamappen innehöll en fil större än 64 MiB.
- Guiden för övergång från GeoServer flyttar nu ImageMosaic, JPEG WorldImage och filer upp till 4 GiB och behåller lagrens titlar, beskrivningar, nyckelord, utbredning och genomskinliga färger.
- Åtgärdat: kartor ritade bara 10 000 objekt per lager så att former saknades. Nu ritas upp till 100 000 och gränsen kan justeras.
- Det går mycket snabbare att öppna stora GeoPackage-filer och söka i dem per område, och lager med fler än en miljon objekt visar exakt antal.
- Stora bilder utan översikter kan visas i sin helhet.
- GeoPackage- och PostGIS-lager med självkorsande polygoner öppnas utan fel.
- Administrationskonsolen, REST och andra tjänster svarar snabbt även vid många samtidiga kartbegäranden eller stora WFS-begäranden. Hälsokontroller väntar inte längre på gränsen för samtidiga begäranden.
- Säkerhetskopiering och återställning omfattar nu reglerna för begränsning av begäranden.
- CSW-poster finns nu även i formatet ISO 19139.
- CSW-adresser som erbjuder lagren i en enda arbetsyta har lagts till (/arbetsyta/csw).

## What's new [da]

- Rettet: serveren genstartede ikke, når datamappen indeholdt en fil på over 64 MiB.
- Guiden til skift fra GeoServer flytter nu ImageMosaic, JPEG WorldImage og filer på op til 4 GiB og bevarer lagenes titler, beskrivelser, nøgleord, udstrækning og gennemsigtige farver.
- Rettet: kort tegnede kun 10.000 objekter pr. lag, så former manglede. Nu tegnes op til 100.000, og grænsen kan justeres.
- Det er meget hurtigere at åbne store GeoPackage-filer og søge i dem efter område, og lag med over en million objekter viser det nøjagtige antal.
- Store billeder uden oversigter kan vises i fuld udstrækning.
- GeoPackage- og PostGIS-lag med selvskærende polygoner åbnes uden fejl.
- Administrationskonsollen, REST og andre tjenester svarer hurtigt, selv når der kommer mange kort- eller store WFS-forespørgsler på én gang. Tilstandskontroller venter ikke længere på grænsen for samtidige forespørgsler.
- Sikkerhedskopiering og gendannelse omfatter nu reglerne for forespørgselsgrænser.
- CSW-poster er nu også tilgængelige i ISO 19139-format.
- Tilføjet CSW-adresser, der tilbyder lagene i et enkelt arbejdsområde (/arbejdsområde/csw).

## What's new [nb]

- Rettet: serveren startet ikke på nytt når datamappen inneholdt en fil på over 64 MiB.
- Veiviseren for overgang fra GeoServer flytter nå ImageMosaic, JPEG WorldImage og filer på opptil 4 GiB og beholder lagenes titler, beskrivelser, nøkkelord, utstrekning og gjennomsiktige farger.
- Rettet: kart tegnet bare 10 000 objekter per lag, slik at former manglet. Nå tegnes opptil 100 000, og grensen kan justeres.
- Det går mye raskere å åpne store GeoPackage-filer og søke i dem etter område, og lag med over én million objekter viser nøyaktig antall.
- Store bilder uten oversikter kan vises i full utstrekning.
- GeoPackage- og PostGIS-lag med selvkryssende polygoner åpnes uten feil.
- Administrasjonskonsollen, REST og andre tjenester svarer raskt selv når det kommer mange kart- eller store WFS-forespørsler samtidig. Tilstandskontroller venter ikke lenger på grensen for samtidige forespørsler.
- Sikkerhetskopiering og gjenoppretting omfatter nå reglene for forespørselsgrenser.
- CSW-poster er nå også tilgjengelige i ISO 19139-format.
- La til CSW-adresser som tilbyr lagene i ett enkelt arbeidsområde (/arbeidsområde/csw).

## What's new [fi]

- Korjattu: palvelin ei käynnistynyt uudelleen, jos datakansiossa oli yli 64 MiB:n tiedosto.
- Ohjattu siirtyminen GeoServeristä siirtää nyt myös ImageMosaicin, JPEG-muotoisen WorldImagen ja enintään 4 GiB:n tiedostot ja säilyttää tasojen otsikot, kuvaukset, avainsanat, rajat ja läpinäkyvät värit.
- Korjattu: kartat piirsivät vain 10 000 kohdetta tasoa kohden, jolloin kuvioita puuttui. Nyt piirretään enintään 100 000, ja rajaa voi säätää.
- Suurten GeoPackage-tiedostojen avaaminen ja aluehaut ovat paljon nopeampia, ja yli miljoonan kohteen tasot näyttävät tarkan määrän.
- Suuret kuvat ilman yleiskuvatasoja voidaan näyttää kokonaan.
- GeoPackage- ja PostGIS-tasot, joissa on itseään leikkaavia monikulmioita, avautuvat ilman virheitä.
- Hallintakonsoli, REST ja muut palvelut vastaavat ajallaan, vaikka kartta- tai suuria WFS-pyyntöjä tulisi ruuhkaksi asti. Tilatarkistukset eivät enää odota samanaikaisten pyyntöjen rajaa.
- Varmuuskopiointi ja palautus sisältävät nyt pyyntörajojen säännöt.
- CSW-tietueet ovat nyt saatavilla myös ISO 19139 -muodossa.
- Lisätty CSW-osoitteet, jotka tarjoavat yhden työtilan tasot (/työtila/csw).

## What's new [el]

- Διορθώθηκε η αδυναμία επανεκκίνησης του διακομιστή όταν ο φάκελος δεδομένων περιείχε αρχείο μεγαλύτερο από 64 MiB.
- Ο οδηγός μετάβασης από GeoServer μεταφέρει πλέον ImageMosaic, WorldImage JPEG και αρχεία έως 4 GiB και διατηρεί τίτλους, περιγραφές, λέξεις-κλειδιά, όρια και διαφανή χρώματα των επιπέδων.
- Διορθώθηκε η σχεδίαση μόνο 10.000 στοιχείων ανά επίπεδο, που άφηνε σχήματα εκτός. Τώρα σχεδιάζονται έως 100.000 και το όριο ρυθμίζεται.
- Το άνοιγμα μεγάλων GeoPackage και τα ερωτήματα ανά περιοχή είναι πολύ ταχύτερα, και τα επίπεδα με πάνω από ένα εκατομμύριο στοιχεία δείχνουν τον ακριβή αριθμό.
- Μεγάλες εικόνες χωρίς επισκοπήσεις μπορούν να εμφανιστούν ολόκληρες.
- Τα επίπεδα GeoPackage και PostGIS με αυτοτεμνόμενα πολύγωνα ανοίγουν χωρίς σφάλματα.
- Η κονσόλα διαχείρισης, το REST και οι άλλες υπηρεσίες ανταποκρίνονται έγκαιρα ακόμη και σε αιχμές αιτημάτων χαρτών ή μεγάλων αιτημάτων WFS. Οι έλεγχοι κατάστασης δεν περιμένουν πλέον το όριο ταυτόχρονων αιτημάτων.
- Τα αντίγραφα ασφαλείας και η επαναφορά περιλαμβάνουν πλέον τους κανόνες ορίων αιτημάτων.
- Οι εγγραφές CSW διατίθενται πλέον και σε μορφή ISO 19139.
- Προστέθηκαν διευθύνσεις CSW που προσφέρουν τα επίπεδα ενός μόνο χώρου εργασίας (/χώρος/csw).

## What's new [tr]

- Veri klasöründe 64 MiB'den büyük bir dosya olduğunda sunucunun yeniden başlamaması sorunu giderildi.
- GeoServer geçiş sihirbazı artık ImageMosaic, JPEG WorldImage ve 4 GiB'a kadar dosyaları taşır; katmanların başlık, açıklama, anahtar sözcük, kapsam ve saydam renklerini korur.
- Haritaların katman başına yalnızca 10.000 öğe çizip şekilleri eksik bırakması sorunu giderildi. Artık 100.000'e kadar çizilir ve sınır ayarlanabilir.
- Büyük GeoPackage dosyalarını açmak ve alana göre sorgulamak çok daha hızlıdır; bir milyondan fazla öğeli katmanlar tam sayıyı gösterir.
- Genel görünümü olmayan büyük görüntüler bütün olarak gösterilebilir.
- Kendisiyle kesişen çokgenler içeren GeoPackage ve PostGIS katmanları hatasız açılır.
- Harita veya büyük WFS istekleri yoğunlaştığında da yönetim konsolu, REST ve diğer hizmetler zamanında yanıt verir. Durum denetimleri artık eşzamanlı istek sınırını beklemez.
- Yedekleme ve geri yükleme artık istek sınırı kurallarını da içerir.
- CSW kayıtları artık ISO 19139 biçiminde de sunuluyor.
- Tek bir çalışma alanının katmanlarını sunan CSW adresleri eklendi (/çalışma-alanı/csw).

## What's new [id]

- Memperbaiki server yang gagal dimulai ulang saat folder data berisi file lebih besar dari 64 MiB.
- Wizard migrasi GeoServer kini memindahkan ImageMosaic, WorldImage JPEG, dan file hingga 4 GiB, serta mempertahankan judul, deskripsi, kata kunci, batas, dan warna transparan layer.
- Memperbaiki peta yang hanya menggambar 10.000 fitur per layer sehingga ada bentuk yang hilang. Kini hingga 100.000 digambar dan batasnya dapat diatur.
- Membuka GeoPackage besar dan mengkuerinya menurut area jauh lebih cepat, dan layer dengan lebih dari satu juta fitur menampilkan jumlah yang tepat.
- Citra besar tanpa ikhtisar dapat ditampilkan secara penuh.
- Layer GeoPackage dan PostGIS yang berisi poligon berpotongan sendiri terbuka tanpa kesalahan.
- Konsol admin, REST, dan layanan lain tetap merespons tepat waktu saat permintaan peta atau WFS besar melonjak. Pemeriksaan kesehatan tidak lagi menunggu batas permintaan bersamaan.
- Pencadangan dan pemulihan kini mencakup aturan batas permintaan.
- Rekaman CSW kini juga tersedia dalam format ISO 19139.
- Menambahkan alamat CSW yang menyediakan lapisan dari satu ruang kerja saja (/ruang-kerja/csw).

## What's new [vi]

- Đã sửa lỗi máy chủ không khởi động lại được khi thư mục dữ liệu có tệp lớn hơn 64 MiB.
- Trình hướng dẫn chuyển từ GeoServer nay chuyển được ImageMosaic, WorldImage JPEG và tệp tới 4 GiB, đồng thời giữ nguyên tiêu đề, mô tả, từ khóa, phạm vi và màu trong suốt của lớp.
- Đã sửa lỗi bản đồ chỉ vẽ 10.000 đối tượng mỗi lớp khiến thiếu hình. Nay vẽ tới 100.000 và có thể điều chỉnh giới hạn.
- Mở GeoPackage lớn và truy vấn theo vùng nhanh hơn nhiều, và lớp có hơn một triệu đối tượng hiển thị đúng số lượng.
- Ảnh lớn không có ảnh tổng quan vẫn hiển thị được toàn bộ.
- Các lớp GeoPackage và PostGIS có đa giác tự cắt mở được mà không báo lỗi.
- Bảng điều khiển quản trị, REST và các dịch vụ khác vẫn phản hồi kịp thời khi có nhiều yêu cầu bản đồ hoặc yêu cầu WFS lớn dồn dập. Kiểm tra tình trạng không còn phải chờ giới hạn yêu cầu đồng thời.
- Sao lưu và khôi phục nay bao gồm các quy tắc giới hạn yêu cầu.
- Bản ghi CSW nay cũng có ở định dạng ISO 19139.
- Đã thêm địa chỉ CSW chỉ cung cấp các lớp của một không gian làm việc (/không-gian/csw).
