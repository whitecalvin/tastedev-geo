# 다음 판에서 달라진 것

<!-- 출시 도구가 다음 출시 때 아래 목록을 docs/releases/vX.Y.Z.md 의 "## 이번 판에서 달라진 것" 절로 옮기고 이 파일을 비운다.
     한 줄 = 쓰는 사람이 알아챌 변화 하나("- " 로 시작). **굵게** · `코드` 표시는 사이트에서 떼어 낸다.
     내부 호스트 · IP · 경로 · 계획 번호 · chore/docs/test 류는 적지 않는다(적어도 출시 도구가 뺀다). 비어 있으면 절을 넣지 않는다. -->

## 이번 판에서 달라진 것

- GeoServer 전환 마법사를 추가했습니다. 점검, 데이터 파일 이동, 설정 이동, 레이어 확인을 차례로 안내하며 GeoServer에는 쓰지 않습니다.
- 연결을 고른 직후 연결 설정 확인 화면이 나타나거나 설정 가져오기·되돌리기가 거부되던 문제를 수정했습니다.
- 요청 제한 화면을 추가했습니다. 서비스·사용자·역할·IP 주소별로 동시 요청 수와 기간당 요청 수를 제한하고 대기·거부 현황을 확인합니다.
- GeoServer의 요청 제한 파일(controlflow.properties)을 데이터 디렉터리에 두면 같은 규칙을 적용합니다.
- 벡터 레이어를 GeoParquet 파일로 내려받거나 추출할 수 있고, GeoParquet 파일을 올려 레이어로 발행할 수 있습니다.
- 높이(Z) 좌표가 있는 레이어를 GeoPackage로 내려받지 못하던 문제를 수정했습니다. 높이 값도 함께 저장합니다.
- 카탈로그 서비스(CSW 2.0.2)를 추가했습니다. QGIS MetaSearch 같은 클라이언트에서 레이어를 검색어 · 키워드 · 범위로 찾을 수 있습니다.
- 서비스 메뉴에 CSW 화면을 추가했습니다. 서비스 주소를 확인하고 레코드를 검색합니다.
- EPSG 데이터베이스 판 번호가 든 좌표계 이름(urn:x-ogc:def:crs:EPSG:6.11:4326 등)을 쓰는 요청을 처리합니다.
- 관리 콘솔이 사용하는 Next.js와 React를 보안 수정 버전으로 업데이트했습니다.
- 서버의 TLS · URL · SQLite · 압축 라이브러리와 함께 설치되는 Node.js(24.22.3)를 보안 수정 버전으로 업데이트했습니다.

## What's new [en]

- Added a GeoServer migration wizard that guides you through checking, transferring data files, transferring settings, and verifying layers. Nothing is written to GeoServer.
- Fixed the connection check screen appearing right after choosing a connection, and importing or undoing settings being rejected.
- Added a Request limits page. Limit concurrent requests and requests per period by service, user, role, or IP address, and see how many requests are waiting or refused.
- Place GeoServer's request limit file (controlflow.properties) in the data directory and the same rules are applied.
- Download or extract vector layers as GeoParquet, and upload a GeoParquet file to publish it as a layer.
- Fixed GeoPackage downloads failing for layers with height (Z) coordinates. The heights are now kept.
- Added a catalogue service (CSW 2.0.2). Find layers by text, keyword or extent in clients such as QGIS MetaSearch.
- Added a CSW page under Services to see the service address and search records.
- Requests that name a CRS with an EPSG database version (such as urn:x-ogc:def:crs:EPSG:6.11:4326) are now accepted.
- Updated Next.js and React in the admin console to versions with security fixes.
- Updated the server's TLS, URL, SQLite and compression libraries and the bundled Node.js (24.22.3) to versions with security fixes.

## What's new [ja]

- GeoServer 移行ウィザードを追加しました。確認、データファイルの移行、設定の移行、レイヤーの確認を順に案内します。GeoServer には書き込みません。
- 接続を選んだ直後に接続確認画面が表示される問題と、設定のインポートや元に戻す操作が拒否される問題を修正しました。
- リクエスト制限画面を追加しました。サービス・ユーザー・ロール・IP アドレスごとに同時リクエスト数と期間あたりのリクエスト数を制限し、待機・拒否の状況を確認できます。
- GeoServer のリクエスト制限ファイル(controlflow.properties)をデータディレクトリに置くと、同じルールが適用されます。
- ベクターレイヤーを GeoParquet ファイルとしてダウンロードまたは抽出でき、GeoParquet ファイルをアップロードしてレイヤーとして公開できます。
- 高さ(Z)座標を持つレイヤーを GeoPackage としてダウンロードできない問題を修正しました。高さの値も保存されます。
- カタログサービス (CSW 2.0.2) を追加しました。QGIS MetaSearch などのクライアントで、検索語・キーワード・範囲からレイヤーを探せます。
- サービスメニューに CSW 画面を追加しました。サービスアドレスの確認とレコードの検索ができます。
- EPSG データベースのバージョン付き座標系名 (urn:x-ogc:def:crs:EPSG:6.11:4326 など) を使うリクエストを処理できるようになりました。
- 管理コンソールで使用する Next.js と React を、セキュリティ修正を含むバージョンに更新しました。
- サーバーの TLS・URL・SQLite・圧縮ライブラリと同梱の Node.js(24.22.3)を、セキュリティ修正を含むバージョンに更新しました。

## What's new [zh]

- 已添加 GeoServer 转换向导，依次引导检查、数据文件迁移、设置迁移和图层验证。不会向 GeoServer 写入。
- 修复了选择连接后立即出现连接检查界面，以及导入或还原设置被拒绝的问题。
- 新增“请求限制”页面。可按服务、用户、角色、IP 地址限制并发请求数和周期请求数,并查看等待和拒绝情况。
- 将 GeoServer 的请求限制文件(controlflow.properties)放入数据目录,即可应用相同的规则。
- 现在可以将矢量图层下载或提取为 GeoParquet 文件,也可以上传 GeoParquet 文件并发布为图层。
- 修复了含高度(Z)坐标的图层无法下载为 GeoPackage 的问题,现在会同时保存高度值。
- 新增了目录服务 (CSW 2.0.2)。可在 QGIS MetaSearch 等客户端中按检索词、关键字或范围查找图层。
- 在服务菜单中新增了 CSW 页面，可查看服务地址并搜索记录。
- 现在可处理使用带 EPSG 数据库版本号的坐标系名称（如 urn:x-ogc:def:crs:EPSG:6.11:4326）的请求。
- 已将管理控制台使用的 Next.js 和 React 更新到包含安全修复的版本。
- 已将服务器的 TLS、URL、SQLite 和压缩库以及随附的 Node.js(24.22.3)更新到包含安全修复的版本。

## What's new [zh-hant]

- 已新增 GeoServer 轉換精靈，依序引導檢查、資料檔案遷移、設定遷移與圖層驗證。不會寫入 GeoServer。
- 修正了選擇連線後立即出現連線檢查畫面，以及匯入或還原設定被拒絕的問題。
- 新增「請求限制」頁面。可依服務、使用者、角色、IP 位址限制並行請求數與週期請求數，並查看等待與拒絕情況。
- 將 GeoServer 的請求限制檔案(controlflow.properties)放入資料目錄，即可套用相同的規則。
- 現在可以將向量圖層下載或擷取為 GeoParquet 檔案,也可以上傳 GeoParquet 檔案並發佈為圖層。
- 修正了含高度(Z)座標的圖層無法下載為 GeoPackage 的問題,現在會一併儲存高度值。
- 新增了目錄服務 (CSW 2.0.2)。可在 QGIS MetaSearch 等用戶端依搜尋詞、關鍵字或範圍尋找圖層。
- 在服務選單中新增了 CSW 頁面，可查看服務位址並搜尋記錄。
- 現在可處理使用含 EPSG 資料庫版本號之座標系統名稱（如 urn:x-ogc:def:crs:EPSG:6.11:4326）的請求。
- 已將管理主控台使用的 Next.js 和 React 更新至包含安全性修正的版本。
- 已將伺服器的 TLS、URL、SQLite 和壓縮程式庫以及隨附的 Node.js(24.22.3)更新至包含安全性修正的版本。

## What's new [de]

- Ein Umstellungsassistent für GeoServer wurde hinzugefügt. Er führt durch Prüfung, Übertragung der Datendateien, Übertragung der Einstellungen und Layer-Prüfung; in GeoServer wird nichts geschrieben.
- Behoben: Die Verbindungsprüfung erschien direkt nach der Verbindungsauswahl, und das Importieren oder Zurücksetzen von Einstellungen wurde abgelehnt.
- Seite „Anfragelimits“ hinzugefügt. Begrenzen Sie gleichzeitige Anfragen und Anfragen pro Zeitraum nach Dienst, Benutzer, Rolle oder IP-Adresse und sehen Sie, wie viele Anfragen warten oder abgelehnt werden.
- Legen Sie die Anfragelimit-Datei von GeoServer (controlflow.properties) im Datenverzeichnis ab, dann werden dieselben Regeln angewendet.
- Vektorlayer können als GeoParquet-Datei heruntergeladen oder extrahiert werden, und GeoParquet-Dateien lassen sich hochladen und als Layer veröffentlichen.
- Es wurde ein Fehler behoben, durch den Layer mit Höhenkoordinaten (Z) nicht als GeoPackage heruntergeladen werden konnten. Die Höhenwerte bleiben nun erhalten.
- Ein Katalogdienst (CSW 2.0.2) wurde hinzugefügt. In Clients wie QGIS MetaSearch lassen sich Layer nach Suchtext, Schlüsselwort oder Ausdehnung finden.
- Im Menü „Dienste“ wurde eine CSW-Seite hinzugefügt, um die Dienstadresse einzusehen und Datensätze zu suchen.
- Anfragen, die ein Koordinatenreferenzsystem mit EPSG-Datenbankversion angeben (z. B. urn:x-ogc:def:crs:EPSG:6.11:4326), werden jetzt akzeptiert.
- Next.js und React in der Verwaltungskonsole auf Versionen mit Sicherheitskorrekturen aktualisiert.
- TLS-, URL-, SQLite- und Komprimierungsbibliotheken des Servers sowie das mitgelieferte Node.js (24.22.3) auf Versionen mit Sicherheitskorrekturen aktualisiert.

## What's new [fr]

- Ajout d'un assistant de migration GeoServer qui guide la vérification, le transfert des fichiers de données, le transfert des paramètres et la vérification des couches. Rien n'est écrit dans GeoServer.
- Correction de l'écran de vérification de connexion qui apparaissait juste après le choix d'une connexion, et du rejet de l'import ou du rétablissement des paramètres.
- Ajout d'une page « Limites de requêtes ». Limitez les requêtes simultanées et les requêtes par période par service, utilisateur, rôle ou adresse IP, et consultez le nombre de requêtes en attente ou refusées.
- Placez le fichier de limites de requêtes de GeoServer (controlflow.properties) dans le répertoire de données pour que les mêmes règles soient appliquées.
- Les couches vectorielles peuvent être téléchargées ou extraites au format GeoParquet, et un fichier GeoParquet peut être téléversé pour être publié comme couche.
- Correction d'un problème qui empêchait de télécharger en GeoPackage les couches comportant des coordonnées d'altitude (Z). Les altitudes sont désormais conservées.
- Ajout d'un service de catalogue (CSW 2.0.2). Les clients comme QGIS MetaSearch permettent de trouver des couches par texte, mot-clé ou étendue.
- Ajout d'une page CSW dans le menu Services pour consulter l'adresse du service et rechercher des enregistrements.
- Les requêtes qui désignent un système de coordonnées avec une version de la base EPSG (par exemple urn:x-ogc:def:crs:EPSG:6.11:4326) sont désormais acceptées.
- Mise à jour de Next.js et React dans la console d’administration vers des versions comportant des correctifs de sécurité.
- Mise à jour des bibliothèques TLS, URL, SQLite et de compression du serveur ainsi que de Node.js fourni (24.22.3) vers des versions comportant des correctifs de sécurité.

## What's new [es]

- Se añadió un asistente de migración de GeoServer que guía la comprobación, la transferencia de archivos de datos, la transferencia de ajustes y la verificación de capas. No se escribe nada en GeoServer.
- Se corrigió que la pantalla de comprobación de conexión aparecía justo después de elegir una conexión y que se rechazaba importar o revertir ajustes.
- Se añadió la página «Límites de solicitudes». Limite las solicitudes simultáneas y las solicitudes por periodo por servicio, usuario, rol o dirección IP, y consulte cuántas solicitudes están en espera o rechazadas.
- Coloque el archivo de límites de solicitudes de GeoServer (controlflow.properties) en el directorio de datos y se aplicarán las mismas reglas.
- Las capas vectoriales se pueden descargar o extraer como GeoParquet, y se puede subir un archivo GeoParquet para publicarlo como capa.
- Se corrigió un error que impedía descargar como GeoPackage las capas con coordenadas de altura (Z). Ahora también se conservan los valores de altura.
- Se añadió un servicio de catálogo (CSW 2.0.2). En clientes como QGIS MetaSearch se pueden encontrar capas por texto, palabra clave o extensión.
- Se añadió una página CSW en el menú Servicios para ver la dirección del servicio y buscar registros.
- Ahora se aceptan las solicitudes que indican un sistema de coordenadas con versión de la base de datos EPSG (como urn:x-ogc:def:crs:EPSG:6.11:4326).
- Se han actualizado Next.js y React en la consola de administración a versiones con correcciones de seguridad.
- Se han actualizado las bibliotecas TLS, URL, SQLite y de compresión del servidor y el Node.js incluido (24.22.3) a versiones con correcciones de seguridad.

## What's new [pt]

- Foi adicionado um assistente de migração do GeoServer que orienta a verificação, a transferência dos arquivos de dados, a transferência das configurações e a verificação das camadas. Nada é gravado no GeoServer.
- Corrigido o aparecimento da tela de verificação de conexão logo após escolher uma conexão e a recusa de importar ou reverter configurações.
- Adicionada a página “Limites de requisições”. Limite as requisições simultâneas e as requisições por período por serviço, usuário, função ou endereço IP e veja quantas requisições estão em espera ou foram recusadas.
- Coloque o arquivo de limites de requisições do GeoServer (controlflow.properties) no diretório de dados e as mesmas regras serão aplicadas.
- As camadas vetoriais podem ser baixadas ou extraídas como GeoParquet, e um arquivo GeoParquet pode ser enviado para ser publicado como camada.
- Corrigido o problema que impedia baixar como GeoPackage camadas com coordenadas de altura (Z). Os valores de altura agora também são mantidos.
- Foi adicionado um serviço de catálogo (CSW 2.0.2). Em clientes como o QGIS MetaSearch, é possível encontrar camadas por texto, palavra-chave ou extensão.
- Foi adicionada uma página CSW no menu Serviços para ver o endereço do serviço e pesquisar registros.
- Agora são aceitas as solicitações que indicam um sistema de coordenadas com versão do banco de dados EPSG (como urn:x-ogc:def:crs:EPSG:6.11:4326).
- O Next.js e o React da consola de administração foram atualizados para versões com correções de segurança.
- As bibliotecas TLS, URL, SQLite e de compressão do servidor e o Node.js incluído (24.22.3) foram atualizados para versões com correções de segurança.

## What's new [it]

- Aggiunta una procedura guidata di migrazione da GeoServer che accompagna controllo, trasferimento dei file di dati, trasferimento delle impostazioni e verifica dei livelli. Non si scrive nulla su GeoServer.
- Corretta la schermata di controllo della connessione che compariva subito dopo la scelta di una connessione e il rifiuto di importazione o ripristino delle impostazioni.
- Aggiunta la pagina «Limiti di richieste». Limita le richieste simultanee e le richieste per periodo per servizio, utente, ruolo o indirizzo IP e controlla quante richieste sono in attesa o rifiutate.
- Inserisci il file dei limiti di richieste di GeoServer (controlflow.properties) nella directory dei dati e verranno applicate le stesse regole.
- I livelli vettoriali possono essere scaricati o estratti come GeoParquet ed è possibile caricare un file GeoParquet per pubblicarlo come livello.
- Risolto il problema che impediva di scaricare come GeoPackage i livelli con coordinate di altezza (Z). Ora anche i valori di altezza vengono conservati.
- Aggiunto un servizio di catalogo (CSW 2.0.2). Nei client come QGIS MetaSearch è possibile trovare i livelli per testo, parola chiave o estensione.
- Aggiunta una pagina CSW nel menu Servizi per vedere l'indirizzo del servizio e cercare i record.
- Ora sono accettate le richieste che indicano un sistema di coordinate con versione del database EPSG (ad esempio urn:x-ogc:def:crs:EPSG:6.11:4326).
- Next.js e React nella console di amministrazione sono stati aggiornati a versioni con correzioni di sicurezza.
- Le librerie TLS, URL, SQLite e di compressione del server e Node.js incluso (24.22.3) sono stati aggiornati a versioni con correzioni di sicurezza.

## What's new [ru]

- Добавлен мастер перехода с GeoServer: он проводит через проверку, перенос файлов данных, перенос настроек и проверку слоёв. В GeoServer ничего не записывается.
- Исправлено появление экрана проверки подключения сразу после выбора подключения, а также отклонение импорта и возврата настроек.
- Добавлена страница «Ограничения запросов». Ограничивайте число одновременных запросов и запросов за период по службе, пользователю, роли или IP-адресу и смотрите, сколько запросов ожидает или отклонено.
- Поместите файл ограничений запросов GeoServer (controlflow.properties) в каталог данных, и будут применены те же правила.
- Векторные слои можно скачивать или извлекать в формате GeoParquet, а файл GeoParquet можно загрузить и опубликовать как слой.
- Исправлена ошибка, из-за которой слои с координатами высоты (Z) не скачивались в GeoPackage. Значения высоты теперь сохраняются.
- Добавлена служба каталога (CSW 2.0.2). В клиентах, таких как QGIS MetaSearch, слои можно искать по тексту, ключевому слову или охвату.
- В меню «Службы» добавлена страница CSW для просмотра адреса службы и поиска записей.
- Теперь принимаются запросы, в которых система координат указана с версией базы данных EPSG (например, urn:x-ogc:def:crs:EPSG:6.11:4326).
- Next.js и React в консоли администрирования обновлены до версий с исправлениями безопасности.
- Библиотеки TLS, URL, SQLite и сжатия на сервере, а также входящий в комплект Node.js (24.22.3) обновлены до версий с исправлениями безопасности.

## What's new [uk]

- Додано майстер переходу з GeoServer: він проводить через перевірку, перенесення файлів даних, перенесення налаштувань і перевірку шарів. У GeoServer нічого не записується.
- Виправлено появу екрана перевірки підключення одразу після вибору підключення, а також відхилення імпорту та повернення налаштувань.
- Додано сторінку «Обмеження запитів». Обмежуйте кількість одночасних запитів і запитів за період за службою, користувачем, роллю або IP-адресою та переглядайте, скільки запитів очікує чи відхилено.
- Помістіть файл обмежень запитів GeoServer (controlflow.properties) у каталог даних, і будуть застосовані ті самі правила.
- Векторні шари можна завантажувати або видобувати у форматі GeoParquet, а файл GeoParquet можна завантажити й опублікувати як шар.
- Виправлено помилку, через яку шари з координатами висоти (Z) не завантажувалися в GeoPackage. Значення висоти тепер зберігаються.
- Додано службу каталогу (CSW 2.0.2). У клієнтах, як-от QGIS MetaSearch, шари можна шукати за текстом, ключовим словом або охопленням.
- У меню «Служби» додано сторінку CSW для перегляду адреси служби та пошуку записів.
- Тепер приймаються запити, у яких систему координат указано з версією бази даних EPSG (наприклад, urn:x-ogc:def:crs:EPSG:6.11:4326).
- Next.js і React у консолі адміністрування оновлено до версій із виправленнями безпеки.
- Бібліотеки TLS, URL, SQLite і стиснення на сервері, а також Node.js (24.22.3) з комплекту оновлено до версій із виправленнями безпеки.

## What's new [pl]

- Dodano kreator migracji z GeoServera, który prowadzi przez sprawdzanie, przenoszenie plików danych, przenoszenie ustawień i weryfikację warstw. Do GeoServera nic nie jest zapisywane.
- Naprawiono wyświetlanie ekranu sprawdzania połączenia tuż po wybraniu połączenia oraz odrzucanie importu lub przywracania ustawień.
- Dodano stronę „Limity żądań”. Ograniczaj równoczesne żądania i żądania na okres według usługi, użytkownika, roli lub adresu IP oraz sprawdzaj, ile żądań oczekuje lub zostało odrzuconych.
- Umieść plik limitów żądań GeoServera (controlflow.properties) w katalogu danych, a zostaną zastosowane te same reguły.
- Warstwy wektorowe można pobierać lub wyodrębniać jako GeoParquet, a plik GeoParquet można przesłać i opublikować jako warstwę.
- Naprawiono błąd uniemożliwiający pobieranie do GeoPackage warstw ze współrzędnymi wysokości (Z). Wartości wysokości są teraz zachowywane.
- Dodano usługę katalogową (CSW 2.0.2). W klientach takich jak QGIS MetaSearch można wyszukiwać warstwy według tekstu, słowa kluczowego lub zasięgu.
- W menu Usługi dodano stronę CSW, na której można sprawdzić adres usługi i wyszukiwać rekordy.
- Akceptowane są teraz żądania, w których układ współrzędnych podano z wersją bazy EPSG (np. urn:x-ogc:def:crs:EPSG:6.11:4326).
- Zaktualizowano Next.js i React w konsoli administracyjnej do wersji z poprawkami zabezpieczeń.
- Zaktualizowano biblioteki TLS, URL, SQLite i kompresji serwera oraz dołączony Node.js (24.22.3) do wersji z poprawkami zabezpieczeń.

## What's new [cs]

- Přidán průvodce převodem z GeoServeru. Provede vás kontrolou, přenosem datových souborů, přenosem nastavení a ověřením vrstev; do GeoServeru se nic nezapisuje.
- Opraveno zobrazení kontroly připojení hned po výběru připojení a odmítnutí importu nebo vrácení nastavení.
- Přidána stránka „Limity požadavků“. Omezujte souběžné požadavky a požadavky za období podle služby, uživatele, role nebo IP adresy a sledujte, kolik požadavků čeká nebo bylo odmítnuto.
- Umístěte soubor limitů požadavků serveru GeoServer (controlflow.properties) do datového adresáře a použijí se stejná pravidla.
- Vektorové vrstvy lze stáhnout nebo extrahovat jako GeoParquet a soubor GeoParquet lze nahrát a publikovat jako vrstvu.
- Opraven problém, kvůli kterému nešlo stáhnout do GeoPackage vrstvy se souřadnicemi výšky (Z). Hodnoty výšky se nyní zachovávají.
- Byla přidána katalogová služba (CSW 2.0.2). V klientech jako QGIS MetaSearch lze vrstvy hledat podle textu, klíčového slova nebo rozsahu.
- V nabídce Služby byla přidána stránka CSW pro zobrazení adresy služby a hledání záznamů.
- Nově se přijímají požadavky, které uvádějí souřadnicový systém s verzí databáze EPSG (např. urn:x-ogc:def:crs:EPSG:6.11:4326).
- Next.js a React v konzoli pro správu byly aktualizovány na verze s opravami zabezpečení.
- Knihovny TLS, URL, SQLite a komprese na serveru a přibalený Node.js (24.22.3) byly aktualizovány na verze s opravami zabezpečení.

## What's new [hu]

- Új GeoServer-átállási varázsló vezeti végig az ellenőrzésen, az adatfájlok átvitelén, a beállítások átvitelén és a rétegek ellenőrzésén. A GeoServerre nem ír semmit.
- Javítva: a kapcsolatellenőrző képernyő közvetlenül a kapcsolat kiválasztása után jelent meg, és a beállítások importálása vagy visszaállítása elutasításra került.
- Új „Kéréskorlátok” oldal. Korlátozhatja az egyidejű kérések és az időszakonkénti kérések számát szolgáltatás, felhasználó, szerepkör vagy IP-cím szerint, és láthatja, hány kérés vár vagy lett elutasítva.
- Ha a GeoServer kéréskorlát-fájlját (controlflow.properties) az adatkönyvtárba helyezi, ugyanazok a szabályok lépnek érvénybe.
- A vektorrétegek GeoParquet fájlként letölthetők vagy kinyerhetők, a GeoParquet fájlok pedig feltölthetők és rétegként közzétehetők.
- Javítottuk a magassági (Z) koordinátákat tartalmazó rétegek GeoPackage formátumú letöltésének hibáját. A magassági értékek mostantól megmaradnak.
- Hozzáadtunk egy katalógusszolgáltatást (CSW 2.0.2). Az olyan kliensekben, mint a QGIS MetaSearch, a rétegek szöveg, kulcsszó vagy kiterjedés alapján kereshetők.
- A Szolgáltatások menübe bekerült egy CSW oldal a szolgáltatás címének megtekintéséhez és a rekordok kereséséhez.
- Mostantól elfogadja azokat a kéréseket, amelyek EPSG-adatbázisverziót tartalmazó koordináta-rendszernevet használnak (például urn:x-ogc:def:crs:EPSG:6.11:4326).
- A felügyeleti konzolban használt Next.js és React biztonsági javításokat tartalmazó verzióra frissült.
- A kiszolgáló TLS-, URL-, SQLite- és tömörítési könyvtárai, valamint a mellékelt Node.js (24.22.3) biztonsági javításokat tartalmazó verzióra frissültek.

## What's new [ro]

- A fost adăugat un expert de migrare GeoServer care vă ghidează prin verificare, transferul fișierelor de date, transferul setărilor și verificarea straturilor. Nu se scrie nimic în GeoServer.
- S-a corectat ecranul de verificare a conexiunii care apărea imediat după alegerea unei conexiuni, precum și respingerea importului sau a restaurării setărilor.
- Am adăugat pagina „Limite de cereri”. Limitați cererile simultane și cererile pe perioadă după serviciu, utilizator, rol sau adresă IP și vedeți câte cereri sunt în așteptare sau refuzate.
- Dacă plasați fișierul de limite de cereri al GeoServer (controlflow.properties) în directorul de date, se aplică aceleași reguli.
- Straturile vectoriale pot fi descărcate sau extrase ca GeoParquet, iar un fișier GeoParquet poate fi încărcat și publicat ca strat.
- A fost remediată problema care împiedica descărcarea în GeoPackage a straturilor cu coordonate de înălțime (Z). Valorile înălțimii sunt acum păstrate.
- A fost adăugat un serviciu de catalog (CSW 2.0.2). În clienți precum QGIS MetaSearch, straturile pot fi găsite după text, cuvânt-cheie sau extindere.
- În meniul Servicii a fost adăugată o pagină CSW pentru a vedea adresa serviciului și a căuta înregistrări.
- Sunt acum acceptate cererile care indică un sistem de coordonate cu versiunea bazei de date EPSG (de exemplu urn:x-ogc:def:crs:EPSG:6.11:4326).
- Next.js și React din consola de administrare au fost actualizate la versiuni cu remedieri de securitate.
- Bibliotecile TLS, URL, SQLite și de compresie ale serverului și Node.js inclus (24.22.3) au fost actualizate la versiuni cu remedieri de securitate.

## What's new [nl]

- Een GeoServer-migratiewizard toegevoegd die u begeleidt bij controle, overzetten van gegevensbestanden, overzetten van instellingen en laagcontrole. Er wordt niets naar GeoServer geschreven.
- Opgelost: het verbindingscontrolescherm verscheen direct na het kiezen van een verbinding, en het importeren of terugzetten van instellingen werd geweigerd.
- Pagina „Verzoeklimieten” toegevoegd. Beperk gelijktijdige verzoeken en verzoeken per periode per service, gebruiker, rol of IP-adres en zie hoeveel verzoeken wachten of zijn geweigerd.
- Plaats het verzoeklimietbestand van GeoServer (controlflow.properties) in de gegevensmap en dezelfde regels worden toegepast.
- Vectorlagen kunnen als GeoParquet worden gedownload of geëxtraheerd, en een GeoParquet-bestand kan worden geüpload en als laag worden gepubliceerd.
- Een probleem is opgelost waardoor lagen met hoogtecoördinaten (Z) niet als GeoPackage konden worden gedownload. De hoogtewaarden blijven nu behouden.
- Er is een catalogusservice (CSW 2.0.2) toegevoegd. In clients zoals QGIS MetaSearch vindt u lagen op zoektekst, trefwoord of extent.
- Onder Services is een CSW-pagina toegevoegd om het service-adres te bekijken en records te zoeken.
- Verzoeken die een coördinatensysteem met een EPSG-databaseversie noemen (zoals urn:x-ogc:def:crs:EPSG:6.11:4326) worden nu geaccepteerd.
- Next.js en React in de beheerconsole zijn bijgewerkt naar versies met beveiligingsoplossingen.
- De TLS-, URL-, SQLite- en compressiebibliotheken van de server en de meegeleverde Node.js (24.22.3) zijn bijgewerkt naar versies met beveiligingsoplossingen.

## What's new [sv]

- En migreringsguide för GeoServer har lagts till som leder dig genom kontroll, överföring av datafiler, överföring av inställningar och lagerkontroll. Inget skrivs till GeoServer.
- Åtgärdat att anslutningskontrollen visades direkt efter val av anslutning och att import eller återställning av inställningar nekades.
- Sidan ”Begränsningar för begäranden” har lagts till. Begränsa samtidiga begäranden och begäranden per period per tjänst, användare, roll eller IP-adress och se hur många begäranden som väntar eller har nekats.
- Lägg GeoServers fil för begränsningar av begäranden (controlflow.properties) i datakatalogen så tillämpas samma regler.
- Vektorlager kan laddas ned eller extraheras som GeoParquet, och en GeoParquet-fil kan laddas upp och publiceras som lager.
- Åtgärdade ett fel som gjorde att lager med höjdkoordinater (Z) inte kunde laddas ned som GeoPackage. Höjdvärdena bevaras nu.
- En katalogtjänst (CSW 2.0.2) har lagts till. I klienter som QGIS MetaSearch kan lager hittas med söktext, nyckelord eller utbredning.
- En CSW-sida har lagts till under Tjänster för att visa tjänsteadressen och söka poster.
- Förfrågningar som anger ett koordinatsystem med EPSG-databasversion (t.ex. urn:x-ogc:def:crs:EPSG:6.11:4326) accepteras nu.
- Next.js och React i administrationskonsolen har uppdaterats till versioner med säkerhetskorrigeringar.
- Serverns bibliotek för TLS, URL, SQLite och komprimering samt medföljande Node.js (24.22.3) har uppdaterats till versioner med säkerhetskorrigeringar.

## What's new [da]

- Tilføjet en GeoServer-migreringsguide, der fører dig gennem kontrol, overførsel af datafiler, overførsel af indstillinger og lagkontrol. Der skrives ikke til GeoServer.
- Rettet, at forbindelseskontrollen dukkede op lige efter valg af forbindelse, og at import eller gendannelse af indstillinger blev afvist.
- Siden „Forespørgselsgrænser” er tilføjet. Begræns samtidige forespørgsler og forespørgsler pr. periode efter tjeneste, bruger, rolle eller IP-adresse, og se, hvor mange forespørgsler der venter eller er afvist.
- Læg GeoServers fil med forespørgselsgrænser (controlflow.properties) i datamappen, så anvendes de samme regler.
- Vektorlag kan downloades eller udtrækkes som GeoParquet, og en GeoParquet-fil kan uploades og publiceres som lag.
- Rettet en fejl, der forhindrede download som GeoPackage af lag med højdekoordinater (Z). Højdeværdierne bevares nu.
- Der er tilføjet en katalogtjeneste (CSW 2.0.2). I klienter som QGIS MetaSearch kan lag findes via søgetekst, nøgleord eller udstrækning.
- Der er tilføjet en CSW-side under Tjenester, hvor du kan se tjenesteadressen og søge i poster.
- Forespørgsler, der angiver et koordinatsystem med EPSG-databaseversion (f.eks. urn:x-ogc:def:crs:EPSG:6.11:4326), accepteres nu.
- Next.js og React i administrationskonsollen er opdateret til versioner med sikkerhedsrettelser.
- Serverens biblioteker til TLS, URL, SQLite og komprimering samt den medfølgende Node.js (24.22.3) er opdateret til versioner med sikkerhedsrettelser.

## What's new [nb]

- Lagt til en migreringsveiviser for GeoServer som veileder deg gjennom kontroll, overføring av datafiler, overføring av innstillinger og lagkontroll. Det skrives ikke til GeoServer.
- Rettet at tilkoblingskontrollen dukket opp rett etter valg av tilkobling, og at import eller tilbakestilling av innstillinger ble avvist.
- Siden «Forespørselsgrenser» er lagt til. Begrens samtidige forespørsler og forespørsler per periode etter tjeneste, bruker, rolle eller IP-adresse, og se hvor mange forespørsler som venter eller er avvist.
- Legg GeoServers fil for forespørselsgrenser (controlflow.properties) i datakatalogen, så brukes de samme reglene.
- Vektorlag kan lastes ned eller trekkes ut som GeoParquet, og en GeoParquet-fil kan lastes opp og publiseres som lag.
- Rettet en feil som hindret nedlasting som GeoPackage av lag med høydekoordinater (Z). Høydeverdiene beholdes nå.
- En katalogtjeneste (CSW 2.0.2) er lagt til. I klienter som QGIS MetaSearch kan lag finnes med søketekst, nøkkelord eller utstrekning.
- Det er lagt til en CSW-side under Tjenester der du kan se tjenesteadressen og søke i poster.
- Forespørsler som oppgir et koordinatsystem med EPSG-databaseversjon (f.eks. urn:x-ogc:def:crs:EPSG:6.11:4326), godtas nå.
- Next.js og React i administrasjonskonsollen er oppdatert til versjoner med sikkerhetsrettelser.
- Serverens biblioteker for TLS, URL, SQLite og komprimering samt medfølgende Node.js (24.22.3) er oppdatert til versjoner med sikkerhetsrettelser.

## What's new [fi]

- Lisättiin GeoServer-siirtymän ohjattu toiminto, joka opastaa tarkistuksen, datatiedostojen siirron, asetusten siirron ja tasojen tarkistuksen läpi. GeoServeriin ei kirjoiteta mitään.
- Korjattiin yhteyden tarkistusnäkymä, joka tuli esiin heti yhteyden valinnan jälkeen, sekä asetusten tuonnin ja palautuksen hylkääminen.
- Lisättiin Pyyntörajat-sivu. Rajoita samanaikaisia pyyntöjä ja jaksokohtaisia pyyntöjä palvelun, käyttäjän, roolin tai IP-osoitteen mukaan ja seuraa, kuinka monta pyyntöä odottaa tai on hylätty.
- Kun asetat GeoServerin pyyntörajatiedoston (controlflow.properties) datahakemistoon, samat säännöt otetaan käyttöön.
- Vektoritasot voi ladata tai purkaa GeoParquet-tiedostona, ja GeoParquet-tiedoston voi ladata palvelimelle ja julkaista tasona.
- Korjattu virhe, joka esti korkeuskoordinaatteja (Z) sisältävien tasojen lataamisen GeoPackage-muodossa. Korkeusarvot säilyvät nyt.
- Lisättiin hakemistopalvelu (CSW 2.0.2). Asiakkaissa, kuten QGIS MetaSearchissa, tasoja voi hakea hakutekstillä, avainsanalla tai laajuudella.
- Palvelut-valikkoon lisättiin CSW-sivu, jolla näet palvelun osoitteen ja voit hakea tietueita.
- Pyynnöt, jotka nimeävät koordinaattijärjestelmän EPSG-tietokannan versiolla (esim. urn:x-ogc:def:crs:EPSG:6.11:4326), hyväksytään nyt.
- Hallintakonsolin Next.js ja React on päivitetty versioihin, joissa on tietoturvakorjauksia.
- Palvelimen TLS-, URL-, SQLite- ja pakkauskirjastot sekä mukana toimitettava Node.js (24.22.3) on päivitetty versioihin, joissa on tietoturvakorjauksia.

## What's new [el]

- Προστέθηκε οδηγός μετάβασης από το GeoServer, που σας καθοδηγεί στον έλεγχο, τη μεταφορά αρχείων δεδομένων, τη μεταφορά ρυθμίσεων και την επαλήθευση επιπέδων. Δεν γράφεται τίποτα στον GeoServer.
- Διορθώθηκε η εμφάνιση της οθόνης ελέγχου σύνδεσης αμέσως μετά την επιλογή σύνδεσης και η απόρριψη της εισαγωγής ή της επαναφοράς ρυθμίσεων.
- Προστέθηκε η σελίδα «Όρια αιτημάτων». Περιορίστε τα ταυτόχρονα αιτήματα και τα αιτήματα ανά περίοδο ανά υπηρεσία, χρήστη, ρόλο ή διεύθυνση IP και δείτε πόσα αιτήματα περιμένουν ή απορρίφθηκαν.
- Τοποθετήστε το αρχείο ορίων αιτημάτων του GeoServer (controlflow.properties) στον κατάλογο δεδομένων και θα εφαρμοστούν οι ίδιοι κανόνες.
- Τα διανυσματικά επίπεδα μπορούν να ληφθούν ή να εξαχθούν ως GeoParquet και ένα αρχείο GeoParquet μπορεί να ανέβει και να δημοσιευτεί ως επίπεδο.
- Διορθώθηκε πρόβλημα που εμπόδιζε τη λήψη σε GeoPackage επιπέδων με συντεταγμένες ύψους (Z). Οι τιμές ύψους πλέον διατηρούνται.
- Προστέθηκε υπηρεσία καταλόγου (CSW 2.0.2). Σε πελάτες όπως το QGIS MetaSearch μπορείτε να βρείτε επίπεδα με κείμενο, λέξη-κλειδί ή έκταση.
- Προστέθηκε σελίδα CSW στο μενού Υπηρεσίες για προβολή της διεύθυνσης υπηρεσίας και αναζήτηση εγγραφών.
- Γίνονται πλέον δεκτά τα αιτήματα που ορίζουν σύστημα συντεταγμένων με έκδοση της βάσης δεδομένων EPSG (π.χ. urn:x-ogc:def:crs:EPSG:6.11:4326).
- Τα Next.js και React στην κονσόλα διαχείρισης ενημερώθηκαν σε εκδόσεις με διορθώσεις ασφαλείας.
- Οι βιβλιοθήκες TLS, URL, SQLite και συμπίεσης του διακομιστή και το Node.js που περιλαμβάνεται (24.22.3) ενημερώθηκαν σε εκδόσεις με διορθώσεις ασφαλείας.

## What's new [tr]

- Kontrol, veri dosyalarını taşıma, ayarları taşıma ve katman doğrulama adımlarında size rehberlik eden bir GeoServer geçiş sihirbazı eklendi. GeoServer'a hiçbir şey yazılmaz.
- Bağlantı seçildikten hemen sonra bağlantı kontrol ekranının görünmesi ve ayarları içe aktarma veya geri alma işleminin reddedilmesi düzeltildi.
- “İstek sınırları” sayfası eklendi. Eşzamanlı istekleri ve dönem içi istekleri hizmet, kullanıcı, rol veya IP adresine göre sınırlayın; kaç isteğin beklediğini veya reddedildiğini görün.
- GeoServer'ın istek sınırı dosyasını (controlflow.properties) veri dizinine koyarsanız aynı kurallar uygulanır.
- Vektör katmanları GeoParquet olarak indirilebilir veya çıkarılabilir; GeoParquet dosyası yüklenip katman olarak yayımlanabilir.
- Yükseklik (Z) koordinatlı katmanların GeoPackage olarak indirilememesi sorunu düzeltildi. Yükseklik değerleri artık korunuyor.
- Bir katalog hizmeti (CSW 2.0.2) eklendi. QGIS MetaSearch gibi istemcilerde katmanlar arama metni, anahtar sözcük veya kapsama göre bulunabilir.
- Hizmetler menüsüne, hizmet adresini görmek ve kayıt aramak için bir CSW sayfası eklendi.
- EPSG veritabanı sürümlü koordinat sistemi adı kullanan istekler (örn. urn:x-ogc:def:crs:EPSG:6.11:4326) artık kabul ediliyor.
- Yönetim konsolundaki Next.js ve React, güvenlik düzeltmeleri içeren sürümlere güncellendi.
- Sunucunun TLS, URL, SQLite ve sıkıştırma kitaplıkları ile birlikte gelen Node.js (24.22.3), güvenlik düzeltmeleri içeren sürümlere güncellendi.

## What's new [id]

- Ditambahkan panduan migrasi GeoServer yang memandu pemeriksaan, pemindahan file data, pemindahan pengaturan, dan verifikasi lapisan. Tidak ada yang ditulis ke GeoServer.
- Memperbaiki layar pemeriksaan koneksi yang muncul tepat setelah memilih koneksi, serta impor atau pengembalian pengaturan yang ditolak.
- Halaman “Batas permintaan” ditambahkan. Batasi permintaan bersamaan dan permintaan per periode menurut layanan, pengguna, peran, atau alamat IP, dan lihat berapa banyak permintaan yang menunggu atau ditolak.
- Letakkan file batas permintaan GeoServer (controlflow.properties) di direktori data dan aturan yang sama akan diterapkan.
- Layer vektor dapat diunduh atau diekstrak sebagai GeoParquet, dan file GeoParquet dapat diunggah lalu dipublikasikan sebagai layer.
- Memperbaiki masalah yang membuat layer dengan koordinat ketinggian (Z) tidak dapat diunduh sebagai GeoPackage. Nilai ketinggian kini ikut disimpan.
- Layanan katalog (CSW 2.0.2) ditambahkan. Di klien seperti QGIS MetaSearch, layer dapat dicari berdasarkan teks, kata kunci, atau cakupan.
- Halaman CSW ditambahkan di menu Layanan untuk melihat alamat layanan dan mencari rekaman.
- Permintaan yang menyebut sistem koordinat dengan versi basis data EPSG (seperti urn:x-ogc:def:crs:EPSG:6.11:4326) kini diterima.
- Next.js dan React di konsol admin telah diperbarui ke versi dengan perbaikan keamanan.
- Pustaka TLS, URL, SQLite, dan kompresi server serta Node.js bawaan (24.22.3) telah diperbarui ke versi dengan perbaikan keamanan.

## What's new [vi]

- Đã thêm trình hướng dẫn chuyển đổi GeoServer, hướng dẫn lần lượt kiểm tra, chuyển tệp dữ liệu, chuyển cài đặt và xác minh lớp. Không ghi gì vào GeoServer.
- Đã sửa lỗi màn hình kiểm tra kết nối xuất hiện ngay sau khi chọn kết nối, và việc nhập hoặc hoàn tác cài đặt bị từ chối.
- Đã thêm trang “Giới hạn yêu cầu”. Giới hạn yêu cầu đồng thời và yêu cầu mỗi chu kỳ theo dịch vụ, người dùng, vai trò hoặc địa chỉ IP, đồng thời xem có bao nhiêu yêu cầu đang chờ hoặc bị từ chối.
- Đặt tệp giới hạn yêu cầu của GeoServer (controlflow.properties) vào thư mục dữ liệu thì các quy tắc tương tự sẽ được áp dụng.
- Có thể tải xuống hoặc trích xuất lớp vector dưới dạng GeoParquet, và tải lên tệp GeoParquet để xuất bản thành lớp.
- Đã sửa lỗi không tải xuống được dưới dạng GeoPackage các lớp có tọa độ độ cao (Z). Giá trị độ cao nay cũng được lưu.
- Đã thêm dịch vụ danh mục (CSW 2.0.2). Trong các ứng dụng khách như QGIS MetaSearch, bạn có thể tìm lớp theo văn bản, từ khóa hoặc phạm vi.
- Đã thêm trang CSW trong menu Dịch vụ để xem địa chỉ dịch vụ và tìm kiếm bản ghi.
- Hiện chấp nhận các yêu cầu nêu hệ tọa độ kèm số phiên bản cơ sở dữ liệu EPSG (như urn:x-ogc:def:crs:EPSG:6.11:4326).
- Đã cập nhật Next.js và React trong bảng điều khiển quản trị lên phiên bản có các bản sửa lỗi bảo mật.
- Đã cập nhật các thư viện TLS, URL, SQLite và nén của máy chủ cùng Node.js đi kèm (24.22.3) lên phiên bản có các bản sửa lỗi bảo mật.
