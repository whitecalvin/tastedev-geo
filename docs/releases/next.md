# 다음 판에서 달라진 것

<!-- 출시 도구가 다음 출시 때 아래 목록을 docs/releases/vX.Y.Z.md 의 "## 이번 판에서 달라진 것" 절로 옮기고 이 파일을 비운다.
     한 줄 = 쓰는 사람이 알아챌 변화 하나("- " 로 시작). **굵게** · `코드` 표시는 사이트에서 떼어 낸다.
     내부 호스트 · IP · 경로 · 계획 번호 · chore/docs/test 류는 적지 않는다(적어도 출시 도구가 뺀다). 비어 있으면 절을 넣지 않는다. -->

## 이번 판에서 달라진 것

- 데이터 폴더에 64 MiB보다 큰 파일이 있으면 서버가 다시 시작되지 않던 문제를 수정했습니다.
- GeoServer 전환 마법사가 ImageMosaic과 JPEG WorldImage, 4 GiB까지의 파일을 옮기고, 레이어의 제목·설명·키워드·범위·투명색도 그대로 옮깁니다.
- 지도에 레이어마다 피처를 1만 개까지만 그려 도형이 빠지던 문제를 수정했습니다. 큰 레이어도 나눠 모두 그리고, 시간 안에 다 그리지 못한 지도는 레이어 통계의 「빠진 지도」에 표시합니다.
- 큰 GeoPackage를 열고 범위로 조회하는 속도를 크게 높였고, 100만 건을 넘는 레이어의 전체 건수를 정확히 표시합니다.
- 축소본이 없는 큰 영상도 전체 보기로 그립니다.
- 자기 교차 다각형이 있는 GeoPackage·PostGIS 레이어가 오류 없이 열립니다.
- 지도나 큰 WFS 요청이 몰려도 관리 콘솔과 REST, 다른 서비스가 제때 응답합니다. 상태 확인은 동시 요청 한도를 기다리지 않습니다.
- 백업 · 복원에 요청 제한 규칙이 포함됩니다.
- CSW 레코드를 ISO 19139 형식으로도 제공합니다.
- 워크스페이스 하나의 레이어만 제공하는 CSW 주소(/워크스페이스/csw)를 추가했습니다.
- 새 레이어의 범위와 기본 스타일을 자동으로 지정합니다. 자료가 바뀌면 레이어 화면의 「범위 다시 계산」으로 범위를 갱신할 수 있습니다.
- PostGIS 레이어의 작은 요청이 더 빨라졌고, 요청이 몰려도 데이터베이스 연결 한도를 넘어 실패하지 않습니다.
- 점이나 작은 도형이 많은 지도를 더 빠르게 그립니다.
- PostGIS의 실수 열을 정수와 비교하는 조건이 오류가 나던 문제를 수정했습니다.
- CSW 레코드에 담당자, 변경 시각, 좌표계를 넣었습니다. 변경 시각과 기관 이름으로 레코드를 검색할 수 있습니다.
- 관리 콘솔의 「시스템 → 전역 설정」에서 서비스 담당자 정보를 편집할 수 있습니다. 설정을 바꾸면 GetCapabilities에서 담당자 정보가 사라지던 문제를 고쳤습니다.
- 워크스페이스, 저장소, 레이어, 테이블, 열, 스타일 이름에 한글을 비롯한 모든 언어의 글자를 쓸 수 있습니다. 공백은 쓸 수 없습니다.
- 글자 집합 정보(.cpg)가 없는 한글 Shapefile을 올려도 글자가 깨지지 않습니다.
- 글꼴을 지정하지 않은 스타일에 한글 라벨이 있으면 지도를 그리지 못하던 문제를 수정했습니다.
- QGIS와 OpenLayers에서 피처를 추가하지 못하고, QGIS에서 WFS 2.0 레이어를 열지 못하던 문제를 수정했습니다.
- 최신 QGIS·GDAL로 만든 GeoPackage 가운데 메타데이터가 든 파일을 열지 못하던 문제를 수정했습니다.
- GeoServer 전환 마법사가 담당자 정보와 Shapefile의 문자 집합 설정도 옮깁니다.
- 관리 콘솔에서 연결을 추가하거나 설정을 저장할 때 「다른 요청이 사용 중」이라며 가끔 실패하던 문제를 수정했습니다.

## What's new [en]

- Fixed the server failing to restart when the data folder contains a file larger than 64 MiB.
- The GeoServer migration wizard now moves ImageMosaic, JPEG WorldImage and files up to 4 GiB, and keeps layer titles, descriptions, keywords, bounds and transparent colors.
- Fixed maps drawing only 10,000 features per layer and leaving shapes out. Large layers are now drawn completely in parts, and maps that could not be finished in time are counted under “Incomplete maps” in the layer statistics.
- Opening large GeoPackages and querying them by area is much faster, and layers with more than one million features report their exact count.
- Large images without overviews can be shown at full extent.
- GeoPackage and PostGIS layers containing self-intersecting polygons open without errors.
- The admin console, REST and other services keep responding promptly under bursts of map or large WFS requests. Health checks no longer wait for the concurrency limit.
- Backup and restore now include the request limit rules.
- CSW records are now also available in ISO 19139 format.
- Added CSW addresses that offer the layers of a single workspace (/workspace/csw).
- New layers get their bounds and default style automatically. After the data changes, use the recalculate button on the layer page to update the bounds.
- Small requests to PostGIS layers are faster, and bursts of requests no longer fail by exceeding the database's connection limit.
- Maps with many points or small shapes are drawn faster.
- Fixed filters that compare a PostGIS floating-point column with a whole number returning an error.
- CSW records now include the contact, the time of the last change and the coordinate system. Records can be searched by change time and organization.
- Service contact information can be edited in the admin console under System → Global settings. Fixed contact information disappearing from GetCapabilities after a configuration change.
- Names of workspaces, stores, layers, tables, columns and styles can use letters of any language. Spaces are not allowed.
- Korean Shapefiles uploaded without character set information (.cpg) keep their text intact.
- Fixed maps failing to draw when a style without a font had labels with non-Latin text.
- Fixed QGIS and OpenLayers being unable to add features, and QGIS being unable to open WFS 2.0 layers.
- Fixed GeoPackages with metadata made by recent QGIS and GDAL versions not opening.
- The GeoServer migration wizard now also moves the contact information and the character set of Shapefiles.
- Fixed adding connections or saving settings in the admin console occasionally failing because “another request” was in progress.

## What's new [ja]

- データフォルダーに 64 MiB を超えるファイルがあるとサーバーが再起動できない問題を修正しました。
- GeoServer 移行ウィザードが ImageMosaic、JPEG の WorldImage、4 GiB までのファイルを移行し、レイヤーのタイトル・説明・キーワード・範囲・透明色もそのまま引き継ぎます。
- 地図がレイヤーごとに 1 万件までしか描画せず図形が欠ける問題を修正しました。大きなレイヤーも分割してすべて描画し、時間内に描き終えなかった地図はレイヤー統計の「不完全な地図」に表示します。
- 大きな GeoPackage を開く速度と範囲検索の速度を大幅に向上し、100 万件を超えるレイヤーの件数を正確に表示します。
- 縮小画像のない大きな画像も全体表示で描画します。
- 自己交差するポリゴンを含む GeoPackage・PostGIS レイヤーをエラーなく開けます。
- 地図や大きな WFS リクエストが集中しても、管理コンソール・REST・他のサービスが遅れずに応答します。ヘルスチェックは同時リクエスト上限を待ちません。
- バックアップと復元にリクエスト制限のルールが含まれます。
- CSW レコードを ISO 19139 形式でも提供します。
- 1 つのワークスペースのレイヤーだけを提供する CSW アドレス（/ワークスペース/csw）を追加しました。
- 新しいレイヤーの範囲と既定のスタイルを自動で設定します。データが変わったら、レイヤー画面の「範囲を再計算」で範囲を更新できます。
- PostGIS レイヤーへの小さなリクエストが速くなり、リクエストが集中してもデータベースの接続数の上限を超えて失敗しなくなりました。
- 点や小さな図形が多い地図をより速く描画します。
- PostGIS の実数列を整数と比較する条件がエラーになる問題を修正しました。
- CSW レコードに担当者、変更日時、座標系を追加しました。変更日時と組織名でレコードを検索できます。
- 管理コンソールのグローバル設定でサービスの担当者情報を編集できます。設定を変更すると GetCapabilities から担当者情報が消える問題を修正しました。
- ワークスペース、ストア、レイヤー、テーブル、列、スタイルの名前に、日本語を含むすべての言語の文字を使えます。空白は使えません。
- 文字コード情報(.cpg)のない韓国語の Shapefile をアップロードしても文字化けしません。
- フォントを指定していないスタイルに英字以外のラベルがあると地図を描画できない問題を修正しました。
- QGIS と OpenLayers でフィーチャーを追加できない問題と、QGIS で WFS 2.0 レイヤーを開けない問題を修正しました。
- 最近の QGIS・GDAL で作成した、メタデータを含む GeoPackage を開けない問題を修正しました。
- GeoServer 移行ウィザードが連絡先情報と Shapefile の文字セット設定も移行します。
- 管理コンソールで接続の追加や設定の保存が「別のリクエストが使用中」としてまれに失敗する問題を修正しました。

## What's new [zh]

- 修复了数据文件夹中存在大于 64 MiB 的文件时服务器无法重新启动的问题。
- GeoServer 迁移向导现在可以迁移 ImageMosaic、JPEG WorldImage 以及最大 4 GiB 的文件，并保留图层的标题、描述、关键字、范围和透明色。
- 修复了地图每个图层只绘制 1 万个要素而缺少图形的问题。现在大图层会分批全部绘制，未能按时绘完的地图会在图层统计中计数。
- 大幅提高了打开大型 GeoPackage 和按范围查询的速度，并准确显示超过 100 万个要素的图层总数。
- 没有概览的大型影像也可以全图显示。
- 包含自相交多边形的 GeoPackage 和 PostGIS 图层可以正常打开。
- 即使地图或大型 WFS 请求集中到来，管理控制台、REST 和其他服务也能及时响应。健康检查不再等待并发上限。
- 备份与恢复现在包含请求限制规则。
- CSW 记录现在也可以 ISO 19139 格式提供。
- 新增只提供单个工作区图层的 CSW 地址（/工作区/csw）。
- 新图层的范围和默认样式会自动设置。数据变化后，可在图层页面重新计算范围。
- PostGIS 图层的小型请求更快，请求集中时也不再因超出数据库连接上限而失败。
- 包含大量点或小图形的地图绘制更快。
- 修复了将 PostGIS 浮点列与整数比较的条件报错的问题。
- CSW 记录现包含联系人、修改时间和坐标系，并可按修改时间和机构名称搜索。
- 可在管理控制台的全局设置中编辑服务联系信息。修复了更改配置后 GetCapabilities 中的联系信息消失的问题。
- 工作区、存储、图层、数据表、列和样式的名称可以使用任何语言的文字，但不能使用空格。
- 上传没有字符集信息（.cpg）的韩文 Shapefile 时，文字不再乱码。
- 修复了未指定字体的样式包含非拉丁文字标注时无法绘制地图的问题。
- 修复了在 QGIS 和 OpenLayers 中无法添加要素，以及 QGIS 无法打开 WFS 2.0 图层的问题。
- 修复了无法打开由新版 QGIS、GDAL 创建且包含元数据的 GeoPackage 的问题。
- GeoServer 迁移向导现在还会迁移联系人信息和 Shapefile 的字符集设置。
- 修复了在管理控制台中添加连接或保存设置时，偶尔因“其他请求正在使用”而失败的问题。

## What's new [zh-hant]

- 修正了資料夾中有大於 64 MiB 的檔案時伺服器無法重新啟動的問題。
- GeoServer 移轉精靈現在可以移轉 ImageMosaic、JPEG WorldImage 以及最大 4 GiB 的檔案，並保留圖層的標題、描述、關鍵字、範圍和透明色。
- 修正了地圖每個圖層只繪製 1 萬個圖徵而缺少圖形的問題。現在大型圖層會分批全部繪製，未能及時繪完的地圖會在圖層統計中計數。
- 大幅提升開啟大型 GeoPackage 和依範圍查詢的速度，並準確顯示超過 100 萬個圖徵的圖層總數。
- 沒有概觀的大型影像也可以全圖顯示。
- 包含自相交多邊形的 GeoPackage 和 PostGIS 圖層可以正常開啟。
- 即使地圖或大型 WFS 請求集中湧入，管理主控台、REST 和其他服務也能及時回應。健康檢查不再等待同時請求上限。
- 備份與還原現在包含請求限制規則。
- CSW 記錄現在也可以 ISO 19139 格式提供。
- 新增只提供單一工作區圖層的 CSW 位址（/工作區/csw）。
- 新圖層的範圍與預設樣式會自動設定。資料變更後，可在圖層頁面重新計算範圍。
- PostGIS 圖層的小型請求更快，請求集中時也不再因超出資料庫連線上限而失敗。
- 包含大量點或小圖形的地圖繪製更快。
- 修正了將 PostGIS 浮點欄位與整數比較的條件發生錯誤的問題。
- CSW 記錄現包含聯絡人、修改時間與座標系統，並可依修改時間和機構名稱搜尋。
- 可在管理主控台的全域設定中編輯服務聯絡資訊。修正了變更設定後 GetCapabilities 中的聯絡資訊消失的問題。
- 工作區、儲存區、圖層、資料表、欄位和樣式的名稱可以使用任何語言的文字，但不能使用空格。
- 上傳沒有字元集資訊（.cpg）的韓文 Shapefile 時，文字不再亂碼。
- 修正了未指定字型的樣式含有非拉丁文字標註時無法繪製地圖的問題。
- 修正了在 QGIS 與 OpenLayers 中無法新增圖徵，以及 QGIS 無法開啟 WFS 2.0 圖層的問題。
- 修正了無法開啟由新版 QGIS、GDAL 建立且含有中繼資料的 GeoPackage 的問題。
- GeoServer 移轉精靈現在也會移轉聯絡人資訊與 Shapefile 的字元集設定。
- 修正了在管理主控台新增連線或儲存設定時，偶爾因「其他要求正在使用」而失敗的問題。

## What's new [de]

- Behoben: Der Server startete nicht neu, wenn der Datenordner eine Datei über 64 MiB enthielt.
- Der GeoServer-Migrationsassistent überträgt jetzt ImageMosaic, JPEG-WorldImage und Dateien bis 4 GiB und übernimmt Titel, Beschreibungen, Schlüsselwörter, Ausdehnungen und transparente Farben der Layer.
- Karten zeichneten nur 10.000 Objekte pro Layer und ließen andere weg – behoben. Große Layer werden nun in Teilen vollständig gezeichnet; nicht rechtzeitig fertige Karten erscheinen in der Layer-Statistik als „Unvollständige Karten“.
- Große GeoPackages öffnen sich deutlich schneller und lassen sich schneller nach Gebiet abfragen; Layer mit mehr als einer Million Objekten zeigen die genaue Anzahl.
- Große Bilder ohne Übersichten lassen sich in voller Ausdehnung anzeigen.
- GeoPackage- und PostGIS-Layer mit sich selbst schneidenden Polygonen öffnen sich ohne Fehler.
- Verwaltungskonsole, REST und andere Dienste antworten auch bei vielen gleichzeitigen Karten- oder großen WFS-Anfragen zügig. Zustandsprüfungen warten nicht mehr auf das Limit gleichzeitiger Anfragen.
- Sicherung und Wiederherstellung enthalten jetzt die Regeln der Anfragelimits.
- CSW-Datensätze stehen jetzt auch im Format ISO 19139 bereit.
- CSW-Adressen hinzugefügt, die nur die Layer eines Arbeitsbereichs anbieten (/Arbeitsbereich/csw).
- Neue Layer erhalten Ausdehnung und Standardstil automatisch. Nach Datenänderungen lässt sich die Ausdehnung auf der Layer-Seite neu berechnen.
- Kleine Anfragen an PostGIS-Layer sind schneller, und Anfragespitzen scheitern nicht mehr am Verbindungslimit der Datenbank.
- Karten mit vielen Punkten oder kleinen Formen werden schneller gezeichnet.
- Filter, die eine PostGIS-Gleitkommaspalte mit einer ganzen Zahl vergleichen, liefern keinen Fehler mehr.
- CSW-Datensätze enthalten jetzt Kontakt, Änderungszeit und Koordinatensystem. Nach Änderungszeit und Organisation kann gesucht werden.
- Die Kontaktdaten der Dienste lassen sich in der Verwaltungskonsole unter den globalen Einstellungen bearbeiten. Behoben: Nach einer Konfigurationsänderung fehlten die Kontaktdaten in GetCapabilities.
- Namen von Arbeitsbereichen, Speichern, Layern, Tabellen, Spalten und Stilen können Buchstaben jeder Sprache enthalten. Leerzeichen sind nicht erlaubt.
- Koreanische Shapefiles ohne Zeichensatzangabe (.cpg) werden beim Hochladen korrekt gelesen.
- Karten wurden nicht gezeichnet, wenn ein Stil ohne Schriftart nichtlateinische Beschriftungen enthielt. Das ist behoben.
- In QGIS und OpenLayers ließen sich keine Objekte hinzufügen, und QGIS konnte WFS-2.0-Layer nicht öffnen. Beides ist behoben.
- GeoPackages mit Metadaten aus neueren Versionen von QGIS und GDAL lassen sich wieder öffnen.
- Der GeoServer-Migrationsassistent übernimmt nun auch die Kontaktdaten und den Zeichensatz von Shapefiles.
- Das Hinzufügen von Verbindungen oder Speichern von Einstellungen in der Verwaltungskonsole schlug gelegentlich wegen einer „anderen Anfrage“ fehl. Das ist behoben.

## What's new [fr]

- Correction : le serveur ne redémarrait pas si le dossier de données contenait un fichier de plus de 64 Mio.
- L’assistant de migration GeoServer transfère désormais ImageMosaic, WorldImage JPEG et les fichiers jusqu’à 4 Gio, et conserve titres, descriptions, mots-clés, emprises et couleurs transparentes des couches.
- Les cartes ne dessinaient que 10 000 entités par couche et en omettaient : corrigé. Les grandes couches sont dessinées entièrement par parties, et les cartes non terminées à temps sont comptées dans « Cartes incomplètes » des statistiques.
- L’ouverture des grands GeoPackages et leur interrogation par zone sont bien plus rapides, et les couches de plus d’un million d’entités affichent leur nombre exact.
- Les grandes images sans aperçus peuvent être affichées en entier.
- Les couches GeoPackage et PostGIS contenant des polygones auto-intersectants s’ouvrent sans erreur.
- La console d’administration, REST et les autres services continuent de répondre rapidement lors d’un afflux de requêtes de cartes ou de grandes requêtes WFS. Les contrôles d’état n’attendent plus la limite de requêtes simultanées.
- La sauvegarde et la restauration incluent désormais les règles de limites de requêtes.
- Les enregistrements CSW sont désormais aussi disponibles au format ISO 19139.
- Ajout d’adresses CSW proposant les couches d’un seul espace de travail (/espace/csw).
- Les nouvelles couches reçoivent automatiquement leur emprise et leur style par défaut. Après une modification des données, recalculez l’emprise sur la page de la couche.
- Les petites requêtes sur les couches PostGIS sont plus rapides et les pics de requêtes n’échouent plus en dépassant la limite de connexions de la base.
- Les cartes comportant beaucoup de points ou de petites formes sont dessinées plus vite.
- Correction des filtres comparant une colonne PostGIS à virgule flottante à un entier, qui renvoyaient une erreur.
- Les enregistrements CSW incluent désormais le contact, la date de modification et le système de coordonnées. La recherche par date de modification et par organisation est possible.
- Les coordonnées des services se modifient dans les paramètres globaux de la console d’administration. Correction : elles disparaissaient des GetCapabilities après un changement de configuration.
- Les noms des espaces de travail, entrepôts, couches, tables, colonnes et styles acceptent les lettres de toutes les langues. Les espaces ne sont pas autorisés.
- Les Shapefiles coréens importés sans indication de jeu de caractères (.cpg) conservent leur texte intact.
- Correction des cartes qui ne s’affichaient pas lorsqu’un style sans police contenait des étiquettes en caractères non latins.
- Correction de l’impossibilité d’ajouter des entités depuis QGIS et OpenLayers et d’ouvrir des couches WFS 2.0 dans QGIS.
- Correction de l’ouverture des GeoPackage contenant des métadonnées créés par les versions récentes de QGIS et GDAL.
- L’assistant de migration GeoServer transfère aussi les coordonnées de contact et le jeu de caractères des Shapefiles.
- Correction de l’échec occasionnel de l’ajout de connexions ou de l’enregistrement des réglages dans la console d’administration, dû à une « autre requête » en cours.

## What's new [es]

- Se corrigió que el servidor no se reiniciara cuando la carpeta de datos contenía un archivo de más de 64 MiB.
- El asistente de migración de GeoServer ahora traslada ImageMosaic, WorldImage JPEG y archivos de hasta 4 GiB, y conserva títulos, descripciones, palabras clave, extensiones y colores transparentes de las capas.
- Corregido: los mapas dibujaban solo 10 000 entidades por capa y omitían el resto. Las capas grandes se dibujan ahora completas por partes, y los mapas que no se terminan a tiempo se cuentan en las estadísticas de capas.
- Abrir GeoPackages grandes y consultarlos por zona es mucho más rápido, y las capas con más de un millón de entidades muestran su número exacto.
- Las imágenes grandes sin vistas generales se pueden mostrar completas.
- Las capas de GeoPackage y PostGIS con polígonos que se cruzan a sí mismos se abren sin errores.
- La consola de administración, REST y los demás servicios siguen respondiendo con rapidez ante picos de solicitudes de mapas o de WFS grandes. Las comprobaciones de estado ya no esperan al límite de solicitudes simultáneas.
- La copia de seguridad y la restauración incluyen ahora las reglas de límites de solicitudes.
- Los registros CSW ahora también están disponibles en formato ISO 19139.
- Se han añadido direcciones CSW que ofrecen las capas de un solo espacio de trabajo (/espacio/csw).
- Las capas nuevas reciben automáticamente su extensión y su estilo predeterminado. Si cambian los datos, se puede recalcular la extensión en la página de la capa.
- Las peticiones pequeñas a capas PostGIS son más rápidas y los picos de peticiones ya no fallan por superar el límite de conexiones de la base de datos.
- Los mapas con muchos puntos o formas pequeñas se dibujan más rápido.
- Corregidos los filtros que comparan una columna PostGIS de coma flotante con un número entero y daban error.
- Los registros CSW incluyen ahora el contacto, la fecha de modificación y el sistema de coordenadas. Se pueden buscar por fecha de modificación y organización.
- Los datos de contacto de los servicios se editan en la configuración global de la consola de administración. Corregido: desaparecían de GetCapabilities tras un cambio de configuración.
- Los nombres de espacios de trabajo, almacenes, capas, tablas, columnas y estilos admiten letras de cualquier idioma. No se permiten espacios.
- Los Shapefile coreanos subidos sin información del juego de caracteres (.cpg) conservan su texto correctamente.
- Se corrigió el fallo al dibujar mapas cuando un estilo sin fuente tenía etiquetas con caracteres no latinos.
- Se corrigió que QGIS y OpenLayers no pudieran añadir entidades y que QGIS no pudiera abrir capas WFS 2.0.
- Se corrigió que no se abrieran los GeoPackage con metadatos creados por versiones recientes de QGIS y GDAL.
- El asistente de migración de GeoServer también traslada los datos de contacto y el juego de caracteres de los Shapefile.
- Se corrigió que a veces fallara añadir conexiones o guardar ajustes en la consola de administración por «otra solicitud» en curso.

## What's new [pt]

- Corrigido o problema que impedia o servidor de reiniciar quando a pasta de dados continha um ficheiro com mais de 64 MiB.
- O assistente de migração do GeoServer passa a mover ImageMosaic, WorldImage JPEG e ficheiros até 4 GiB, e mantém títulos, descrições, palavras-chave, limites e cores transparentes das camadas.
- Corrigido: os mapas desenhavam apenas 10 000 entidades por camada e omitiam as restantes. As camadas grandes são agora desenhadas por completo em partes, e os mapas não concluídos a tempo são contados nas estatísticas de camadas.
- Abrir GeoPackages grandes e consultá-los por área é muito mais rápido, e as camadas com mais de um milhão de elementos indicam o número exato.
- As imagens grandes sem vistas gerais podem ser mostradas na totalidade.
- As camadas GeoPackage e PostGIS com polígonos que se intersetam a si próprios abrem sem erros.
- A consola de administração, o REST e os outros serviços continuam a responder rapidamente durante picos de pedidos de mapas ou de WFS grandes. As verificações de estado já não esperam pelo limite de pedidos simultâneos.
- A cópia de segurança e o restauro incluem agora as regras de limites de pedidos.
- Os registos CSW estão agora também disponíveis no formato ISO 19139.
- Adicionados endereços CSW que oferecem as camadas de um único espaço de trabalho (/espaço/csw).
- As novas camadas recebem automaticamente a extensão e o estilo predefinido. Se os dados mudarem, é possível recalcular a extensão na página da camada.
- Os pedidos pequenos a camadas PostGIS são mais rápidos e os picos de pedidos já não falham por excederem o limite de ligações da base de dados.
- Os mapas com muitos pontos ou formas pequenas são desenhados mais depressa.
- Corrigidos os filtros que comparam uma coluna PostGIS de vírgula flutuante com um número inteiro e davam erro.
- Os registos CSW incluem agora o contacto, a data de modificação e o sistema de coordenadas. É possível pesquisar por data de modificação e organização.
- Os dados de contacto dos serviços podem ser editados nas definições globais da consola de administração. Corrigido: desapareciam do GetCapabilities após uma alteração da configuração.
- Os nomes de espaços de trabalho, armazenamentos, camadas, tabelas, colunas e estilos aceitam letras de qualquer idioma. Espaços não são permitidos.
- Shapefiles coreanos enviados sem informação do conjunto de caracteres (.cpg) mantêm o texto correto.
- Corrigida a falha ao desenhar mapas quando um estilo sem fonte tinha rótulos com caracteres não latinos.
- Corrigida a impossibilidade de adicionar feições no QGIS e no OpenLayers e de abrir camadas WFS 2.0 no QGIS.
- Corrigida a abertura de GeoPackages com metadados criados por versões recentes do QGIS e do GDAL.
- O assistente de migração do GeoServer também transfere os dados de contato e o conjunto de caracteres dos Shapefiles.
- Corrigida a falha ocasional ao adicionar conexões ou salvar configurações no console de administração por causa de “outra solicitação” em andamento.

## What's new [it]

- Corretto il mancato riavvio del server quando la cartella dati contiene un file più grande di 64 MiB.
- La procedura guidata di migrazione da GeoServer ora trasferisce ImageMosaic, WorldImage JPEG e file fino a 4 GiB e conserva titoli, descrizioni, parole chiave, estensioni e colori trasparenti dei layer.
- Corretto: le mappe disegnavano solo 10.000 elementi per layer e ne omettevano altri. I layer grandi ora vengono disegnati per intero a parti e le mappe non completate in tempo sono conteggiate nelle statistiche dei layer.
- L’apertura di GeoPackage di grandi dimensioni e le interrogazioni per area sono molto più veloci, e i layer con oltre un milione di elementi mostrano il numero esatto.
- Le immagini grandi senza panoramiche possono essere mostrate per intero.
- I layer GeoPackage e PostGIS con poligoni autointersecanti si aprono senza errori.
- La console di amministrazione, REST e gli altri servizi continuano a rispondere prontamente anche con picchi di richieste di mappe o WFS di grandi dimensioni. I controlli di stato non attendono più il limite di richieste simultanee.
- Backup e ripristino includono ora le regole dei limiti di richieste.
- I record CSW sono ora disponibili anche in formato ISO 19139.
- Aggiunti indirizzi CSW che offrono i livelli di una sola area di lavoro (/area/csw).
- I nuovi layer ricevono automaticamente estensione e stile predefinito. Se i dati cambiano, l’estensione si può ricalcolare nella pagina del layer.
- Le piccole richieste ai layer PostGIS sono più veloci e i picchi di richieste non falliscono più superando il limite di connessioni del database.
- Le mappe con molti punti o piccole forme vengono disegnate più velocemente.
- Corretti i filtri che confrontano una colonna PostGIS in virgola mobile con un numero intero e restituivano un errore.
- I record CSW includono ora il contatto, la data di modifica e il sistema di coordinate. È possibile cercarli per data di modifica e organizzazione.
- Le informazioni di contatto dei servizi si modificano nelle impostazioni globali della console di amministrazione. Corretto: scomparivano da GetCapabilities dopo una modifica della configurazione.
- I nomi di aree di lavoro, archivi, layer, tabelle, colonne e stili possono usare le lettere di qualsiasi lingua. Gli spazi non sono ammessi.
- Gli Shapefile coreani caricati senza informazioni sul set di caratteri (.cpg) mantengono il testo corretto.
- Corretto l’errore per cui le mappe non venivano disegnate se uno stile senza font aveva etichette in caratteri non latini.
- Corretta l’impossibilità di aggiungere elementi da QGIS e OpenLayers e di aprire layer WFS 2.0 in QGIS.
- Corretta l’apertura dei GeoPackage con metadati creati da versioni recenti di QGIS e GDAL.
- La procedura guidata di migrazione da GeoServer trasferisce anche i dati di contatto e il set di caratteri degli Shapefile.
- Corretto il fallimento occasionale dell’aggiunta di connessioni o del salvataggio delle impostazioni nella console di amministrazione per «un’altra richiesta» in corso.

## What's new [ru]

- Исправлено: сервер не перезапускался, если в папке данных был файл больше 64 МиБ.
- Мастер перехода с GeoServer теперь переносит ImageMosaic, WorldImage в формате JPEG и файлы до 4 ГиБ и сохраняет названия, описания, ключевые слова, границы и прозрачные цвета слоёв.
- Исправлено: карты рисовали только 10 000 объектов на слой и пропускали остальные. Большие слои теперь рисуются полностью по частям, а карты, не законченные вовремя, учитываются в статистике слоёв.
- Открытие больших GeoPackage и запросы по области стали намного быстрее, а слои с более чем миллионом объектов показывают точное количество.
- Большие изображения без обзорных уровней можно показывать целиком.
- Слои GeoPackage и PostGIS с самопересекающимися полигонами открываются без ошибок.
- Консоль администрирования, REST и другие службы своевременно отвечают даже при наплыве запросов карт или больших запросов WFS. Проверки состояния больше не ждут лимита одновременных запросов.
- Резервное копирование и восстановление теперь включают правила ограничений запросов.
- Записи CSW теперь доступны и в формате ISO 19139.
- Добавлены адреса CSW, предоставляющие слои одной рабочей области (/область/csw).
- Для новых слоёв охват и стиль по умолчанию задаются автоматически. После изменения данных охват можно пересчитать на странице слоя.
- Небольшие запросы к слоям PostGIS выполняются быстрее, а всплески запросов больше не завершаются ошибкой из-за лимита подключений к базе данных.
- Карты с множеством точек или мелких фигур рисуются быстрее.
- Исправлена ошибка в условиях, сравнивающих столбец PostGIS с плавающей точкой с целым числом.
- Записи CSW теперь содержат контакт, время изменения и систему координат. Их можно искать по времени изменения и организации.
- Контактные данные служб можно изменить в глобальных настройках консоли администрирования. Исправлено исчезновение контактных данных из GetCapabilities после изменения конфигурации.
- В именах рабочих областей, хранилищ, слоёв, таблиц, столбцов и стилей можно использовать буквы любого языка. Пробелы не допускаются.
- Текст корейских Shapefile, загруженных без сведений о кодировке (.cpg), больше не искажается.
- Исправлена ошибка, из-за которой карта не рисовалась, если в стиле без шрифта были подписи нелатинскими символами.
- Исправлено: в QGIS и OpenLayers нельзя было добавлять объекты, а QGIS не открывал слои WFS 2.0.
- Исправлено открытие файлов GeoPackage с метаданными, созданных новыми версиями QGIS и GDAL.
- Мастер перехода с GeoServer теперь переносит также контактные данные и кодировку Shapefile.
- Исправлено: добавление подключений и сохранение настроек в консоли администратора иногда завершалось ошибкой из-за «другого запроса».

## What's new [uk]

- Виправлено: сервер не перезапускався, якщо в папці даних був файл понад 64 МіБ.
- Майстер переходу з GeoServer тепер переносить ImageMosaic, WorldImage у форматі JPEG і файли до 4 ГіБ та зберігає назви, описи, ключові слова, межі й прозорі кольори шарів.
- Виправлено: карти малювали лише 10 000 об’єктів на шар і пропускали решту. Великі шари тепер малюються повністю частинами, а карти, не завершені вчасно, враховуються у статистиці шарів.
- Відкриття великих GeoPackage і запити за областю стали значно швидшими, а шари з понад мільйоном об’єктів показують точну кількість.
- Великі зображення без оглядових рівнів можна показувати повністю.
- Шари GeoPackage і PostGIS із самоперетинними полігонами відкриваються без помилок.
- Консоль адміністрування, REST та інші служби вчасно відповідають навіть під час напливу запитів карт або великих запитів WFS. Перевірки стану більше не чекають на ліміт одночасних запитів.
- Резервне копіювання та відновлення тепер містять правила обмежень запитів.
- Записи CSW тепер доступні й у форматі ISO 19139.
- Додано адреси CSW, що надають шари однієї робочої області (/область/csw).
- Для нових шарів охоплення та типовий стиль задаються автоматично. Після зміни даних охоплення можна перерахувати на сторінці шару.
- Невеликі запити до шарів PostGIS виконуються швидше, а сплески запитів більше не завершуються помилкою через ліміт підключень до бази даних.
- Карти з великою кількістю точок або дрібних фігур малюються швидше.
- Виправлено помилку в умовах, що порівнюють стовпець PostGIS із рухомою комою з цілим числом.
- Записи CSW тепер містять контакт, час зміни та систему координат. Їх можна шукати за часом зміни й організацією.
- Контактні дані служб можна редагувати в глобальних налаштуваннях консолі адміністрування. Виправлено зникнення контактних даних із GetCapabilities після зміни конфігурації.
- В іменах робочих областей, сховищ, шарів, таблиць, стовпців і стилів можна використовувати літери будь-якої мови. Пробіли не допускаються.
- Текст корейських Shapefile, завантажених без відомостей про кодування (.cpg), більше не спотворюється.
- Виправлено помилку, через яку карта не малювалася, якщо у стилі без шрифту були підписи нелатинськими символами.
- Виправлено: у QGIS та OpenLayers не можна було додавати об’єкти, а QGIS не відкривав шари WFS 2.0.
- Виправлено відкриття файлів GeoPackage з метаданими, створених новими версіями QGIS і GDAL.
- Майстер переходу з GeoServer тепер переносить також контактні дані та кодування Shapefile.
- Виправлено: додавання підключень і збереження налаштувань у консолі адміністратора іноді завершувалося помилкою через «інший запит».

## What's new [pl]

- Naprawiono brak ponownego uruchomienia serwera, gdy folder danych zawierał plik większy niż 64 MiB.
- Kreator migracji z GeoServera przenosi teraz ImageMosaic, WorldImage JPEG i pliki do 4 GiB oraz zachowuje tytuły, opisy, słowa kluczowe, zasięgi i przezroczyste kolory warstw.
- Naprawiono: mapy rysowały tylko 10 000 obiektów na warstwę i pomijały pozostałe. Duże warstwy są teraz rysowane w całości partiami, a mapy nieukończone na czas są zliczane w statystykach warstw.
- Otwieranie dużych plików GeoPackage i zapytania o obszar są znacznie szybsze, a warstwy z ponad milionem obiektów pokazują dokładną liczbę.
- Duże obrazy bez podglądów można wyświetlać w całości.
- Warstwy GeoPackage i PostGIS z samoprzecinającymi się wielokątami otwierają się bez błędów.
- Konsola administracyjna, REST i inne usługi odpowiadają na czas nawet przy natłoku żądań map lub dużych żądań WFS. Kontrole stanu nie czekają już na limit równoczesnych żądań.
- Kopia zapasowa i przywracanie obejmują teraz reguły limitów żądań.
- Rekordy CSW są teraz dostępne także w formacie ISO 19139.
- Dodano adresy CSW udostępniające warstwy jednego obszaru roboczego (/obszar/csw).
- Nowe warstwy automatycznie otrzymują zasięg i styl domyślny. Po zmianie danych zasięg można przeliczyć na stronie warstwy.
- Małe żądania do warstw PostGIS są szybsze, a spiętrzenia żądań nie kończą się już błędem z powodu limitu połączeń bazy danych.
- Mapy z wieloma punktami lub małymi kształtami są rysowane szybciej.
- Naprawiono błąd warunków porównujących zmiennoprzecinkową kolumnę PostGIS z liczbą całkowitą.
- Rekordy CSW zawierają teraz kontakt, czas zmiany i układ współrzędnych. Można je wyszukiwać według czasu zmiany i organizacji.
- Dane kontaktowe usług można edytować w ustawieniach globalnych konsoli administracyjnej. Naprawiono znikanie danych kontaktowych z GetCapabilities po zmianie konfiguracji.
- Nazwy obszarów roboczych, magazynów, warstw, tabel, kolumn i stylów mogą zawierać litery dowolnego języka. Spacje są niedozwolone.
- Koreańskie pliki Shapefile przesłane bez informacji o zestawie znaków (.cpg) zachowują poprawny tekst.
- Naprawiono błąd, przez który mapa nie była rysowana, gdy styl bez czcionki miał etykiety ze znakami innymi niż łacińskie.
- Naprawiono brak możliwości dodawania obiektów w QGIS i OpenLayers oraz otwierania warstw WFS 2.0 w QGIS.
- Naprawiono otwieranie plików GeoPackage z metadanymi utworzonych w nowych wersjach QGIS i GDAL.
- Kreator migracji z GeoServera przenosi teraz także dane kontaktowe i zestaw znaków plików Shapefile.
- Naprawiono sporadyczne błędy dodawania połączeń i zapisywania ustawień w konsoli administracyjnej z powodu „innego żądania”.

## What's new [cs]

- Opraveno: server se znovu nespustil, když datová složka obsahovala soubor větší než 64 MiB.
- Průvodce přechodem z GeoServeru nyní přenáší ImageMosaic, WorldImage ve formátu JPEG a soubory do 4 GiB a zachovává názvy, popisy, klíčová slova, rozsahy a průhledné barvy vrstev.
- Opraveno: mapy kreslily jen 10 000 prvků na vrstvu a ostatní vynechávaly. Velké vrstvy se nyní kreslí celé po částech a mapy nedokončené včas se počítají ve statistikách vrstev.
- Otevírání velkých souborů GeoPackage a dotazy podle oblasti jsou mnohem rychlejší a vrstvy s více než milionem prvků ukazují přesný počet.
- Velké snímky bez přehledů lze zobrazit celé.
- Vrstvy GeoPackage a PostGIS s polygony protínajícími samy sebe se otevírají bez chyb.
- Konzole pro správu, REST a další služby odpovídají včas i při náporu požadavků na mapy nebo velkých požadavků WFS. Kontroly stavu už nečekají na limit souběžných požadavků.
- Zálohování a obnovení nyní zahrnuje pravidla limitů požadavků.
- Záznamy CSW jsou nyní k dispozici i ve formátu ISO 19139.
- Přidány adresy CSW nabízející vrstvy jediného pracovního prostoru (/prostor/csw).
- Nové vrstvy automaticky dostanou rozsah a výchozí styl. Po změně dat lze rozsah přepočítat na stránce vrstvy.
- Malé požadavky na vrstvy PostGIS jsou rychlejší a nápor požadavků už neselhává kvůli limitu připojení k databázi.
- Mapy s mnoha body nebo malými tvary se kreslí rychleji.
- Opravena chyba podmínek porovnávajících sloupec PostGIS s plovoucí čárkou s celým číslem.
- Záznamy CSW nyní obsahují kontakt, čas změny a souřadnicový systém. Lze je vyhledávat podle času změny a organizace.
- Kontaktní údaje služeb lze upravit v globálních nastaveních konzoly pro správu. Opraveno mizení kontaktních údajů z GetCapabilities po změně konfigurace.
- Názvy pracovních prostorů, úložišť, vrstev, tabulek, sloupců a stylů mohou obsahovat písmena libovolného jazyka. Mezery nejsou povoleny.
- Korejské soubory Shapefile nahrané bez údaje o znakové sadě (.cpg) si zachovají správný text.
- Opraveno selhání kreslení mapy, když měl styl bez písma popisky v jiném než latinském písmu.
- Opraveno: v QGIS a OpenLayers nešlo přidávat prvky a QGIS neotevřel vrstvy WFS 2.0.
- Opraveno otevírání souborů GeoPackage s metadaty vytvořených novými verzemi QGIS a GDAL.
- Průvodce přechodem z GeoServeru nyní přenáší také kontaktní údaje a znakovou sadu souborů Shapefile.
- Opraveno občasné selhání přidání připojení nebo uložení nastavení v administrační konzoli kvůli „jinému požadavku“.

## What's new [hu]

- Javítva: a kiszolgáló nem indult újra, ha az adatmappában 64 MiB-nál nagyobb fájl volt.
- A GeoServer-áttérési varázsló már ImageMosaic, JPEG WorldImage és legfeljebb 4 GiB méretű fájlokat is áthelyez, és megőrzi a rétegek címét, leírását, kulcsszavait, kiterjedését és átlátszó színét.
- Javítva: a térképek rétegenként csak 10 000 elemet rajzoltak, a többit kihagyták. A nagy rétegek mostantól részletekben, teljes egészében kirajzolódnak, az időben el nem készült térképeket pedig a rétegstatisztika számolja.
- A nagy GeoPackage fájlok megnyitása és terület szerinti lekérdezése sokkal gyorsabb, az egymilliónál több elemet tartalmazó rétegek pontos darabszámot mutatnak.
- Az áttekintő képek nélküli nagy képek teljes kiterjedésükben is megjeleníthetők.
- Az önmagukat metsző sokszögeket tartalmazó GeoPackage- és PostGIS-rétegek hiba nélkül megnyílnak.
- A felügyeleti konzol, a REST és a többi szolgáltatás akkor is időben válaszol, ha egyszerre sok térkép- vagy nagy WFS-kérés érkezik. Az állapotellenőrzés már nem vár az egyidejű kérések korlátjára.
- A biztonsági mentés és visszaállítás mostantól a kéréskorlátok szabályait is tartalmazza.
- A CSW-rekordok mostantól ISO 19139 formátumban is elérhetők.
- Új CSW-címek, amelyek egyetlen munkaterület rétegeit kínálják (/munkaterület/csw).
- Az új rétegek automatikusan megkapják kiterjedésüket és alapértelmezett stílusukat. Adatváltozás után a kiterjedés a réteg oldalán újraszámítható.
- A PostGIS-rétegek kis kérései gyorsabbak, és a kérések torlódása többé nem okoz hibát az adatbázis kapcsolati korlátja miatt.
- A sok pontot vagy kis alakzatot tartalmazó térképek gyorsabban rajzolódnak ki.
- Javítva: a PostGIS lebegőpontos oszlopát egész számmal összehasonlító feltételek hibát adtak.
- A CSW-rekordok mostantól tartalmazzák a kapcsolattartót, a módosítás idejét és a koordináta-rendszert. A módosítás ideje és a szervezet szerint is kereshetők.
- A szolgáltatások kapcsolattartási adatai a felügyeleti konzol globális beállításaiban szerkeszthetők. Javítva: a konfiguráció módosítása után eltűntek a GetCapabilities dokumentumból.
- A munkaterületek, tárolók, rétegek, táblák, oszlopok és stílusok neve bármely nyelv betűit tartalmazhatja. Szóköz nem használható.
- A karakterkészlet-információ (.cpg) nélkül feltöltött koreai Shapefile-ok szövege hibátlan marad.
- Javítottuk, hogy a térkép nem rajzolódott ki, ha egy betűtípus nélküli stílus nem latin betűs feliratokat tartalmazott.
- Javítva: a QGIS-ben és az OpenLayersben nem lehetett elemeket hozzáadni, és a QGIS nem nyitotta meg a WFS 2.0 rétegeket.
- Javítva az új QGIS- és GDAL-verziókkal készült, metaadatot tartalmazó GeoPackage-fájlok megnyitása.
- A GeoServer-áttérési varázsló mostantól a kapcsolattartási adatokat és a Shapefile-ok karakterkészletét is átviszi.
- Javítva, hogy a felügyeleti konzolon a kapcsolatok hozzáadása vagy a beállítások mentése néha „másik kérés” miatt meghiúsult.

## What's new [ro]

- S-a remediat problema prin care serverul nu repornea dacă dosarul de date conținea un fișier mai mare de 64 MiB.
- Asistentul de migrare din GeoServer mută acum ImageMosaic, WorldImage JPEG și fișiere de până la 4 GiB și păstrează titlurile, descrierile, cuvintele-cheie, întinderile și culorile transparente ale straturilor.
- Remediat: hărțile desenau doar 10.000 de entități per strat și le omiteau pe celelalte. Straturile mari sunt acum desenate complet, pe părți, iar hărțile neterminate la timp sunt numărate în statisticile straturilor.
- Deschiderea fișierelor GeoPackage mari și interogarea lor după zonă sunt mult mai rapide, iar straturile cu peste un milion de entități arată numărul exact.
- Imaginile mari fără imagini de ansamblu pot fi afișate integral.
- Straturile GeoPackage și PostGIS cu poligoane care se autointersectează se deschid fără erori.
- Consola de administrare, REST și celelalte servicii răspund prompt chiar și la valuri de cereri de hărți sau cereri WFS mari. Verificările de stare nu mai așteaptă limita de cereri simultane.
- Copia de rezervă și restaurarea includ acum regulile limitelor de cereri.
- Înregistrările CSW sunt acum disponibile și în format ISO 19139.
- Au fost adăugate adrese CSW care oferă straturile unui singur spațiu de lucru (/spațiu/csw).
- Straturile noi primesc automat întinderea și stilul implicit. După modificarea datelor, întinderea poate fi recalculată în pagina stratului.
- Cererile mici către straturile PostGIS sunt mai rapide, iar vârfurile de cereri nu mai eșuează din cauza limitei de conexiuni a bazei de date.
- Hărțile cu multe puncte sau forme mici sunt desenate mai repede.
- Remediată eroarea condițiilor care compară o coloană PostGIS cu virgulă mobilă cu un număr întreg.
- Înregistrările CSW includ acum contactul, data modificării și sistemul de coordonate. Pot fi căutate după data modificării și organizație.
- Datele de contact ale serviciilor pot fi editate în setările globale ale consolei de administrare. Remediat: dispăreau din GetCapabilities după o modificare a configurației.
- Numele spațiilor de lucru, depozitelor, straturilor, tabelelor, coloanelor și stilurilor pot folosi litere din orice limbă. Spațiile nu sunt permise.
- Fișierele Shapefile coreene încărcate fără informații despre setul de caractere (.cpg) își păstrează textul corect.
- S-a remediat eroarea prin care harta nu se desena când un stil fără font avea etichete cu caractere nelatine.
- S-a remediat imposibilitatea de a adăuga entități din QGIS și OpenLayers și de a deschide straturi WFS 2.0 în QGIS.
- S-a remediat deschiderea fișierelor GeoPackage cu metadate create de versiuni recente QGIS și GDAL.
- Asistentul de migrare GeoServer transferă acum și datele de contact și setul de caractere al fișierelor Shapefile.
- S-a remediat eșecul ocazional la adăugarea conexiunilor sau salvarea setărilor în consola de administrare din cauza „altei cereri”.

## What's new [nl]

- Opgelost: de server startte niet opnieuw als de gegevensmap een bestand groter dan 64 MiB bevatte.
- De GeoServer-migratiewizard verplaatst nu ook ImageMosaic, JPEG-WorldImage en bestanden tot 4 GiB, en behoudt titels, beschrijvingen, trefwoorden, begrenzingen en transparante kleuren van lagen.
- Opgelost: kaarten tekenden slechts 10.000 objecten per laag en lieten de rest weg. Grote lagen worden nu in delen volledig getekend en kaarten die niet op tijd klaar zijn, worden geteld in de laagstatistieken.
- Grote GeoPackages openen en per gebied opvragen gaat veel sneller, en lagen met meer dan een miljoen objecten tonen het exacte aantal.
- Grote afbeeldingen zonder overzichten kunnen volledig worden getoond.
- GeoPackage- en PostGIS-lagen met zichzelf snijdende polygonen openen zonder fouten.
- De beheerconsole, REST en andere services blijven vlot reageren bij pieken in kaart- of grote WFS-verzoeken. Statuscontroles wachten niet meer op de limiet voor gelijktijdige verzoeken.
- Back-up en herstel bevatten nu de regels voor verzoeklimieten.
- CSW-records zijn nu ook beschikbaar in ISO 19139-indeling.
- CSW-adressen toegevoegd die de lagen van één werkruimte aanbieden (/werkruimte/csw).
- Nieuwe lagen krijgen automatisch hun bereik en standaardstijl. Na een gegevenswijziging kan het bereik op de laagpagina opnieuw worden berekend.
- Kleine verzoeken aan PostGIS-lagen zijn sneller, en pieken in verzoeken mislukken niet meer door de verbindingslimiet van de database.
- Kaarten met veel punten of kleine vormen worden sneller getekend.
- Opgelost: filters die een PostGIS-kolom met drijvende komma met een geheel getal vergelijken, gaven een fout.
- CSW-records bevatten nu de contactpersoon, het wijzigingstijdstip en het coördinatensysteem. Zoeken op wijzigingstijdstip en organisatie is mogelijk.
- De contactgegevens van de services zijn te bewerken in de algemene instellingen van de beheerconsole. Opgelost: ze verdwenen uit GetCapabilities na een configuratiewijziging.
- Namen van werkruimten, opslagen, lagen, tabellen, kolommen en stijlen mogen letters uit elke taal bevatten. Spaties zijn niet toegestaan.
- Koreaanse Shapefiles die zonder tekensetinformatie (.cpg) worden geüpload, behouden hun tekst correct.
- Opgelost dat kaarten niet werden getekend wanneer een stijl zonder lettertype labels met niet-Latijnse tekens had.
- Opgelost dat in QGIS en OpenLayers geen objecten konden worden toegevoegd en dat QGIS geen WFS 2.0-lagen kon openen.
- Opgelost dat GeoPackages met metadata uit recente versies van QGIS en GDAL niet openden.
- De GeoServer-migratiewizard neemt nu ook de contactgegevens en de tekenset van Shapefiles over.
- Opgelost dat het toevoegen van verbindingen of opslaan van instellingen in de beheerconsole soms mislukte door een “ander verzoek”.

## What's new [sv]

- Åtgärdat: servern startade inte om när datamappen innehöll en fil större än 64 MiB.
- Guiden för övergång från GeoServer flyttar nu ImageMosaic, JPEG WorldImage och filer upp till 4 GiB och behåller lagrens titlar, beskrivningar, nyckelord, utbredning och genomskinliga färger.
- Åtgärdat: kartor ritade bara 10 000 objekt per lager och utelämnade resten. Stora lager ritas nu fullständigt i delar, och kartor som inte blev klara i tid räknas i lagerstatistiken.
- Det går mycket snabbare att öppna stora GeoPackage-filer och söka i dem per område, och lager med fler än en miljon objekt visar exakt antal.
- Stora bilder utan översikter kan visas i sin helhet.
- GeoPackage- och PostGIS-lager med självkorsande polygoner öppnas utan fel.
- Administrationskonsolen, REST och andra tjänster svarar snabbt även vid många samtidiga kartbegäranden eller stora WFS-begäranden. Hälsokontroller väntar inte längre på gränsen för samtidiga begäranden.
- Säkerhetskopiering och återställning omfattar nu reglerna för begränsning av begäranden.
- CSW-poster finns nu även i formatet ISO 19139.
- CSW-adresser som erbjuder lagren i en enda arbetsyta har lagts till (/arbetsyta/csw).
- Nya lager får automatiskt utbredning och standardstil. När data har ändrats kan utbredningen räknas om på lagersidan.
- Små förfrågningar till PostGIS-lager går snabbare, och toppar av förfrågningar misslyckas inte längre på grund av databasens anslutningsgräns.
- Kartor med många punkter eller små former ritas snabbare.
- Åtgärdat: filter som jämför en PostGIS-flyttalskolumn med ett heltal gav fel.
- CSW-poster innehåller nu kontakt, ändringstid och koordinatsystem. De kan sökas efter ändringstid och organisation.
- Tjänsternas kontaktuppgifter kan redigeras i administrationskonsolens globala inställningar. Åtgärdat: de försvann från GetCapabilities efter en konfigurationsändring.
- Namn på arbetsytor, lager, kartlager, tabeller, kolumner och stilar kan innehålla bokstäver från alla språk. Mellanslag är inte tillåtna.
- Koreanska Shapefiler som laddas upp utan uppgift om teckenuppsättning (.cpg) behåller sin text korrekt.
- Åtgärdade att kartor inte ritades när en stil utan typsnitt hade etiketter med icke-latinska tecken.
- Åtgärdade att objekt inte kunde läggas till från QGIS och OpenLayers och att QGIS inte kunde öppna WFS 2.0-lager.
- Åtgärdade att GeoPackage-filer med metadata från nyare versioner av QGIS och GDAL inte öppnades.
- GeoServer-migreringsguiden flyttar nu även kontaktuppgifter och teckenuppsättning för Shapefiler.
- Åtgärdade att det ibland misslyckades att lägga till anslutningar eller spara inställningar i administrationskonsolen på grund av ”en annan begäran”.

## What's new [da]

- Rettet: serveren genstartede ikke, når datamappen indeholdt en fil på over 64 MiB.
- Guiden til skift fra GeoServer flytter nu ImageMosaic, JPEG WorldImage og filer på op til 4 GiB og bevarer lagenes titler, beskrivelser, nøgleord, udstrækning og gennemsigtige farver.
- Rettet: kort tegnede kun 10.000 objekter pr. lag og udelod resten. Store lag tegnes nu fuldstændigt i dele, og kort, der ikke blev færdige i tide, tælles i lagstatistikken.
- Det er meget hurtigere at åbne store GeoPackage-filer og søge i dem efter område, og lag med over en million objekter viser det nøjagtige antal.
- Store billeder uden oversigter kan vises i fuld udstrækning.
- GeoPackage- og PostGIS-lag med selvskærende polygoner åbnes uden fejl.
- Administrationskonsollen, REST og andre tjenester svarer hurtigt, selv når der kommer mange kort- eller store WFS-forespørgsler på én gang. Tilstandskontroller venter ikke længere på grænsen for samtidige forespørgsler.
- Sikkerhedskopiering og gendannelse omfatter nu reglerne for forespørgselsgrænser.
- CSW-poster er nu også tilgængelige i ISO 19139-format.
- Tilføjet CSW-adresser, der tilbyder lagene i et enkelt arbejdsområde (/arbejdsområde/csw).
- Nye lag får automatisk udstrækning og standardstil. Når data ændres, kan udstrækningen genberegnes på lagsiden.
- Små forespørgsler til PostGIS-lag er hurtigere, og spidsbelastninger fejler ikke længere på grund af databasens forbindelsesgrænse.
- Kort med mange punkter eller små figurer tegnes hurtigere.
- Rettet: filtre, der sammenligner en PostGIS-flydekommakolonne med et heltal, gav fejl.
- CSW-poster indeholder nu kontakt, ændringstidspunkt og koordinatsystem. De kan søges efter ændringstidspunkt og organisation.
- Tjenesternes kontaktoplysninger kan redigeres i administrationskonsollens globale indstillinger. Rettet: de forsvandt fra GetCapabilities efter en konfigurationsændring.
- Navne på arbejdsområder, datalagre, lag, tabeller, kolonner og stilarter kan bruge bogstaver fra alle sprog. Mellemrum er ikke tilladt.
- Koreanske Shapefiler, der uploades uden oplysning om tegnsæt (.cpg), bevarer deres tekst korrekt.
- Rettede, at kort ikke blev tegnet, når en stil uden skrifttype havde etiketter med ikke-latinske tegn.
- Rettede, at objekter ikke kunne tilføjes fra QGIS og OpenLayers, og at QGIS ikke kunne åbne WFS 2.0-lag.
- Rettede, at GeoPackage-filer med metadata fra nyere versioner af QGIS og GDAL ikke kunne åbnes.
- GeoServer-migreringsguiden flytter nu også kontaktoplysninger og tegnsæt for Shapefiler.
- Rettede, at tilføjelse af forbindelser eller lagring af indstillinger i administrationskonsollen af og til mislykkedes på grund af "en anden anmodning".

## What's new [nb]

- Rettet: serveren startet ikke på nytt når datamappen inneholdt en fil på over 64 MiB.
- Veiviseren for overgang fra GeoServer flytter nå ImageMosaic, JPEG WorldImage og filer på opptil 4 GiB og beholder lagenes titler, beskrivelser, nøkkelord, utstrekning og gjennomsiktige farger.
- Rettet: kart tegnet bare 10 000 objekter per lag og utelot resten. Store lag tegnes nå fullstendig i deler, og kart som ikke ble ferdige i tide, telles i lagstatistikken.
- Det går mye raskere å åpne store GeoPackage-filer og søke i dem etter område, og lag med over én million objekter viser nøyaktig antall.
- Store bilder uten oversikter kan vises i full utstrekning.
- GeoPackage- og PostGIS-lag med selvkryssende polygoner åpnes uten feil.
- Administrasjonskonsollen, REST og andre tjenester svarer raskt selv når det kommer mange kart- eller store WFS-forespørsler samtidig. Tilstandskontroller venter ikke lenger på grensen for samtidige forespørsler.
- Sikkerhetskopiering og gjenoppretting omfatter nå reglene for forespørselsgrenser.
- CSW-poster er nå også tilgjengelige i ISO 19139-format.
- La til CSW-adresser som tilbyr lagene i ett enkelt arbeidsområde (/arbeidsområde/csw).
- Nye lag får automatisk utstrekning og standardstil. Når dataene endres, kan utstrekningen beregnes på nytt på lagsiden.
- Små forespørsler til PostGIS-lag er raskere, og topper i forespørsler mislykkes ikke lenger på grunn av databasens tilkoblingsgrense.
- Kart med mange punkter eller små former tegnes raskere.
- Rettet: filtre som sammenligner en PostGIS-flyttallskolonne med et heltall, ga feil.
- CSW-poster inneholder nå kontakt, endringstidspunkt og koordinatsystem. De kan søkes etter endringstidspunkt og organisasjon.
- Kontaktinformasjonen for tjenestene kan redigeres i de globale innstillingene i administrasjonskonsollen. Rettet: den forsvant fra GetCapabilities etter en konfigurasjonsendring.
- Navn på arbeidsområder, lagre, kartlag, tabeller, kolonner og stiler kan bruke bokstaver fra alle språk. Mellomrom er ikke tillatt.
- Koreanske Shapefiler som lastes opp uten opplysning om tegnsett (.cpg), beholder teksten riktig.
- Rettet at kart ikke ble tegnet når en stil uten skrift hadde etiketter med ikke-latinske tegn.
- Rettet at objekter ikke kunne legges til fra QGIS og OpenLayers, og at QGIS ikke kunne åpne WFS 2.0-lag.
- Rettet at GeoPackage-filer med metadata fra nyere versjoner av QGIS og GDAL ikke kunne åpnes.
- GeoServer-migreringsveiviseren flytter nå også kontaktinformasjon og tegnsett for Shapefiler.
- Rettet at det av og til mislyktes å legge til tilkoblinger eller lagre innstillinger i administrasjonskonsollen på grunn av «en annen forespørsel».

## What's new [fi]

- Korjattu: palvelin ei käynnistynyt uudelleen, jos datakansiossa oli yli 64 MiB:n tiedosto.
- Ohjattu siirtyminen GeoServeristä siirtää nyt myös ImageMosaicin, JPEG-muotoisen WorldImagen ja enintään 4 GiB:n tiedostot ja säilyttää tasojen otsikot, kuvaukset, avainsanat, rajat ja läpinäkyvät värit.
- Korjattu: kartat piirsivät vain 10 000 kohdetta tasoa kohden ja jättivät loput pois. Suuret tasot piirretään nyt kokonaan osissa, ja ajoissa valmistumattomat kartat lasketaan tasotilastoihin.
- Suurten GeoPackage-tiedostojen avaaminen ja aluehaut ovat paljon nopeampia, ja yli miljoonan kohteen tasot näyttävät tarkan määrän.
- Suuret kuvat ilman yleiskuvatasoja voidaan näyttää kokonaan.
- GeoPackage- ja PostGIS-tasot, joissa on itseään leikkaavia monikulmioita, avautuvat ilman virheitä.
- Hallintakonsoli, REST ja muut palvelut vastaavat ajallaan, vaikka kartta- tai suuria WFS-pyyntöjä tulisi ruuhkaksi asti. Tilatarkistukset eivät enää odota samanaikaisten pyyntöjen rajaa.
- Varmuuskopiointi ja palautus sisältävät nyt pyyntörajojen säännöt.
- CSW-tietueet ovat nyt saatavilla myös ISO 19139 -muodossa.
- Lisätty CSW-osoitteet, jotka tarjoavat yhden työtilan tasot (/työtila/csw).
- Uudet tasot saavat laajuuden ja oletustyylin automaattisesti. Kun tiedot muuttuvat, laajuuden voi laskea uudelleen tason sivulla.
- Pienet pyynnöt PostGIS-tasoihin ovat nopeampia, eivätkä pyyntöruuhkat enää epäonnistu tietokannan yhteysrajan vuoksi.
- Kartat, joissa on paljon pisteitä tai pieniä kuvioita, piirtyvät nopeammin.
- Korjattu virhe ehdoissa, jotka vertaavat PostGIS-liukulukusaraketta kokonaislukuun.
- CSW-tietueet sisältävät nyt yhteystiedot, muutosajan ja koordinaattijärjestelmän. Niitä voi hakea muutosajan ja organisaation mukaan.
- Palvelujen yhteystietoja voi muokata hallintakonsolin yleisissä asetuksissa. Korjattu: yhteystiedot katosivat GetCapabilities-dokumentista määritysten muutoksen jälkeen.
- Työtilojen, varastojen, tasojen, taulujen, sarakkeiden ja tyylien nimissä voi käyttää minkä tahansa kielen kirjaimia. Välilyöntejä ei sallita.
- Ilman merkistötietoa (.cpg) ladattujen korealaisten Shapefile-tiedostojen teksti säilyy oikein.
- Korjattu virhe, jossa karttaa ei piirretty, jos fontittomassa tyylissä oli muita kuin latinalaisia merkkejä sisältäviä nimiöitä.
- Korjattu: kohteita ei voinut lisätä QGIS:stä ja OpenLayersista, eikä QGIS avannut WFS 2.0 -tasoja.
- Korjattu uusilla QGIS- ja GDAL-versioilla tehtyjen metatietoja sisältävien GeoPackage-tiedostojen avaaminen.
- GeoServerin siirtoavustaja siirtää nyt myös yhteystiedot ja Shapefile-tiedostojen merkistön.
- Korjattu: yhteyksien lisääminen tai asetusten tallennus hallintakonsolissa epäonnistui joskus ”toisen pyynnön” vuoksi.

## What's new [el]

- Διορθώθηκε η αδυναμία επανεκκίνησης του διακομιστή όταν ο φάκελος δεδομένων περιείχε αρχείο μεγαλύτερο από 64 MiB.
- Ο οδηγός μετάβασης από GeoServer μεταφέρει πλέον ImageMosaic, WorldImage JPEG και αρχεία έως 4 GiB και διατηρεί τίτλους, περιγραφές, λέξεις-κλειδιά, όρια και διαφανή χρώματα των επιπέδων.
- Διορθώθηκε: οι χάρτες σχεδίαζαν μόνο 10.000 στοιχεία ανά επίπεδο και παρέλειπαν τα υπόλοιπα. Τα μεγάλα επίπεδα σχεδιάζονται πλέον πλήρως τμηματικά και οι χάρτες που δεν ολοκληρώθηκαν εγκαίρως μετρώνται στα στατιστικά επιπέδων.
- Το άνοιγμα μεγάλων GeoPackage και τα ερωτήματα ανά περιοχή είναι πολύ ταχύτερα, και τα επίπεδα με πάνω από ένα εκατομμύριο στοιχεία δείχνουν τον ακριβή αριθμό.
- Μεγάλες εικόνες χωρίς επισκοπήσεις μπορούν να εμφανιστούν ολόκληρες.
- Τα επίπεδα GeoPackage και PostGIS με αυτοτεμνόμενα πολύγωνα ανοίγουν χωρίς σφάλματα.
- Η κονσόλα διαχείρισης, το REST και οι άλλες υπηρεσίες ανταποκρίνονται έγκαιρα ακόμη και σε αιχμές αιτημάτων χαρτών ή μεγάλων αιτημάτων WFS. Οι έλεγχοι κατάστασης δεν περιμένουν πλέον το όριο ταυτόχρονων αιτημάτων.
- Τα αντίγραφα ασφαλείας και η επαναφορά περιλαμβάνουν πλέον τους κανόνες ορίων αιτημάτων.
- Οι εγγραφές CSW διατίθενται πλέον και σε μορφή ISO 19139.
- Προστέθηκαν διευθύνσεις CSW που προσφέρουν τα επίπεδα ενός μόνο χώρου εργασίας (/χώρος/csw).
- Τα νέα επίπεδα αποκτούν αυτόματα έκταση και προεπιλεγμένο στυλ. Μετά από αλλαγή δεδομένων, η έκταση υπολογίζεται ξανά από τη σελίδα του επιπέδου.
- Τα μικρά αιτήματα σε επίπεδα PostGIS είναι ταχύτερα και οι αιχμές αιτημάτων δεν αποτυγχάνουν πλέον λόγω του ορίου συνδέσεων της βάσης.
- Οι χάρτες με πολλά σημεία ή μικρά σχήματα σχεδιάζονται ταχύτερα.
- Διορθώθηκε σφάλμα σε συνθήκες που συγκρίνουν στήλη κινητής υποδιαστολής του PostGIS με ακέραιο.
- Οι εγγραφές CSW περιλαμβάνουν πλέον τα στοιχεία επικοινωνίας, την ώρα αλλαγής και το σύστημα συντεταγμένων. Αναζητούνται με βάση την ώρα αλλαγής και τον οργανισμό.
- Τα στοιχεία επικοινωνίας των υπηρεσιών επεξεργάζονται στις καθολικές ρυθμίσεις της κονσόλας διαχείρισης. Διορθώθηκε η εξαφάνισή τους από το GetCapabilities μετά από αλλαγή ρυθμίσεων.
- Τα ονόματα χώρων εργασίας, αποθηκών, επιπέδων, πινάκων, στηλών και στυλ μπορούν να περιέχουν γράμματα κάθε γλώσσας. Δεν επιτρέπονται κενά.
- Τα κορεατικά Shapefile που μεταφορτώνονται χωρίς πληροφορία συνόλου χαρακτήρων (.cpg) διατηρούν σωστά το κείμενό τους.
- Διορθώθηκε η αποτυχία σχεδίασης χαρτών όταν ένα στυλ χωρίς γραμματοσειρά είχε ετικέτες με μη λατινικούς χαρακτήρες.
- Διορθώθηκε η αδυναμία προσθήκης αντικειμένων από QGIS και OpenLayers και ανοίγματος επιπέδων WFS 2.0 στο QGIS.
- Διορθώθηκε το άνοιγμα αρχείων GeoPackage με μεταδεδομένα από νεότερες εκδόσεις των QGIS και GDAL.
- Ο οδηγός μετάβασης από GeoServer μεταφέρει πλέον και τα στοιχεία επικοινωνίας και το σύνολο χαρακτήρων των Shapefile.
- Διορθώθηκε η περιστασιακή αποτυχία προσθήκης συνδέσεων ή αποθήκευσης ρυθμίσεων στην κονσόλα διαχείρισης λόγω «άλλου αιτήματος».

## What's new [tr]

- Veri klasöründe 64 MiB'den büyük bir dosya olduğunda sunucunun yeniden başlamaması sorunu giderildi.
- GeoServer geçiş sihirbazı artık ImageMosaic, JPEG WorldImage ve 4 GiB'a kadar dosyaları taşır; katmanların başlık, açıklama, anahtar sözcük, kapsam ve saydam renklerini korur.
- Haritaların katman başına yalnızca 10.000 öğe çizip kalanları atlaması düzeltildi. Büyük katmanlar artık parçalar hâlinde tümüyle çizilir; zamanında tamamlanamayan haritalar katman istatistiklerinde sayılır.
- Büyük GeoPackage dosyalarını açmak ve alana göre sorgulamak çok daha hızlıdır; bir milyondan fazla öğeli katmanlar tam sayıyı gösterir.
- Genel görünümü olmayan büyük görüntüler bütün olarak gösterilebilir.
- Kendisiyle kesişen çokgenler içeren GeoPackage ve PostGIS katmanları hatasız açılır.
- Harita veya büyük WFS istekleri yoğunlaştığında da yönetim konsolu, REST ve diğer hizmetler zamanında yanıt verir. Durum denetimleri artık eşzamanlı istek sınırını beklemez.
- Yedekleme ve geri yükleme artık istek sınırı kurallarını da içerir.
- CSW kayıtları artık ISO 19139 biçiminde de sunuluyor.
- Tek bir çalışma alanının katmanlarını sunan CSW adresleri eklendi (/çalışma-alanı/csw).
- Yeni katmanların kapsamı ve varsayılan stili otomatik ayarlanır. Veriler değiştiğinde kapsam, katman sayfasından yeniden hesaplanabilir.
- PostGIS katmanlarına yapılan küçük istekler daha hızlı; yoğun istekler artık veritabanının bağlantı sınırı nedeniyle başarısız olmuyor.
- Çok sayıda nokta veya küçük şekil içeren haritalar daha hızlı çizilir.
- PostGIS ondalıklı sayı sütununu tam sayıyla karşılaştıran koşulların hata vermesi düzeltildi.
- CSW kayıtları artık ilgili kişiyi, değişiklik zamanını ve koordinat sistemini içeriyor. Değişiklik zamanına ve kuruluşa göre aranabilir.
- Hizmetlerin iletişim bilgileri yönetim konsolundaki genel ayarlardan düzenlenebilir. Yapılandırma değişikliğinden sonra iletişim bilgilerinin GetCapabilities içinden kaybolması düzeltildi.
- Çalışma alanı, depo, katman, tablo, sütun ve stil adlarında her dilin harfleri kullanılabilir. Boşluk kullanılamaz.
- Karakter kümesi bilgisi (.cpg) olmadan yüklenen Korece Shapefile dosyalarının metni bozulmaz.
- Yazı tipi belirtilmemiş bir stilde Latin alfabesi dışındaki etiketler olduğunda haritanın çizilememesi sorunu giderildi.
- QGIS ve OpenLayers’ta nesne eklenememesi ve QGIS’in WFS 2.0 katmanlarını açamaması giderildi.
- Yeni QGIS ve GDAL sürümleriyle oluşturulan, meta veri içeren GeoPackage dosyalarının açılmaması giderildi.
- GeoServer geçiş sihirbazı artık iletişim bilgilerini ve Shapefile karakter kümesini de taşıyor.
- Yönetim konsolunda bağlantı eklemenin veya ayar kaydetmenin bazen “başka bir istek” nedeniyle başarısız olması giderildi.

## What's new [id]

- Memperbaiki server yang gagal dimulai ulang saat folder data berisi file lebih besar dari 64 MiB.
- Wizard migrasi GeoServer kini memindahkan ImageMosaic, WorldImage JPEG, dan file hingga 4 GiB, serta mempertahankan judul, deskripsi, kata kunci, batas, dan warna transparan layer.
- Memperbaiki peta yang hanya menggambar 10.000 fitur per lapisan dan melewatkan sisanya. Lapisan besar kini digambar lengkap secara bertahap, dan peta yang tidak selesai tepat waktu dihitung dalam statistik lapisan.
- Membuka GeoPackage besar dan mengkuerinya menurut area jauh lebih cepat, dan layer dengan lebih dari satu juta fitur menampilkan jumlah yang tepat.
- Citra besar tanpa ikhtisar dapat ditampilkan secara penuh.
- Layer GeoPackage dan PostGIS yang berisi poligon berpotongan sendiri terbuka tanpa kesalahan.
- Konsol admin, REST, dan layanan lain tetap merespons tepat waktu saat permintaan peta atau WFS besar melonjak. Pemeriksaan kesehatan tidak lagi menunggu batas permintaan bersamaan.
- Pencadangan dan pemulihan kini mencakup aturan batas permintaan.
- Rekaman CSW kini juga tersedia dalam format ISO 19139.
- Menambahkan alamat CSW yang menyediakan lapisan dari satu ruang kerja saja (/ruang-kerja/csw).
- Lapisan baru otomatis mendapatkan cakupan dan gaya bawaan. Setelah data berubah, cakupan dapat dihitung ulang di halaman lapisan.
- Permintaan kecil ke lapisan PostGIS lebih cepat, dan lonjakan permintaan tidak lagi gagal karena batas koneksi basis data.
- Peta dengan banyak titik atau bentuk kecil digambar lebih cepat.
- Memperbaiki kesalahan pada kondisi yang membandingkan kolom pecahan PostGIS dengan bilangan bulat.
- Rekaman CSW kini memuat kontak, waktu perubahan, dan sistem koordinat. Rekaman dapat dicari menurut waktu perubahan dan organisasi.
- Informasi kontak layanan dapat diedit di setelan global konsol admin. Memperbaiki informasi kontak yang hilang dari GetCapabilities setelah perubahan konfigurasi.
- Nama ruang kerja, penyimpanan, layer, tabel, kolom, dan gaya dapat memakai huruf dari bahasa apa pun. Spasi tidak diperbolehkan.
- Teks Shapefile berbahasa Korea yang diunggah tanpa informasi set karakter (.cpg) tidak lagi rusak.
- Memperbaiki peta yang gagal digambar ketika gaya tanpa font memiliki label dengan aksara non-Latin.
- Memperbaiki QGIS dan OpenLayers yang tidak dapat menambah fitur, dan QGIS yang tidak dapat membuka layer WFS 2.0.
- Memperbaiki GeoPackage berisi metadata dari versi terbaru QGIS dan GDAL yang tidak dapat dibuka.
- Wizard migrasi GeoServer kini juga memindahkan informasi kontak dan set karakter Shapefile.
- Memperbaiki penambahan koneksi atau penyimpanan pengaturan di konsol admin yang sesekali gagal karena “permintaan lain”.

## What's new [vi]

- Đã sửa lỗi máy chủ không khởi động lại được khi thư mục dữ liệu có tệp lớn hơn 64 MiB.
- Trình hướng dẫn chuyển từ GeoServer nay chuyển được ImageMosaic, WorldImage JPEG và tệp tới 4 GiB, đồng thời giữ nguyên tiêu đề, mô tả, từ khóa, phạm vi và màu trong suốt của lớp.
- Đã sửa lỗi bản đồ chỉ vẽ 10.000 đối tượng mỗi lớp và bỏ sót phần còn lại. Lớp lớn nay được vẽ đầy đủ theo từng phần, và bản đồ không hoàn tất kịp được đếm trong thống kê lớp.
- Mở GeoPackage lớn và truy vấn theo vùng nhanh hơn nhiều, và lớp có hơn một triệu đối tượng hiển thị đúng số lượng.
- Ảnh lớn không có ảnh tổng quan vẫn hiển thị được toàn bộ.
- Các lớp GeoPackage và PostGIS có đa giác tự cắt mở được mà không báo lỗi.
- Bảng điều khiển quản trị, REST và các dịch vụ khác vẫn phản hồi kịp thời khi có nhiều yêu cầu bản đồ hoặc yêu cầu WFS lớn dồn dập. Kiểm tra tình trạng không còn phải chờ giới hạn yêu cầu đồng thời.
- Sao lưu và khôi phục nay bao gồm các quy tắc giới hạn yêu cầu.
- Bản ghi CSW nay cũng có ở định dạng ISO 19139.
- Đã thêm địa chỉ CSW chỉ cung cấp các lớp của một không gian làm việc (/không-gian/csw).
- Lớp mới tự động có phạm vi và kiểu mặc định. Khi dữ liệu thay đổi, có thể tính lại phạm vi trên trang của lớp.
- Các yêu cầu nhỏ tới lớp PostGIS nhanh hơn, và khi yêu cầu dồn dập không còn lỗi do vượt giới hạn kết nối của cơ sở dữ liệu.
- Bản đồ có nhiều điểm hoặc hình nhỏ được vẽ nhanh hơn.
- Đã sửa lỗi ở điều kiện so sánh cột số thực của PostGIS với số nguyên.
- Bản ghi CSW nay có người liên hệ, thời gian thay đổi và hệ tọa độ. Có thể tìm theo thời gian thay đổi và tổ chức.
- Có thể chỉnh sửa thông tin liên hệ của dịch vụ trong phần thiết lập chung của bảng điều khiển quản trị. Đã sửa lỗi thông tin liên hệ biến mất khỏi GetCapabilities sau khi thay đổi cấu hình.
- Tên không gian làm việc, kho, lớp, bảng, cột và kiểu hiển thị có thể dùng chữ cái của mọi ngôn ngữ. Không được dùng dấu cách.
- Shapefile tiếng Hàn được tải lên mà không có thông tin bộ ký tự (.cpg) vẫn giữ đúng văn bản.
- Đã sửa lỗi không vẽ được bản đồ khi kiểu hiển thị không chỉ định phông chữ có nhãn dùng ký tự không phải Latinh.
- Đã sửa lỗi không thêm được đối tượng từ QGIS và OpenLayers, và QGIS không mở được lớp WFS 2.0.
- Đã sửa lỗi không mở được GeoPackage có siêu dữ liệu do các phiên bản QGIS và GDAL mới tạo ra.
- Trình hướng dẫn chuyển từ GeoServer nay chuyển cả thông tin liên hệ và bộ ký tự của Shapefile.
- Đã sửa lỗi thêm kết nối hoặc lưu cài đặt trong bảng quản trị đôi khi thất bại do “yêu cầu khác” đang chạy.
