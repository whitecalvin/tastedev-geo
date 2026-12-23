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
