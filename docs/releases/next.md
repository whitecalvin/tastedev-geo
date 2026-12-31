# 다음 판에서 달라진 것

<!-- 출시 도구가 다음 출시 때 아래 목록을 docs/releases/vX.Y.Z.md 의 "## 이번 판에서 달라진 것" 절로 옮기고 이 파일을 비운다.
     한 줄 = 쓰는 사람이 알아챌 변화 하나("- " 로 시작). **굵게** · `코드` 표시는 사이트에서 떼어 낸다.
     내부 호스트 · IP · 경로 · 계획 번호 · chore/docs/test 류는 적지 않는다(적어도 출시 도구가 뺀다). 비어 있으면 절을 넣지 않는다. -->

## 이번 판에서 달라진 것

- Apple Silicon Mac(macOS 14 이상)용 설치 파일(dmg)을 제공합니다. 앱을 열면 서버와 관리 콘솔이 함께 시작되고, 처음 실행할 때 필요한 설정이 만들어집니다.
- 기본 키가 없는 PostGIS 테이블과 뷰도 지도와 피처 조회로 제공합니다. 이런 레이어는 편집할 수 없습니다.
- 읽지 못해 빠졌던 PostGIS 레이어는 테이블이나 권한을 고치면 서버를 다시 시작하지 않아도 자동으로 나타납니다.
- WCS 2.0.1에서 여러 커버리지의 정보를 한 번에 조회할 수 있습니다. WCS 1.0.0의 버전 협상과 오류, WFS 1.0.0의 잠금 응답은 표준 형식을 따릅니다.
- 이름에 마침표나 하이픈이 있는 PostGIS 컬럼을 사용할 수 있습니다. WFS 편집 요청의 조건에 접두사가 붙은 속성 이름도 쓸 수 있습니다.
- OGC API Features가 날짜 변경선을 넘는 범위와 높이를 포함한 범위를 받습니다. 지원하지 않는 요청 매개변수는 무시하지 않고 오류로 알립니다.
- WMS와 WMTS 서비스 정보에 범례 그림의 크기가 표시되고, CSW에서 요청 검증과 날짜 항목 조회를 할 수 있습니다.

## What's new [en]

- An installer (dmg) for Apple Silicon Macs (macOS 14 or later) is now available. Opening the app starts the server and the admin console together and creates the settings on first launch.
- PostGIS tables and views without a primary key are now served as maps and features. These layers cannot be edited.
- PostGIS layers left out because their table could not be read return automatically once the table or its permissions are fixed, without a server restart.
- WCS 2.0.1 can now describe several coverages in one request. WCS 1.0.0 version negotiation and errors, and WFS 1.0.0 lock responses, now follow the standard format.
- PostGIS columns with a period or hyphen in their name can now be used. Filters in WFS edit requests also accept prefixed property names.
- OGC API Features accepts bounding boxes that cross the antimeridian or include height. Unsupported request parameters now return an error instead of being ignored.
- WMS and WMTS service information now states the size of legend images, and CSW supports request validation and the date element.

## What's new [ja]

- Apple Silicon 搭載 Mac(macOS 14 以降)用のインストーラー(dmg)を提供します。アプリを開くとサーバーと管理コンソールが一緒に起動し、初回起動時に必要な設定が作成されます。
- 主キーのない PostGIS のテーブルとビューも、地図とフィーチャとして提供します。これらのレイヤーは編集できません。
- 読み取れずに除外されていた PostGIS レイヤーは、テーブルや権限を修正すると、サーバーを再起動しなくても自動的に表示されます。
- WCS 2.0.1で複数のカバレッジの情報を一度に取得できます。WCS 1.0.0のバージョン交渉とエラー、WFS 1.0.0のロック応答は標準の形式に従います。
- 名前にピリオドやハイフンを含むPostGISの列を使用できます。WFS編集リクエストの条件で、接頭辞付きの属性名も使えます。
- OGC API Featuresが日付変更線をまたぐ範囲と高さを含む範囲を受け付けます。対応していないパラメーターは無視せず、エラーで知らせます。
- WMSとWMTSのサービス情報に凡例画像のサイズが表示され、CSWでリクエストの検証と日付項目の取得ができます。

## What's new [zh]

- 现在提供适用于 Apple Silicon Mac(macOS 14 或更高版本)的安装文件(dmg)。打开应用会同时启动服务器和管理控制台,并在首次启动时创建所需设置。
- 没有主键的 PostGIS 表和视图现在也可以作为地图和要素提供。这些图层不能编辑。
- 因无法读取而被排除的 PostGIS 图层，在修复表或权限后会自动恢复，无需重新启动服务器。
- WCS 2.0.1 可以一次查询多个覆盖的信息。WCS 1.0.0 的版本协商和错误以及 WFS 1.0.0 的锁定响应遵循标准格式。
- 可以使用名称中含有句点或连字符的 PostGIS 列。WFS 编辑请求的条件中也可以使用带前缀的属性名。
- OGC API Features 接受跨越国际日期变更线的范围和包含高度的范围。不支持的请求参数不再被忽略，而是返回错误。
- WMS 和 WMTS 的服务信息会显示图例图像的尺寸，CSW 支持请求验证和日期元素查询。

## What's new [zh-hant]

- 現在提供適用於 Apple Silicon Mac(macOS 14 或以上版本)的安裝檔(dmg)。開啟應用程式會同時啟動伺服器和管理主控台,並在首次啟動時建立所需設定。
- 沒有主鍵的 PostGIS 資料表和檢視表現在也能以地圖和圖徵提供。這些圖層無法編輯。
- 因無法讀取而被排除的 PostGIS 圖層，在修正資料表或權限後會自動恢復，不需重新啟動伺服器。
- WCS 2.0.1 可以一次查詢多個涵蓋的資訊。WCS 1.0.0 的版本協商和錯誤以及 WFS 1.0.0 的鎖定回應遵循標準格式。
- 可以使用名稱中含有句點或連字號的 PostGIS 欄位。WFS 編輯要求的條件中也可以使用帶前綴的屬性名稱。
- OGC API Features 接受跨越國際換日線的範圍和包含高度的範圍。不支援的要求參數不再被忽略，而是傳回錯誤。
- WMS 和 WMTS 的服務資訊會顯示圖例影像的尺寸，CSW 支援要求驗證和日期元素查詢。

## What's new [de]

- Für Macs mit Apple Silicon (ab macOS 14) gibt es jetzt eine Installationsdatei (dmg). Beim Öffnen der App starten Server und Verwaltungskonsole gemeinsam; beim ersten Start werden die Einstellungen angelegt.
- PostGIS-Tabellen und -Sichten ohne Primärschlüssel werden jetzt als Karten und Features bereitgestellt. Diese Layer können nicht bearbeitet werden.
- PostGIS-Layer, deren Tabelle nicht lesbar war, erscheinen nach Korrektur der Tabelle oder der Berechtigungen automatisch wieder, ohne Neustart des Servers.
- WCS 2.0.1 kann mehrere Coverages in einer Anfrage beschreiben. Versionsaushandlung und Fehler in WCS 1.0.0 sowie Sperrantworten in WFS 1.0.0 folgen dem Standardformat.
- PostGIS-Spalten mit Punkt oder Bindestrich im Namen können verwendet werden. Filter in WFS-Bearbeitungsanfragen akzeptieren auch Eigenschaftsnamen mit Präfix.
- OGC API Features akzeptiert Bereiche über die Datumsgrenze hinweg und Bereiche mit Höhe. Nicht unterstützte Anfrageparameter werden nicht mehr ignoriert, sondern als Fehler gemeldet.
- Die Dienstinformationen von WMS und WMTS nennen die Größe der Legendenbilder. CSW unterstützt die Prüfung von Anfragen und das Datumselement.

## What's new [fr]

- Un fichier d’installation (dmg) est désormais disponible pour les Mac Apple Silicon (macOS 14 ou ultérieur). L’ouverture de l’app démarre le serveur et la console d’administration, et crée les réglages au premier lancement.
- Les tables et vues PostGIS sans clé primaire sont désormais proposées sous forme de cartes et d’entités. Ces couches ne sont pas modifiables.
- Les couches PostGIS écartées faute de pouvoir lire leur table reviennent automatiquement une fois la table ou ses droits corrigés, sans redémarrer le serveur.
- WCS 2.0.1 peut décrire plusieurs couvertures en une seule requête. La négociation de version et les erreurs de WCS 1.0.0, ainsi que les réponses de verrouillage de WFS 1.0.0, suivent le format standard.
- Les colonnes PostGIS dont le nom contient un point ou un trait d'union sont utilisables. Les filtres des requêtes d'édition WFS acceptent aussi les noms de propriété préfixés.
- OGC API Features accepte les emprises qui traversent l'antiméridien ou incluent l'altitude. Les paramètres non pris en charge renvoient une erreur au lieu d'être ignorés.
- Les informations de service WMS et WMTS indiquent la taille des images de légende. CSW permet de valider une requête et de demander l'élément date.

## What's new [es]

- Ya hay un instalador (dmg) para Mac con Apple Silicon (macOS 14 o posterior). Al abrir la aplicación se inician juntos el servidor y la consola de administración, y en el primer inicio se crean los ajustes.
- Las tablas y vistas de PostGIS sin clave primaria ahora se ofrecen como mapas y entidades. Estas capas no se pueden editar.
- Las capas de PostGIS excluidas porque no se podía leer su tabla vuelven automáticamente al corregir la tabla o sus permisos, sin reiniciar el servidor.
- WCS 2.0.1 puede describir varias coberturas en una sola solicitud. La negociación de versión y los errores de WCS 1.0.0, así como las respuestas de bloqueo de WFS 1.0.0, siguen el formato estándar.
- Se pueden usar columnas de PostGIS con un punto o un guion en el nombre. Los filtros de las solicitudes de edición WFS también aceptan nombres de propiedad con prefijo.
- OGC API Features acepta extensiones que cruzan el antimeridiano o que incluyen altura. Los parámetros no admitidos devuelven un error en lugar de ignorarse.
- La información de los servicios WMS y WMTS indica el tamaño de las imágenes de leyenda. CSW permite validar solicitudes y consultar el elemento de fecha.

## What's new [pt]

- Já existe um instalador (dmg) para Macs com Apple Silicon (macOS 14 ou posterior). Ao abrir o aplicativo, o servidor e o console de administração iniciam juntos, e as configurações são criadas na primeira execução.
- As tabelas e vistas PostGIS sem chave primária passam a estar disponíveis como mapas e entidades. Estas camadas não podem ser editadas.
- As camadas PostGIS excluídas por não ser possível ler a tabela voltam automaticamente depois de corrigir a tabela ou as permissões, sem reiniciar o servidor.
- O WCS 2.0.1 pode descrever várias coberturas em um único pedido. A negociação de versão e os erros do WCS 1.0.0, bem como as respostas de bloqueio do WFS 1.0.0, seguem o formato padrão.
- É possível usar colunas PostGIS com ponto ou hífen no nome. Os filtros dos pedidos de edição WFS também aceitam nomes de propriedade com prefixo.
- O OGC API Features aceita extensões que cruzam o antimeridiano ou que incluem altura. Parâmetros não suportados devolvem um erro em vez de serem ignorados.
- As informações dos serviços WMS e WMTS indicam o tamanho das imagens de legenda. O CSW permite validar pedidos e consultar o elemento de data.

## What's new [it]

- È disponibile un file di installazione (dmg) per i Mac con Apple Silicon (macOS 14 o successivo). Aprendo l’app si avviano insieme il server e la console di amministrazione; al primo avvio vengono create le impostazioni.
- Le tabelle e le viste PostGIS senza chiave primaria sono ora disponibili come mappe ed elementi. Questi layer non sono modificabili.
- I layer PostGIS esclusi perché la tabella non era leggibile tornano automaticamente dopo la correzione della tabella o dei permessi, senza riavviare il server.
- WCS 2.0.1 può descrivere più coperture in una sola richiesta. La negoziazione della versione e gli errori di WCS 1.0.0 e le risposte di blocco di WFS 1.0.0 seguono il formato standard.
- È possibile usare colonne PostGIS con un punto o un trattino nel nome. I filtri delle richieste di modifica WFS accettano anche nomi di proprietà con prefisso.
- OGC API Features accetta estensioni che attraversano l'antimeridiano o che includono l'altezza. I parametri non supportati restituiscono un errore invece di essere ignorati.
- Le informazioni dei servizi WMS e WMTS indicano la dimensione delle immagini della legenda. CSW consente di convalidare le richieste e di interrogare l'elemento data.

## What's new [ru]

- Доступен установочный файл (dmg) для Mac с Apple Silicon (macOS 14 и новее). При открытии приложения вместе запускаются сервер и консоль управления, а при первом запуске создаются настройки.
- Таблицы и представления PostGIS без первичного ключа теперь доступны как карты и объекты. Редактировать такие слои нельзя.
- Слои PostGIS, исключённые из-за нечитаемой таблицы, появляются автоматически после исправления таблицы или прав доступа, без перезапуска сервера.
- WCS 2.0.1 может описать несколько покрытий в одном запросе. Согласование версий и ошибки WCS 1.0.0, а также ответы о блокировке WFS 1.0.0 соответствуют стандартному формату.
- Можно использовать столбцы PostGIS с точкой или дефисом в имени. Фильтры в запросах редактирования WFS также принимают имена свойств с префиксом.
- OGC API Features принимает области, пересекающие линию перемены дат, и области с высотой. Неподдерживаемые параметры запроса больше не игнорируются, а возвращают ошибку.
- В сведениях о службах WMS и WMTS указан размер изображений легенды. CSW поддерживает проверку запросов и элемент даты.

## What's new [uk]

- Доступний інсталяційний файл (dmg) для Mac з Apple Silicon (macOS 14 або новіша). Під час відкриття програми разом запускаються сервер і консоль керування, а під час першого запуску створюються налаштування.
- Таблиці та подання PostGIS без первинного ключа тепер доступні як карти й об’єкти. Редагувати такі шари не можна.
- Шари PostGIS, вилучені через неможливість прочитати таблицю, з’являються автоматично після виправлення таблиці або прав доступу, без перезапуску сервера.
- WCS 2.0.1 може описати кілька покриттів в одному запиті. Узгодження версій і помилки WCS 1.0.0, а також відповіді про блокування WFS 1.0.0 відповідають стандартному формату.
- Можна використовувати стовпці PostGIS із крапкою або дефісом у назві. Фільтри в запитах редагування WFS також приймають назви властивостей із префіксом.
- OGC API Features приймає області, що перетинають лінію зміни дат, та області з висотою. Непідтримувані параметри запиту більше не ігноруються, а повертають помилку.
- У відомостях про служби WMS і WMTS указано розмір зображень легенди. CSW підтримує перевірку запитів і елемент дати.

## What's new [pl]

- Dostępny jest plik instalacyjny (dmg) dla komputerów Mac z Apple Silicon (macOS 14 lub nowszy). Otwarcie aplikacji uruchamia razem serwer i konsolę administracyjną, a przy pierwszym uruchomieniu tworzone są ustawienia.
- Tabele i widoki PostGIS bez klucza głównego są teraz udostępniane jako mapy i obiekty. Tych warstw nie można edytować.
- Warstwy PostGIS pominięte z powodu nieczytelnej tabeli wracają automatycznie po naprawieniu tabeli lub uprawnień, bez ponownego uruchamiania serwera.
- WCS 2.0.1 może opisać kilka pokryć w jednym żądaniu. Negocjacja wersji i błędy WCS 1.0.0 oraz odpowiedzi blokady WFS 1.0.0 są zgodne ze standardowym formatem.
- Można używać kolumn PostGIS z kropką lub łącznikiem w nazwie. Filtry w żądaniach edycji WFS przyjmują także nazwy właściwości z prefiksem.
- OGC API Features przyjmuje zakresy przecinające linię zmiany daty oraz zakresy z wysokością. Nieobsługiwane parametry żądania zwracają błąd zamiast być ignorowane.
- Informacje o usługach WMS i WMTS podają rozmiar obrazów legendy. CSW obsługuje sprawdzanie żądań i element daty.

## What's new [cs]

- K dispozici je instalační soubor (dmg) pro počítače Mac s Apple Silicon (macOS 14 nebo novější). Po otevření aplikace se společně spustí server i konzole pro správu a při prvním spuštění se vytvoří nastavení.
- Tabulky a pohledy PostGIS bez primárního klíče jsou nyní dostupné jako mapy a prvky. Tyto vrstvy nelze upravovat.
- Vrstvy PostGIS vynechané kvůli nečitelné tabulce se po opravě tabulky nebo oprávnění vrátí automaticky, bez restartu serveru.
- WCS 2.0.1 dokáže popsat více pokrytí v jednom požadavku. Vyjednávání verze a chyby WCS 1.0.0 i odpovědi zámků WFS 1.0.0 odpovídají standardnímu formátu.
- Lze používat sloupce PostGIS s tečkou nebo spojovníkem v názvu. Filtry v požadavcích na úpravy WFS přijímají také názvy vlastností s předponou.
- OGC API Features přijímá rozsahy přes datovou hranici a rozsahy s výškou. Nepodporované parametry požadavku se už neignorují, ale vrátí chybu.
- Informace o službách WMS a WMTS uvádějí velikost obrázků legendy. CSW podporuje ověření požadavku a prvek data.

## What's new [hu]

- Elérhető a telepítőfájl (dmg) Apple Silicon Mac gépekhez (macOS 14 vagy újabb). Az alkalmazás megnyitásakor együtt indul a kiszolgáló és a felügyeleti konzol, az első indításkor pedig létrejönnek a beállítások.
- Az elsődleges kulcs nélküli PostGIS-táblák és -nézetek mostantól térképként és elemként is elérhetők. Ezek a rétegek nem szerkeszthetők.
- Az olvashatatlan tábla miatt kihagyott PostGIS-rétegek a tábla vagy a jogosultságok javítása után automatikusan visszatérnek, a kiszolgáló újraindítása nélkül.
- A WCS 2.0.1 egy kérésben több lefedettséget is leírhat. A WCS 1.0.0 verzióegyeztetése és hibái, valamint a WFS 1.0.0 zárolási válaszai a szabványos formátumot követik.
- Használhatók a nevükben pontot vagy kötőjelet tartalmazó PostGIS-oszlopok. A WFS szerkesztési kérések szűrői előtagos tulajdonságneveket is elfogadnak.
- Az OGC API Features elfogadja a dátumválasztó vonalat átlépő és a magasságot tartalmazó tartományokat. A nem támogatott kérésparaméterek hibát adnak vissza, nem maradnak figyelmen kívül.
- A WMS és a WMTS szolgáltatásadatai megadják a jelmagyarázat képeinek méretét. A CSW támogatja a kérések ellenőrzését és a dátum elemet.

## What's new [ro]

- Este disponibil un fișier de instalare (dmg) pentru Mac-uri cu Apple Silicon (macOS 14 sau mai nou). La deschiderea aplicației pornesc împreună serverul și consola de administrare, iar la prima pornire se creează setările.
- Tabelele și vizualizările PostGIS fără cheie primară sunt acum oferite ca hărți și entități. Aceste straturi nu pot fi editate.
- Straturile PostGIS omise deoarece tabelul nu putea fi citit revin automat după corectarea tabelului sau a permisiunilor, fără repornirea serverului.
- WCS 2.0.1 poate descrie mai multe acoperiri într-o singură cerere. Negocierea versiunii și erorile WCS 1.0.0, precum și răspunsurile de blocare WFS 1.0.0, respectă formatul standard.
- Se pot folosi coloane PostGIS cu punct sau cratimă în nume. Filtrele din cererile de editare WFS acceptă și nume de proprietăți cu prefix.
- OGC API Features acceptă întinderi care traversează antimeridianul sau includ înălțimea. Parametrii neacceptați returnează o eroare în loc să fie ignorați.
- Informațiile serviciilor WMS și WMTS indică dimensiunea imaginilor legendei. CSW permite validarea cererilor și interogarea elementului dată.

## What's new [nl]

- Er is nu een installatiebestand (dmg) voor Macs met Apple Silicon (macOS 14 of nieuwer). Bij het openen van de app starten de server en de beheerconsole samen; bij de eerste start worden de instellingen aangemaakt.
- PostGIS-tabellen en -weergaven zonder primaire sleutel worden nu aangeboden als kaarten en objecten. Deze lagen kunnen niet worden bewerkt.
- PostGIS-lagen die ontbraken omdat hun tabel niet leesbaar was, komen automatisch terug zodra de tabel of de rechten zijn hersteld, zonder de server opnieuw te starten.
- WCS 2.0.1 kan meerdere coverages in één verzoek beschrijven. Versieonderhandeling en fouten van WCS 1.0.0 en vergrendelingsantwoorden van WFS 1.0.0 volgen de standaardindeling.
- PostGIS-kolommen met een punt of koppelteken in de naam kunnen worden gebruikt. Filters in WFS-bewerkingsverzoeken accepteren ook eigenschapsnamen met een voorvoegsel.
- OGC API Features accepteert gebieden die de datumgrens kruisen of hoogte bevatten. Niet-ondersteunde parameters geven een fout in plaats van te worden genegeerd.
- De servicegegevens van WMS en WMTS vermelden de grootte van legenda-afbeeldingen. CSW ondersteunt het controleren van verzoeken en het datumelement.

## What's new [sv]

- Nu finns en installationsfil (dmg) för Mac med Apple Silicon (macOS 14 eller senare). När appen öppnas startar servern och administrationskonsolen tillsammans, och vid första starten skapas inställningarna.
- PostGIS-tabeller och vyer utan primärnyckel tillhandahålls nu som kartor och objekt. Dessa lager kan inte redigeras.
- PostGIS-lager som utelämnats för att tabellen inte kunde läsas kommer tillbaka automatiskt när tabellen eller behörigheterna har rättats, utan att servern startas om.
- WCS 2.0.1 kan beskriva flera täckningar i en begäran. Versionsförhandling och fel i WCS 1.0.0 samt låssvar i WFS 1.0.0 följer standardformatet.
- PostGIS-kolumner med punkt eller bindestreck i namnet kan användas. Filter i WFS-redigeringar accepterar även egenskapsnamn med prefix.
- OGC API Features accepterar områden som korsar datumlinjen och områden med höjd. Parametrar som inte stöds ger ett fel i stället för att ignoreras.
- Tjänsteinformationen för WMS och WMTS anger storleken på teckenförklaringens bilder. CSW stöder kontroll av begäranden och datumelementet.

## What's new [da]

- Der er nu en installationsfil (dmg) til Mac med Apple Silicon (macOS 14 eller nyere). Når appen åbnes, starter serveren og administrationskonsollen sammen, og ved første start oprettes indstillingerne.
- PostGIS-tabeller og -visninger uden primærnøgle leveres nu som kort og objekter. Disse lag kan ikke redigeres.
- PostGIS-lag, der var udeladt, fordi tabellen ikke kunne læses, vender automatisk tilbage, når tabellen eller rettighederne er rettet, uden genstart af serveren.
- WCS 2.0.1 kan beskrive flere dækninger i én forespørgsel. Versionsforhandling og fejl i WCS 1.0.0 samt låsesvar i WFS 1.0.0 følger standardformatet.
- PostGIS-kolonner med punktum eller bindestreg i navnet kan bruges. Filtre i WFS-redigeringer accepterer også egenskabsnavne med præfiks.
- OGC API Features accepterer områder, der krydser datolinjen, og områder med højde. Parametre, der ikke understøttes, giver en fejl i stedet for at blive ignoreret.
- Tjenesteoplysningerne for WMS og WMTS angiver størrelsen på signaturforklaringens billeder. CSW understøtter kontrol af forespørgsler og datoelementet.

## What's new [nb]

- Det finnes nå en installasjonsfil (dmg) for Mac med Apple Silicon (macOS 14 eller nyere). Når appen åpnes, starter serveren og administrasjonskonsollen sammen, og innstillingene opprettes ved første oppstart.
- PostGIS-tabeller og -visninger uten primærnøkkel leveres nå som kart og objekter. Disse lagene kan ikke redigeres.
- PostGIS-lag som var utelatt fordi tabellen ikke kunne leses, kommer automatisk tilbake når tabellen eller rettighetene er rettet, uten omstart av serveren.
- WCS 2.0.1 kan beskrive flere dekninger i én forespørsel. Versjonsforhandling og feil i WCS 1.0.0 og låsesvar i WFS 1.0.0 følger standardformatet.
- PostGIS-kolonner med punktum eller bindestrek i navnet kan brukes. Filtre i WFS-redigeringer godtar også egenskapsnavn med prefiks.
- OGC API Features godtar områder som krysser datolinjen, og områder med høyde. Parametere som ikke støttes, gir en feil i stedet for å bli ignorert.
- Tjenesteinformasjonen for WMS og WMTS oppgir størrelsen på tegnforklaringens bilder. CSW støtter kontroll av forespørsler og datoelementet.

## What's new [fi]

- Apple Silicon -Maceille (macOS 14 tai uudempi) on nyt asennustiedosto (dmg). Sovelluksen avaaminen käynnistää palvelimen ja hallintakonsolin yhdessä, ja asetukset luodaan ensimmäisellä käynnistyksellä.
- PostGIS-taulut ja -näkymät, joilla ei ole perusavainta, tarjotaan nyt karttoina ja kohteina. Näitä tasoja ei voi muokata.
- PostGIS-tasot, jotka puuttuivat lukukelvottoman taulun vuoksi, palaavat automaattisesti, kun taulu tai sen oikeudet on korjattu, ilman palvelimen uudelleenkäynnistystä.
- WCS 2.0.1 voi kuvata useita peittoja yhdellä pyynnöllä. WCS 1.0.0:n versioneuvottelu ja virheet sekä WFS 1.0.0:n lukitusvastaukset noudattavat vakiomuotoa.
- PostGIS-sarakkeita, joiden nimessä on piste tai yhdysmerkki, voi käyttää. WFS-muokkauspyyntöjen suodattimet hyväksyvät myös etuliitteelliset ominaisuuksien nimet.
- OGC API Features hyväksyy päivämäärärajan ylittävät alueet ja korkeuden sisältävät alueet. Parametrit, joita ei tueta, palauttavat virheen eikä niitä enää ohiteta.
- WMS- ja WMTS-palvelutiedot ilmoittavat selitekuvien koon. CSW tukee pyyntöjen tarkistusta ja päivämääräelementtiä.

## What's new [el]

- Διατίθεται αρχείο εγκατάστασης (dmg) για Mac με Apple Silicon (macOS 14 ή νεότερο). Με το άνοιγμα της εφαρμογής ξεκινούν μαζί ο διακομιστής και η κονσόλα διαχείρισης, ενώ στην πρώτη εκκίνηση δημιουργούνται οι ρυθμίσεις.
- Οι πίνακες και οι προβολές PostGIS χωρίς πρωτεύον κλειδί παρέχονται πλέον ως χάρτες και οντότητες. Αυτά τα επίπεδα δεν είναι επεξεργάσιμα.
- Τα επίπεδα PostGIS που παραλείφθηκαν επειδή ο πίνακας δεν διαβαζόταν επανέρχονται αυτόματα μόλις διορθωθεί ο πίνακας ή τα δικαιώματα, χωρίς επανεκκίνηση του διακομιστή.
- Το WCS 2.0.1 μπορεί να περιγράψει πολλές καλύψεις σε ένα αίτημα. Η διαπραγμάτευση έκδοσης και τα σφάλματα του WCS 1.0.0, καθώς και οι απαντήσεις κλειδώματος του WFS 1.0.0, ακολουθούν την τυπική μορφή.
- Μπορούν να χρησιμοποιηθούν στήλες PostGIS με τελεία ή ενωτικό στο όνομα. Τα φίλτρα στα αιτήματα επεξεργασίας WFS δέχονται και ονόματα ιδιοτήτων με πρόθεμα.
- Το OGC API Features δέχεται εκτάσεις που διασχίζουν τη γραμμή αλλαγής ημερομηνίας ή περιλαμβάνουν ύψος. Οι μη υποστηριζόμενες παράμετροι επιστρέφουν σφάλμα αντί να αγνοούνται.
- Οι πληροφορίες υπηρεσίας WMS και WMTS αναφέρουν το μέγεθος των εικόνων υπομνήματος. Το CSW υποστηρίζει έλεγχο αιτημάτων και το στοιχείο ημερομηνίας.

## What's new [tr]

- Apple Silicon Mac’ler (macOS 14 veya üzeri) için kurulum dosyası (dmg) artık sunuluyor. Uygulama açıldığında sunucu ve yönetim konsolu birlikte başlar, ilk açılışta gerekli ayarlar oluşturulur.
- Birincil anahtarı olmayan PostGIS tabloları ve görünümleri artık harita ve detay olarak sunuluyor. Bu katmanlar düzenlenemez.
- Tablosu okunamadığı için dışarıda kalan PostGIS katmanları, tablo veya izinler düzeltildiğinde sunucu yeniden başlatılmadan otomatik olarak geri gelir.
- WCS 2.0.1 tek istekte birden çok kapsamı açıklayabilir. WCS 1.0.0 sürüm anlaşması ve hataları ile WFS 1.0.0 kilit yanıtları standart biçime uyar.
- Adında nokta veya kısa çizgi bulunan PostGIS sütunları kullanılabilir. WFS düzenleme isteklerindeki filtreler ön ekli özellik adlarını da kabul eder.
- OGC API Features, tarih değiştirme çizgisini geçen ve yükseklik içeren kapsamları kabul eder. Desteklenmeyen istek parametreleri yok sayılmak yerine hata döndürür.
- WMS ve WMTS hizmet bilgileri gösterge görüntülerinin boyutunu belirtir. CSW, istek doğrulamayı ve tarih öğesini destekler.

## What's new [id]

- Kini tersedia berkas instalasi (dmg) untuk Mac Apple Silicon (macOS 14 atau lebih baru). Membuka aplikasi akan menjalankan server dan konsol admin bersamaan, dan pengaturan dibuat saat pertama kali dijalankan.
- Tabel dan view PostGIS tanpa kunci utama kini disajikan sebagai peta dan fitur. Layer ini tidak dapat diedit.
- Layer PostGIS yang dilewati karena tabelnya tidak dapat dibaca akan muncul kembali secara otomatis setelah tabel atau izinnya diperbaiki, tanpa memulai ulang server.
- WCS 2.0.1 dapat menjelaskan beberapa cakupan dalam satu permintaan. Negosiasi versi dan kesalahan WCS 1.0.0 serta respons penguncian WFS 1.0.0 mengikuti format standar.
- Kolom PostGIS dengan titik atau tanda hubung pada namanya dapat digunakan. Filter dalam permintaan pengeditan WFS juga menerima nama properti berawalan.
- OGC API Features menerima area yang melintasi garis tanggal internasional atau menyertakan ketinggian. Parameter yang tidak didukung menghasilkan kesalahan, bukan diabaikan.
- Informasi layanan WMS dan WMTS mencantumkan ukuran gambar legenda. CSW mendukung validasi permintaan dan elemen tanggal.

## What's new [vi]

- Đã có tệp cài đặt (dmg) cho máy Mac dùng Apple Silicon (macOS 14 trở lên). Khi mở ứng dụng, máy chủ và bảng điều khiển quản trị cùng khởi động, và các thiết lập được tạo trong lần chạy đầu tiên.
- Các bảng và khung nhìn PostGIS không có khóa chính nay được cung cấp dưới dạng bản đồ và đối tượng. Không thể chỉnh sửa các lớp này.
- Các lớp PostGIS bị loại vì không đọc được bảng sẽ tự động xuất hiện lại sau khi sửa bảng hoặc quyền truy cập, không cần khởi động lại máy chủ.
- WCS 2.0.1 có thể mô tả nhiều vùng phủ trong một yêu cầu. Việc thương lượng phiên bản và lỗi của WCS 1.0.0 cùng phản hồi khóa của WFS 1.0.0 tuân theo định dạng chuẩn.
- Có thể dùng các cột PostGIS có dấu chấm hoặc dấu gạch nối trong tên. Bộ lọc trong yêu cầu chỉnh sửa WFS cũng chấp nhận tên thuộc tính có tiền tố.
- OGC API Features chấp nhận phạm vi đi qua đường đổi ngày hoặc có độ cao. Tham số không được hỗ trợ sẽ trả về lỗi thay vì bị bỏ qua.
- Thông tin dịch vụ WMS và WMTS cho biết kích thước hình chú giải. CSW hỗ trợ kiểm tra yêu cầu và phần tử ngày.
