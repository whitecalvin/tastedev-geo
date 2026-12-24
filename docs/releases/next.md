# 다음 판에서 달라진 것

<!-- 출시 도구가 다음 출시 때 아래 목록을 docs/releases/vX.Y.Z.md 의 "## 이번 판에서 달라진 것" 절로 옮기고 이 파일을 비운다.
     한 줄 = 쓰는 사람이 알아챌 변화 하나("- " 로 시작). **굵게** · `코드` 표시는 사이트에서 떼어 낸다.
     내부 호스트 · IP · 경로 · 계획 번호 · chore/docs/test 류는 적지 않는다(적어도 출시 도구가 뺀다). 비어 있으면 절을 넣지 않는다. -->

## 이번 판에서 달라진 것

- WFS DescribeFeatureType 요청의 NAMESPACES 에 워크스페이스 접두어를 다른 주소로 적어도, GeoServer 처럼 그 워크스페이스의 스키마를 돌려줍니다(전에는 오류).
- 서버를 여러 대로 묶어 쓸 때 로그인 실패 횟수와 잠금을 모든 서버가 함께 셉니다. 서버마다 따로 세던 때처럼 서버 수만큼 더 시도할 수 없습니다.
- CSW 검색에서 범위 사각형(BBOX) 말고도 겹침 · 떨어짐 · 안에 있음 · 포함 · 거리 이내 · 거리 밖 조건으로 레이어를 찾을 수 있습니다.
- CQL 필터(WFS 의 CQL_FILTER 등)에서 DWITHIN · BEYOND 로 도형에서 일정 거리 이내 · 밖의 피처를 찾을 수 있습니다.
- CSW 레코드에 등록일과 작성자가 나옵니다. 등록일 · 작성자로 검색 · 정렬할 수 있습니다(이번 판부터 추가한 레이어부터 등록일이 기록됨).
- 앱 아이콘과 로고를 새 디자인으로 바꿨습니다. 제품마다 고유한 색으로 구분됩니다.
- 관리 콘솔의 카탈로그 목록 화면에서 한국어가 아닌 언어일 때 설명에 한국어 이름이 섞이던 문제를 고쳤습니다.
- 열 지도와 점 묶기 스타일이 레이어의 모든 피처로 그려집니다(전에는 앞의 10만 개만 쓰거나 빈 지도가 나올 수 있었습니다).
- 벡터 타일에 피처가 1만 개를 넘어도 빠지지 않고 담깁니다.
- PostGIS 레이어의 WFS 편집이 DB 연결을 다시 써서 더 빨리 저장됩니다.
- 관리 콘솔에서 한국어로만 나오던 안내 · 오류 문구와 단추가 선택한 언어로 나옵니다.
- 콘솔에서 화면을 옮기며 취소된 요청을 오류로 세지 않습니다.
- CQL 필터에서 문자열 · 숫자 함수(strLength, round 등), 사칙 연산, 날짜 조건(BEFORE · AFTER · DURING)을 쓸 수 있습니다.
- CQL 필터의 NOT 조건이 GeoServer 처럼 값이 비어 있는 피처도 돌려줍니다. 결과 건수가 전보다 늘어날 수 있습니다.
- WFS 1.1.0 이상의 CQL 필터에서 EPSG:4326 레이어의 도형 좌표를 GeoServer 처럼 위도, 경도 순서로 읽습니다. 경도를 먼저 쓴 필터는 순서를 바꿔야 합니다.
- WMS 지도를 회전(ANGLE)하거나 다각형으로 자르고(CLIP), 피처의 그리는 순서(SORTBY)와 개수, 해상도(dpi)를 지정할 수 있습니다.
- WMS 지도를 PNG8 · GIF · TIFF · GeoTIFF · PDF · KMZ 형식과, 투명한 부분이 있으면 PNG 를 고르는 JPEG/PNG 자동 형식으로도 받을 수 있습니다.
- WMS · WFS 요청에서 워크스페이스 없이 레이어 이름만 적어도 됩니다. 같은 이름이 여러 워크스페이스에 있으면 기본 워크스페이스의 레이어를 씁니다.
- DB 가 잠시 멈춘 동안의 요청에 「레이어 없음」 같은 틀린 오류 대신 일시 장애(HTTP 503)로 답합니다. 레이어 목록은 그대로 유지되고, DB 가 꺼진 채 시작한 서버도 DB 가 켜지면 레이어를 스스로 되찾습니다.
- 외부 WMS · WFS 서버가 멈추면 일시 장애(HTTP 503)로 답하고 레이어 목록을 유지하며, 서버가 돌아오면 스스로 복구합니다. 응답 없는 외부 서버 때문에 다른 설정 변경이 막히지 않습니다.

## What's new [en]

- WFS DescribeFeatureType now returns the workspace schema, as GeoServer does, even when NAMESPACES binds the workspace prefix to a different URI (this used to fail).
- In a cluster, all servers now share the count of failed sign-ins and the lockout, so attempts no longer multiply with the number of servers.
- CSW searches can now find layers with Intersects, Disjoint, Within, Contains, DWithin and Beyond conditions, not only a bounding box.
- CQL filters (such as WFS CQL_FILTER) now accept DWITHIN and BEYOND to find features within or beyond a distance of a geometry.
- CSW records now include the creation date and creator, and you can search and sort by them (creation dates are recorded for layers added from this version on).
- New app icon and logo design. Each product now has its own colour.
- Fixed catalog list pages in the admin console showing a Korean name in their description in other languages.
- Heat map and point stacker styles now draw from every feature of the layer (before, only the first 100,000 were used, or the map could be blank).
- Vector tiles keep all their features, even beyond 10,000.
- WFS edits on PostGIS layers are saved faster because database connections are reused.
- Messages, errors and buttons in the admin console that appeared only in Korean now follow the selected language.
- The console no longer counts requests cancelled by changing screens as errors.
- CQL filters now accept text and number functions (such as strLength and round), arithmetic, and date conditions (BEFORE, AFTER, DURING).
- NOT conditions in CQL filters now also return features whose value is empty, as GeoServer does. Such filters may return more features than before.
- In WFS 1.1.0 and later, CQL filters on EPSG:4326 layers now read geometry coordinates as latitude, longitude, as GeoServer does. Filters written longitude first must be swapped.
- WMS maps can be rotated (ANGLE) and cut to a polygon (CLIP), and you can set the drawing order (SORTBY), the number of features and the resolution (dpi).
- WMS maps are also available as PNG8, GIF, TIFF, GeoTIFF, PDF and KMZ, and in an automatic JPEG/PNG format that picks PNG when the map has transparent areas.
- WMS and WFS requests accept layer names without the workspace. If several workspaces have the same name, the layer in the default workspace is used.
- While a database is briefly down, requests get a temporary error (HTTP 503) instead of a wrong "layer missing" error. Layers stay listed, and a server started without its database brings them back once it answers.
- When an external WMS or WFS server is down, requests get a temporary error (HTTP 503), its layers stay listed and recover by themselves. A server that hangs no longer blocks other configuration changes.

## What's new [ja]

- WFS DescribeFeatureType で NAMESPACES がワークスペースの接頭辞を別の URI に割り当てていても、GeoServer と同じくそのワークスペースのスキーマを返すようになりました（以前はエラー）。
- クラスターでは、ログイン失敗回数とロックをすべてのサーバーで共有するようになり、サーバー数に応じて試行回数が増えなくなりました。
- CSW 検索で、範囲矩形 (BBOX) だけでなく Intersects・Disjoint・Within・Contains・DWithin・Beyond 条件でレイヤーを探せるようになりました。
- CQL フィルター (WFS の CQL_FILTER など) で DWITHIN・BEYOND を使い、図形から一定距離以内・以遠の地物を探せるようになりました。
- CSW レコードに登録日と作成者が表示され、それらで検索・並べ替えできます(登録日はこの版以降に追加したレイヤーから記録)。
- アプリのアイコンとロゴを新しいデザインに変更しました。製品ごとに固有の色で区別できます。
- 管理コンソールのカタログ一覧画面で、韓国語以外の言語でも説明に韓国語の名前が混ざる問題を修正しました。
- ヒートマップとポイント集約のスタイルが、レイヤーのすべての地物から描画されます(以前は先頭の 10 万件だけを使うか、空の地図になることがありました)。
- ベクタータイルの地物が 1 万件を超えても欠けなくなりました。
- PostGIS レイヤーの WFS 編集がデータベース接続を再利用し、より速く保存されます。
- 管理コンソールで韓国語のまま表示されていた案内・エラー・ボタンが、選択した言語で表示されます。
- 画面の移動で取り消されたリクエストを、コンソールがエラーとして数えなくなりました。
- CQL フィルターで文字列・数値関数 (strLength、round など)、四則演算、日付条件 (BEFORE・AFTER・DURING) を使えるようになりました。
- CQL フィルターの NOT 条件が、GeoServer と同じく値が空の地物も返すようになりました。結果の件数が以前より増えることがあります。
- WFS 1.1.0 以降の CQL フィルターで、EPSG:4326 レイヤーの図形座標を GeoServer と同じく緯度、経度の順に読み取ります。経度を先に書いたフィルターは順序の変更が必要です。
- WMS の地図を回転 (ANGLE)、多角形で切り抜き (CLIP) でき、描画順 (SORTBY)、地物数、解像度 (dpi) も指定できます。
- WMS の地図を PNG8・GIF・TIFF・GeoTIFF・PDF・KMZ 形式と、透明部分があれば PNG を選ぶ JPEG/PNG 自動形式でも取得できます。
- WMS・WFS のリクエストで、ワークスペースなしのレイヤー名を使えます。同じ名前が複数のワークスペースにある場合は、既定のワークスペースのレイヤーを使います。
- DB が一時的に停止している間、「レイヤーがない」という誤ったエラーではなく一時障害(HTTP 503)を返します。レイヤー一覧は保たれ、DB 停止中に起動したサーバーも DB が復旧すると自動でレイヤーを戻します。
- 外部の WMS・WFS サーバーが停止すると一時障害(HTTP 503)を返し、レイヤー一覧を保ったまま復旧後に自動で元に戻ります。応答しない外部サーバーが他の設定変更を妨げることもなくなりました。

## What's new [zh]

- WFS DescribeFeatureType 中即使 NAMESPACES 将工作区前缀绑定到其他 URI，也会像 GeoServer 一样返回该工作区的模式（以前会报错）。
- 在集群中，所有服务器现在共享登录失败次数和锁定，尝试次数不再随服务器数量成倍增加。
- CSW 搜索现在除了范围框 (BBOX) 外，还可以使用 Intersects、Disjoint、Within、Contains、DWithin 和 Beyond 条件查找图层。
- CQL 过滤器（如 WFS 的 CQL_FILTER）现在支持 DWITHIN 和 BEYOND，可查找距某几何图形一定距离以内或以外的要素。
- CSW 记录现在包含创建日期和创建者，并可按其搜索和排序（创建日期从此版本起添加的图层开始记录）。
- 应用图标和标志已更换为新设计,每个产品都有自己的颜色。
- 修复了管理控制台目录列表页面在非韩语界面下说明中混入韩语名称的问题。
- 热力图和点聚合样式现在使用图层的全部要素绘制(以前只使用前 10 万个,或可能得到空白地图)。
- 矢量切片中的要素超过 1 万个时也不再丢失。
- PostGIS 图层的 WFS 编辑会复用数据库连接,保存更快。
- 管理控制台中原本只显示韩语的提示、错误和按钮现在按所选语言显示。
- 控制台不再把切换页面时取消的请求计为错误。
- CQL 过滤器现在支持文本和数值函数（如 strLength、round）、四则运算以及日期条件（BEFORE、AFTER、DURING）。
- CQL 过滤器中的 NOT 条件现在与 GeoServer 一样，也会返回值为空的要素，结果数量可能比以前多。
- 在 WFS 1.1.0 及更高版本中，EPSG:4326 图层的 CQL 过滤器现在与 GeoServer 一样按纬度、经度顺序读取几何坐标。先写经度的过滤器需要调换顺序。
- WMS 地图可以旋转（ANGLE）、按多边形裁剪（CLIP），还可以指定绘制顺序（SORTBY）、要素数量和分辨率（dpi）。
- WMS 地图还可输出为 PNG8、GIF、TIFF、GeoTIFF、PDF 和 KMZ，以及自动 JPEG/PNG 格式（地图有透明区域时选用 PNG）。
- WMS 和 WFS 请求可以使用不带工作区的图层名称。如果多个工作区中有同名图层，则使用默认工作区中的图层。
- 数据库短暂停止期间,请求返回临时故障(HTTP 503),不再误报“图层不存在”。图层列表保持不变;数据库停止时启动的服务器,也会在数据库恢复后自动恢复图层。
- 外部 WMS、WFS 服务器停止时返回临时故障(HTTP 503),图层仍保留在列表中,服务器恢复后自动恢复。无响应的外部服务器不再阻碍其他配置更改。

## What's new [zh-hant]

- WFS DescribeFeatureType 中即使 NAMESPACES 將工作區前綴繫結到其他 URI，也會像 GeoServer 一樣傳回該工作區的結構描述（以前會出錯）。
- 在叢集中，所有伺服器現在共享登入失敗次數與鎖定，嘗試次數不再隨伺服器數量倍增。
- CSW 搜尋現在除了範圍框 (BBOX) 外，也能以 Intersects、Disjoint、Within、Contains、DWithin 與 Beyond 條件尋找圖層。
- CQL 篩選器（如 WFS 的 CQL_FILTER）現在支援 DWITHIN 與 BEYOND，可尋找距某幾何圖形一定距離以內或以外的圖徵。
- CSW 記錄現在包含建立日期與建立者，並可依其搜尋與排序（建立日期自此版本起新增的圖層開始記錄）。
- 應用程式圖示和標誌已換成新設計,每個產品都有自己的顏色。
- 修正了管理主控台目錄清單頁面在非韓語介面下說明中混入韓語名稱的問題。
- 熱度圖和點聚合樣式現在使用圖層的全部圖徵繪製(以前只使用前 10 萬個,或可能得到空白地圖)。
- 向量圖磚中的圖徵超過 1 萬個時也不再遺漏。
- PostGIS 圖層的 WFS 編輯會重複使用資料庫連線,儲存更快。
- 管理主控台中原本只顯示韓文的提示、錯誤和按鈕現在依所選語言顯示。
- 主控台不再把切換畫面時取消的請求計為錯誤。
- CQL 篩選現在支援文字和數值函式（如 strLength、round）、四則運算以及日期條件（BEFORE、AFTER、DURING）。
- CQL 篩選中的 NOT 條件現在與 GeoServer 一樣，也會傳回值為空的圖徵，結果數量可能比以前多。
- 在 WFS 1.1.0 及更新版本中，EPSG:4326 圖層的 CQL 篩選現在與 GeoServer 一樣依緯度、經度順序讀取幾何座標。先寫經度的篩選需要調換順序。
- WMS 地圖可以旋轉（ANGLE）、依多邊形裁切（CLIP），還可以指定繪製順序（SORTBY）、圖徵數量和解析度（dpi）。
- WMS 地圖還可輸出為 PNG8、GIF、TIFF、GeoTIFF、PDF 和 KMZ，以及自動 JPEG/PNG 格式（地圖有透明區域時選用 PNG）。
- WMS 和 WFS 請求可以使用不含工作區的圖層名稱。如果多個工作區有同名圖層，則使用預設工作區中的圖層。
- 資料庫短暫停止期間,請求會傳回暫時故障(HTTP 503),不再誤報「圖層不存在」。圖層清單保持不變;資料庫停止時啟動的伺服器,也會在資料庫恢復後自動恢復圖層。
- 外部 WMS、WFS 伺服器停止時會傳回暫時故障(HTTP 503),圖層仍保留在清單中,伺服器恢復後自動恢復。沒有回應的外部伺服器不再阻礙其他設定變更。

## What's new [de]

- WFS DescribeFeatureType liefert jetzt wie GeoServer das Schema des Arbeitsbereichs, auch wenn NAMESPACES dessen Präfix an eine andere URI bindet (bisher ein Fehler).
- Im Cluster zählen jetzt alle Server fehlgeschlagene Anmeldungen und die Sperre gemeinsam, sodass sich Versuche nicht mehr mit der Serverzahl vervielfachen.
- CSW-Suchen finden Layer jetzt nicht nur per Begrenzungsrahmen, sondern auch mit Intersects, Disjoint, Within, Contains, DWithin und Beyond.
- CQL-Filter (etwa WFS CQL_FILTER) akzeptieren jetzt DWITHIN und BEYOND, um Features innerhalb oder außerhalb eines Abstands zu einer Geometrie zu finden.
- CSW-Datensätze enthalten jetzt Erstellungsdatum und Ersteller; danach kann gesucht und sortiert werden (Erstellungsdaten werden ab dieser Version für neue Layer erfasst).
- Neues Design für App-Symbol und Logo. Jedes Produkt hat jetzt eine eigene Farbe.
- Katalog-Listenseiten der Admin-Konsole zeigten in anderen Sprachen einen koreanischen Namen in der Beschreibung; behoben.
- Heatmap- und Punktbündelungs-Stile werden jetzt aus allen Objekten des Layers gezeichnet (bisher nur aus den ersten 100.000, oder die Karte blieb leer).
- Vektorkacheln enthalten alle Objekte, auch bei mehr als 10.000.
- WFS-Bearbeitungen an PostGIS-Layern werden schneller gespeichert, weil Datenbankverbindungen wiederverwendet werden.
- Hinweise, Fehler und Schaltflächen der Verwaltungskonsole, die nur auf Koreanisch erschienen, folgen jetzt der gewählten Sprache.
- Die Konsole zählt beim Seitenwechsel abgebrochene Anfragen nicht mehr als Fehler.
- CQL-Filter unterstützen jetzt Text- und Zahlenfunktionen (z. B. strLength, round), Grundrechenarten und Datumsbedingungen (BEFORE, AFTER, DURING).
- NOT-Bedingungen in CQL-Filtern liefern jetzt wie GeoServer auch Objekte mit leerem Wert. Solche Filter können mehr Objekte liefern als bisher.
- Ab WFS 1.1.0 lesen CQL-Filter auf EPSG:4326-Layern Geometriekoordinaten wie GeoServer als Breite, Länge. Filter mit der Länge zuerst müssen getauscht werden.
- WMS-Karten lassen sich drehen (ANGLE) und auf ein Polygon zuschneiden (CLIP); Zeichenreihenfolge (SORTBY), Objektanzahl und Auflösung (dpi) sind einstellbar.
- WMS-Karten gibt es auch als PNG8, GIF, TIFF, GeoTIFF, PDF und KMZ sowie in einem automatischen JPEG/PNG-Format, das bei transparenten Bereichen PNG wählt.
- WMS- und WFS-Anfragen akzeptieren Layernamen ohne Arbeitsbereich. Gibt es den Namen in mehreren Arbeitsbereichen, wird der Layer des Standardarbeitsbereichs verwendet.
- Ist eine Datenbank kurz nicht erreichbar, erhalten Anfragen einen vorübergehenden Fehler (HTTP 503) statt fälschlich „Layer fehlt“. Layer bleiben gelistet; ein ohne Datenbank gestarteter Server stellt sie wieder her, sobald sie antwortet.
- Ist ein externer WMS- oder WFS-Server nicht erreichbar, kommt ein vorübergehender Fehler (HTTP 503); seine Layer bleiben gelistet und kehren von selbst zurück. Ein hängender Server blockiert andere Konfigurationsänderungen nicht mehr.

## What's new [fr]

- WFS DescribeFeatureType renvoie désormais, comme GeoServer, le schéma de l’espace de travail même si NAMESPACES lie son préfixe à une autre URI (auparavant une erreur).
- En grappe, tous les serveurs partagent désormais le nombre d’échecs de connexion et le verrouillage : les tentatives ne se multiplient plus avec le nombre de serveurs.
- Les recherches CSW trouvent désormais les couches avec Intersects, Disjoint, Within, Contains, DWithin et Beyond, pas seulement avec une emprise.
- Les filtres CQL (comme CQL_FILTER en WFS) acceptent désormais DWITHIN et BEYOND pour trouver les entités à moins ou à plus d’une distance d’une géométrie.
- Les fiches CSW indiquent désormais la date de création et le créateur, utilisables pour la recherche et le tri (date enregistrée pour les couches ajoutées à partir de cette version).
- Nouveau design de l'icône et du logo de l'application. Chaque produit a désormais sa propre couleur.
- Correction des pages de liste du catalogue de la console qui affichaient un nom coréen dans leur description dans les autres langues.
- Les styles de carte de chaleur et de regroupement de points utilisent désormais toutes les entités de la couche (auparavant, seules les 100 000 premières, ou la carte pouvait être vide).
- Les tuiles vectorielles conservent toutes leurs entités, même au-delà de 10 000.
- Les modifications WFS des couches PostGIS s'enregistrent plus vite grâce à la réutilisation des connexions à la base.
- Les messages, erreurs et boutons de la console d'administration qui n'apparaissaient qu'en coréen suivent désormais la langue choisie.
- La console ne compte plus comme erreurs les requêtes annulées par un changement d'écran.
- Les filtres CQL acceptent désormais des fonctions de texte et de nombre (strLength, round, etc.), l'arithmétique et des conditions de date (BEFORE, AFTER, DURING).
- Les conditions NOT des filtres CQL renvoient désormais aussi les entités dont la valeur est vide, comme GeoServer. Ces filtres peuvent renvoyer plus d'entités qu'avant.
- À partir de WFS 1.1.0, les filtres CQL sur les couches EPSG:4326 lisent les coordonnées dans l'ordre latitude, longitude, comme GeoServer. Les filtres écrits avec la longitude en premier doivent être inversés.
- Les cartes WMS peuvent être tournées (ANGLE) et découpées selon un polygone (CLIP) ; l'ordre de dessin (SORTBY), le nombre d'entités et la résolution (dpi) sont réglables.
- Les cartes WMS sont aussi disponibles en PNG8, GIF, TIFF, GeoTIFF, PDF et KMZ, ainsi que dans un format JPEG/PNG automatique qui choisit PNG si la carte a des zones transparentes.
- Les requêtes WMS et WFS acceptent les noms de couche sans espace de travail. Si plusieurs espaces de travail ont le même nom, la couche de l'espace par défaut est utilisée.
- Pendant une brève panne de la base de données, les requêtes reçoivent une erreur temporaire (HTTP 503) au lieu d'un faux « couche absente ». Les couches restent listées, et un serveur démarré sans sa base les rétablit dès qu'elle répond.
- Si un serveur WMS ou WFS externe est en panne, les requêtes reçoivent une erreur temporaire (HTTP 503) ; ses couches restent listées et se rétablissent seules. Un serveur qui ne répond pas ne bloque plus les autres changements de configuration.

## What's new [es]

- WFS DescribeFeatureType ahora devuelve el esquema del espacio de trabajo, como GeoServer, aunque NAMESPACES vincule su prefijo a otra URI (antes fallaba).
- En un clúster, todos los servidores comparten ahora los intentos de inicio de sesión fallidos y el bloqueo, por lo que los intentos ya no se multiplican por el número de servidores.
- Las búsquedas CSW ahora encuentran capas con Intersects, Disjoint, Within, Contains, DWithin y Beyond, no solo con un rectángulo envolvente.
- Los filtros CQL (como CQL_FILTER de WFS) ahora aceptan DWITHIN y BEYOND para encontrar entidades dentro o más allá de una distancia de una geometría.
- Los registros CSW incluyen ahora la fecha de creación y el creador, y se puede buscar y ordenar por ellos (la fecha se registra para las capas añadidas desde esta versión).
- Nuevo diseño del icono y el logotipo de la aplicación. Cada producto tiene ahora su propio color.
- Corregidas las páginas de lista del catálogo de la consola que mostraban un nombre en coreano en la descripción en otros idiomas.
- Los estilos de mapa de calor y de agrupación de puntos usan ahora todas las entidades de la capa (antes solo las primeras 100 000, o el mapa podía salir en blanco).
- Las teselas vectoriales conservan todas sus entidades, aunque superen las 10 000.
- Las ediciones WFS en capas PostGIS se guardan más rápido porque se reutilizan las conexiones a la base de datos.
- Los mensajes, errores y botones de la consola de administración que solo aparecían en coreano siguen ahora el idioma elegido.
- La consola ya no cuenta como errores las solicitudes canceladas al cambiar de pantalla.
- Los filtros CQL admiten ahora funciones de texto y numéricas (como strLength y round), aritmética y condiciones de fecha (BEFORE, AFTER, DURING).
- Las condiciones NOT de los filtros CQL devuelven ahora también los objetos con valor vacío, como GeoServer. Estos filtros pueden devolver más objetos que antes.
- Desde WFS 1.1.0, los filtros CQL en capas EPSG:4326 leen las coordenadas como latitud, longitud, igual que GeoServer. Hay que invertir los filtros escritos con la longitud primero.
- Los mapas WMS se pueden girar (ANGLE) y recortar con un polígono (CLIP), y se puede indicar el orden de dibujo (SORTBY), el número de objetos y la resolución (dpi).
- Los mapas WMS también están disponibles en PNG8, GIF, TIFF, GeoTIFF, PDF y KMZ, y en un formato JPEG/PNG automático que elige PNG si hay zonas transparentes.
- Las peticiones WMS y WFS admiten nombres de capa sin el espacio de trabajo. Si varios espacios tienen el mismo nombre, se usa la capa del espacio de trabajo predeterminado.
- Durante una caída breve de la base de datos, las solicitudes reciben un error temporal (HTTP 503) en lugar de un falso «capa inexistente». Las capas siguen en la lista y un servidor iniciado sin su base las recupera cuando esta responde.
- Si un servidor WMS o WFS externo no funciona, las solicitudes reciben un error temporal (HTTP 503); sus capas siguen en la lista y se recuperan solas. Un servidor que no responde ya no bloquea otros cambios de configuración.

## What's new [pt]

- O WFS DescribeFeatureType agora retorna o esquema do espaço de trabalho, como o GeoServer, mesmo quando NAMESPACES associa o prefixo a outra URI (antes falhava).
- Em um cluster, todos os servidores agora compartilham as falhas de login e o bloqueio, então as tentativas não se multiplicam mais pelo número de servidores.
- As pesquisas CSW agora encontram camadas com Intersects, Disjoint, Within, Contains, DWithin e Beyond, não só com um retângulo envolvente.
- Os filtros CQL (como o CQL_FILTER do WFS) agora aceitam DWITHIN e BEYOND para encontrar feições dentro ou além de uma distância de uma geometria.
- Os registros CSW agora incluem a data de criação e o criador, e é possível pesquisar e ordenar por eles (a data é registrada para camadas adicionadas a partir desta versão).
- Novo design do ícone e do logótipo da aplicação. Cada produto tem agora a sua própria cor.
- Corrigidas as páginas de lista do catálogo do console que exibiam um nome em coreano na descrição em outros idiomas.
- Os estilos de mapa de calor e de agrupamento de pontos agora usam todas as feições da camada (antes, só as primeiras 100.000, ou o mapa podia ficar em branco).
- Os blocos vetoriais mantêm todas as feições, mesmo acima de 10.000.
- As edições WFS em camadas PostGIS são salvas mais rápido porque as conexões com o banco são reutilizadas.
- Mensagens, erros e botões do console de administração que só apareciam em coreano agora seguem o idioma escolhido.
- O console não conta mais como erros as solicitações canceladas ao mudar de tela.
- Os filtros CQL aceitam agora funções de texto e numéricas (como strLength e round), aritmética e condições de data (BEFORE, AFTER, DURING).
- As condições NOT dos filtros CQL devolvem agora também as feições com valor vazio, como o GeoServer. Esses filtros podem devolver mais feições do que antes.
- A partir do WFS 1.1.0, os filtros CQL em camadas EPSG:4326 leem as coordenadas como latitude, longitude, tal como o GeoServer. Os filtros escritos com a longitude primeiro têm de ser invertidos.
- Os mapas WMS podem ser rodados (ANGLE) e recortados por um polígono (CLIP), e é possível definir a ordem de desenho (SORTBY), o número de feições e a resolução (dpi).
- Os mapas WMS também estão disponíveis em PNG8, GIF, TIFF, GeoTIFF, PDF e KMZ, e num formato JPEG/PNG automático que escolhe PNG quando há zonas transparentes.
- Os pedidos WMS e WFS aceitam nomes de camada sem o espaço de trabalho. Se vários espaços tiverem o mesmo nome, é usada a camada do espaço de trabalho predefinido.
- Durante uma breve queda da base de dados, os pedidos recebem um erro temporário (HTTP 503) em vez de um falso “camada inexistente”. As camadas continuam listadas, e um servidor iniciado sem a base recupera-as quando ela responde.
- Se um servidor WMS ou WFS externo estiver em baixo, os pedidos recebem um erro temporário (HTTP 503); as camadas continuam listadas e recuperam sozinhas. Um servidor que não responde já não bloqueia outras alterações de configuração.

## What's new [it]

- WFS DescribeFeatureType ora restituisce lo schema del workspace, come GeoServer, anche se NAMESPACES associa il prefisso a un altro URI (prima dava errore).
- In un cluster tutti i server condividono ora i tentativi di accesso falliti e il blocco, quindi i tentativi non si moltiplicano più per il numero di server.
- Le ricerche CSW ora trovano i layer con Intersects, Disjoint, Within, Contains, DWithin e Beyond, non solo con un riquadro di delimitazione.
- I filtri CQL (come CQL_FILTER di WFS) ora accettano DWITHIN e BEYOND per trovare elementi entro o oltre una distanza da una geometria.
- I record CSW includono ora data di creazione e autore, utilizzabili per ricerca e ordinamento (la data è registrata per i layer aggiunti da questa versione).
- Nuovo design per icona e logo dell'app. Ogni prodotto ha ora un proprio colore.
- Corrette le pagine elenco del catalogo della console che mostravano un nome coreano nella descrizione nelle altre lingue.
- Gli stili mappa di calore e raggruppamento di punti ora usano tutti gli elementi del layer (prima solo i primi 100.000, oppure la mappa poteva risultare vuota).
- Le tile vettoriali mantengono tutti gli elementi, anche oltre 10.000.
- Le modifiche WFS sui layer PostGIS si salvano più velocemente perché le connessioni al database vengono riutilizzate.
- Messaggi, errori e pulsanti della console di amministrazione che apparivano solo in coreano ora seguono la lingua scelta.
- La console non conta più come errori le richieste annullate dal cambio di schermata.
- I filtri CQL accettano ora funzioni di testo e numeriche (come strLength e round), operazioni aritmetiche e condizioni di data (BEFORE, AFTER, DURING).
- Le condizioni NOT dei filtri CQL restituiscono ora anche gli elementi con valore vuoto, come GeoServer. Questi filtri possono restituire più elementi di prima.
- Da WFS 1.1.0 in poi, i filtri CQL sui layer EPSG:4326 leggono le coordinate come latitudine, longitudine, come GeoServer. I filtri scritti con la longitudine per prima vanno invertiti.
- Le mappe WMS possono essere ruotate (ANGLE) e ritagliate con un poligono (CLIP); si possono indicare l'ordine di disegno (SORTBY), il numero di elementi e la risoluzione (dpi).
- Le mappe WMS sono disponibili anche in PNG8, GIF, TIFF, GeoTIFF, PDF e KMZ, e in un formato JPEG/PNG automatico che sceglie PNG se ci sono aree trasparenti.
- Le richieste WMS e WFS accettano nomi di layer senza lo spazio di lavoro. Se più spazi di lavoro hanno lo stesso nome, si usa il layer di quello predefinito.
- Durante una breve interruzione del database, le richieste ricevono un errore temporaneo (HTTP 503) invece di un errato «layer mancante». I layer restano in elenco e un server avviato senza database li ripristina appena questo risponde.
- Se un server WMS o WFS esterno non è disponibile, le richieste ricevono un errore temporaneo (HTTP 503); i suoi layer restano in elenco e si ripristinano da soli. Un server che non risponde non blocca più le altre modifiche di configurazione.

## What's new [ru]

- WFS DescribeFeatureType теперь, как GeoServer, возвращает схему рабочей области, даже если NAMESPACES связывает её префикс с другим URI (раньше была ошибка).
- В кластере все серверы теперь вместе считают неудачные входы и блокировку, поэтому число попыток больше не умножается на число серверов.
- Поиск CSW теперь находит слои по условиям Intersects, Disjoint, Within, Contains, DWithin и Beyond, а не только по охвату.
- Фильтры CQL (например, CQL_FILTER в WFS) теперь принимают DWITHIN и BEYOND для поиска объектов в пределах или за пределами расстояния от геометрии.
- Записи CSW теперь содержат дату создания и автора, по ним можно искать и сортировать (дата записывается для слоёв, добавленных начиная с этой версии).
- Новый дизайн значка и логотипа приложения. У каждого продукта теперь свой цвет.
- Исправлено: на страницах списков каталога консоли в других языках в описании появлялось название на корейском.
- Стили тепловой карты и группировки точек теперь строятся по всем объектам слоя (раньше использовались только первые 100 000, или карта могла быть пустой).
- Векторные тайлы сохраняют все объекты, даже если их больше 10 000.
- Правки WFS в слоях PostGIS сохраняются быстрее благодаря повторному использованию подключений к базе данных.
- Сообщения, ошибки и кнопки консоли администратора, которые выводились только на корейском, теперь отображаются на выбранном языке.
- Консоль больше не считает ошибками запросы, отменённые при смене экрана.
- Фильтры CQL теперь поддерживают текстовые и числовые функции (например, strLength и round), арифметику и условия по дате (BEFORE, AFTER, DURING).
- Условия NOT в фильтрах CQL теперь, как в GeoServer, возвращают и объекты с пустым значением. Таких объектов в результате может стать больше, чем раньше.
- Начиная с WFS 1.1.0 фильтры CQL для слоёв EPSG:4326 читают координаты в порядке широта, долгота, как GeoServer. В фильтрах, где первой указана долгота, порядок нужно поменять.
- Карты WMS можно поворачивать (ANGLE) и обрезать по многоугольнику (CLIP), а также задавать порядок отрисовки (SORTBY), число объектов и разрешение (dpi).
- Карты WMS доступны также в форматах PNG8, GIF, TIFF, GeoTIFF, PDF и KMZ и в автоматическом формате JPEG/PNG, который выбирает PNG при наличии прозрачных областей.
- Запросы WMS и WFS принимают имена слоёв без рабочей области. Если имя есть в нескольких рабочих областях, используется слой из области по умолчанию.
- Пока база данных ненадолго недоступна, запросы получают временную ошибку (HTTP 503), а не ложное «слой отсутствует». Слои остаются в списке, а сервер, запущенный без базы, сам вернёт их, когда она ответит.
- Если внешний сервер WMS или WFS недоступен, запросы получают временную ошибку (HTTP 503), его слои остаются в списке и восстанавливаются сами. Зависший сервер больше не мешает менять другие настройки.

## What's new [uk]

- WFS DescribeFeatureType тепер, як GeoServer, повертає схему робочої області, навіть якщо NAMESPACES пов’язує її префікс з іншим URI (раніше була помилка).
- У кластері всі сервери тепер разом рахують невдалі входи та блокування, тож кількість спроб більше не множиться на кількість серверів.
- Пошук CSW тепер знаходить шари за умовами Intersects, Disjoint, Within, Contains, DWithin і Beyond, а не лише за охопленням.
- Фільтри CQL (наприклад, CQL_FILTER у WFS) тепер приймають DWITHIN і BEYOND для пошуку об’єктів у межах або поза відстанню від геометрії.
- Записи CSW тепер містять дату створення та автора, за ними можна шукати й сортувати (дата записується для шарів, доданих починаючи з цієї версії).
- Новий дизайн значка й логотипа застосунку. Кожен продукт тепер має власний колір.
- Виправлено: на сторінках списків каталогу консолі іншими мовами в описі з’являлася назва корейською.
- Стилі теплової карти та групування точок тепер будуються за всіма об'єктами шару (раніше використовувалися лише перші 100 000, або карта могла бути порожньою).
- Векторні тайли зберігають усі об'єкти, навіть якщо їх понад 10 000.
- Правки WFS у шарах PostGIS зберігаються швидше завдяки повторному використанню підключень до бази даних.
- Повідомлення, помилки й кнопки консолі адміністратора, які виводилися лише корейською, тепер відображаються вибраною мовою.
- Консоль більше не вважає помилками запити, скасовані під час зміни екрана.
- Фільтри CQL тепер підтримують текстові та числові функції (наприклад, strLength і round), арифметику та умови за датою (BEFORE, AFTER, DURING).
- Умови NOT у фільтрах CQL тепер, як у GeoServer, повертають і об'єкти з порожнім значенням. Результатів може бути більше, ніж раніше.
- Починаючи з WFS 1.1.0, фільтри CQL для шарів EPSG:4326 читають координати в порядку широта, довгота, як GeoServer. У фільтрах, де першою вказано довготу, порядок треба змінити.
- Карти WMS можна повертати (ANGLE) й обрізати за багатокутником (CLIP), а також задавати порядок малювання (SORTBY), кількість об'єктів і роздільність (dpi).
- Карти WMS доступні також у форматах PNG8, GIF, TIFF, GeoTIFF, PDF і KMZ та в автоматичному форматі JPEG/PNG, який вибирає PNG за наявності прозорих ділянок.
- Запити WMS і WFS приймають назви шарів без робочої області. Якщо назва є в кількох робочих областях, використовується шар із типової.
- Поки база даних тимчасово недоступна, запити отримують тимчасову помилку (HTTP 503), а не хибне «шар відсутній». Шари лишаються у списку, а сервер, запущений без бази, сам поверне їх, коли вона відповість.
- Якщо зовнішній сервер WMS або WFS недоступний, запити отримують тимчасову помилку (HTTP 503), його шари лишаються у списку й відновлюються самі. Завислий сервер більше не заважає змінювати інші налаштування.

## What's new [pl]

- WFS DescribeFeatureType zwraca teraz, jak GeoServer, schemat obszaru roboczego, nawet gdy NAMESPACES wiąże jego prefiks z innym URI (wcześniej błąd).
- W klastrze wszystkie serwery wspólnie liczą teraz nieudane logowania i blokadę, więc liczba prób nie mnoży się już przez liczbę serwerów.
- Wyszukiwanie CSW znajduje teraz warstwy warunkami Intersects, Disjoint, Within, Contains, DWithin i Beyond, nie tylko prostokątem zasięgu.
- Filtry CQL (np. CQL_FILTER w WFS) akceptują teraz DWITHIN i BEYOND do wyszukiwania obiektów w odległości od geometrii lub poza nią.
- Rekordy CSW zawierają teraz datę utworzenia i twórcę; można według nich wyszukiwać i sortować (data jest zapisywana dla warstw dodanych od tej wersji).
- Nowy wygląd ikony i logo aplikacji. Każdy produkt ma teraz własny kolor.
- Naprawiono strony list katalogu w konsoli, które w innych językach pokazywały w opisie koreańską nazwę.
- Style mapy cieplnej i grupowania punktów korzystają teraz ze wszystkich obiektów warstwy (wcześniej tylko z pierwszych 100 000 albo mapa mogła być pusta).
- Kafelki wektorowe zachowują wszystkie obiekty, nawet powyżej 10 000.
- Edycje WFS w warstwach PostGIS zapisują się szybciej, ponieważ połączenia z bazą są używane ponownie.
- Komunikaty, błędy i przyciski konsoli administracyjnej widoczne dotąd tylko po koreańsku są teraz w wybranym języku.
- Konsola nie liczy już jako błędów żądań anulowanych przy zmianie ekranu.
- Filtry CQL obsługują teraz funkcje tekstowe i liczbowe (np. strLength i round), działania arytmetyczne oraz warunki daty (BEFORE, AFTER, DURING).
- Warunki NOT w filtrach CQL zwracają teraz także obiekty z pustą wartością, tak jak GeoServer. Takie filtry mogą zwracać więcej obiektów niż wcześniej.
- Od WFS 1.1.0 filtry CQL na warstwach EPSG:4326 odczytują współrzędne w kolejności szerokość, długość, tak jak GeoServer. W filtrach z długością na pierwszym miejscu trzeba zamienić kolejność.
- Mapy WMS można obracać (ANGLE) i przycinać do wielokąta (CLIP), a także ustawić kolejność rysowania (SORTBY), liczbę obiektów i rozdzielczość (dpi).
- Mapy WMS są dostępne również jako PNG8, GIF, TIFF, GeoTIFF, PDF i KMZ oraz w automatycznym formacie JPEG/PNG, który wybiera PNG, gdy mapa ma przezroczyste obszary.
- Żądania WMS i WFS przyjmują nazwy warstw bez obszaru roboczego. Jeśli nazwa występuje w kilku obszarach, używana jest warstwa z domyślnego.
- Podczas krótkiej przerwy w działaniu bazy danych żądania otrzymują błąd tymczasowy (HTTP 503) zamiast błędnego „brak warstwy”. Warstwy pozostają na liście, a serwer uruchomiony bez bazy przywraca je, gdy baza odpowie.
- Gdy zewnętrzny serwer WMS lub WFS nie działa, żądania otrzymują błąd tymczasowy (HTTP 503), a jego warstwy pozostają na liście i wracają samoczynnie. Zawieszony serwer nie blokuje już innych zmian konfiguracji.

## What's new [cs]

- WFS DescribeFeatureType nyní stejně jako GeoServer vrací schéma pracovního prostoru, i když NAMESPACES váže jeho předponu na jiné URI (dříve chyba).
- V clusteru nyní všechny servery společně počítají neúspěšná přihlášení a zámek, takže se pokusy už nenásobí počtem serverů.
- Vyhledávání CSW nyní najde vrstvy podmínkami Intersects, Disjoint, Within, Contains, DWithin a Beyond, nejen ohraničujícím obdélníkem.
- Filtry CQL (např. CQL_FILTER ve WFS) nyní přijímají DWITHIN a BEYOND pro hledání prvků do určité vzdálenosti od geometrie nebo za ní.
- Záznamy CSW nyní obsahují datum vytvoření a autora, podle nichž lze vyhledávat a řadit (datum se ukládá u vrstev přidaných od této verze).
- Nový vzhled ikony a loga aplikace. Každý produkt má nyní vlastní barvu.
- Opraveny stránky seznamů katalogu v konzoli, které v jiných jazycích zobrazovaly v popisu korejský název.
- Styly teplotní mapy a seskupování bodů se nyní kreslí ze všech prvků vrstvy (dříve jen z prvních 100 000, nebo mohla být mapa prázdná).
- Vektorové dlaždice obsahují všechny prvky, i když jich je více než 10 000.
- Úpravy WFS ve vrstvách PostGIS se ukládají rychleji, protože se databázová připojení používají opakovaně.
- Zprávy, chyby a tlačítka konzole pro správu, které se zobrazovaly jen korejsky, se nyní řídí zvoleným jazykem.
- Konzole už nepočítá jako chyby požadavky zrušené při změně obrazovky.
- Filtry CQL nyní podporují textové a číselné funkce (např. strLength a round), aritmetiku a podmínky data (BEFORE, AFTER, DURING).
- Podmínky NOT ve filtrech CQL nyní stejně jako GeoServer vracejí i prvky s prázdnou hodnotou. Takové filtry mohou vrátit více prvků než dříve.
- Od WFS 1.1.0 čtou filtry CQL nad vrstvami EPSG:4326 souřadnice v pořadí šířka, délka, stejně jako GeoServer. Ve filtrech s délkou na prvním místě je třeba pořadí prohodit.
- Mapy WMS lze otočit (ANGLE) a oříznout polygonem (CLIP) a lze nastavit pořadí kreslení (SORTBY), počet prvků a rozlišení (dpi).
- Mapy WMS jsou k dispozici také jako PNG8, GIF, TIFF, GeoTIFF, PDF a KMZ a v automatickém formátu JPEG/PNG, který při průhledných oblastech zvolí PNG.
- Požadavky WMS a WFS přijímají názvy vrstev bez pracovního prostoru. Pokud je název ve více prostorech, použije se vrstva z výchozího.
- Při krátkém výpadku databáze dostanou požadavky dočasnou chybu (HTTP 503) místo mylného „vrstva chybí“. Vrstvy zůstávají v seznamu a server spuštěný bez databáze je obnoví, jakmile databáze odpoví.
- Při výpadku externího serveru WMS nebo WFS dostanou požadavky dočasnou chybu (HTTP 503); jeho vrstvy zůstávají v seznamu a obnoví se samy. Server, který neodpovídá, už neblokuje jiné změny nastavení.

## What's new [hu]

- A WFS DescribeFeatureType most a GeoServerhez hasonlóan visszaadja a munkaterület sémáját akkor is, ha a NAMESPACES más URI-hoz köti az előtagot (korábban hiba volt).
- Fürtben a kiszolgálók mostantól közösen számolják a sikertelen bejelentkezéseket és a zárolást, így a próbálkozások nem sokszorozódnak a kiszolgálók számával.
- A CSW-keresés mostantól nemcsak befoglaló téglalappal, hanem Intersects, Disjoint, Within, Contains, DWithin és Beyond feltétellel is megtalálja a rétegeket.
- A CQL-szűrők (például a WFS CQL_FILTER) mostantól elfogadják a DWITHIN és BEYOND feltételt egy geometriától adott távolságon belüli vagy kívüli elemek kereséséhez.
- A CSW-rekordok mostantól tartalmazzák a létrehozás dátumát és a létrehozót, ezek szerint kereshet és rendezhet (a dátum az ettől a verziótól hozzáadott rétegeknél kerül rögzítésre).
- Új alkalmazásikon és logó. Minden terméknek saját színe van.
- Javítottuk, hogy a konzol katalóguslista-oldalain más nyelveken koreai név jelent meg a leírásban.
- A hőtérkép- és pontcsoportosító stílusok mostantól a réteg összes eleméből készülnek (korábban csak az első 100 000-ből, vagy a térkép üres lehetett).
- A vektorcsempék 10 000 fölött is minden elemet megtartanak.
- A PostGIS-rétegek WFS-szerkesztései gyorsabban mentődnek, mert az adatbázis-kapcsolatok újra felhasználódnak.
- Az adminisztrációs konzol eddig csak koreaiul megjelenő üzenetei, hibái és gombjai a választott nyelven láthatók.
- A konzol már nem számolja hibának a képernyőváltáskor megszakított kéréseket.
- A CQL-szűrők mostantól szöveg- és számfüggvényeket (pl. strLength, round), alapműveleteket és dátumfeltételeket (BEFORE, AFTER, DURING) is elfogadnak.
- A CQL-szűrők NOT feltételei a GeoServerhez hasonlóan az üres értékű elemeket is visszaadják. Az ilyen szűrők a korábbinál több elemet adhatnak.
- A WFS 1.1.0-tól az EPSG:4326 rétegek CQL-szűrői a GeoServerhez hasonlóan szélesség, hosszúság sorrendben olvassák a koordinátákat. A hosszúsággal kezdődő szűrőkben fel kell cserélni a sorrendet.
- A WMS-térképek elforgathatók (ANGLE) és sokszöggel kivághatók (CLIP), továbbá megadható a rajzolási sorrend (SORTBY), az elemek száma és a felbontás (dpi).
- A WMS-térképek PNG8, GIF, TIFF, GeoTIFF, PDF és KMZ formátumban is elérhetők, valamint automatikus JPEG/PNG formátumban, amely átlátszó részek esetén PNG-t választ.
- A WMS- és WFS-kérések munkaterület nélküli rétegneveket is elfogadnak. Ha több munkaterületen is van ilyen név, az alapértelmezett munkaterület rétege érvényes.
- Az adatbázis rövid leállásakor a kérések átmeneti hibát (HTTP 503) kapnak a téves „hiányzó réteg” helyett. A rétegek a listában maradnak, az adatbázis nélkül indított kiszolgáló pedig visszaállítja őket, amint az válaszol.
- Ha egy külső WMS- vagy WFS-kiszolgáló leáll, a kérések átmeneti hibát (HTTP 503) kapnak; a rétegei a listában maradnak, és maguktól helyreállnak. A nem válaszoló kiszolgáló már nem akadályozza a többi beállítás módosítását.

## What's new [ro]

- WFS DescribeFeatureType returnează acum, ca GeoServer, schema spațiului de lucru chiar dacă NAMESPACES leagă prefixul de alt URI (anterior era eroare).
- Într-un cluster, toate serverele numără acum împreună autentificările eșuate și blocarea, astfel încât încercările nu se mai înmulțesc cu numărul de servere.
- Căutările CSW găsesc acum straturi cu Intersects, Disjoint, Within, Contains, DWithin și Beyond, nu doar cu un dreptunghi de încadrare.
- Filtrele CQL (precum CQL_FILTER din WFS) acceptă acum DWITHIN și BEYOND pentru a găsi entități în interiorul sau dincolo de o distanță față de o geometrie.
- Înregistrările CSW includ acum data creării și autorul, după care se poate căuta și sorta (data se înregistrează pentru straturile adăugate începând cu această versiune).
- Design nou pentru pictograma și sigla aplicației. Fiecare produs are acum propria culoare.
- Am corectat paginile de listă din catalogul consolei care afișau un nume coreean în descriere în alte limbi.
- Stilurile de hartă termică și de grupare a punctelor folosesc acum toate entitățile stratului (înainte doar primele 100.000 sau harta putea fi goală).
- Plăcile vectoriale păstrează toate entitățile, chiar și peste 10.000.
- Editările WFS pe straturile PostGIS se salvează mai repede, deoarece conexiunile la baza de date sunt refolosite.
- Mesajele, erorile și butoanele consolei de administrare care apăreau doar în coreeană urmează acum limba aleasă.
- Consola nu mai numără ca erori cererile anulate la schimbarea ecranului.
- Filtrele CQL acceptă acum funcții de text și numerice (precum strLength și round), operații aritmetice și condiții de dată (BEFORE, AFTER, DURING).
- Condițiile NOT din filtrele CQL returnează acum și elementele cu valoare goală, la fel ca GeoServer. Astfel de filtre pot returna mai multe elemente decât înainte.
- Începând cu WFS 1.1.0, filtrele CQL pe straturi EPSG:4326 citesc coordonatele ca latitudine, longitudine, la fel ca GeoServer. Filtrele scrise cu longitudinea prima trebuie inversate.
- Hărțile WMS pot fi rotite (ANGLE) și decupate după un poligon (CLIP), iar ordinea de desenare (SORTBY), numărul de elemente și rezoluția (dpi) pot fi stabilite.
- Hărțile WMS sunt disponibile și ca PNG8, GIF, TIFF, GeoTIFF, PDF și KMZ, precum și într-un format JPEG/PNG automat care alege PNG dacă există zone transparente.
- Cererile WMS și WFS acceptă nume de straturi fără spațiul de lucru. Dacă mai multe spații au același nume, se folosește stratul din spațiul de lucru implicit.
- În timpul unei scurte întreruperi a bazei de date, cererile primesc o eroare temporară (HTTP 503) în locul falsului „strat inexistent”. Straturile rămân listate, iar un server pornit fără bază le restabilește când aceasta răspunde.
- Când un server WMS sau WFS extern este oprit, cererile primesc o eroare temporară (HTTP 503); straturile lui rămân listate și revin singure. Un server care nu răspunde nu mai blochează alte modificări de configurare.

## What's new [nl]

- WFS DescribeFeatureType geeft nu, net als GeoServer, het schema van de werkruimte terug, ook als NAMESPACES het voorvoegsel aan een andere URI koppelt (voorheen een fout).
- In een cluster tellen alle servers mislukte aanmeldingen en de vergrendeling nu samen, zodat pogingen niet meer vermenigvuldigen met het aantal servers.
- CSW-zoekopdrachten vinden lagen nu ook met Intersects, Disjoint, Within, Contains, DWithin en Beyond, niet alleen met een begrenzingsvak.
- CQL-filters (zoals WFS CQL_FILTER) accepteren nu DWITHIN en BEYOND om objecten binnen of buiten een afstand tot een geometrie te vinden.
- CSW-records bevatten nu de aanmaakdatum en de maker, waarop u kunt zoeken en sorteren (aanmaakdatum wordt vastgelegd voor lagen die vanaf deze versie worden toegevoegd).
- Nieuw ontwerp voor app-pictogram en logo. Elk product heeft nu een eigen kleur.
- Cataloguslijstpagina’s in de console toonden in andere talen een Koreaanse naam in de beschrijving; opgelost.
- Stijlen voor heatmaps en puntgroepering gebruiken nu alle objecten van de laag (voorheen alleen de eerste 100.000, of de kaart kon leeg zijn).
- Vectortegels behouden al hun objecten, ook boven 10.000.
- WFS-bewerkingen op PostGIS-lagen worden sneller opgeslagen doordat databaseverbindingen worden hergebruikt.
- Meldingen, fouten en knoppen in de beheerconsole die alleen in het Koreaans verschenen, volgen nu de gekozen taal.
- De console telt verzoeken die door een schermwissel zijn geannuleerd niet meer als fouten.
- CQL-filters ondersteunen nu tekst- en getalfuncties (zoals strLength en round), rekenbewerkingen en datumvoorwaarden (BEFORE, AFTER, DURING).
- NOT-voorwaarden in CQL-filters geven nu net als GeoServer ook objecten met een lege waarde terug. Zulke filters kunnen meer objecten opleveren dan voorheen.
- Vanaf WFS 1.1.0 lezen CQL-filters op EPSG:4326-lagen coördinaten als breedtegraad, lengtegraad, net als GeoServer. Filters met de lengtegraad eerst moeten worden omgedraaid.
- WMS-kaarten kunnen worden gedraaid (ANGLE) en op een polygoon bijgesneden (CLIP); de tekenvolgorde (SORTBY), het aantal objecten en de resolutie (dpi) zijn instelbaar.
- WMS-kaarten zijn ook beschikbaar als PNG8, GIF, TIFF, GeoTIFF, PDF en KMZ, en in een automatisch JPEG/PNG-formaat dat PNG kiest bij transparante delen.
- WMS- en WFS-verzoeken accepteren laagnamen zonder werkruimte. Als meerdere werkruimten dezelfde naam hebben, wordt de laag in de standaardwerkruimte gebruikt.
- Als een database even niet bereikbaar is, krijgen verzoeken een tijdelijke fout (HTTP 503) in plaats van een onterechte ‘laag ontbreekt’. Lagen blijven in de lijst; een server die zonder database start, herstelt ze zodra die antwoordt.
- Als een externe WMS- of WFS-server niet werkt, krijgen verzoeken een tijdelijke fout (HTTP 503); de lagen blijven in de lijst en herstellen vanzelf. Een server die niet reageert, blokkeert andere configuratiewijzigingen niet meer.

## What's new [sv]

- WFS DescribeFeatureType returnerar nu, liksom GeoServer, arbetsytans schema även när NAMESPACES binder prefixet till en annan URI (tidigare ett fel).
- I ett kluster räknar nu alla servrar misslyckade inloggningar och spärren gemensamt, så försöken mångdubblas inte längre med antalet servrar.
- CSW-sökningar hittar nu lager med Intersects, Disjoint, Within, Contains, DWithin och Beyond, inte bara med en omslutande rektangel.
- CQL-filter (som WFS CQL_FILTER) tar nu emot DWITHIN och BEYOND för att hitta objekt inom eller bortom ett avstånd från en geometri.
- CSW-poster innehåller nu skapandedatum och skapare, som du kan söka och sortera på (datumet sparas för lager som läggs till från och med denna version).
- Ny design för appikon och logotyp. Varje produkt har nu en egen färg.
- Katalogens listsidor i konsolen visade ett koreanskt namn i beskrivningen på andra språk; åtgärdat.
- Stilar för värmekartor och punktgruppering ritas nu från lagrets alla objekt (tidigare bara de första 100 000, eller så kunde kartan bli tom).
- Vektorrutor behåller alla objekt, även fler än 10 000.
- WFS-redigeringar i PostGIS-lager sparas snabbare eftersom databasanslutningar återanvänds.
- Meddelanden, fel och knappar i administrationskonsolen som bara visades på koreanska följer nu valt språk.
- Konsolen räknar inte längre förfrågningar som avbryts vid skärmbyte som fel.
- CQL-filter stöder nu text- och talfunktioner (t.ex. strLength och round), räkneoperationer och datumvillkor (BEFORE, AFTER, DURING).
- NOT-villkor i CQL-filter returnerar nu även objekt med tomt värde, precis som GeoServer. Sådana filter kan ge fler objekt än tidigare.
- Från WFS 1.1.0 läser CQL-filter på EPSG:4326-lager koordinater som latitud, longitud, precis som GeoServer. Filter med longituden först måste kastas om.
- WMS-kartor kan roteras (ANGLE) och beskäras med en polygon (CLIP), och du kan ange ritordning (SORTBY), antal objekt och upplösning (dpi).
- WMS-kartor finns även som PNG8, GIF, TIFF, GeoTIFF, PDF och KMZ samt i ett automatiskt JPEG/PNG-format som väljer PNG när kartan har genomskinliga delar.
- WMS- och WFS-förfrågningar accepterar lagernamn utan arbetsyta. Om flera arbetsytor har samma namn används lagret i standardarbetsytan.
- När en databas tillfälligt ligger nere får förfrågningar ett tillfälligt fel (HTTP 503) i stället för ett felaktigt ”lagret saknas”. Lagren finns kvar i listan, och en server som startats utan databasen återställer dem när den svarar.
- När en extern WMS- eller WFS-server ligger nere får förfrågningar ett tillfälligt fel (HTTP 503); dess lager finns kvar i listan och återställs av sig själva. En server som inte svarar blockerar inte längre andra konfigurationsändringar.

## What's new [da]

- WFS DescribeFeatureType returnerer nu, ligesom GeoServer, arbejdsområdets skema, selv når NAMESPACES binder præfikset til en anden URI (tidligere en fejl).
- I en klynge tæller alle servere nu mislykkede logins og spærringen sammen, så forsøg ikke længere ganges med antallet af servere.
- CSW-søgninger finder nu lag med Intersects, Disjoint, Within, Contains, DWithin og Beyond, ikke kun med et afgrænsningsfelt.
- CQL-filtre (som WFS CQL_FILTER) accepterer nu DWITHIN og BEYOND til at finde objekter inden for eller uden for en afstand fra en geometri.
- CSW-poster indeholder nu oprettelsesdato og opretter, som du kan søge og sortere efter (datoen gemmes for lag tilføjet fra denne version).
- Nyt design af appikon og logo. Hvert produkt har nu sin egen farve.
- Katalogets listesider i konsollen viste et koreansk navn i beskrivelsen på andre sprog; rettet.
- Stilarter til varmekort og punktgruppering tegnes nu ud fra alle lagets objekter (før kun de første 100.000, eller kortet kunne være tomt).
- Vektorfliser beholder alle objekter, også over 10.000.
- WFS-redigeringer i PostGIS-lag gemmes hurtigere, fordi databaseforbindelser genbruges.
- Meddelelser, fejl og knapper i administrationskonsollen, der kun blev vist på koreansk, følger nu det valgte sprog.
- Konsollen tæller ikke længere forespørgsler, der annulleres ved skærmskift, som fejl.
- CQL-filtre understøtter nu tekst- og talfunktioner (f.eks. strLength og round), regneoperationer og datobetingelser (BEFORE, AFTER, DURING).
- NOT-betingelser i CQL-filtre returnerer nu også objekter med tom værdi, ligesom GeoServer. Sådanne filtre kan give flere objekter end før.
- Fra WFS 1.1.0 læser CQL-filtre på EPSG:4326-lag koordinater som breddegrad, længdegrad, ligesom GeoServer. Filtre med længdegraden først skal byttes om.
- WMS-kort kan roteres (ANGLE) og beskæres med en polygon (CLIP), og du kan angive tegnerækkefølge (SORTBY), antal objekter og opløsning (dpi).
- WMS-kort fås også som PNG8, GIF, TIFF, GeoTIFF, PDF og KMZ samt i et automatisk JPEG/PNG-format, der vælger PNG, når kortet har gennemsigtige områder.
- WMS- og WFS-anmodninger accepterer lagnavne uden arbejdsområde. Hvis flere arbejdsområder har samme navn, bruges laget i standardarbejdsområdet.
- Når en database kortvarigt er nede, får forespørgsler en midlertidig fejl (HTTP 503) i stedet for et forkert »laget mangler«. Lagene bliver på listen, og en server startet uden databasen gendanner dem, når den svarer.
- Når en ekstern WMS- eller WFS-server er nede, får forespørgsler en midlertidig fejl (HTTP 503); dens lag bliver på listen og gendannes af sig selv. En server, der ikke svarer, blokerer ikke længere andre konfigurationsændringer.

## What's new [nb]

- WFS DescribeFeatureType returnerer nå, som GeoServer, arbeidsområdets skjema selv når NAMESPACES binder prefikset til en annen URI (tidligere en feil).
- I en klynge teller alle servere nå mislykkede pålogginger og sperringen sammen, så forsøk ikke lenger ganges med antall servere.
- CSW-søk finner nå lag med Intersects, Disjoint, Within, Contains, DWithin og Beyond, ikke bare med et avgrensningsrektangel.
- CQL-filtre (som WFS CQL_FILTER) godtar nå DWITHIN og BEYOND for å finne objekter innenfor eller utenfor en avstand fra en geometri.
- CSW-poster inneholder nå opprettelsesdato og oppretter, som du kan søke og sortere etter (datoen lagres for lag lagt til fra denne versjonen).
- Nytt design for appikon og logo. Hvert produkt har nå sin egen farge.
- Katalogens listesider i konsollen viste et koreansk navn i beskrivelsen på andre språk; rettet.
- Stiler for varmekart og punktgruppering tegnes nå fra alle objektene i laget (tidligere bare de første 100 000, eller kartet kunne bli tomt).
- Vektorfliser beholder alle objekter, også over 10 000.
- WFS-redigeringer i PostGIS-lag lagres raskere fordi databasetilkoblinger gjenbrukes.
- Meldinger, feil og knapper i administrasjonskonsollen som bare ble vist på koreansk, følger nå det valgte språket.
- Konsollen teller ikke lenger forespørsler som avbrytes ved skjermbytte, som feil.
- CQL-filtre støtter nå tekst- og tallfunksjoner (f.eks. strLength og round), regneoperasjoner og datobetingelser (BEFORE, AFTER, DURING).
- NOT-betingelser i CQL-filtre returnerer nå også objekter med tom verdi, slik GeoServer gjør. Slike filtre kan gi flere objekter enn før.
- Fra WFS 1.1.0 leser CQL-filtre på EPSG:4326-lag koordinater som breddegrad, lengdegrad, slik GeoServer gjør. Filtre med lengdegraden først må byttes om.
- WMS-kart kan roteres (ANGLE) og beskjæres med et polygon (CLIP), og du kan angi tegnerekkefølge (SORTBY), antall objekter og oppløsning (dpi).
- WMS-kart finnes også som PNG8, GIF, TIFF, GeoTIFF, PDF og KMZ, og i et automatisk JPEG/PNG-format som velger PNG når kartet har gjennomsiktige områder.
- WMS- og WFS-forespørsler godtar lagnavn uten arbeidsområde. Hvis flere arbeidsområder har samme navn, brukes laget i standardarbeidsområdet.
- Når en database er nede en kort stund, får forespørsler en midlertidig feil (HTTP 503) i stedet for en feilaktig «laget mangler». Lagene blir stående i listen, og en server startet uten databasen gjenoppretter dem når den svarer.
- Når en ekstern WMS- eller WFS-server er nede, får forespørsler en midlertidig feil (HTTP 503); lagene blir stående i listen og gjenopprettes av seg selv. En server som ikke svarer, blokkerer ikke lenger andre konfigurasjonsendringer.

## What's new [fi]

- WFS DescribeFeatureType palauttaa nyt GeoServerin tavoin työtilan skeeman, vaikka NAMESPACES sitoisi etuliitteen toiseen URI:iin (aiemmin virhe).
- Klusterissa kaikki palvelimet laskevat nyt epäonnistuneet kirjautumiset ja lukituksen yhdessä, joten yritykset eivät enää moninkertaistu palvelinten määrällä.
- CSW-haku löytää nyt tasoja ehdoilla Intersects, Disjoint, Within, Contains, DWithin ja Beyond, ei vain rajaavalla suorakulmiolla.
- CQL-suodattimet (kuten WFS:n CQL_FILTER) hyväksyvät nyt DWITHIN- ja BEYOND-ehdot kohteiden etsimiseen tietyn etäisyyden sisältä tai ulkopuolelta.
- CSW-tietueissa on nyt luontipäivä ja tekijä, joiden mukaan voi hakea ja lajitella (luontipäivä tallennetaan tästä versiosta alkaen lisätyille tasoille).
- Sovelluksen kuvake ja logo on uudistettu. Jokaisella tuotteella on nyt oma värinsä.
- Korjattu konsolin luettelosivut, jotka näyttivät muilla kielillä kuvauksessa korealaisen nimen.
- Lämpökartta- ja pisteryhmittelytyylit piirretään nyt tason kaikista kohteista (aiemmin vain ensimmäisistä 100 000:sta, tai kartta saattoi jäädä tyhjäksi).
- Vektoriruudut säilyttävät kaikki kohteensa, vaikka niitä olisi yli 10 000.
- PostGIS-tasojen WFS-muokkaukset tallentuvat nopeammin, koska tietokantayhteyksiä käytetään uudelleen.
- Hallintakonsolin viestit, virheet ja painikkeet, jotka näkyivät vain koreaksi, noudattavat nyt valittua kieltä.
- Konsoli ei enää laske näkymän vaihdon peruuttamia pyyntöjä virheiksi.
- CQL-suodattimet tukevat nyt teksti- ja lukufunktioita (esim. strLength ja round), laskutoimituksia ja päivämääräehtoja (BEFORE, AFTER, DURING).
- CQL-suodattimien NOT-ehdot palauttavat nyt GeoServerin tapaan myös kohteet, joiden arvo on tyhjä. Tulos voi sisältää aiempaa enemmän kohteita.
- WFS 1.1.0:sta alkaen EPSG:4326-tasojen CQL-suodattimet lukevat koordinaatit GeoServerin tapaan järjestyksessä leveysaste, pituusaste. Jos pituusaste on ensin, järjestys on vaihdettava.
- WMS-karttoja voi kiertää (ANGLE) ja rajata monikulmiolla (CLIP), ja piirtojärjestyksen (SORTBY), kohteiden määrän ja tarkkuuden (dpi) voi määrittää.
- WMS-kartat saa myös muodoissa PNG8, GIF, TIFF, GeoTIFF, PDF ja KMZ sekä automaattisessa JPEG/PNG-muodossa, joka valitsee PNG:n, jos kartassa on läpinäkyviä alueita.
- WMS- ja WFS-pyynnöissä voi käyttää tason nimeä ilman työtilaa. Jos sama nimi on useassa työtilassa, käytetään oletustyötilan tasoa.
- Kun tietokanta on hetken poissa käytöstä, pyynnöt saavat tilapäisen virheen (HTTP 503) virheellisen ”taso puuttuu” -ilmoituksen sijaan. Tasot pysyvät luettelossa, ja ilman tietokantaa käynnistetty palvelin palauttaa ne, kun se vastaa.
- Kun ulkoinen WMS- tai WFS-palvelin on poissa käytöstä, pyynnöt saavat tilapäisen virheen (HTTP 503); sen tasot pysyvät luettelossa ja palautuvat itsestään. Vastaamaton palvelin ei enää estä muita asetusmuutoksia.

## What's new [el]

- Το WFS DescribeFeatureType επιστρέφει πλέον, όπως το GeoServer, το σχήμα του χώρου εργασίας ακόμη κι αν το NAMESPACES δεσμεύει το πρόθεμα σε άλλο URI (παλιότερα σφάλμα).
- Σε σύμπλεγμα, όλοι οι διακομιστές μετρούν πλέον μαζί τις αποτυχημένες συνδέσεις και το κλείδωμα, ώστε οι προσπάθειες να μην πολλαπλασιάζονται με τον αριθμό διακομιστών.
- Οι αναζητήσεις CSW βρίσκουν πλέον επίπεδα με Intersects, Disjoint, Within, Contains, DWithin και Beyond, όχι μόνο με πλαίσιο οριοθέτησης.
- Τα φίλτρα CQL (όπως το CQL_FILTER του WFS) δέχονται πλέον DWITHIN και BEYOND για εύρεση στοιχείων εντός ή πέρα από μια απόσταση από γεωμετρία.
- Οι εγγραφές CSW περιλαμβάνουν πλέον ημερομηνία δημιουργίας και δημιουργό, με δυνατότητα αναζήτησης και ταξινόμησης (η ημερομηνία καταγράφεται για επίπεδα που προστίθενται από αυτή την έκδοση).
- Νέος σχεδιασμός για το εικονίδιο και το λογότυπο της εφαρμογής. Κάθε προϊόν έχει πλέον το δικό του χρώμα.
- Διορθώθηκαν οι σελίδες λίστας καταλόγου της κονσόλας που εμφάνιζαν κορεατικό όνομα στην περιγραφή σε άλλες γλώσσες.
- Τα στυλ θερμικού χάρτη και ομαδοποίησης σημείων σχεδιάζονται πλέον από όλα τα στοιχεία του επιπέδου (πριν μόνο από τα πρώτα 100.000, ή ο χάρτης μπορεί να ήταν κενός).
- Τα διανυσματικά πλακίδια διατηρούν όλα τα στοιχεία, ακόμη και πάνω από 10.000.
- Οι επεξεργασίες WFS σε επίπεδα PostGIS αποθηκεύονται ταχύτερα, επειδή οι συνδέσεις με τη βάση επαναχρησιμοποιούνται.
- Μηνύματα, σφάλματα και κουμπιά της κονσόλας διαχείρισης που εμφανίζονταν μόνο στα κορεατικά ακολουθούν πλέον την επιλεγμένη γλώσσα.
- Η κονσόλα δεν μετρά πλέον ως σφάλματα τα αιτήματα που ακυρώνονται με την αλλαγή οθόνης.
- Τα φίλτρα CQL δέχονται πλέον συναρτήσεις κειμένου και αριθμών (όπως strLength και round), αριθμητικές πράξεις και συνθήκες ημερομηνίας (BEFORE, AFTER, DURING).
- Οι συνθήκες NOT στα φίλτρα CQL επιστρέφουν πλέον και τα στοιχεία με κενή τιμή, όπως ο GeoServer. Τέτοια φίλτρα μπορεί να επιστρέφουν περισσότερα στοιχεία από πριν.
- Από το WFS 1.1.0 και μετά, τα φίλτρα CQL σε επίπεδα EPSG:4326 διαβάζουν τις συντεταγμένες ως πλάτος, μήκος, όπως ο GeoServer. Στα φίλτρα με πρώτο το μήκος πρέπει να αλλάξει η σειρά.
- Οι χάρτες WMS μπορούν να περιστραφούν (ANGLE) και να αποκοπούν με πολύγωνο (CLIP), και ορίζονται η σειρά σχεδίασης (SORTBY), το πλήθος στοιχείων και η ανάλυση (dpi).
- Οι χάρτες WMS διατίθενται και ως PNG8, GIF, TIFF, GeoTIFF, PDF και KMZ, καθώς και σε αυτόματη μορφή JPEG/PNG που επιλέγει PNG όταν υπάρχουν διαφανείς περιοχές.
- Τα αιτήματα WMS και WFS δέχονται ονόματα επιπέδων χωρίς τον χώρο εργασίας. Αν το ίδιο όνομα υπάρχει σε πολλούς χώρους, χρησιμοποιείται το επίπεδο του προεπιλεγμένου.
- Όσο μια βάση δεδομένων είναι προσωρινά εκτός λειτουργίας, τα αιτήματα λαμβάνουν προσωρινό σφάλμα (HTTP 503) αντί για λανθασμένο «το επίπεδο λείπει». Τα επίπεδα μένουν στη λίστα και επανέρχονται μόνα τους σε διακομιστή που ξεκίνησε χωρίς τη βάση.
- Όταν ένας εξωτερικός διακομιστής WMS ή WFS είναι εκτός λειτουργίας, τα αιτήματα λαμβάνουν προσωρινό σφάλμα (HTTP 503)· τα επίπεδά του μένουν στη λίστα και επανέρχονται μόνα τους. Αν δεν αποκρίνεται, δεν εμποδίζει πλέον άλλες αλλαγές ρυθμίσεων.

## What's new [tr]

- WFS DescribeFeatureType artık GeoServer gibi, NAMESPACES ön eki başka bir URI’ye bağlasa bile çalışma alanının şemasını döndürür (önceden hata veriyordu).
- Kümede tüm sunucular artık başarısız girişleri ve kilitlemeyi birlikte sayar; denemeler sunucu sayısıyla katlanmaz.
- CSW aramaları artık katmanları yalnızca sınırlayıcı kutuyla değil, Intersects, Disjoint, Within, Contains, DWithin ve Beyond koşullarıyla da bulur.
- CQL filtreleri (WFS CQL_FILTER gibi) artık bir geometriye belirli uzaklık içindeki veya ötesindeki nesneleri bulmak için DWITHIN ve BEYOND kabul eder.
- CSW kayıtları artık oluşturma tarihini ve oluşturanı içeriyor; bunlara göre arama ve sıralama yapılabilir (tarih bu sürümden itibaren eklenen katmanlar için kaydedilir).
- Uygulama simgesi ve logosu yeni tasarıma geçti. Her ürünün artık kendi rengi var.
- Konsoldaki katalog liste sayfalarının diğer dillerde açıklamada Korece ad göstermesi düzeltildi.
- Isı haritası ve nokta kümeleme stilleri artık katmanın tüm öğelerinden çiziliyor (önceden yalnızca ilk 100.000 öğe kullanılıyordu veya harita boş kalabiliyordu).
- Vektör karolar 10.000'i aşsa bile tüm öğelerini koruyor.
- PostGIS katmanlarındaki WFS düzenlemeleri, veritabanı bağlantıları yeniden kullanıldığı için daha hızlı kaydediliyor.
- Yönetim konsolunda yalnızca Korece görünen iletiler, hatalar ve düğmeler artık seçilen dilde gösteriliyor.
- Konsol, ekran değiştirilirken iptal edilen istekleri artık hata saymıyor.
- CQL filtreleri artık metin ve sayı işlevlerini (strLength, round gibi), dört işlemi ve tarih koşullarını (BEFORE, AFTER, DURING) destekliyor.
- CQL filtrelerindeki NOT koşulları artık GeoServer gibi değeri boş olan nesneleri de döndürüyor. Bu filtreler öncekinden daha fazla nesne döndürebilir.
- WFS 1.1.0 ve sonrasında EPSG:4326 katmanlarındaki CQL filtreleri koordinatları GeoServer gibi enlem, boylam sırasıyla okur. Boylamın önce yazıldığı filtrelerde sıra değiştirilmelidir.
- WMS haritaları döndürülebilir (ANGLE) ve bir çokgenle kırpılabilir (CLIP); çizim sırası (SORTBY), nesne sayısı ve çözünürlük (dpi) belirtilebilir.
- WMS haritaları PNG8, GIF, TIFF, GeoTIFF, PDF ve KMZ olarak ve saydam alan varsa PNG seçen otomatik JPEG/PNG biçiminde de alınabilir.
- WMS ve WFS istekleri çalışma alanı olmadan katman adlarını kabul eder. Aynı ad birden çok çalışma alanında varsa varsayılan çalışma alanındaki katman kullanılır.
- Veritabanı kısa süre kapalıyken istekler yanlış “katman yok” hatası yerine geçici hata (HTTP 503) alır. Katmanlar listede kalır; veritabanı olmadan başlatılan sunucu, veritabanı yanıt verince katmanları kendiliğinden geri getirir.
- Harici bir WMS veya WFS sunucusu kapalıyken istekler geçici hata (HTTP 503) alır; katmanları listede kalır ve kendiliğinden geri gelir. Yanıt vermeyen bir sunucu artık diğer yapılandırma değişikliklerini engellemez.

## What's new [id]

- WFS DescribeFeatureType kini, seperti GeoServer, mengembalikan skema workspace meski NAMESPACES mengikat prefiksnya ke URI lain (sebelumnya galat).
- Dalam klaster, semua server kini menghitung bersama gagal masuk dan penguncian, sehingga percobaan tidak lagi berlipat sesuai jumlah server.
- Pencarian CSW kini dapat menemukan layer dengan Intersects, Disjoint, Within, Contains, DWithin, dan Beyond, tidak hanya dengan kotak batas.
- Filter CQL (seperti CQL_FILTER WFS) kini menerima DWITHIN dan BEYOND untuk menemukan fitur dalam atau di luar jarak tertentu dari geometri.
- Rekaman CSW kini memuat tanggal pembuatan dan pembuat, dan dapat dicari serta diurutkan berdasarkan keduanya (tanggal dicatat untuk layer yang ditambahkan sejak versi ini).
- Desain baru untuk ikon dan logo aplikasi. Setiap produk kini memiliki warnanya sendiri.
- Memperbaiki halaman daftar katalog di konsol yang menampilkan nama berbahasa Korea pada deskripsi di bahasa lain.
- Gaya peta panas dan pengelompokan titik kini digambar dari semua fitur layer (sebelumnya hanya 100.000 pertama, atau peta bisa kosong).
- Ubin vektor mempertahankan semua fiturnya, bahkan lebih dari 10.000.
- Penyuntingan WFS pada layer PostGIS tersimpan lebih cepat karena koneksi basis data digunakan kembali.
- Pesan, kesalahan, dan tombol konsol admin yang sebelumnya hanya berbahasa Korea kini mengikuti bahasa yang dipilih.
- Konsol tidak lagi menghitung permintaan yang dibatalkan saat berpindah layar sebagai kesalahan.
- Filter CQL kini mendukung fungsi teks dan angka (seperti strLength dan round), operasi aritmetika, dan kondisi tanggal (BEFORE, AFTER, DURING).
- Kondisi NOT dalam filter CQL kini juga mengembalikan fitur yang nilainya kosong, seperti GeoServer. Filter seperti ini dapat menghasilkan lebih banyak fitur daripada sebelumnya.
- Pada WFS 1.1.0 dan yang lebih baru, filter CQL di layer EPSG:4326 membaca koordinat sebagai lintang, bujur, seperti GeoServer. Filter yang menulis bujur lebih dulu harus ditukar.
- Peta WMS dapat diputar (ANGLE) dan dipotong dengan poligon (CLIP), serta dapat diatur urutan gambar (SORTBY), jumlah fitur, dan resolusinya (dpi).
- Peta WMS juga tersedia sebagai PNG8, GIF, TIFF, GeoTIFF, PDF, dan KMZ, serta dalam format JPEG/PNG otomatis yang memilih PNG bila ada area transparan.
- Permintaan WMS dan WFS menerima nama layer tanpa ruang kerja. Jika beberapa ruang kerja memiliki nama yang sama, layer di ruang kerja default yang digunakan.
- Saat basis data berhenti sebentar, permintaan menerima galat sementara (HTTP 503), bukan galat keliru “layer tidak ada”. Layer tetap terdaftar, dan server yang dijalankan tanpa basis data memulihkannya begitu basis data menjawab.
- Saat server WMS atau WFS eksternal mati, permintaan menerima galat sementara (HTTP 503); layernya tetap terdaftar dan pulih sendiri. Server yang tidak merespons tidak lagi menghalangi perubahan konfigurasi lain.

## What's new [vi]

- WFS DescribeFeatureType giờ trả về lược đồ của workspace như GeoServer, kể cả khi NAMESPACES gán tiền tố cho URI khác (trước đây báo lỗi).
- Trong cụm máy chủ, mọi máy chủ giờ cùng đếm số lần đăng nhập sai và khóa, nên số lần thử không còn nhân lên theo số máy chủ.
- Tìm kiếm CSW giờ có thể tìm lớp bằng Intersects, Disjoint, Within, Contains, DWithin và Beyond, không chỉ bằng khung bao.
- Bộ lọc CQL (như CQL_FILTER của WFS) giờ nhận DWITHIN và BEYOND để tìm đối tượng trong hoặc ngoài một khoảng cách tới hình học.
- Bản ghi CSW nay có ngày tạo và người tạo, có thể tìm kiếm và sắp xếp theo đó (ngày tạo được ghi cho các lớp thêm từ phiên bản này).
- Biểu tượng và logo ứng dụng có thiết kế mới. Mỗi sản phẩm giờ có màu riêng.
- Đã sửa các trang danh sách danh mục trong bảng điều khiển hiển thị tên tiếng Hàn trong mô tả ở ngôn ngữ khác.
- Kiểu bản đồ nhiệt và gom cụm điểm nay được vẽ từ mọi đối tượng của lớp (trước đây chỉ dùng 100.000 đối tượng đầu, hoặc bản đồ có thể trống).
- Ô vectơ giữ đủ mọi đối tượng, kể cả khi vượt quá 10.000.
- Chỉnh sửa WFS trên lớp PostGIS được lưu nhanh hơn nhờ dùng lại kết nối cơ sở dữ liệu.
- Thông báo, lỗi và nút trong bảng quản trị trước đây chỉ hiện bằng tiếng Hàn nay theo ngôn ngữ đã chọn.
- Bảng quản trị không còn tính các yêu cầu bị hủy khi chuyển màn hình là lỗi.
- Bộ lọc CQL nay hỗ trợ hàm văn bản và số (như strLength, round), phép tính số học và điều kiện ngày (BEFORE, AFTER, DURING).
- Điều kiện NOT trong bộ lọc CQL nay trả về cả đối tượng có giá trị trống, giống GeoServer. Các bộ lọc này có thể trả về nhiều đối tượng hơn trước.
- Từ WFS 1.1.0 trở lên, bộ lọc CQL trên lớp EPSG:4326 đọc tọa độ theo thứ tự vĩ độ, kinh độ, giống GeoServer. Bộ lọc viết kinh độ trước cần đổi thứ tự.
- Bản đồ WMS có thể xoay (ANGLE) và cắt theo đa giác (CLIP), đồng thời đặt được thứ tự vẽ (SORTBY), số đối tượng và độ phân giải (dpi).
- Bản đồ WMS còn có ở dạng PNG8, GIF, TIFF, GeoTIFF, PDF và KMZ, cùng định dạng JPEG/PNG tự động chọn PNG khi bản đồ có vùng trong suốt.
- Yêu cầu WMS và WFS chấp nhận tên lớp không kèm không gian làm việc. Nếu nhiều không gian làm việc có cùng tên, lớp trong không gian mặc định được dùng.
- Khi cơ sở dữ liệu tạm ngừng, yêu cầu nhận lỗi tạm thời (HTTP 503) thay vì lỗi sai “không có lớp”. Danh sách lớp được giữ nguyên, và máy chủ khởi động khi thiếu cơ sở dữ liệu sẽ tự khôi phục các lớp khi cơ sở dữ liệu trả lời.
- Khi máy chủ WMS hoặc WFS bên ngoài ngừng hoạt động, yêu cầu nhận lỗi tạm thời (HTTP 503); các lớp của nó vẫn trong danh sách và tự khôi phục. Máy chủ không phản hồi không còn cản trở các thay đổi cấu hình khác.
