# 다음 판에서 달라진 것

<!-- 출시 도구가 다음 출시 때 아래 목록을 docs/releases/vX.Y.Z.md 의 "## 이번 판에서 달라진 것" 절로 옮기고 이 파일을 비운다.
     한 줄 = 쓰는 사람이 알아챌 변화 하나("- " 로 시작). **굵게** · `코드` 표시는 사이트에서 떼어 낸다.
     내부 호스트 · IP · 경로 · 계획 번호 · chore/docs/test 류는 적지 않는다(적어도 출시 도구가 뺀다). 비어 있으면 절을 넣지 않는다. -->


## 이번 판에서 달라진 것

- WFS 1.0·1.1에서 피처 추가·수정·삭제와 잠금 조회를 지원하고, 실패한 트랜잭션을 롤백합니다. WFS 1.1의 좌표 축 순서도 바로잡았습니다.

- 전역 WFS의 BASIC·TRANSACTIONAL·COMPLETE 설정을 저장·복구하고, 서비스 정보와 실제 편집 실행에 같은 수준을 적용합니다.

- 워크스페이스별 WMS·WFS·WCS 설정을 저장·복구하고, 재정의를 삭제하면 전역 설정으로 돌아가도록 지원합니다.

- 전역 WMS·WFS·WCS의 비활성 버전 설정을 저장·복구하고, 서비스 화면과 대시보드에 실제 협상 버전과 오류 상태를 표시합니다.

- OGC 작업의 누락·중복·알 수 없는 요청에 대한 오류 상태와 XML 응답 형식을 GeoServer 3.x 기준에 맞췄습니다.

- WMS·WFS·WCS·WMTS의 서비스 정보 버전 선택과 WCS 갱신 순서 응답을 GeoServer 3.x 기준에 맞췄습니다.

- WCS 2의 비어 있거나 대소문자가 잘못된 SERVICE를 거부하고, 권한 확인 뒤 표준 오류를 반환합니다.

- WMS·WFS·WCS 요청의 서비스·작업·버전 값에 붙은 공백을 처리하며 레이어 이름은 변경하지 않습니다.

- 서버 응답의 크기와 대기 시간을 제한하고, 큰 다운로드는 임시 파일로 처리합니다. 연결이 변경되면 이전 대상의 응답을 차단합니다.

- 로그인·복원·관리 요청의 본문을 읽는 동안 바이트 크기와 시간을 제한합니다. 권한 확인 전에 감사용 본문을 읽지 않으며, 큰 본문과 불완전한 JSON은 감사 기록에서 생략합니다.

- REST 도움말의 샘플을 해당 탭의 연결에서 실행하고, 보안 관리 API의 별칭·인코딩 경로에도 관리자 권한을 적용합니다.

- Linux tar.gz·AppImage에 Node.js 24.22.2를 포함하고, tar.gz 설치는 시스템 Node 대신 내장 런타임을 사용합니다.

- 카탈로그 공개 모드 HIDE·CHALLENGE·MIXED를 저장하고 관리 화면에서 변경할 수 있습니다. 목록·메타데이터 공개와 실제 데이터 접근 권한을 구분합니다.


## What's new [en]

- WFS 1.0 and 1.1 support feature insertion, updates, deletion and locked queries, with rollback on transaction failure. WFS 1.1 coordinate axis ordering is corrected.

- Global WFS BASIC, TRANSACTIONAL and COMPLETE settings now persist and restore, with consistent capability reporting and edit execution.

- Save and recover workspace WMS, WFS and WCS settings; deleting an override restores global settings.

- Global WMS, WFS and WCS disabled-version settings can be saved and recovered; service screens and the dashboard show negotiated versions and error states.

- Error status and XML responses for missing, duplicate and unknown OGC operation requests now follow GeoServer 3.x behavior.

- Service capabilities version selection for WMS, WFS, WCS and WMTS, and WCS update-sequence responses now follow GeoServer 3.x behavior.

- WCS 2 rejects empty or incorrectly cased SERVICE values and returns a standard error after authorization.

- WMS, WFS and WCS accept surrounding spaces in service, operation and version values without changing layer names.

- Server responses enforce size and time limits; large downloads use temporary files. Responses from an earlier target are blocked when the connection changes.

- Login, restore and management requests enforce byte and time limits while reading. Audit capture starts after authorization and omits oversized bodies and incomplete JSON.

- REST help samples use the connection bound to their tab; security administration aliases and encoded paths require administrator access.

- Linux tar.gz and AppImage payloads include Node.js 24.22.2; the tar.gz installer uses the bundled runtime instead of system Node.

- Catalog visibility mode: HIDE / CHALLENGE / MIXED. Hide unauthorized layers from listings and direct lookup. Hide layers from listings; require authentication or permission for direct requests. Expose listings and metadata; require authentication or permission for data requests.


## What's new [ja]

- WFS 1.0・1.1でフィーチャの追加・更新・削除とロック付き照会に対応し、トランザクション失敗時はロールバックします。WFS 1.1の座標軸順序も修正しました。

- グローバルWFSのBASIC・TRANSACTIONAL・COMPLETE設定を保存・復元し、機能情報と実際の編集処理に同じレベルを適用します。

- ワークスペースごとのWMS・WFS・WCS設定を保存・復元でき、上書き設定を削除すると全体設定に戻ります。

- グローバル WMS・WFS・WCS の無効バージョン設定を保存・復元し、サービス画面とダッシュボードに実際のネゴシエーション版とエラー状態を表示します。

- OGC 操作の欠落・重複・不明な要求に対するエラー状態と XML 応答形式を GeoServer 3.x に合わせました。

- WMS・WFS・WCS・WMTS のサービス情報のバージョン選択と WCS の更新シーケンス応答を GeoServer 3.x の動作に合わせました。

- WCS 2で空または大文字小文字が不正なSERVICEを拒否し、権限確認後に標準エラーを返します。

- WMS・WFS・WCSのサービス・操作・バージョン値の前後の空白を処理し、レイヤー名は変更しません。

- サーバー応答のサイズと待機時間を制限し、大きなダウンロードは一時ファイルで処理します。接続変更時は以前の対象からの応答を遮断します。

- ログイン・復元・管理リクエストの読み取り中にバイト数と時間を制限します。監査用本文は権限確認後に読み、大きな本文や不完全なJSONは記録から省略します。

- RESTヘルプのサンプルは対象タブの接続で実行し、セキュリティ管理APIの別名・エンコードされたパスにも管理者権限を適用します。

- Linux の tar.gz と AppImage に Node.js 24.22.2 を含め、tar.gz のインストールではシステムの Node ではなく内蔵ランタイムを使用します。

- カタログ公開モード: HIDE / CHALLENGE / MIXED. 権限のないレイヤーを一覧と直接参照から隠します。 一覧では隠し、直接リクエストには認証または権限を要求します。 一覧とメタデータを公開し、データの取得には認証または権限を要求します。


## What's new [zh]

- WFS 1.0 和 1.1 支持要素新增、修改、删除及加锁查询，事务失败时回滚，并修正了 WFS 1.1 的坐标轴顺序。

- 全局 WFS 的 BASIC、TRANSACTIONAL 和 COMPLETE 设置现可保存和恢复，并统一应用于功能信息与实际编辑操作。

- 支持保存和恢复工作区的 WMS、WFS 和 WCS 设置；删除覆盖设置后恢复使用全局设置。

- 支持保存和恢复全局 WMS、WFS、WCS 的禁用版本设置，并在服务页面和仪表板显示实际协商版本及错误状态。

- 缺失、重复及未知 OGC 操作请求的错误状态和 XML 响应格式现遵循 GeoServer 3.x 行为。

- WMS、WFS、WCS 和 WMTS 的服务能力版本选择及 WCS 更新序列响应现与 GeoServer 3.x 行为一致。

- WCS 2 拒绝空白或大小写错误的 SERVICE 值，并在权限检查后返回标准错误。

- WMS、WFS 和 WCS 可处理服务、操作及版本值前后的空格，图层名称保持不变。

- 限制服务器响应大小和等待时间，并使用临时文件处理大型下载。连接更改时阻止旧目标的响应。

- 登录、恢复和管理请求在读取过程中限制字节数及耗时。审计仅在权限确认后读取正文，并省略过大的正文与不完整的 JSON。

- REST 帮助示例使用所属标签页的连接；安全管理 API 的别名及编码路径同样需要管理员权限。

- Linux tar.gz 和 AppImage 包含 Node.js 24.22.2；tar.gz 安装程序使用内置运行时，不依赖系统 Node。

- 目录可见模式: HIDE / CHALLENGE / MIXED. 在列表和直接查询中隐藏无权限的图层。 在列表中隐藏图层，直接请求需要身份验证或权限。 公开列表和元数据，数据请求需要身份验证或权限。


## What's new [zh-hant]

- WFS 1.0 和 1.1 支援圖徵新增、修改、刪除及鎖定查詢，交易失敗時回復，並修正了 WFS 1.1 的座標軸順序。

- 全域 WFS 的 BASIC、TRANSACTIONAL 和 COMPLETE 設定現在可儲存與還原，並一致套用於功能資訊及實際編輯操作。

- 支援儲存與還原工作區的 WMS、WFS 與 WCS 設定；刪除覆寫設定後恢復使用全域設定。

- 支援儲存與復原全域 WMS、WFS、WCS 的停用版本設定，並在服務頁面與儀表板顯示實際協商版本及錯誤狀態。

- 缺漏、重複及未知 OGC 操作請求的錯誤狀態和 XML 回應格式現遵循 GeoServer 3.x 行為。

- WMS、WFS、WCS 和 WMTS 的服務能力版本選擇及 WCS 更新序列回應現與 GeoServer 3.x 行為一致。

- WCS 2 拒絕空白或大小寫錯誤的 SERVICE 值，並在權限檢查後傳回標準錯誤。

- WMS、WFS 與 WCS 可處理服務、操作及版本值前後的空白，圖層名稱保持不變。

- 限制伺服器回應大小與等待時間，並使用暫存檔處理大型下載。連線變更時阻擋舊目標的回應。

- 登入、還原及管理請求在讀取過程中限制位元組數與耗時。稽核僅在權限確認後讀取本文，並省略過大的本文與不完整的 JSON。

- REST 說明範例使用所屬分頁的連線；安全管理 API 的別名及編碼路徑同樣需要管理員權限。

- Linux tar.gz 和 AppImage 包含 Node.js 24.22.2；tar.gz 安裝程式使用內建執行環境，不依賴系統 Node。

- 目錄可見模式: HIDE / CHALLENGE / MIXED. 在清單和直接查詢中隱藏無權限的圖層。 在清單中隱藏圖層，直接請求需要驗證或權限。 公開清單和中繼資料，資料請求需要驗證或權限。


## What's new [de]

- WFS 1.0 und 1.1 unterstützen das Einfügen, Ändern und Löschen von Features sowie gesperrte Abfragen mit Rollback bei Transaktionsfehlern. Die Achsenreihenfolge in WFS 1.1 wurde korrigiert.

- Globale WFS-Einstellungen für BASIC, TRANSACTIONAL und COMPLETE werden gespeichert und wiederhergestellt; Funktionsanzeige und Bearbeitung verwenden dieselbe Stufe.

- WMS-, WFS- und WCS-Einstellungen pro Arbeitsbereich speichern und wiederherstellen; nach dem Löschen einer Überschreibung gelten wieder die globalen Einstellungen.

- Deaktivierte Versionen globaler WMS-, WFS- und WCS-Dienste lassen sich speichern und wiederherstellen; Dienstansichten und Dashboard zeigen ausgehandelte Versionen und Fehlerzustände.

- Fehlerstatus und XML-Antworten für fehlende, doppelte und unbekannte OGC-Operationsanfragen folgen jetzt GeoServer 3.x.

- Die Versionsauswahl der Dienstfähigkeiten für WMS, WFS, WCS und WMTS sowie die WCS-Antworten zur Aktualisierungssequenz folgen jetzt GeoServer 3.x.

- WCS 2 weist leere oder falsch geschriebene SERVICE-Werte zurück und gibt nach der Berechtigungsprüfung einen Standardfehler zurück.

- WMS, WFS und WCS akzeptieren umgebende Leerzeichen in Dienst-, Operations- und Versionswerten, ohne Layernamen zu ändern.

- Serverantworten haben Größen- und Zeitlimits; große Downloads nutzen temporäre Dateien. Bei Verbindungsänderungen werden Antworten des vorherigen Ziels blockiert.

- Anmeldung, Wiederherstellung und Verwaltung begrenzen Bytes und Lesezeit. Audit erfasst Inhalte erst nach der Berechtigungsprüfung und lässt zu große Inhalte sowie unvollständiges JSON aus.

- REST-Hilfebeispiele verwenden die Verbindung ihres Tabs; Aliase und kodierte Pfade der Sicherheitsverwaltung erfordern Administratorrechte.

- Linux-tar.gz und AppImage enthalten Node.js 24.22.2; die tar.gz-Installation verwendet die mitgelieferte Laufzeit statt des System-Node.

- Katalogsichtbarkeit: HIDE / CHALLENGE / MIXED. Nicht autorisierte Layer in Listen und beim direkten Zugriff ausblenden. Layer in Listen ausblenden; direkte Anfragen erfordern Anmeldung oder Berechtigung. Listen und Metadaten anzeigen; Datenanfragen erfordern Anmeldung oder Berechtigung.


## What's new [fr]

- WFS 1.0 et 1.1 permettent l’ajout, la modification et la suppression d’entités ainsi que les requêtes avec verrouillage, avec annulation en cas d’échec. L’ordre des axes WFS 1.1 est corrigé.

- Les paramètres WFS globaux BASIC, TRANSACTIONAL et COMPLETE sont conservés et restaurés, avec un niveau cohérent pour les capacités et les modifications.

- Enregistrez et restaurez les paramètres WMS, WFS et WCS par espace de travail ; supprimer une surcharge rétablit les paramètres globaux.

- Les versions désactivées des services globaux WMS, WFS et WCS peuvent être enregistrées et restaurées ; les écrans de service et le tableau de bord affichent les versions négociées et les erreurs.

- Les statuts d’erreur et réponses XML des requêtes OGC manquantes, dupliquées ou inconnues suivent désormais GeoServer 3.x.

- La sélection de version des capacités WMS, WFS, WCS et WMTS et les réponses de séquence de mise à jour WCS suivent désormais GeoServer 3.x.

- WCS 2 refuse les valeurs SERVICE vides ou de casse incorrecte et renvoie une erreur standard après le contrôle des droits.

- WMS, WFS et WCS acceptent les espaces entourant les valeurs de service, opération et version sans modifier les noms des couches.

- Les réponses du serveur sont limitées en taille et en durée ; les téléchargements volumineux utilisent des fichiers temporaires. Un changement de connexion bloque les réponses de la cible précédente.

- La connexion, la restauration et la gestion limitent les octets et le temps de lecture. La capture d’audit commence après autorisation et omet les contenus trop volumineux et le JSON incomplet.

- Les exemples REST utilisent la connexion de leur onglet ; les alias et chemins encodés de gestion de la sécurité nécessitent des droits administrateur.

- Les versions Linux tar.gz et AppImage incluent Node.js 24.22.2 ; l’installation tar.gz utilise ce moteur intégré plutôt que Node du système.

- Visibilité du catalogue: HIDE / CHALLENGE / MIXED. Masquer les couches non autorisées dans les listes et les accès directs. Masquer les couches des listes ; exiger une authentification ou une autorisation pour les accès directs. Afficher les listes et les métadonnées ; exiger une authentification ou une autorisation pour les données.


## What's new [es]

- WFS 1.0 y 1.1 admiten inserción, modificación y eliminación de entidades y consultas con bloqueo, con reversión si falla la transacción. Se corrige el orden de ejes de WFS 1.1.

- Las opciones globales WFS BASIC, TRANSACTIONAL y COMPLETE se guardan y restauran, con el mismo nivel en las capacidades y las operaciones de edición.

- Guarda y recupera la configuración WMS, WFS y WCS por espacio de trabajo; al eliminar una configuración específica se vuelve a la global.

- Las versiones deshabilitadas de los servicios globales WMS, WFS y WCS se guardan y recuperan; las pantallas y el panel muestran las versiones negociadas y los errores.

- Los estados de error y respuestas XML de solicitudes OGC ausentes, duplicadas o desconocidas siguen ahora GeoServer 3.x.

- La selección de versión de las capacidades WMS, WFS, WCS y WMTS y las respuestas de secuencia de actualización WCS siguen ahora GeoServer 3.x.

- WCS 2 rechaza valores SERVICE vacíos o con mayúsculas incorrectas y devuelve un error estándar tras comprobar los permisos.

- WMS, WFS y WCS aceptan espacios alrededor de los valores de servicio, operación y versión sin cambiar los nombres de capa.

- Las respuestas del servidor tienen límites de tamaño y tiempo; las descargas grandes usan archivos temporales. Al cambiar la conexión se bloquean las respuestas del destino anterior.

- El inicio de sesión, la restauración y la administración limitan los bytes y el tiempo de lectura. La auditoría comienza tras autorizar y omite cuerpos demasiado grandes y JSON incompleto.

- Los ejemplos de ayuda REST usan la conexión de su pestaña; los alias y las rutas codificadas de administración de seguridad requieren permisos de administrador.

- Los archivos Linux tar.gz y AppImage incluyen Node.js 24.22.2; el instalador tar.gz usa el entorno incluido en lugar del Node del sistema.

- Visibilidad del catálogo: HIDE / CHALLENGE / MIXED. Ocultar capas no autorizadas en listas y consultas directas. Ocultar capas en listas; exigir autenticación o permisos para solicitudes directas. Mostrar listas y metadatos; exigir autenticación o permisos para datos.


## What's new [it]

- WFS 1.0 e 1.1 supportano inserimento, modifica ed eliminazione delle feature e query con blocco, con rollback in caso di errore. Corretto anche l’ordine degli assi WFS 1.1.

- Le impostazioni WFS globali BASIC, TRANSACTIONAL e COMPLETE vengono salvate e ripristinate, applicando lo stesso livello alle funzionalità dichiarate e alle modifiche.

- Salva e ripristina le impostazioni WMS, WFS e WCS per area di lavoro; eliminando una personalizzazione si torna alle impostazioni globali.

- Le versioni disabilitate dei servizi globali WMS, WFS e WCS possono essere salvate e ripristinate; schermate e dashboard mostrano le versioni negoziate e gli errori.

- Gli stati di errore e le risposte XML per richieste OGC mancanti, duplicate o sconosciute ora seguono GeoServer 3.x.

- La selezione della versione delle funzionalità WMS, WFS, WCS e WMTS e le risposte alla sequenza di aggiornamento WCS ora seguono GeoServer 3.x.

- WCS 2 rifiuta valori SERVICE vuoti o con maiuscole errate e restituisce un errore standard dopo la verifica dei permessi.

- WMS, WFS e WCS accettano spazi attorno ai valori di servizio, operazione e versione senza modificare i nomi dei layer.

- Le risposte del server hanno limiti di dimensione e tempo; i download grandi usano file temporanei. Cambiare connessione blocca le risposte della destinazione precedente.

- Accesso, ripristino e gestione limitano byte e tempo di lettura. La registrazione di controllo inizia dopo l’autorizzazione e omette corpi troppo grandi e JSON incompleto.

- Gli esempi REST usano la connessione della propria scheda; alias e percorsi codificati di gestione della sicurezza richiedono diritti di amministratore.

- I pacchetti Linux tar.gz e AppImage includono Node.js 24.22.2; l’installazione tar.gz usa il runtime incluso invece del Node di sistema.

- Visibilità del catalogo: HIDE / CHALLENGE / MIXED. Nasconde i layer non autorizzati negli elenchi e nelle richieste dirette. Nasconde i layer negli elenchi; richiede autenticazione o permessi per le richieste dirette. Mostra elenchi e metadati; richiede autenticazione o permessi per i dati.


## What's new [pt]

- WFS 1.0 e 1.1 suportam inserção, alteração e exclusão de feições e consultas com bloqueio, com reversão em caso de falha. A ordem dos eixos WFS 1.1 foi corrigida.

- As definições WFS globais BASIC, TRANSACTIONAL e COMPLETE são guardadas e restauradas, com o mesmo nível nas capacidades e nas operações de edição.

- Guarde e recupere as definições WMS, WFS e WCS por espaço de trabalho; eliminar uma substituição repõe as definições globais.

- As versões desativadas dos serviços globais WMS, WFS e WCS podem ser guardadas e recuperadas; os ecrãs e o painel mostram as versões negociadas e os erros.

- Os estados de erro e respostas XML de pedidos OGC ausentes, duplicados ou desconhecidos agora seguem o GeoServer 3.x.

- A seleção de versão das capacidades WMS, WFS, WCS e WMTS e as respostas de sequência de atualização WCS agora seguem o GeoServer 3.x.

- O WCS 2 rejeita valores SERVICE vazios ou com capitalização incorreta e retorna um erro padrão após verificar as permissões.

- WMS, WFS e WCS aceitam espaços ao redor dos valores de serviço, operação e versão sem alterar os nomes das camadas.

- As respostas do servidor têm limites de tamanho e tempo; downloads grandes usam arquivos temporários. Alterar a conexão bloqueia respostas do destino anterior.

- Login, restauração e gerenciamento limitam bytes e tempo de leitura. A auditoria lê após a autorização e omite corpos muito grandes e JSON incompleto.

- Os exemplos da ajuda REST usam a conexão da própria aba; aliases e caminhos codificados de administração de segurança exigem acesso de administrador.

- Os pacotes Linux tar.gz e AppImage incluem Node.js 24.22.2; a instalação tar.gz usa o runtime incluído em vez do Node do sistema.

- Visibilidade do catálogo: HIDE / CHALLENGE / MIXED. Ocultar camadas não autorizadas nas listas e consultas diretas. Ocultar camadas nas listas; exigir autenticação ou permissão para pedidos diretos. Exibir listas e metadados; exigir autenticação ou permissão para dados.


## What's new [nl]

- WFS 1.0 en 1.1 ondersteunen het toevoegen, wijzigen en verwijderen van objecten en vergrendelde query’s, met terugdraaien bij transactiefouten. De asvolgorde van WFS 1.1 is gecorrigeerd.

- Globale WFS-instellingen voor BASIC, TRANSACTIONAL en COMPLETE worden opgeslagen en hersteld, met hetzelfde niveau voor capaciteiten en bewerkingen.

- Bewaar en herstel WMS-, WFS- en WCS-instellingen per werkruimte; na het verwijderen van een overschrijving gelden de globale instellingen weer.

- Uitgeschakelde versies van globale WMS-, WFS- en WCS-diensten kunnen worden opgeslagen en hersteld; schermen en dashboard tonen onderhandelde versies en fouten.

- Foutstatussen en XML-antwoorden voor ontbrekende, dubbele en onbekende OGC-aanvragen volgen nu GeoServer 3.x.

- De versiekeuze voor WMS-, WFS-, WCS- en WMTS-servicecapaciteiten en WCS-antwoorden op de updatereeks volgen nu GeoServer 3.x.

- WCS 2 weigert lege SERVICE-waarden of een onjuist hoofdlettergebruik en geeft na de rechtencontrole een standaardfout terug.

- WMS, WFS en WCS accepteren spaties rond service-, bewerkings- en versiewaarden zonder laagnamen te wijzigen.

- Serverantwoorden hebben grootte- en tijdslimieten; grote downloads gebruiken tijdelijke bestanden. Bij een verbindingswijziging worden antwoorden van het vorige doel geblokkeerd.

- Aanmelden, herstellen en beheren begrenzen bytes en leestijd. Auditregistratie leest pas na autorisatie en laat te grote inhoud en onvolledige JSON weg.

- REST-hulpvoorbeelden gebruiken de verbinding van hun tabblad; aliassen en gecodeerde paden voor beveiligingsbeheer vereisen beheerdersrechten.

- Linux tar.gz en AppImage bevatten Node.js 24.22.2; het tar.gz-installatieprogramma gebruikt de meegeleverde runtime in plaats van de systeemversie.

- Cataloguszichtbaarheid: HIDE / CHALLENGE / MIXED. Verberg onbevoegde lagen in lijsten en directe verzoeken. Verberg lagen in lijsten; vereis aanmelding of toestemming voor directe verzoeken. Toon lijsten en metadata; vereis aanmelding of toestemming voor gegevens.


## What's new [sv]

- WFS 1.0 och 1.1 stöder tillägg, ändring och borttagning av objekt samt låsta frågor, med återställning om transaktionen misslyckas. Axelordningen i WFS 1.1 har korrigerats.

- Globala WFS-inställningar för BASIC, TRANSACTIONAL och COMPLETE sparas och återställs med samma nivå för funktionsinformation och redigering.

- Spara och återställ WMS-, WFS- och WCS-inställningar per arbetsyta; när en åsidosättning tas bort används de globala inställningarna igen.

- Inaktiverade versioner för globala WMS-, WFS- och WCS-tjänster kan sparas och återställas; vyer och instrumentpanel visar förhandlade versioner och fel.

- Felstatus och XML-svar för saknade, dubbla och okända OGC-anrop följer nu GeoServer 3.x.

- Versionsval för WMS-, WFS-, WCS- och WMTS-tjänstfunktioner samt WCS-svar för uppdateringssekvenser följer nu GeoServer 3.x.

- WCS 2 avvisar tomma SERVICE-värden eller fel skiftläge och ger ett standardfel efter behörighetskontrollen.

- WMS, WFS och WCS accepterar omgivande blanksteg i tjänste-, åtgärds- och versionsvärden utan att ändra lagernamn.

- Serversvar har storleks- och tidsgränser; stora nedladdningar använder tillfälliga filer. När anslutningen ändras blockeras svar från det tidigare målet.

- Inloggning, återställning och administration begränsar byte och lästid. Granskningsloggen läser först efter behörighetskontroll och utelämnar stora innehåll och ofullständig JSON.

- REST-hjälpens exempel använder flikens anslutning; alias och kodade sökvägar för säkerhetsadministration kräver administratörsbehörighet.

- Linux tar.gz och AppImage innehåller Node.js 24.22.2; tar.gz-installationen använder den medföljande körmiljön i stället för systemets Node.

- Katalogens synlighet: HIDE / CHALLENGE / MIXED. Dölj obehöriga lager i listor och direktåtkomst. Dölj lager i listor; kräv autentisering eller behörighet för direkta anrop. Visa listor och metadata; kräv autentisering eller behörighet för data.


## What's new [da]

- WFS 1.0 og 1.1 understøtter tilføjelse, ændring og sletning af objekter samt låste forespørgsler, med tilbagerulning ved transaktionsfejl. Akserækkefølgen i WFS 1.1 er rettet.

- Globale WFS-indstillinger for BASIC, TRANSACTIONAL og COMPLETE gemmes og gendannes med samme niveau for funktionsoplysninger og redigering.

- Gem og gendan WMS-, WFS- og WCS-indstillinger pr. arbejdsområde; når en tilsidesættelse slettes, bruges de globale indstillinger igen.

- Deaktiverede versioner for globale WMS-, WFS- og WCS-tjenester kan gemmes og gendannes; visninger og dashboard viser forhandlede versioner og fejl.

- Fejlstatus og XML-svar for manglende, dobbelte og ukendte OGC-anmodninger følger nu GeoServer 3.x.

- Versionsvalg for WMS-, WFS-, WCS- og WMTS-tjenestefunktioner samt WCS-svar på opdateringssekvenser følger nu GeoServer 3.x.

- WCS 2 afviser tomme SERVICE-værdier eller forkert brug af store bogstaver og giver en standardfejl efter rettighedskontrollen.

- WMS, WFS og WCS accepterer mellemrum omkring tjeneste-, handlings- og versionsværdier uden at ændre lagnavne.

- Serversvar har størrelses- og tidsgrænser; store downloads bruger midlertidige filer. Ved ændring af forbindelsen blokeres svar fra det tidligere mål.

- Login, gendannelse og administration begrænser bytes og læsetid. Audit læser først efter adgangskontrol og udelader store indhold og ufuldstændig JSON.

- REST-hjælpens eksempler bruger fanens forbindelse; aliaser og kodede stier til sikkerhedsadministration kræver administratoradgang.

- Linux tar.gz og AppImage indeholder Node.js 24.22.2; tar.gz-installationen bruger den medfølgende runtime i stedet for systemets Node.

- Katalogets synlighed: HIDE / CHALLENGE / MIXED. Skjul lag uden adgang i lister og direkte opslag. Skjul lag i lister; kræv godkendelse eller tilladelse til direkte anmodninger. Vis lister og metadata; kræv godkendelse eller tilladelse til data.


## What's new [nb]

- WFS 1.0 og 1.1 støtter innsetting, endring og sletting av objekter samt låste spørringer, med tilbakerulling ved transaksjonsfeil. Akserekkefølgen i WFS 1.1 er rettet.

- Globale WFS-innstillinger for BASIC, TRANSACTIONAL og COMPLETE lagres og gjenopprettes med samme nivå for funksjonsinformasjon og redigering.

- Lagre og gjenopprett WMS-, WFS- og WCS-innstillinger per arbeidsområde; når en overstyring slettes, brukes de globale innstillingene igjen.

- Deaktiverte versjoner for globale WMS-, WFS- og WCS-tjenester kan lagres og gjenopprettes; visninger og dashbord viser fremforhandlede versjoner og feil.

- Feilstatus og XML-svar for manglende, doble og ukjente OGC-forespørsler følger nå GeoServer 3.x.

- Versjonsvalg for WMS-, WFS-, WCS- og WMTS-tjenestefunksjoner og WCS-svar på oppdateringssekvenser følger nå GeoServer 3.x.

- WCS 2 avviser tomme SERVICE-verdier eller feil bruk av store bokstaver og gir en standardfeil etter rettighetskontrollen.

- WMS, WFS og WCS godtar mellomrom rundt tjeneste-, operasjons- og versjonsverdier uten å endre lagnavn.

- Serversvar har størrelses- og tidsgrenser; store nedlastinger bruker midlertidige filer. Når tilkoblingen endres, blokkeres svar fra det forrige målet.

- Innlogging, gjenoppretting og administrasjon begrenser byte og lesetid. Revisjonsloggen leser først etter tilgangskontroll og utelater store innhold og ufullstendig JSON.

- REST-hjelpens eksempler bruker tilkoblingen til fanen; aliaser og kodede stier for sikkerhetsadministrasjon krever administratortilgang.

- Linux tar.gz og AppImage inneholder Node.js 24.22.2; tar.gz-installasjonen bruker den medfølgende kjøretiden i stedet for systemets Node.

- Katalogens synlighet: HIDE / CHALLENGE / MIXED. Skjul lag uten tilgang i lister og direkte oppslag. Skjul lag i lister; krev autentisering eller tillatelse for direkte forespørsler. Vis lister og metadata; krev autentisering eller tillatelse for data.


## What's new [fi]

- WFS 1.0 ja 1.1 tukevat kohteiden lisäämistä, muokkaamista ja poistamista sekä lukittuja kyselyjä. Epäonnistunut tapahtuma perutaan. WFS 1.1:n akselijärjestys on korjattu.

- Yleiset WFS-asetukset BASIC, TRANSACTIONAL ja COMPLETE tallennetaan ja palautetaan, ja sama taso koskee toimintotietoja ja muokkausta.

- Tallenna ja palauta työtilan WMS-, WFS- ja WCS-asetukset; ohituksen poistaminen palauttaa käyttöön yleiset asetukset.

- Globaalien WMS-, WFS- ja WCS-palvelujen käytöstä poistetut versiot voidaan tallentaa ja palauttaa; näkymät näyttävät neuvotellut versiot ja virheet.

- Puuttuvien, toistuvien ja tuntemattomien OGC-pyyntöjen virhetilat ja XML-vastaukset noudattavat nyt GeoServer 3.x:n toimintaa.

- WMS-, WFS-, WCS- ja WMTS-palvelukuvausten versiovalinta sekä WCS-päivityssekvenssien vastaukset noudattavat nyt GeoServer 3.x:n toimintaa.

- WCS 2 hylkää tyhjät tai kirjainkooltaan virheelliset SERVICE-arvot ja palauttaa vakiovirheen käyttöoikeustarkistuksen jälkeen.

- WMS, WFS ja WCS hyväksyvät palvelu-, toiminto- ja versioarvojen ympärillä olevat välilyönnit muuttamatta tasojen nimiä.

- Palvelinvastauksilla on koko- ja aikarajat; suuret lataukset käyttävät väliaikaistiedostoja. Yhteyden vaihtuessa edellisen kohteen vastaukset estetään.

- Kirjautuminen, palautus ja hallinta rajoittavat tavuja ja lukuaikaa. Tarkastusloki lukee sisällön vasta käyttöoikeuksien tarkistuksen jälkeen ja ohittaa liian suuren sisällön sekä keskeneräisen JSONin.

- REST-ohjeen esimerkit käyttävät välilehden yhteyttä; suojauksen hallinnan aliakset ja koodatut polut edellyttävät järjestelmänvalvojan oikeuksia.

- Linuxin tar.gz- ja AppImage-paketit sisältävät Node.js 24.22.2:n; tar.gz-asennus käyttää mukana toimitettua ajonaikaista ympäristöä järjestelmän Noden sijaan.

- Luettelon näkyvyys: HIDE / CHALLENGE / MIXED. Piilota luvattomat tasot luetteloista ja suorista hauista. Piilota tasot luetteloista; vaadi tunnistautuminen tai oikeus suoriin pyyntöihin. Näytä luettelot ja metatiedot; vaadi tunnistautuminen tai oikeus tietopyyntöihin.


## What's new [pl]

- WFS 1.0 i 1.1 obsługują dodawanie, zmianę i usuwanie obiektów oraz zapytania z blokadą, z wycofaniem przy błędzie transakcji. Poprawiono kolejność osi WFS 1.1.

- Globalne ustawienia WFS BASIC, TRANSACTIONAL i COMPLETE są zapisywane i przywracane, a ten sam poziom dotyczy deklarowanych możliwości i edycji.

- Zapisuj i przywracaj ustawienia WMS, WFS i WCS obszaru roboczego; usunięcie nadpisania przywraca ustawienia globalne.

- Ustawienia wyłączonych wersji globalnych usług WMS, WFS i WCS można zapisywać i przywracać; widoki i pulpit pokazują wynegocjowane wersje i błędy.

- Statusy błędów i odpowiedzi XML dla brakujących, zduplikowanych i nieznanych żądań OGC są teraz zgodne z GeoServer 3.x.

- Wybór wersji możliwości usług WMS, WFS, WCS i WMTS oraz odpowiedzi sekwencji aktualizacji WCS są teraz zgodne z GeoServer 3.x.

- WCS 2 odrzuca puste wartości SERVICE lub nieprawidłową wielkość liter i zwraca standardowy błąd po sprawdzeniu uprawnień.

- WMS, WFS i WCS akceptują spacje wokół wartości usługi, operacji i wersji bez zmiany nazw warstw.

- Odpowiedzi serwera mają limity rozmiaru i czasu; duże pliki są pobierane z użyciem plików tymczasowych. Zmiana połączenia blokuje odpowiedzi poprzedniego celu.

- Logowanie, przywracanie i zarządzanie ograniczają liczbę bajtów i czas odczytu. Audyt odczytuje treść dopiero po autoryzacji, pomijając zbyt duże dane i niekompletny JSON.

- Przykłady pomocy REST używają połączenia swojej karty; aliasy i kodowane ścieżki zarządzania zabezpieczeniami wymagają uprawnień administratora.

- Pakiety Linux tar.gz i AppImage zawierają Node.js 24.22.2; instalator tar.gz używa dołączonego środowiska zamiast systemowego Node.

- Widoczność katalogu: HIDE / CHALLENGE / MIXED. Ukrywaj niedostępne warstwy na listach i w bezpośrednich zapytaniach. Ukrywaj warstwy na listach; wymagaj uwierzytelnienia lub uprawnień przy bezpośrednich żądaniach. Udostępniaj listy i metadane; wymagaj uwierzytelnienia lub uprawnień przy żądaniach danych.


## What's new [cs]

- WFS 1.0 a 1.1 podporují vkládání, úpravy a mazání prvků i dotazy se zámkem a vrácení změn při selhání transakce. Opraveno je pořadí os WFS 1.1.

- Globální nastavení WFS BASIC, TRANSACTIONAL a COMPLETE se ukládají a obnovují a stejná úroveň platí pro informace o funkcích i úpravy.

- Ukládejte a obnovujte nastavení WMS, WFS a WCS pracovního prostoru; odstranění přepsání obnoví globální nastavení.

- Nastavení zakázaných verzí globálních služeb WMS, WFS a WCS lze ukládat a obnovovat; obrazovky a přehled zobrazují vyjednané verze a chyby.

- Chybové stavy a odpovědi XML pro chybějící, duplicitní a neznámé požadavky OGC nyní odpovídají GeoServer 3.x.

- Výběr verze schopností služeb WMS, WFS, WCS a WMTS a odpovědi na aktualizační sekvence WCS nyní odpovídají GeoServer 3.x.

- WCS 2 odmítá prázdné hodnoty SERVICE či nesprávnou velikost písmen a po kontrole oprávnění vrací standardní chybu.

- WMS, WFS a WCS přijímají mezery kolem hodnot služby, operace a verze, aniž by měnily názvy vrstev.

- Odpovědi serveru mají omezenou velikost a dobu čekání; velká stahování používají dočasné soubory. Změna připojení blokuje odpovědi předchozího cíle.

- Přihlášení, obnova a správa omezují při čtení počet bajtů i čas. Audit čte tělo až po ověření oprávnění a vynechává příliš velká těla a neúplný JSON.

- Ukázky v nápovědě REST používají připojení své karty; aliasy a kódované cesty správy zabezpečení vyžadují správce.

- Balíčky Linux tar.gz a AppImage obsahují Node.js 24.22.2; instalace tar.gz používá přibalené prostředí místo systémového Node.

- Viditelnost katalogu: HIDE / CHALLENGE / MIXED. Skrýt nepřístupné vrstvy v seznamech i při přímém přístupu. Skrýt vrstvy v seznamech; přímé požadavky vyžadují ověření nebo oprávnění. Zobrazit seznamy a metadata; požadavky na data vyžadují ověření nebo oprávnění.


## What's new [hu]

- A WFS 1.0 és 1.1 támogatja az elemek beszúrását, módosítását és törlését, valamint a zárolt lekérdezéseket, tranzakciós hiba esetén visszaállítással. Javítottuk a WFS 1.1 tengelysorrendjét.

- A globális WFS BASIC, TRANSACTIONAL és COMPLETE beállításai menthetők és visszaállíthatók; a képességek és a szerkesztés azonos szintet használnak.

- Mentse és állítsa vissza a munkaterület WMS-, WFS- és WCS-beállításait; a felülírás törlése visszaállítja a globális beállításokat.

- A globális WMS, WFS és WCS szolgáltatások letiltott verziói menthetők és visszaállíthatók; a nézetek a kiválasztott verziókat és hibákat mutatják.

- A hiányzó, ismétlődő és ismeretlen OGC-kérések hibakódjai és XML-válaszai most a GeoServer 3.x működését követik.

- A WMS, WFS, WCS és WMTS szolgáltatásképességek verzióválasztása és a WCS frissítési sorrendre adott válaszai most a GeoServer 3.x működését követik.

- A WCS 2 elutasítja az üres vagy hibás kis- és nagybetűzésű SERVICE-értékeket, és a jogosultság ellenőrzése után szabványos hibát ad.

- A WMS, WFS és WCS elfogadja a szolgáltatás-, művelet- és verzióértékek körüli szóközöket a rétegnevek módosítása nélkül.

- A szerverválaszok mérete és várakozási ideje korlátozott; a nagy letöltések ideiglenes fájlokat használnak. A kapcsolat változása blokkolja az előző cél válaszait.

- A bejelentkezés, visszaállítás és felügyelet korlátozza a bájtokat és az olvasási időt. A naplózás csak jogosultságvizsgálat után olvas, és kihagyja a túl nagy tartalmat és a hiányos JSON-t.

- A REST-súgó példái a laphoz kötött kapcsolatot használják; a biztonsági felügyelet álnevei és kódolt útvonalai rendszergazdai jogot igényelnek.

- A Linux tar.gz és AppImage tartalmazza a Node.js 24.22.2-t; a tar.gz telepítő a mellékelt futtatókörnyezetet használja a rendszer Node-ja helyett.

- Katalógus láthatósága: HIDE / CHALLENGE / MIXED. Az engedély nélküli rétegek elrejtése a listákból és a közvetlen lekérdezésekből. Rétegek elrejtése a listákból; közvetlen kérésekhez hitelesítés vagy jogosultság szükséges. Listák és metaadatok megjelenítése; adatkérésekhez hitelesítés vagy jogosultság szükséges.


## What's new [ro]

- WFS 1.0 și 1.1 acceptă adăugarea, modificarea și ștergerea obiectelor și interogări cu blocare, cu anulare la eșecul tranzacției. Ordinea axelor WFS 1.1 a fost corectată.

- Setările WFS globale BASIC, TRANSACTIONAL și COMPLETE sunt salvate și restaurate, cu același nivel pentru capabilități și editare.

- Salvați și restaurați setările WMS, WFS și WCS ale spațiului de lucru; ștergerea unei suprascrieri reactivează setările globale.

- Versiunile dezactivate ale serviciilor globale WMS, WFS și WCS pot fi salvate și recuperate; ecranele și tabloul de bord arată versiunile negociate și erorile.

- Stările de eroare și răspunsurile XML pentru cereri OGC lipsă, duplicate sau necunoscute urmează acum GeoServer 3.x.

- Selectarea versiunii capabilităților WMS, WFS, WCS și WMTS și răspunsurile secvenței de actualizare WCS urmează acum GeoServer 3.x.

- WCS 2 respinge valorile SERVICE goale sau cu majuscule incorecte și returnează o eroare standard după verificarea permisiunilor.

- WMS, WFS și WCS acceptă spații în jurul valorilor de serviciu, operație și versiune fără a modifica numele straturilor.

- Răspunsurile serverului au limite de dimensiune și timp; descărcările mari folosesc fișiere temporare. Schimbarea conexiunii blochează răspunsurile destinației anterioare.

- Autentificarea, restaurarea și administrarea limitează octeții și timpul de citire. Auditul citește după autorizare și omite corpurile prea mari și JSON incomplet.

- Exemplele din ajutorul REST folosesc conexiunea filei; aliasurile și căile codificate de administrare a securității necesită drepturi de administrator.

- Pachetele Linux tar.gz și AppImage includ Node.js 24.22.2; instalarea tar.gz folosește mediul inclus în locul Node din sistem.

- Vizibilitatea catalogului: HIDE / CHALLENGE / MIXED. Ascunde straturile neautorizate din liste și din accesul direct. Ascunde straturile din liste; solicită autentificare sau permisiune pentru acces direct. Afișează liste și metadate; solicită autentificare sau permisiune pentru date.


## What's new [el]

- Τα WFS 1.0 και 1.1 υποστηρίζουν εισαγωγή, αλλαγή και διαγραφή στοιχείων και ερωτήματα με κλείδωμα, με αναίρεση σε αποτυχία συναλλαγής. Διορθώθηκε η σειρά αξόνων WFS 1.1.

- Οι καθολικές ρυθμίσεις WFS BASIC, TRANSACTIONAL και COMPLETE αποθηκεύονται και επαναφέρονται, με το ίδιο επίπεδο στις δυνατότητες και την επεξεργασία.

- Αποθηκεύστε και επαναφέρετε τις ρυθμίσεις WMS, WFS και WCS ανά χώρο εργασίας· η διαγραφή μιας παράκαμψης επαναφέρει τις καθολικές ρυθμίσεις.

- Οι απενεργοποιημένες εκδόσεις των καθολικών WMS, WFS και WCS αποθηκεύονται και επαναφέρονται· οι οθόνες εμφανίζουν τις συμφωνημένες εκδόσεις και τα σφάλματα.

- Οι καταστάσεις σφάλματος και οι αποκρίσεις XML για ελλιπή, διπλά και άγνωστα αιτήματα OGC ακολουθούν πλέον το GeoServer 3.x.

- Η επιλογή έκδοσης δυνατοτήτων WMS, WFS, WCS και WMTS και οι απαντήσεις ακολουθίας ενημέρωσης WCS ακολουθούν πλέον το GeoServer 3.x.

- Το WCS 2 απορρίπτει κενές τιμές SERVICE ή λανθασμένη χρήση πεζών και κεφαλαίων και επιστρέφει τυπικό σφάλμα μετά τον έλεγχο δικαιωμάτων.

- Τα WMS, WFS και WCS δέχονται κενά γύρω από τις τιμές υπηρεσίας, λειτουργίας και έκδοσης χωρίς να αλλάζουν τα ονόματα επιπέδων.

- Οι αποκρίσεις διακομιστή έχουν όρια μεγέθους και χρόνου· οι μεγάλες λήψεις χρησιμοποιούν προσωρινά αρχεία. Η αλλαγή σύνδεσης αποκλείει αποκρίσεις του προηγούμενου προορισμού.

- Η σύνδεση, επαναφορά και διαχείριση περιορίζουν τα byte και τον χρόνο ανάγνωσης. Η καταγραφή ελέγχου ξεκινά μετά την εξουσιοδότηση και παραλείπει μεγάλα σώματα και ελλιπές JSON.

- Τα παραδείγματα REST χρησιμοποιούν τη σύνδεση της καρτέλας τους· τα ψευδώνυμα και οι κωδικοποιημένες διαδρομές διαχείρισης ασφάλειας απαιτούν διαχειριστή.

- Τα Linux tar.gz και AppImage περιλαμβάνουν Node.js 24.22.2· η εγκατάσταση tar.gz χρησιμοποιεί το ενσωματωμένο περιβάλλον αντί του Node του συστήματος.

- Ορατότητα καταλόγου: HIDE / CHALLENGE / MIXED. Απόκρυψη μη εξουσιοδοτημένων επιπέδων από λίστες και άμεση πρόσβαση. Απόκρυψη επιπέδων από λίστες· απαιτείται έλεγχος ταυτότητας ή άδεια για άμεσα αιτήματα. Εμφάνιση λιστών και μεταδεδομένων· απαιτείται έλεγχος ταυτότητας ή άδεια για δεδομένα.


## What's new [ru]

- WFS 1.0 и 1.1 поддерживают добавление, изменение и удаление объектов и запросы с блокировкой с откатом при сбое транзакции. Исправлен порядок осей WFS 1.1.

- Глобальные настройки WFS BASIC, TRANSACTIONAL и COMPLETE сохраняются и восстанавливаются; сведения о возможностях и редактирование используют один уровень.

- Сохраняйте и восстанавливайте настройки WMS, WFS и WCS рабочего пространства; удаление переопределения возвращает глобальные настройки.

- Настройки отключённых версий глобальных служб WMS, WFS и WCS сохраняются и восстанавливаются; экраны и панель показывают согласованные версии и ошибки.

- Статусы ошибок и XML-ответы для отсутствующих, повторяющихся и неизвестных запросов OGC приведены к поведению GeoServer 3.x.

- Выбор версии возможностей служб WMS, WFS, WCS и WMTS и ответы WCS на последовательность обновления приведены к поведению GeoServer 3.x.

- WCS 2 отклоняет пустые значения SERVICE и неверный регистр, возвращая стандартную ошибку после проверки прав.

- WMS, WFS и WCS принимают пробелы вокруг значений сервиса, операции и версии, не изменяя имена слоёв.

- Ответы сервера ограничены по размеру и времени; большие загрузки используют временные файлы. При изменении подключения ответы предыдущей цели блокируются.

- Вход, восстановление и управление ограничивают байты и время чтения. Аудит читает тело после проверки прав и пропускает слишком большие данные и неполный JSON.

- Примеры справки REST используют подключение своей вкладки; псевдонимы и кодированные пути управления безопасностью требуют прав администратора.

- Пакеты Linux tar.gz и AppImage включают Node.js 24.22.2; установщик tar.gz использует встроенную среду вместо системного Node.

- Видимость каталога: HIDE / CHALLENGE / MIXED. Скрывать недоступные слои в списках и при прямом обращении. Скрывать слои в списках; прямые запросы требуют аутентификации или разрешения. Показывать списки и метаданные; запросы данных требуют аутентификации или разрешения.


## What's new [uk]

- WFS 1.0 і 1.1 підтримують додавання, зміну та видалення об’єктів і запити з блокуванням із відкатом у разі збою транзакції. Виправлено порядок осей WFS 1.1.

- Глобальні налаштування WFS BASIC, TRANSACTIONAL і COMPLETE зберігаються та відновлюються; відомості про можливості й редагування використовують один рівень.

- Зберігайте й відновлюйте налаштування WMS, WFS і WCS робочого простору; видалення перевизначення повертає глобальні налаштування.

- Налаштування вимкнених версій глобальних служб WMS, WFS і WCS зберігаються та відновлюються; екрани й панель показують узгоджені версії та помилки.

- Статуси помилок і XML-відповіді для відсутніх, повторюваних і невідомих запитів OGC узгоджено з GeoServer 3.x.

- Вибір версії можливостей служб WMS, WFS, WCS і WMTS та відповіді WCS на послідовність оновлення узгоджено з GeoServer 3.x.

- WCS 2 відхиляє порожні значення SERVICE та неправильний регістр, повертаючи стандартну помилку після перевірки прав.

- WMS, WFS і WCS приймають пробіли навколо значень служби, операції та версії, не змінюючи назв шарів.

- Відповіді сервера обмежені за розміром і часом; великі завантаження використовують тимчасові файли. Зміна підключення блокує відповіді попередньої цілі.

- Вхід, відновлення та керування обмежують байти й час читання. Аудит читає тіло після перевірки прав і пропускає завеликі дані та неповний JSON.

- Приклади довідки REST використовують підключення своєї вкладки; псевдоніми й кодовані шляхи керування безпекою потребують прав адміністратора.

- Пакунки Linux tar.gz та AppImage містять Node.js 24.22.2; інсталятор tar.gz використовує вбудоване середовище замість системного Node.

- Видимість каталогу: HIDE / CHALLENGE / MIXED. Приховувати недоступні шари у списках і за прямого звернення. Приховувати шари у списках; прямі запити потребують автентифікації або дозволу. Показувати списки й метадані; запити даних потребують автентифікації або дозволу.


## What's new [tr]

- WFS 1.0 ve 1.1; nesne ekleme, güncelleme, silme ve kilitli sorguları, işlem hatasında geri alma ile destekler. WFS 1.1 eksen sırası düzeltildi.

- Genel WFS BASIC, TRANSACTIONAL ve COMPLETE ayarları kaydedilip geri yüklenir; yetenek bilgileri ve düzenleme işlemleri aynı düzeyi kullanır.

- Çalışma alanına özel WMS, WFS ve WCS ayarlarını kaydedin ve geri yükleyin; geçersiz kılmayı silmek genel ayarlara döndürür.

- Genel WMS, WFS ve WCS hizmetlerinin devre dışı sürümleri kaydedilip geri yüklenebilir; ekranlar ve pano anlaşmalı sürümleri ve hataları gösterir.

- Eksik, yinelenen ve bilinmeyen OGC isteklerinin hata durumları ve XML yanıtları artık GeoServer 3.x davranışını izler.

- WMS, WFS, WCS ve WMTS hizmet yeteneklerinin sürüm seçimi ve WCS güncelleme sırası yanıtları artık GeoServer 3.x davranışını izler.

- WCS 2, boş veya harf büyüklüğü yanlış SERVICE değerlerini reddeder ve yetki kontrolünden sonra standart hata döndürür.

- WMS, WFS ve WCS, katman adlarını değiştirmeden hizmet, işlem ve sürüm değerlerinin çevresindeki boşlukları kabul eder.

- Sunucu yanıtlarına boyut ve süre sınırları uygulanır; büyük indirmeler geçici dosyalar kullanır. Bağlantı değiştiğinde önceki hedefin yanıtları engellenir.

- Oturum açma, geri yükleme ve yönetim istekleri bayt ve okuma süresini sınırlar. Denetim kaydı yetkilendirmeden sonra okur; büyük gövdeleri ve eksik JSON verilerini atlar.

- REST yardım örnekleri kendi sekmelerinin bağlantısını kullanır; güvenlik yönetimi takma adları ve kodlanmış yollar yönetici erişimi gerektirir.

- Linux tar.gz ve AppImage, Node.js 24.22.2 içerir; tar.gz kurulumu sistemdeki Node yerine paketle gelen çalışma ortamını kullanır.

- Katalog görünürlüğü: HIDE / CHALLENGE / MIXED. Yetkisiz katmanları listelerde ve doğrudan sorgularda gizler. Katmanları listelerde gizler; doğrudan isteklerde kimlik doğrulama veya izin gerektirir. Listeleri ve meta verileri gösterir; veri isteklerinde kimlik doğrulama veya izin gerektirir.


## What's new [id]

- WFS 1.0 dan 1.1 mendukung penambahan, perubahan, penghapusan fitur dan kueri dengan penguncian, serta pembatalan perubahan saat transaksi gagal. Urutan sumbu WFS 1.1 diperbaiki.

- Pengaturan WFS global BASIC, TRANSACTIONAL, dan COMPLETE kini disimpan dan dipulihkan, dengan tingkat yang sama untuk informasi kemampuan dan operasi penyuntingan.

- Simpan dan pulihkan pengaturan WMS, WFS, dan WCS ruang kerja; menghapus pengaturan khusus akan kembali ke pengaturan global.

- Versi nonaktif layanan global WMS, WFS, dan WCS dapat disimpan dan dipulihkan; layar layanan dan dasbor menampilkan versi hasil negosiasi serta kesalahan.

- Status kesalahan dan respons XML untuk permintaan OGC yang hilang, duplikat, atau tidak dikenal kini mengikuti GeoServer 3.x.

- Pemilihan versi kapabilitas layanan WMS, WFS, WCS, dan WMTS serta respons urutan pembaruan WCS kini mengikuti perilaku GeoServer 3.x.

- WCS 2 menolak nilai SERVICE kosong atau dengan huruf besar-kecil yang salah dan mengembalikan galat standar setelah pemeriksaan izin.

- WMS, WFS, dan WCS menerima spasi di sekitar nilai layanan, operasi, dan versi tanpa mengubah nama lapisan.

- Respons server dibatasi ukuran dan waktunya; unduhan besar menggunakan berkas sementara. Perubahan koneksi memblokir respons dari target sebelumnya.

- Login, pemulihan, dan pengelolaan membatasi byte serta waktu baca. Audit membaca setelah otorisasi dan mengabaikan isi terlalu besar atau JSON tidak lengkap.

- Contoh bantuan REST memakai koneksi tab terkait; alias dan jalur tersandi administrasi keamanan memerlukan akses administrator.

- Paket Linux tar.gz dan AppImage menyertakan Node.js 24.22.2; penginstal tar.gz memakai runtime bawaan, bukan Node sistem.

- Visibilitas katalog: HIDE / CHALLENGE / MIXED. Sembunyikan layer tanpa izin dari daftar dan akses langsung. Sembunyikan layer dari daftar; akses langsung memerlukan autentikasi atau izin. Tampilkan daftar dan metadata; permintaan data memerlukan autentikasi atau izin.


## What's new [vi]

- WFS 1.0 và 1.1 hỗ trợ thêm, sửa, xóa đối tượng và truy vấn có khóa, đồng thời hoàn tác khi giao dịch thất bại. Thứ tự trục tọa độ WFS 1.1 đã được sửa.

- Các thiết lập WFS toàn cục BASIC, TRANSACTIONAL và COMPLETE được lưu và khôi phục, áp dụng cùng mức cho thông tin khả năng và thao tác chỉnh sửa.

- Lưu và khôi phục cài đặt WMS, WFS và WCS theo không gian làm việc; xóa cấu hình ghi đè sẽ khôi phục cài đặt toàn cục.

- Có thể lưu và khôi phục phiên bản bị vô hiệu hóa của dịch vụ WMS, WFS, WCS toàn cục; màn hình và bảng điều khiển hiển thị phiên bản đã thương lượng cùng lỗi.

- Trạng thái lỗi và phản hồi XML cho yêu cầu OGC thiếu, trùng lặp hoặc không xác định hiện tuân theo GeoServer 3.x.

- Việc chọn phiên bản khả năng dịch vụ WMS, WFS, WCS và WMTS cùng phản hồi chuỗi cập nhật WCS hiện tuân theo GeoServer 3.x.

- WCS 2 từ chối giá trị SERVICE trống hoặc sai chữ hoa, chữ thường và trả về lỗi chuẩn sau khi kiểm tra quyền.

- WMS, WFS và WCS chấp nhận khoảng trắng quanh giá trị dịch vụ, thao tác và phiên bản mà không thay đổi tên lớp.

- Phản hồi máy chủ có giới hạn kích thước và thời gian; bản tải xuống lớn dùng tệp tạm. Khi kết nối thay đổi, phản hồi từ đích trước đó sẽ bị chặn.

- Đăng nhập, khôi phục và quản lý giới hạn số byte và thời gian đọc. Nhật ký kiểm toán chỉ đọc sau khi cấp quyền và bỏ qua nội dung quá lớn hoặc JSON chưa hoàn chỉnh.

- Mẫu trợ giúp REST dùng kết nối của tab tương ứng; bí danh và đường dẫn mã hóa của quản trị bảo mật yêu cầu quyền quản trị viên.

- Gói Linux tar.gz và AppImage bao gồm Node.js 24.22.2; trình cài đặt tar.gz dùng môi trường đi kèm thay cho Node của hệ thống.

- Chế độ hiển thị danh mục: HIDE / CHALLENGE / MIXED. Ẩn các lớp không được phép khỏi danh sách và truy vấn trực tiếp. Ẩn lớp khỏi danh sách; yêu cầu xác thực hoặc quyền cho truy cập trực tiếp. Hiển thị danh sách và siêu dữ liệu; yêu cầu xác thực hoặc quyền cho dữ liệu.
