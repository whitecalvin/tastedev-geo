# 다음 판에서 달라진 것

<!-- 출시 도구가 다음 출시 때 아래 목록을 docs/releases/vX.Y.Z.md 의 "## 이번 판에서 달라진 것" 절로 옮기고 이 파일을 비운다.
     한 줄 = 쓰는 사람이 알아챌 변화 하나("- " 로 시작). **굵게** · `코드` 표시는 사이트에서 떼어 낸다.
     내부 호스트 · IP · 경로 · 계획 번호 · chore/docs/test 류는 적지 않는다(적어도 출시 도구가 뺀다). 비어 있으면 절을 넣지 않는다. -->

## 이번 판에서 달라진 것

- DB별 편집 복구와 초안 보존, TIFF 원본 창 읽기, COG 공개 URL·환경변수 인증 참조 설정을 지원합니다.

- 실제 행이 없는 Shapefile FIX 잔존 항목을 직접 조회하면 빈 성공 대신 GeoServer와 같은 WFS 버전별 오류를 반환하도록 수정했습니다.

- Shapefile 저장 시 XY 파일에서는 Z를 제외하고, XYZ 파일에 Z가 없으면 0으로 저장하도록 GeoServer와 좌표 차원 변환을 맞췄습니다.

- Admin에서 Shapefile 편집 준비와 쓰기 허용을 따로 설정하고, 문자셋·시간대도 함께 관리할 수 있습니다.

- Shapefile의 CP1252·EUC-KR 필드명을 스키마 조회와 편집 저장에서 같은 문자셋으로 해석하도록 수정했습니다.

- GeoServer에서 편집한 Shapefile의 .fix 식별자 인덱스를 반영해 삭제·추가 후 FID 조회가 올바른 행을 반환하도록 수정했습니다. 인덱스 변경 시 이전 캐시를 거부합니다.

- WAL 모드 GeoPackage의 편집 저장을 지원합니다. DB와 WAL에 기록된 커밋 상태를 함께 확인해 롤백·재시작 시 피처와 저장 결과를 일관되게 보존합니다.

- GeoPackage 피처를 추가하거나 수정할 때 Z 좌표를 보존합니다. 열의 Z 필수·선택·금지 설정을 적용하며 잘못된 차원의 저장은 롤백합니다.

- GeoPackage 저장 중 강제 종료 뒤 남은 저널 때문에 편집 저장소가 활성화되지 않는 문제를 수정했습니다. 비공개 사본에서 마지막 커밋과 복구 세대를 검증한 준비 파일만 복구하며, 읽기 전용·미준비·다른 세대의 원본은 변경하지 않습니다.

- GeoPackage에 운영자 복구 유지보수·세대 전환·명세 검증을 추가했습니다. 데이터·저장 결과·구조가 외부 기준과 다르면 쓰기 재개를 차단하며, 이전 준비 형식은 명시적 준비 동작에서만 이전합니다.

- 운영자 전용 API로 등록된 GeoPackage를 편집 준비할 수 있습니다. 현재 설정 버전과 복구 세대를 확인하며, 준비만으로 쓰기를 허용하거나 기존 복구 정보를 덮어쓰지 않습니다.

- Admin에서 GeoPackage의 피처 편집 허용 설정을 켜거나 끌 수 있습니다. 준비되지 않거나 복구 세대가 다른 파일의 쓰기는 차단합니다.

- WFS 1.1·2.0의 GeoServer 호환 GML에서 이름 속성의 네임스페이스·순서·스키마 상속을 수정하고 Admin의 편집 필드와 기본키 보호 정보를 유지합니다.

- GeoServer 호환 GML의 보조 유니코드 문자 생략 동작을 기준 서버와 맞췄습니다. JSON과 원본 값은 보존합니다.

- Admin에서 Shapefile 문자셋·시간대를 지정하고 기존 저장소의 설정을 변경하거나 초기화할 수 있습니다.

- Shapefile의 명시 문자셋 우선 적용과 Latin-1 문자 처리를 바로잡고, 큰 정수를 정렬할 때의 정밀도를 보존합니다.

- 지원하지 않는 새 상태 형식을 읽을 때 예전 백업으로 자동 대체하지 않아 설정이 유실되는 것을 방지합니다.

- GeoServer 호환 WFS JSON 응답의 문자열 "null" 표기를 기준 서버와 맞췄습니다.

- GeoPackage의 작은 정수 열 자료형을 바로잡고, 큰 정수와 피처 ID의 64비트 정밀도를 유지합니다.

- WFS 스키마의 Shapefile 열 순서와 GeoPackage 도형 형식 표시를 수정했습니다.

- Shapefile 정수 열의 자료형과 큰 정수 조회를 바로잡아 값이 반올림되거나 응답이 끊기던 문제를 수정했습니다. WFS 1.0 정수 스키마와 WFS 2.0 빈 속성 출력도 GeoServer 동작에 맞췄습니다.

- 메모리 색인 한도를 넘는 Shapefile에서 첫 페이지·FID 조회가 실패하던 문제를 수정하고, WFS 1.1 건수 조회에 시작 위치와 반환 한도를 반영했습니다.

- 속성표가 비어 있는 도형 전용 Shapefile을 불러오거나 조회하지 못하는 문제를 수정했습니다.

- WFS 조회에서 함께 사용할 수 없는 검색 조건을 명확히 거부하고 GeoServer와 같은 오류를 반환하도록 수정했습니다. 공간·속성 조건을 결합할 때는 하나의 CQL/XML 필터를 사용합니다.

- Shapefile WFS의 총건수·hits·그룹 페이지 정보를 GeoServer 기준으로 맞췄습니다. 물리 건수와 실제 반환 행을 구분하고 JSON 건수 정보도 일관되게 표시합니다.

- WFS CQL BBOX 필터에서 CRS를 생략하거나 URN으로 지정했을 때 좌표 축이 잘못 해석되던 문제를 수정했습니다.

- Shapefile 조회 시 일부 도형에 다른 도형의 속성 정보가 표시되는 문제를 수정했습니다.

- Shapefile 레이어의 문자·숫자 정렬을 필터·페이지 이동·속성 선택과 함께 지원합니다. 이전 페이지의 행 겹침과 잘못된 정렬 필드의 오류 처리를 수정했습니다.

- 같은 PostGIS 연결의 여러 스키마를 함께 사용할 때 피처 저장이 잘못 차단되던 문제를 수정했습니다. 동명 테이블과 기본키 표시 설정을 구분하고 재시도 시 원래 복구 키를 유지합니다.

- 여러 저장소가 연결된 환경에서 선택한 레이어의 저장 준비와 결과 조회가 잘못 차단되던 문제를 수정했습니다.

- WFS 1.0·1.1 삽입의 fid 속성과 점이 포함된 레이어 이름의 기존 복합키 ID 처리를 수정했습니다.

- PostGIS 기본키 열 이름에 한글 등 Unicode 문자를 사용할 수 있도록 지원을 추가했습니다.

- 전역 레이어 REST 경로에서도 수정·삭제를 지원하며, 동명 레이어의 모호한 대상과 오래된 카탈로그 기준의 변경을 차단합니다.

- WFS에서 실제 반환 ID에 네임스페이스를 덧붙인 다른 FID가 기존 피처를 조회·수정·삭제하던 문제를 수정했습니다. 복합키 값 안의 문자와 정상 ID는 보존합니다.

- WFS GetFeatureById에서 해석할 수 없는 조회 대상의 NotFound 오류를 GeoServer와 맞췄습니다. 기존 권한 검사와 빈 JSON 결과는 유지합니다.

- WFS 삽입 응답에서 작업 식별용 handle을 보존하고 레거시 빈 삽입 결과를 수정했습니다. 응답 크기 한도를 넘는 편집은 커밋 전에 롤백합니다.

- WFS의 GML 좌표 순서와 CRS 이름 해석을 수정해 조회·공간 필터·편집에서 좌표가 뒤바뀌는 문제를 해결했습니다.

- 일반 WFS에서 삭제한 기본키를 다시 사용해도 실제 피처 ID를 반환하도록 수정했습니다. 버전 이력은 명시적으로 설정한 경우에 사용합니다.

- PostGIS에서 기존 ID를 지정해 추가할 때 빈 문자 복합키를 잘못 거부하던 문제를 수정했습니다.

- 브라우저 초안이 없어도 내 저장 작업에서 미확정 피처 편집을 원래 키와 수정 기준으로 복원하고 명시적으로 재시도할 수 있습니다.

- PostGIS 문자 복합키의 공백·쉼표·Unicode를 조회와 편집에서 보존하고, WFS 2.0 ID 조회 및 저장 응답 ID 복원 오류를 수정했습니다.

- 읽기 전용 계정에서는 카탈로그 등록을 숨기고 수정·삭제 버튼을 비활성화합니다.

- 피처 편집에서 기존 기본키 변경을 막고, 큰 정수 키가 초안과 저장 요청에서 반올림되는 문제를 수정했습니다.
- WFS 2.0에서도 FEATUREID로 복합 기본키 피처를 조회할 수 있도록 수정했습니다.
- PostGIS numeric 속성의 큰 수와 소수 정밀도를 조회·편집 초안·저장 요청에서 보존합니다.
- PostGIS 피처 추가에서 복합키 자동 생성과 WFS 1.1의 기존 ID 사용을 구분합니다.
- 피처를 추가·수정·삭제한 뒤 레이어 속성 표가 바로 갱신되도록 수정했습니다.
- PostGIS 피처 추가에서 다시 조회할 수 없는 ID와 WFS 공개 ID 길이 초과를 저장 전에 차단합니다.
- PostGIS 저장소를 등록·수정할 때 기본키 속성의 표시 여부를 선택할 수 있습니다.
- WFS 스키마와 GML 응답에서 원본 속성 순서를 보존하도록 수정했습니다.
- Linux 앱 아이콘을 새 입체 브랜드 디자인으로 바꿨습니다.

## What's new [en]

- Added database-specific edit recovery and draft preservation, windowed TIFF source reads, and COG public URLs with environment-based authentication references.

- Direct lookup of leftover Shapefile FIX entries without a row now returns the GeoServer-compatible versioned WFS error instead of an empty success.

- Shapefile saves now match GeoServer dimension conversion: XY files discard Z, and XYZ files use 0 when Z is absent.

- Fixed Shapefile schema queries and edit saves to interpret CP1252 and EUC-KR field names consistently.

- Admin adds separate Shapefile editing preparation and write consent, alongside charset and timezone settings.

- Shapefile reads now honor .fix identity indexes created by GeoServer, keeping FID lookups attached to the correct rows after deletions and additions. Index changes invalidate cached readers.

- Editing now supports WAL-mode GeoPackages. Committed database and WAL contents are checked together to preserve features and save results consistently across rollback and restart.

- GeoPackage feature inserts and updates now preserve Z coordinates. Required, optional and prohibited Z column settings are enforced, and invalid dimensions roll back the save.

- Fixed prepared GeoPackage stores failing to activate after a save process was killed. Recovery validates the last commit and recovery generation in a private copy first; read-only, unprepared and differently fenced sources remain unchanged.

- GeoPackage now supports operator recovery maintenance, generation rotation and manifest verification. Writes cannot resume when data, saved results or schema differ from the external baseline. Legacy preparation is migrated only by an explicit preparation action.

- An operator-only API prepares registered GeoPackages for editing. It checks the current configuration version and recovery generation, without enabling writes or replacing existing recovery information.

- Admin can enable or disable GeoPackage feature editing. Writes are blocked if the file is unprepared or its recovery generation does not match.

- Corrected name namespaces, ordering and schema inheritance in GeoServer-compatible WFS 1.1/2.0 GML, retaining Admin edit fields and primary-key protection metadata.

- GeoServer-compatible GML now follows the reference server when omitting supplementary Unicode characters. JSON and original values are preserved.

- Admin now lets you set the Shapefile charset and time zone and change or reset existing store settings.

- Shapefile reading now honors explicit charset priority, preserves Latin-1 characters, and sorts large integers without losing precision.

- Unsupported newer state formats now stop recovery instead of silently replacing settings with an older backup.

- Matched the reference handling of the string "null" in GeoServer-compatible WFS JSON responses.

- Corrected GeoPackage integer column types while preserving 64-bit large integers and feature IDs.

- Corrected Shapefile column order and GeoPackage geometry types in WFS schemas.

- Corrected Shapefile integer types and large integer reads, preventing rounded values and interrupted query responses. WFS 1.0 integer schemas and WFS 2.0 empty-property output now follow GeoServer behavior.

- Fixed first-page and FID queries for Shapefiles above the in-memory index limit, and applied start position and result limits to WFS 1.1 hit counts.

- Fixed loading and querying geometry-only Shapefiles with an empty attribute table.

- WFS queries now reject incompatible selector parameters with GeoServer-compatible errors. Combine spatial and attribute conditions within one CQL/XML filter.

- Shapefile WFS totals, hits and grouped paging follow GeoServer. Physical counts remain separate from returned rows, with consistent JSON count metadata.

- Fixed coordinate-axis handling in WFS CQL BBOX filters with an omitted CRS or a URN CRS.

- Fixed Shapefile queries associating another record’s attributes and FID with a deleted DBF row.

- Shapefile layers support sorting text and numeric attributes with filters, paging and property selection. Previous-page links no longer overlap the current page, and invalid sort fields return version-appropriate WFS errors.

- Fixed feature saves being incorrectly blocked when multiple schemas share one PostGIS connection. Tables with the same name and primary-key visibility remain separate, and retries retain their original recovery keys.

- Fixed edit preparation and result lookup being incorrectly blocked for a selected layer when multiple stores are connected.

- Fixed the fid attribute in WFS 1.0/1.1 inserts and existing composite IDs for layer names containing dots.

- Added support for Unicode names in PostGIS primary key columns.

- Global layer REST routes now support updates and deletion, rejecting ambiguous names and changes based on stale catalog state.

- Fixed WFS treating a namespace-prefixed different FID as an existing feature during reads, updates, and deletes. Valid emitted IDs and characters within composite keys are preserved.

- WFS GetFeatureById now returns the matching NotFound error for unresolved targets. Existing authorization checks and empty JSON results are preserved.

- WFS insertion responses now preserve operation handles, and empty legacy insertion results are corrected. Edits exceeding the response size limit roll back before commit.

- Corrected GML coordinate order and CRS name handling in WFS queries, spatial filters and edits to prevent swapped coordinates.

- Ordinary WFS now returns the live feature ID when a deleted primary key is reused. Version history remains available when explicitly configured.

- PostGIS inserts using an existing ID no longer incorrectly reject empty text components in composite keys.

- Unconfirmed feature edits can be restored from My save operations without a browser draft, retaining the original key and baseline for an explicit retry.

- PostGIS composite text keys retain spaces, commas and Unicode during queries and editing; WFS 2.0 ID queries and ID decoding in save responses are corrected.

- Read-only accounts no longer show catalog creation actions and cannot activate edit or delete buttons.

- Feature editing prevents changes to existing primary keys and preserves large integer keys in drafts and save requests.
- WFS 2.0 now accepts FEATUREID for querying features with composite primary keys.
- PostGIS numeric attributes retain large values and decimal precision in queries, editing drafts, and save requests.
- PostGIS inserts distinguish generated composite keys from WFS 1.1 requests that use an existing ID.
- Layer attribute tables now refresh after features are added, edited, or deleted.
- PostGIS inserts now reject IDs that cannot be queried again and oversized public WFS IDs before committing.
- Choose whether primary key attributes are shown when registering or updating a PostGIS store.
- WFS schemas and GML responses now preserve the source attribute order.
- The Linux app icon now uses the new 3D brand design.

## What's new [ja]

- DB別の編集復旧と下書き保持、TIFFの部分読み取り、COG公開URLと環境変数による認証参照に対応しました。

- 実際の行がないShapefile FIX残存項目の直接検索では、空の成功結果ではなくGeoServer互換のWFSバージョン別エラーを返します。

- Shapefile保存時の次元変換をGeoServerに合わせ、XYファイルではZを除き、XYZファイルでZがない場合は0を保存します。

- ShapefileのCP1252・EUC-KRフィールド名を、スキーマ取得と編集保存で一貫して解釈するよう修正しました。

- AdminでShapefileの編集準備と書き込み許可を個別に設定し、文字セットとタイムゾーンも管理できます。

- GeoServerで編集したShapefileの.fix識別子インデックスに対応し、削除・追加後もFID検索が正しい行を返すよう修正しました。インデックス変更時は古いキャッシュを拒否します。

- WALモードのGeoPackage編集に対応しました。DBとWALのコミット状態を合わせて確認し、ロールバックや再起動でもフィーチャーと保存結果の整合性を保ちます。

- GeoPackageのフィーチャー追加・更新でZ座標を保持します。列のZ必須・任意・禁止設定を適用し、不正な次元の保存はロールバックします。

- 保存中の強制終了後に準備済みGeoPackageが有効化されない問題を修正しました。非公開コピーで最終コミットと復旧世代を検証してから復旧し、読み取り専用・未準備・別世代の原本は変更しません。

- GeoPackageに運用者向けの復旧保守・世代切替・マニフェスト検証を追加しました。データ・保存結果・構造が外部基準と異なる場合は書き込み再開を拒否し、旧準備形式は明示的な準備操作でのみ移行します。

- 運用者専用APIで登録済みGeoPackageの編集準備ができます。現在の設定バージョンと復旧世代を確認し、書き込みの有効化や既存の復旧情報の上書きは行いません。

- AdminでGeoPackageのフィーチャ編集許可を切り替えられます。未準備のファイルや復旧世代が一致しないファイルへの書き込みは拒否します。

- GeoServer互換WFS 1.1/2.0 GMLの名前属性の名前空間・順序・スキーマ継承を修正し、Adminの編集項目と主キー保護情報を保持します。

- GeoServer互換GMLの補助Unicode文字の省略動作を基準サーバーに合わせました。JSONと元の値は保持します。

- AdminでShapefileの文字セットとタイムゾーンを指定し、既存ストアの設定を変更・リセットできます。

- Shapefileの明示文字セット優先処理とLatin-1文字の読み取りを修正し、大きな整数の並べ替え精度を維持します。

- 未対応の新しい状態形式では、古いバックアップへの自動置換を停止し、設定の消失を防ぎます。

- GeoServer 互換 WFS JSON 応答で文字列 "null" の出力を基準サーバーに合わせました。

- GeoPackage の整数列の型を修正し、大きな整数とフィーチャ ID の64ビット精度を維持しました。

- WFS スキーマの Shapefile 列順序と GeoPackage ジオメトリ型の表示を修正しました。

- Shapefileの整数型と大きな整数の読み取りを修正し、値の丸めと検索応答の中断を防ぎました。 WFS 1.0の整数スキーマとWFS 2.0の空属性出力もGeoServerに合わせました。

- メモリ索引の上限を超えるShapefileの先頭ページ・FID検索を修正し、WFS 1.1の件数取得に開始位置と取得上限を反映しました。

- 属性テーブルが空の、図形のみを含む Shapefile を読み込めない、または検索できない問題を修正しました。

- WFS 検索で併用できない選択パラメーターを拒否し、GeoServer と同じエラーを返すよう修正しました。空間条件と属性条件は一つの CQL/XML フィルター内で組み合わせます。

- Shapefile WFSの総件数・hits・グループ別ページ処理をGeoServer基準に合わせました。物理件数と実際の返却行を区別し、JSONの件数情報を一貫させました。

- WFS CQL BBOXフィルターでCRSを省略した場合やURN形式で指定した場合の座標軸の解釈を修正しました。

- 削除されたDBF行の検索時に、別レコードの属性とFIDが誤って関連付けられるShapefileの問題を修正しました。

- Shapefile レイヤーで、文字・数値属性の並べ替えをフィルター、ページ移動、プロパティ選択と組み合わせて使用できます。前のページとの行の重複を修正し、無効な並べ替えフィールドには WFS のバージョンに応じたエラーを返します。

- 同じPostGIS接続で複数のスキーマを使用するとフィーチャーの保存が誤ってブロックされる問題を修正しました。同名テーブルと主キーの表示設定を区別し、再試行時も元の復旧キーを維持します。

- 複数のストアが接続されている場合に、選択したレイヤーの保存準備と結果照会が誤ってブロックされる問題を修正しました。

- WFS 1.0・1.1 挿入の fid 属性と、ドットを含むレイヤー名の既存複合キー ID の処理を修正しました。

- PostGIS主キー列でUnicodeの名前を使用できるようになりました。

- グローバルなレイヤーRESTパスで更新と削除に対応し、曖昧な同名レイヤーや古いカタログ状態に基づく変更を拒否します。

- WFS が返却 ID に名前空間を付けた別の FID で既存フィーチャを取得・更新・削除する問題を修正しました。正しい返却 ID と複合キー内の文字は保持します。

- WFS GetFeatureById で解決できない参照先の NotFound エラーを修正しました。既存の権限チェックと空の JSON 結果は維持されます。

- WFS 挿入応答で操作識別用の handle を保持し、旧形式の空の挿入結果を修正しました。応答サイズの上限を超える編集はコミット前にロールバックします。

- WFS の GML 座標順序と CRS 名の解釈を修正し、照会・空間フィルター・編集で座標が入れ替わる問題を解消しました。

- 通常のWFSで削除済みの主キーを再利用した場合も、実際のフィーチャIDを返すよう修正しました。バージョン履歴は明示的に設定した場合に利用できます。

- PostGISで既存のIDを指定して追加する際、複合キーの空文字成分を誤って拒否する問題を修正しました。

- ブラウザーの下書きがなくても、自分の保存作業から未確定のフィーチャ編集を元のキーと変更基準で復元し、明示的に再試行できます。

- PostGISの文字列複合キーに含まれる空白・カンマ・Unicodeを検索と編集で保持し、WFS 2.0のID検索と保存応答のID復元を修正しました。

- 読み取り専用アカウントではカタログの登録を非表示にし、編集・削除ボタンを無効にします。

- フィーチャ編集で既存の主キーの変更を防ぎ、下書きと保存要求で大きな整数キーを正確に保持します。
- WFS 2.0でもFEATUREIDで複合主キーのフィーチャを検索できるようにしました。
- PostGISのnumeric属性の大きな値と小数の精度を、検索・編集の下書き・保存要求で保持します。
- PostGIS のフィーチャ追加で、複合キーの自動生成と WFS 1.1 の既存 ID 使用を区別します。
- フィーチャの追加・編集・削除後にレイヤの属性表を更新するよう修正しました。
- PostGIS の追加時に、再検索できない ID と長すぎる WFS 公開 ID をコミット前に拒否します。
- PostGIS ストアの登録・更新時に、主キー属性を表示するか選べます。
- WFS スキーマと GML 応答で元の属性順を保持するよう修正しました。
- Linux のアプリアイコンを新しい立体ブランドデザインに変更しました。

## What's new [zh]

- 支持按数据库恢复编辑并保留草稿、TIFF 源窗口读取，以及 COG 公开 URL 和环境变量认证引用。

- 直接查询没有实际记录的 Shapefile FIX 残留条目时，现按 WFS 版本返回与 GeoServer 兼容的错误，而非空成功结果。

- Shapefile 保存现与 GeoServer 的维度转换一致：XY 文件忽略 Z，XYZ 文件缺少 Z 时保存为 0。

- 修复了 Shapefile 架构查询与编辑保存对 CP1252、EUC-KR 字段名的编码解析不一致问题。

- Admin 新增 Shapefile 编辑准备和写入授权的独立设置，并可同时管理字符集和时区。

- 读取 Shapefile 时遵循 GeoServer 创建的 .fix 标识索引，确保删除和新增后 FID 查询仍对应正确行。索引变化会使旧缓存失效。

- 支持编辑 WAL 模式的 GeoPackage。联合检查数据库和 WAL 的已提交内容，在回滚和重启时保持要素与保存结果一致。

- GeoPackage 要素新增和更新现在保留 Z 坐标。遵守列的 Z 必需、可选和禁止设置，维度无效时回滚保存。

- 修复保存进程被强制终止后已准备的 GeoPackage 无法激活的问题。先在私有副本中验证最后提交和恢复代次；只读、未准备或不同代次的原件保持不变。

- GeoPackage 新增运维恢复维护、代次切换和清单验证。数据、保存结果或结构与外部基准不一致时拒绝恢复写入；旧准备格式仅通过明确的准备操作迁移。

- 运维专用 API 可为已注册的 GeoPackage 准备编辑。它检查当前配置版本和恢复代次，不会启用写入或覆盖现有恢复信息。

- Admin可开启或关闭GeoPackage要素编辑。文件未准备或恢复代次不匹配时将阻止写入。

- 修正了GeoServer兼容WFS 1.1/2.0 GML中名称属性的命名空间、顺序和模式继承，并保留Admin编辑字段和主键保护信息。

- GeoServer兼容GML的补充Unicode字符省略行为现与参考服务器一致，JSON和原始值保持不变。

- 现在可在Admin中设置Shapefile字符集和时区，并修改或重置现有存储的设置。

- 修正 Shapefile 显式字符集优先级和 Latin-1 字符读取，并保持大整数排序精度。

- 遇到不支持的新状态格式时停止恢复，避免自动使用旧备份导致设置丢失。

- 将 GeoServer 兼容 WFS JSON 响应中字符串 "null" 的输出与基准服务器对齐。

- 修正了 GeoPackage 整数列的类型，并保留大整数和要素 ID 的64位精度。

- 修正了 WFS 架构中的 Shapefile 列顺序和 GeoPackage 几何类型。

- 修正 Shapefile 整数类型和大整数读取，解决数值舍入及查询响应中断问题。 WFS 1.0 整数模式和 WFS 2.0 空属性输出也已与 GeoServer 对齐。

- 修复超过内存索引上限的 Shapefile 首页面和 FID 查询，并在 WFS 1.1 计数中应用起始位置和结果上限。

- 修复无法加载或查询属性表为空、仅含几何数据的 Shapefile 的问题。

- WFS 查询现在会拒绝不能同时使用的选择参数，并返回与 GeoServer 兼容的错误。请在同一个 CQL/XML 过滤器内组合空间与属性条件。

- 将 Shapefile WFS 的总数、hits 与分组分页对齐 GeoServer。区分物理记录数与实际返回行，并统一 JSON 计数信息。

- 修复 WFS CQL BBOX 过滤器省略 CRS 或使用 URN 格式 CRS 时坐标轴解读错误的问题。

- 修复查询已删除的 Shapefile DBF 行时，错误关联其他记录属性与 FID 的问题。

- Shapefile 图层支持将文本和数值属性排序与筛选、分页及属性选择结合使用。已修复上一页与当前页的行重叠问题，无效排序字段会返回与 WFS 版本相应的错误。

- 修复了同一PostGIS连接使用多个模式时要素保存被错误阻止的问题。区分同名表和主键显示设置，并在重试时保留原恢复键。

- 修复了连接多个存储时，所选图层的保存准备和结果查询被错误阻止的问题。

- 修复了 WFS 1.0/1.1 插入的 fid 属性处理，以及名称含点的图层使用现有复合键 ID 时的问题。

- 新增对使用 Unicode 名称的 PostGIS 主键列的支持。

- 全局图层 REST 路径现支持修改和删除，并拒绝名称歧义或基于过期目录状态的更改。

- 修复了 WFS 将返回 ID 添加命名空间后的不同 FID 当作现有要素进行查询、修改或删除的问题。保留有效返回 ID 和复合键内的字符。

- 修正了 WFS GetFeatureById 无法解析查询目标时的 NotFound 错误，保留现有权限检查和空 JSON 结果。

- WFS 插入响应现在保留操作标识 handle，并修正了旧版空插入结果。响应大小超过限制的编辑会在提交前回滚。

- 修正了 WFS 的 GML 坐标顺序和 CRS 名称解析，避免查询、空间筛选和编辑时坐标颠倒。

- 修复了普通 WFS 在重用已删除主键时返回的要素 ID。现在返回实际要素 ID，版本历史仅在明确配置后启用。

- 修复 PostGIS 使用现有 ID 插入时错误拒绝复合键中空文本分量的问题。

- 即使没有浏览器草稿，也可从“我的保存任务”恢复未确认的要素编辑，保留原始键和修改基准后明确重试。

- 查询和编辑时保留 PostGIS 文本复合键中的空格、逗号和 Unicode，并修复 WFS 2.0 ID 查询及保存响应的 ID 解码。

- 只读账户隐藏目录创建入口，并禁用编辑和删除按钮。

- 要素编辑可防止修改现有主键，并在草稿和保存请求中准确保留大整数键。
- WFS 2.0现在也支持使用FEATUREID查询具有复合主键的要素。
- PostGIS numeric属性在查询、编辑草稿和保存请求中保留大数值与小数精度。
- PostGIS 新增要素时区分复合键自动生成与 WFS 1.1 使用已有 ID 的请求。
- 修复新增、编辑或删除要素后图层属性表未更新的问题。
- PostGIS 新增要素时，在提交前拒绝无法再次查询的 ID 和超长的 WFS 公开 ID。
- 注册或修改 PostGIS 存储时可选择是否显示主键属性。
- 修复 WFS 模式和 GML 响应未保留原始属性顺序的问题。
- Linux 应用图标已更换为新的立体品牌设计。

## What's new [zh-hant]

- 支援按資料庫復原編輯並保留草稿、TIFF 來源視窗讀取，以及 COG 公開 URL 和環境變數驗證參照。

- 直接查詢沒有實際記錄的 Shapefile FIX 殘留項目時，現依 WFS 版本傳回與 GeoServer 相容的錯誤，而非空白成功結果。

- Shapefile 儲存現與 GeoServer 的維度轉換一致：XY 檔案忽略 Z，XYZ 檔案缺少 Z 時儲存為 0。

- 修正 Shapefile 結構查詢與編輯儲存對 CP1252、EUC-KR 欄位名稱的編碼解析不一致問題。

- Admin 新增 Shapefile 編輯準備與寫入授權的獨立設定，並可同時管理字元集和時區。

- 讀取 Shapefile 時遵循 GeoServer 建立的 .fix 識別索引，確保刪除和新增後 FID 查詢仍對應正確資料列。索引變更會使舊快取失效。

- 支援編輯 WAL 模式的 GeoPackage。合併檢查資料庫與 WAL 的已提交內容，在回復與重新啟動時維持圖徵和儲存結果一致。

- GeoPackage 圖徵新增與更新現在保留 Z 座標。套用欄位的 Z 必要、選用及禁止設定，維度無效時回復儲存作業。

- 修正儲存程序被強制終止後已準備的 GeoPackage 無法啟用的問題。先在私有副本驗證最後提交與復原世代；唯讀、未準備或不同世代的原件保持不變。

- GeoPackage 新增維運復原維護、世代切換與清單驗證。資料、儲存結果或結構與外部基準不一致時拒絕恢復寫入；舊準備格式僅透過明確的準備操作遷移。

- 維運專用 API 可為已註冊的 GeoPackage 準備編輯。它檢查目前設定版本與復原世代，不會啟用寫入或覆寫現有復原資訊。

- Admin可開啟或關閉GeoPackage圖徵編輯。檔案未準備或復原世代不符時會阻止寫入。

- 修正了GeoServer相容WFS 1.1/2.0 GML中名稱屬性的命名空間、順序和結構描述繼承，並保留Admin編輯欄位和主鍵保護資訊。

- GeoServer相容GML的補充Unicode字元省略行為現與參考伺服器一致，JSON與原始值保持不變。

- 現在可在Admin中設定Shapefile字元集和時區，並修改或重設現有儲存的設定。

- 修正 Shapefile 明確指定字元集的優先順序與 Latin-1 字元讀取，並保留大整數排序精度。

- 遇到不支援的新狀態格式時停止復原，避免自動使用舊備份造成設定遺失。

- 將 GeoServer 相容 WFS JSON 回應中字串 "null" 的輸出與基準伺服器對齊。

- 修正了 GeoPackage 整數欄位的類型，並保留大整數和圖徵 ID 的64位元精確度。

- 修正了 WFS 結構描述中的 Shapefile 欄位順序與 GeoPackage 幾何類型。

- 修正 Shapefile 整數類型和大整數讀取，解決數值捨入及查詢回應中斷問題。 WFS 1.0 整數結構和 WFS 2.0 空屬性輸出也已與 GeoServer 對齊。

- 修正超過記憶體索引上限的 Shapefile 首頁和 FID 查詢，並在 WFS 1.1 計數中套用起始位置和結果上限。

- 修正無法載入或查詢屬性表為空、僅含幾何資料的 Shapefile 的問題。

- WFS 查詢現在會拒絕無法並用的選取參數，並傳回與 GeoServer 相容的錯誤。請在同一個 CQL/XML 篩選器內結合空間與屬性條件。

- 將 Shapefile WFS 的總數、hits 與群組分頁對齊 GeoServer。區分實體記錄數與實際回傳資料列，並統一 JSON 計數資訊。

- 修正 WFS CQL BBOX 篩選器省略 CRS 或使用 URN 格式 CRS 時，座標軸解讀錯誤的問題。

- 修正查詢已刪除的 Shapefile DBF 資料列時，錯誤關聯其他記錄屬性與 FID 的問題。

- Shapefile 圖層支援將文字與數值屬性排序搭配篩選、分頁及屬性選取使用。已修正上一頁與目前頁面的資料列重疊問題，無效排序欄位會傳回符合 WFS 版本的錯誤。

- 修正同一PostGIS連線使用多個綱要時，圖徵儲存遭錯誤阻擋的問題。區分同名資料表與主鍵顯示設定，並在重試時保留原復原金鑰。

- 修正連接多個儲存區時，所選圖層的儲存準備與結果查詢遭錯誤阻擋的問題。

- 修正 WFS 1.0/1.1 新增的 fid 屬性處理，以及名稱含點的圖層使用既有複合鍵 ID 時的問題。

- 新增對使用 Unicode 名稱的 PostGIS 主鍵欄位的支援。

- 全域圖層 REST 路徑現支援修改與刪除，並拒絕名稱歧義或基於過期目錄狀態的變更。

- 修正 WFS 將回傳 ID 加上命名空間後的不同 FID 當成既有圖徵進行查詢、修改或刪除的問題。保留有效回傳 ID 與複合鍵內的字元。

- 修正 WFS GetFeatureById 無法解析查詢目標時的 NotFound 錯誤，保留既有權限檢查與空 JSON 結果。

- WFS 插入回應現在保留操作識別用的 handle，並修正舊版空插入結果。回應大小超過限制的編輯會在提交前回復。

- 修正了 WFS 的 GML 座標順序與 CRS 名稱解析，避免查詢、空間篩選與編輯時座標顛倒。

- 修正一般 WFS 重用已刪除主鍵時回傳的圖徵 ID。現在會回傳實際圖徵 ID，版本歷程僅在明確設定後啟用。

- 修正 PostGIS 使用既有 ID 新增時錯誤拒絕複合鍵中空文字分量的問題。

- 即使沒有瀏覽器草稿，也可從「我的儲存工作」復原未確認的圖徵編輯，保留原始鍵和修改基準後明確重試。

- 查詢和編輯時保留 PostGIS 文字複合鍵中的空格、逗號和 Unicode，並修正 WFS 2.0 ID 查詢及儲存回應的 ID 解碼。

- 唯讀帳戶隱藏目錄建立入口，並停用編輯和刪除按鈕。

- 圖徵編輯可防止修改現有主鍵，並在草稿與儲存請求中準確保留大整數鍵。
- WFS 2.0現在也支援使用FEATUREID查詢具有複合主鍵的圖徵。
- PostGIS numeric屬性在查詢、編輯草稿及儲存請求中保留大數值與小數精度。
- PostGIS 新增圖徵時區分複合鍵自動產生與 WFS 1.1 使用既有 ID 的請求。
- 修正新增、編輯或刪除圖徵後圖層屬性表未更新的問題。
- PostGIS 新增圖徵時，在提交前拒絕無法再次查詢的 ID 與過長的 WFS 公開 ID。
- 註冊或修改 PostGIS 儲存區時可選擇是否顯示主鍵屬性。
- 修正 WFS 結構描述與 GML 回應未保留原始屬性順序的問題。
- Linux 應用程式圖示已更換為新的立體品牌設計。

## What's new [de]

- Neu: datenbankspezifische Bearbeitungswiederherstellung mit Entwürfen, TIFF-Fensterzugriffe und öffentliche COG-URLs mit Authentifizierungsreferenzen auf Umgebungsvariablen.

- Direktabfragen verbliebener Shapefile-FIX-Einträge ohne Datensatz liefern jetzt den GeoServer-kompatiblen WFS-Versionsfehler statt eines leeren Erfolgs.

- Shapefile speichert Dimensionen wie GeoServer: XY-Dateien verwerfen Z, XYZ-Dateien verwenden 0 bei fehlendem Z.

- Shapefile-Schemaabfragen und gespeicherte Änderungen interpretieren CP1252- und EUC-KR-Feldnamen jetzt einheitlich.

- Admin bietet getrennte Einstellungen für die Shapefile-Bearbeitungsvorbereitung und Schreibfreigabe sowie Zeichensatz und Zeitzone.

- Shapefile-Abfragen berücksichtigen jetzt die von GeoServer erstellten .fix-ID-Indizes. FID-Abfragen liefern nach Löschungen und Ergänzungen die richtigen Zeilen; Indexänderungen machen alte Leser-Caches ungültig.

- GeoPackages im WAL-Modus können jetzt bearbeitet werden. Bestätigte Datenbank- und WAL-Inhalte werden gemeinsam geprüft, damit Features und Speicherergebnisse bei Rollback und Neustart konsistent bleiben.

- Beim Einfügen und Ändern von GeoPackage-Features bleiben Z-Koordinaten erhalten. Erforderliche, optionale und verbotene Z-Werte werden beachtet; ungültige Dimensionen führen zum Rollback.

- Vorbereitete GeoPackages werden nach einem abgebrochenen Speicherprozess wieder aktiviert. Die Wiederherstellung prüft zuerst letzten Commit und Generation in einer privaten Kopie; schreibgeschützte, unvorbereitete oder anders abgesicherte Quellen bleiben unverändert.

- GeoPackage unterstützt Wartung zur Wiederherstellung, Generationswechsel und Manifestprüfung. Abweichungen bei Daten, gespeicherten Ergebnissen oder Schema verhindern die Schreibfreigabe. Das alte Vorbereitungsformat wird nur ausdrücklich migriert.

- Eine API nur für Administratoren bereitet registrierte GeoPackages zur Bearbeitung vor. Sie prüft die aktuelle Konfigurationsversion und Wiederherstellungsgeneration, ohne Schreibzugriffe zu aktivieren oder Wiederherstellungsdaten zu ersetzen.

- Admin kann die GeoPackage-Bearbeitung aktivieren oder deaktivieren. Nicht vorbereitete Dateien und abweichende Wiederherstellungsgenerationen sperren Schreibzugriffe.

- Namensräume, Reihenfolge und Schemavererbung der Namensattribute in GeoServer-kompatiblem WFS-1.1/2.0-GML wurden korrigiert. Admin-Bearbeitungsfelder und Primärschlüsselschutz bleiben erhalten.

- GeoServer-kompatibles GML übernimmt das Auslassen ergänzender Unicode-Zeichen vom Referenzserver. JSON und Originalwerte bleiben erhalten.

- In Admin lassen sich Zeichensatz und Zeitzone für Shapefile festlegen sowie bestehende Speichereinstellungen ändern oder zurücksetzen.

- Shapefile berücksichtigt explizite Zeichensätze, bewahrt Latin-1-Zeichen und sortiert große Ganzzahlen ohne Präzisionsverlust.

- Nicht unterstützte neuere Zustandsformate stoppen die Wiederherstellung, statt Einstellungen durch ein älteres Backup zu ersetzen.

- Die Ausgabe der Zeichenfolge "null" in GeoServer-kompatiblen WFS-JSON-Antworten entspricht nun dem Referenzserver.

- GeoPackage-Ganzzahltypen wurden korrigiert; große Ganzzahlen und Feature-IDs behalten ihre 64-Bit-Genauigkeit.

- Die Shapefile-Spaltenreihenfolge und GeoPackage-Geometrietypen in WFS-Schemas wurden korrigiert.

- Shapefile-Ganzzahltypen und das Lesen großer Ganzzahlen wurden korrigiert, um gerundete Werte und abgebrochene Abfrageantworten zu vermeiden. Ganzzahlschemas in WFS 1.0 und die Ausgabe leerer Eigenschaften in WFS 2.0 entsprechen jetzt GeoServer.

- Abfragen der ersten Seite und nach FID funktionieren auch für Shapefiles über dem Speicherindexlimit. WFS-1.1-Trefferzahlen berücksichtigen Startposition und Ergebnislimit.

- Das Laden und Abfragen von Shapefiles mit ausschließlich Geometrie und leerer Attributtabelle wurde korrigiert.

- WFS-Abfragen weisen unvereinbare Auswahlparameter mit GeoServer-kompatiblen Fehlern zurück. Räumliche und Attributbedingungen werden in einem CQL/XML-Filter kombiniert.

- Gesamtzahlen, hits und gruppierte Seitennavigation von Shapefile WFS folgen GeoServer. Physische Anzahlen bleiben von zurückgegebenen Zeilen getrennt; JSON-Zählmetadaten sind konsistent.

- Die Behandlung der Koordinatenachsen in WFS-CQL-BBOX-Filtern ohne CRS oder mit URN-CRS wurde korrigiert.

- Shapefile-Abfragen ordnen einer gelöschten DBF-Zeile nicht mehr Attribute und FID eines anderen Datensatzes zu.

- Shapefile-Layer unterstützen die Sortierung von Text- und Zahlenattributen mit Filtern, Seitennavigation und Eigenschaftsauswahl. Die vorherige Seite überschneidet sich nicht mehr mit der aktuellen; ungültige Sortierfelder liefern zur WFS-Version passende Fehler.

- Die fälschliche Blockierung des Speicherns bei mehreren Schemas derselben PostGIS-Verbindung wurde behoben. Gleichnamige Tabellen und die Sichtbarkeit von Primärschlüsseln bleiben getrennt; Wiederholungen behalten den ursprünglichen Wiederherstellungsschlüssel.

- Die fälschliche Blockierung der Speichervorbereitung und Ergebnisabfrage für den gewählten Layer bei mehreren verbundenen Datenspeichern wurde behoben.

- Die Verarbeitung des fid-Attributs beim Einfügen mit WFS 1.0/1.1 und bestehender zusammengesetzter IDs bei Layernamen mit Punkten wurde korrigiert.

- Unicode-Namen werden jetzt für PostGIS-Primärschlüsselspalten unterstützt.

- Globale REST-Pfade für Layer unterstützen jetzt Änderungen und Löschen; mehrdeutige Namen und Änderungen auf veraltetem Katalogstand werden abgelehnt.

- WFS behandelt eine abweichende FID mit Namensraumpräfix beim Lesen, Ändern und Löschen nicht mehr als vorhandenes Feature. Gültige ausgegebene IDs und Zeichen in zusammengesetzten Schlüsseln bleiben erhalten.

- WFS GetFeatureById liefert für nicht auflösbare Ziele den passenden NotFound-Fehler. Bestehende Berechtigungsprüfungen und leere JSON-Ergebnisse bleiben erhalten.

- WFS-Einfügeantworten behalten nun die Vorgangs-Handles bei; leere Einfügeergebnisse älterer Versionen wurden korrigiert. Änderungen mit zu großen Antworten werden vor dem Commit zurückgerollt.

- GML-Koordinatenreihenfolge und CRS-Namen in WFS-Abfragen, räumlichen Filtern und Änderungen wurden korrigiert, um vertauschte Koordinaten zu verhindern.

- Bei der Wiederverwendung eines gelöschten Primärschlüssels liefert normales WFS nun die aktuelle Objekt-ID. Die Versionshistorie bleibt bei expliziter Konfiguration verfügbar.

- PostGIS-Einfügungen mit vorhandener ID lehnen leere Textbestandteile zusammengesetzter Schlüssel nicht mehr fälschlich ab.

- Unbestätigte Objektänderungen können ohne Browserentwurf aus den eigenen Speichervorgängen mit ursprünglichem Schlüssel und Ausgangsstand wiederhergestellt und ausdrücklich erneut versucht werden.

- PostGIS-Verbundschlüssel aus Text behalten Leerzeichen, Kommas und Unicode bei Abfragen und Bearbeitungen. WFS-2.0-ID-Abfragen und die ID-Dekodierung in Speicherantworten wurden korrigiert.

- Schreibgeschützte Konten sehen keine Kataloganlage und können Bearbeiten oder Löschen nicht aktivieren.

- Die Objektbearbeitung verhindert Änderungen bestehender Primärschlüssel und erhält große ganzzahlige Schlüssel in Entwürfen und Speicheranfragen exakt.
- WFS 2.0 unterstützt jetzt FEATUREID für Abfragen von Objekten mit zusammengesetzten Primärschlüsseln.
- Große Werte und Dezimalgenauigkeit von PostGIS-numeric-Attributen bleiben in Abfragen, Bearbeitungsentwürfen und Speicheranfragen erhalten.
- PostGIS unterscheidet beim Einfügen zwischen erzeugten zusammengesetzten Schlüsseln und WFS-1.1-Anfragen mit vorhandener ID.
- Attributtabellen werden nach dem Hinzufügen, Bearbeiten oder Löschen von Features aktualisiert.
- PostGIS-Einfügungen weisen nicht erneut abfragbare IDs und zu lange öffentliche WFS-IDs vor dem Commit zurück.
- Beim Registrieren oder Aktualisieren eines PostGIS-Speichers können Primärschlüsselattribute ein- oder ausgeblendet werden.
- WFS-Schemas und GML-Antworten behalten jetzt die ursprüngliche Attributreihenfolge bei.
- Das Linux-App-Symbol verwendet jetzt das neue 3D-Markendesign.

## What's new [fr]

- Ajout de la récupération par base avec brouillons, de la lecture partielle TIFF et des URL publiques COG avec références d’authentification par variables d’environnement.

- La recherche directe d’entrées FIX Shapefile sans ligne renvoie désormais une erreur WFS compatible GeoServer selon la version, au lieu d’un succès vide.

- Les enregistrements Shapefile suivent GeoServer : les fichiers XY ignorent Z et les fichiers XYZ utilisent 0 si Z est absent.

- Les requêtes de schéma et les modifications Shapefile interprètent désormais les noms de champs CP1252 et EUC-KR de façon cohérente.

- Admin sépare la préparation de l’édition Shapefile et l’autorisation d’écriture, avec les réglages du jeu de caractères et du fuseau horaire.

- La lecture Shapefile respecte les index d’identité .fix de GeoServer : les recherches FID retrouvent les bonnes lignes après suppression ou ajout. Les modifications d’index invalident les lecteurs en cache.

- Les GeoPackage en mode WAL sont désormais modifiables. Le contenu validé de la base et du WAL est vérifié ensemble pour préserver la cohérence des objets et résultats après annulation ou redémarrage.

- Les ajouts et modifications de GeoPackage conservent les coordonnées Z. Les exigences Z obligatoires, facultatives ou interdites sont respectées ; une dimension invalide annule la sauvegarde.

- Correction de l’activation des GeoPackages préparés après l’arrêt forcé d’un enregistrement. Le dernier commit et la génération sont vérifiés sur une copie privée ; les sources en lecture seule, non préparées ou d’une autre génération restent intactes.

- GeoPackage prend en charge la maintenance de restauration, le changement de génération et la vérification du manifeste. Un écart des données, résultats enregistrés ou schémas bloque la reprise des écritures. L’ancien format est migré uniquement par une préparation explicite.

- Une API réservée aux opérateurs prépare les GeoPackages enregistrés à la modification. Elle vérifie la version de configuration et la génération de restauration sans activer les écritures ni remplacer les informations de restauration.

- Admin permet d’activer ou de désactiver la modification GeoPackage. Les écritures sont bloquées si le fichier n’est pas préparé ou si sa génération de récupération ne correspond pas.

- Correction des espaces de noms, de l’ordre et de l’héritage du schéma des attributs de nom dans le GML WFS 1.1/2.0 compatible GeoServer, en conservant les champs Admin et la protection des clés primaires.

- Le GML compatible GeoServer suit le serveur de référence pour omettre les caractères Unicode supplémentaires. Le JSON et les valeurs originales sont préservés.

- Admin permet de définir le jeu de caractères et le fuseau horaire des Shapefile, puis de modifier ou réinitialiser les paramètres existants.

- La lecture Shapefile respecte le jeu de caractères explicite, préserve Latin-1 et trie les grands entiers sans perte de précision.

- Un format d’état plus récent non pris en charge arrête la restauration au lieu de remplacer les paramètres par une ancienne sauvegarde.

- Le traitement de la chaîne "null" dans les réponses JSON WFS compatibles GeoServer correspond désormais au serveur de référence.

- Correction des types entiers GeoPackage, avec conservation de la précision sur 64 bits des grands entiers et identifiants d’entités.

- Correction de l’ordre des colonnes Shapefile et des types de géométrie GeoPackage dans les schémas WFS.

- Correction des types entiers Shapefile et de la lecture des grands entiers pour éviter les valeurs arrondies et les réponses interrompues. Les schémas entiers WFS 1.0 et la sortie des propriétés vides WFS 2.0 suivent désormais GeoServer.

- Correction des requêtes de première page et par FID des Shapefiles dépassant la limite de l’index mémoire. Les comptes WFS 1.1 respectent la position de départ et la limite de résultats.

- Correction du chargement et des requêtes des fichiers Shapefile contenant uniquement des géométries avec une table attributaire vide.

- Les requêtes WFS rejettent les paramètres de sélection incompatibles avec des erreurs conformes à GeoServer. Combinez les conditions spatiales et attributaires dans un seul filtre CQL/XML.

- Les totaux, hits et la pagination groupée Shapefile WFS suivent GeoServer. Les comptes physiques sont séparés des lignes renvoyées, avec des métadonnées JSON cohérentes.

- Correction des axes de coordonnées dans les filtres WFS CQL BBOX sans CRS ou avec un CRS au format URN.

- Les requêtes Shapefile n’associent plus les attributs et le FID d’un autre enregistrement à une ligne DBF supprimée.

- Les couches Shapefile permettent de trier les attributs textuels et numériques avec les filtres, la pagination et la sélection des propriétés. La page précédente ne chevauche plus la page actuelle et les champs de tri non valides renvoient des erreurs adaptées à la version WFS.

- Correction du blocage incorrect de l’enregistrement avec plusieurs schémas sur une même connexion PostGIS. Les tables homonymes et la visibilité des clés primaires restent distinctes, et les nouvelles tentatives conservent leur clé de récupération initiale.

- Correction du blocage incorrect de la préparation d’enregistrement et de la consultation du résultat pour la couche sélectionnée lorsque plusieurs stockages sont connectés.

- Correction de l’attribut fid lors des insertions WFS 1.0/1.1 et des identifiants composites existants pour les noms de couches contenant des points.

- Les colonnes de clé primaire PostGIS prennent désormais en charge les noms Unicode.

- Les routes REST globales des couches permettent la modification et la suppression, en refusant les noms ambigus et les changements fondés sur un catalogue obsolète.

- WFS ne traite plus un FID différent préfixé par un espace de noms comme une entité existante lors des lectures, modifications et suppressions. Les ID valides renvoyés et les caractères des clés composites sont conservés.

- WFS GetFeatureById renvoie l’erreur NotFound appropriée pour les cibles non résolues. Les contrôles d’accès et les résultats JSON vides sont conservés.

- Les réponses d’insertion WFS conservent les identifiants handle des opérations et les résultats d’insertion vides des anciennes versions sont corrigés. Les modifications dépassant la taille de réponse autorisée sont annulées avant validation.

- Correction de l’ordre des coordonnées GML et de l’interprétation des noms CRS dans les requêtes, filtres spatiaux et modifications WFS pour éviter les coordonnées inversées.

- Le WFS standard renvoie désormais l’identifiant réel de l’entité lors de la réutilisation d’une clé primaire supprimée. L’historique des versions reste disponible sur configuration explicite.

- Les insertions PostGIS utilisant un ID existant ne rejettent plus à tort les composants textuels vides des clés composites.

- Les modifications d’entités non confirmées peuvent être restaurées depuis vos opérations de sauvegarde sans brouillon du navigateur, en conservant la clé et la référence d’origine pour une relance explicite.

- Les clés composites textuelles PostGIS conservent les espaces, virgules et caractères Unicode lors des requêtes et modifications. Les requêtes par ID WFS 2.0 et le décodage des ID des réponses de sauvegarde sont corrigés.

- Les comptes en lecture seule ne voient plus la création du catalogue et les boutons de modification et suppression sont désactivés.

- L’édition des entités empêche la modification des clés primaires existantes et préserve les grandes clés entières dans les brouillons et les demandes d’enregistrement.
- WFS 2.0 accepte désormais FEATUREID pour interroger les entités ayant une clé primaire composée.
- Les grandes valeurs et la précision décimale des attributs numeric de PostGIS sont préservées dans les requêtes, les brouillons et les demandes d’enregistrement.
- Les insertions PostGIS distinguent les clés composites générées des requêtes WFS 1.1 utilisant un identifiant existant.
- Les tables attributaires sont actualisées après l’ajout, la modification ou la suppression d’entités.
- Les insertions PostGIS refusent avant validation les identifiants impossibles à rechercher et les identifiants WFS publics trop longs.
- Choisissez si les attributs de clé primaire sont affichés lors de la création ou de la modification d’un stockage PostGIS.
- Les schémas WFS et les réponses GML conservent désormais l’ordre des attributs source.
- L'icône de l'application sous Linux adopte le nouveau design de marque en 3D.

## What's new [es]

- Se añade recuperación por base con borradores, lectura parcial TIFF y URL públicas COG con referencias de autenticación por variables de entorno.

- La consulta directa de entradas FIX de Shapefile sin fila devuelve ahora el error WFS compatible con GeoServer según la versión, en lugar de un éxito vacío.

- Shapefile convierte dimensiones como GeoServer: los archivos XY descartan Z y los XYZ usan 0 si falta Z.

- Se corrigió la interpretación de nombres de campo CP1252 y EUC-KR en las consultas de esquema y al guardar cambios de Shapefile.

- Admin separa la preparación de edición de Shapefile y el permiso de escritura, junto con los ajustes de codificación y zona horaria.

- La lectura Shapefile respeta los índices .fix de GeoServer para que las consultas FID devuelvan las filas correctas tras eliminar o añadir datos. Los cambios del índice invalidan la caché de lectura.

- Ahora se pueden editar GeoPackages en modo WAL. Se comprueban juntos los datos confirmados de la base y del WAL para mantener coherentes los objetos y resultados tras revertir o reiniciar.

- Las inserciones y actualizaciones de GeoPackage conservan las coordenadas Z. Se respetan los valores Z obligatorios, opcionales o prohibidos; una dimensión no válida revierte el guardado.

- Corregida la activación de GeoPackages preparados tras detener forzosamente un guardado. Se verifican el último commit y la generación en una copia privada; los originales de solo lectura, sin preparar o de otra generación no cambian.

- GeoPackage admite mantenimiento de recuperación, cambio de generación y verificación del manifiesto. Las diferencias en datos, resultados guardados o esquema bloquean la escritura. El formato anterior solo se migra mediante preparación explícita.

- Una API exclusiva para operadores prepara los GeoPackages registrados para su edición. Comprueba la versión de configuración y la generación de recuperación sin habilitar escrituras ni reemplazar información de recuperación.

- Admin permite activar o desactivar la edición GeoPackage. Se bloquea la escritura si el archivo no está preparado o su generación de recuperación no coincide.

- Se corrigieron los espacios de nombres, el orden y la herencia del esquema de nombres en GML WFS 1.1/2.0 compatible con GeoServer, conservando los campos de Admin y la protección de claves primarias.

- El GML compatible con GeoServer sigue al servidor de referencia al omitir caracteres Unicode suplementarios. Se conservan JSON y los valores originales.

- Admin permite configurar el juego de caracteres y la zona horaria de Shapefile y cambiar o restablecer los ajustes existentes.

- Shapefile respeta el juego de caracteres explícito, conserva Latin-1 y ordena enteros grandes sin perder precisión.

- Los formatos de estado nuevos no compatibles detienen la recuperación para evitar sustituir la configuración por una copia anterior.

- El tratamiento de la cadena "null" en respuestas JSON WFS compatibles con GeoServer se ajustó al servidor de referencia.

- Se corrigieron los tipos enteros de GeoPackage, conservando la precisión de 64 bits de los enteros grandes y los ID de entidades.

- Se corrigieron el orden de columnas Shapefile y los tipos de geometría GeoPackage en los esquemas WFS.

- Se corrigieron los tipos enteros de Shapefile y la lectura de enteros grandes para evitar valores redondeados y respuestas interrumpidas. Los esquemas enteros WFS 1.0 y la salida de propiedades vacías WFS 2.0 ahora siguen a GeoServer.

- Se corrigieron las consultas de primera página y FID de Shapefiles que superan el límite del índice en memoria. El recuento WFS 1.1 respeta la posición inicial y el límite de resultados.

- Se corrigió la carga y consulta de archivos Shapefile con solo geometría y una tabla de atributos vacía.

- Las consultas WFS rechazan parámetros de selección incompatibles con errores equivalentes a GeoServer. Combine las condiciones espaciales y de atributos en un solo filtro CQL/XML.

- Los totales, hits y la paginación agrupada de Shapefile WFS siguen GeoServer. Los conteos físicos se separan de las filas devueltas y los metadatos JSON son coherentes.

- Se corrigió el manejo de ejes de coordenadas en filtros WFS CQL BBOX con CRS omitido o en formato URN.

- Se corrigieron las consultas Shapefile que asociaban atributos y FID de otro registro con una fila DBF eliminada.

- Las capas Shapefile permiten ordenar atributos de texto y numéricos con filtros, paginación y selección de propiedades. La página anterior ya no se solapa con la actual y los campos de ordenación no válidos devuelven errores según la versión de WFS.

- Se corrigió el bloqueo incorrecto del guardado al usar varios esquemas en una misma conexión PostGIS. Se distinguen las tablas del mismo nombre y la visibilidad de las claves primarias; los reintentos conservan la clave de recuperación original.

- Se corrigió el bloqueo incorrecto de la preparación del guardado y la consulta del resultado de una capa seleccionada al conectar varios almacenes.

- Se corrigieron el atributo fid en inserciones WFS 1.0/1.1 y los ID compuestos existentes de capas cuyos nombres contienen puntos.

- Se añadió compatibilidad con nombres Unicode en las columnas de clave primaria de PostGIS.

- Las rutas REST globales de capas permiten modificar y eliminar, rechazando nombres ambiguos y cambios basados en un catálogo desactualizado.

- Se corrigió que WFS tratara un FID distinto con prefijo de espacio de nombres como una entidad existente al consultar, modificar o eliminar. Se conservan los ID válidos devueltos y los caracteres de las claves compuestas.

- WFS GetFeatureById devuelve el error NotFound correspondiente para destinos no resueltos. Se conservan las comprobaciones de permisos y los resultados JSON vacíos.

- Las respuestas de inserción WFS conservan los identificadores handle de las operaciones y se corrigen los resultados vacíos de versiones antiguas. Las ediciones cuya respuesta supera el límite de tamaño se revierten antes de confirmar.

- Se corrigieron el orden de coordenadas GML y los nombres CRS en consultas, filtros espaciales y ediciones WFS para evitar coordenadas intercambiadas.

- WFS normal ahora devuelve el ID real de la entidad al reutilizar una clave primaria eliminada. El historial de versiones sigue disponible mediante configuración explícita.

- Las inserciones de PostGIS con un ID existente ya no rechazan incorrectamente componentes de texto vacíos en claves compuestas.

- Las ediciones de entidades sin confirmar pueden restaurarse desde Mis operaciones de guardado sin un borrador del navegador, conservando la clave y la referencia originales para reintentarlas explícitamente.

- Las claves compuestas de texto de PostGIS conservan espacios, comas y Unicode al consultar y editar. Se corrigen las consultas por ID de WFS 2.0 y la decodificación de ID en las respuestas de guardado.

- Las cuentas de solo lectura ocultan la creación del catálogo y desactivan los botones de edición y eliminación.

- La edición de entidades impide cambiar claves primarias existentes y conserva las claves enteras grandes en borradores y solicitudes de guardado.
- WFS 2.0 ahora admite FEATUREID para consultar entidades con claves primarias compuestas.
- Los atributos numeric de PostGIS conservan valores grandes y precisión decimal en consultas, borradores y solicitudes de guardado.
- Las inserciones PostGIS distinguen las claves compuestas generadas de las solicitudes WFS 1.1 que usan un ID existente.
- Las tablas de atributos se actualizan tras añadir, editar o eliminar entidades.
- Las inserciones PostGIS rechazan antes de confirmar los ID que no se pueden volver a consultar y los ID públicos WFS demasiado largos.
- Al registrar o modificar un almacén PostGIS, puede elegir si se muestran los atributos de clave primaria.
- Los esquemas WFS y las respuestas GML conservan ahora el orden original de los atributos.
- El icono de la aplicación en Linux usa ahora el nuevo diseño de marca en 3D.

## What's new [pt]

- Adicionamos recuperação por base com rascunhos, leitura parcial TIFF e URLs públicas COG com referências de autenticação por variáveis de ambiente.

- A consulta direta de entradas FIX de Shapefile sem linha agora retorna o erro WFS compatível com GeoServer por versão, em vez de sucesso vazio.

- Shapefile converte dimensões como o GeoServer: arquivos XY descartam Z e arquivos XYZ usam 0 quando Z está ausente.

- Corrigida a interpretação consistente de nomes de campos CP1252 e EUC-KR nas consultas de esquema e ao salvar edições de Shapefile.

- O Admin separa a preparação da edição de Shapefile da permissão de escrita, com definições de codificação e fuso horário.

- A leitura Shapefile respeita os índices .fix do GeoServer, mantendo consultas FID nas linhas corretas após exclusões e adições. Alterações do índice invalidam os leitores em cache.

- A edição agora suporta GeoPackages em modo WAL. O conteúdo confirmado da base e do WAL é verificado em conjunto para preservar feições e resultados após reversão ou reinício.

- A inserção e atualização de feições GeoPackage preservam coordenadas Z. As regras de Z obrigatório, opcional ou proibido são aplicadas; dimensões inválidas revertem a gravação.

- Corrigida a ativação de GeoPackages preparados após terminar um processo de gravação. O último commit e a geração são verificados numa cópia privada; originais só de leitura, não preparados ou de outra geração não são alterados.

- O GeoPackage suporta manutenção de recuperação, mudança de geração e verificação do manifesto. Diferenças nos dados, resultados guardados ou esquema bloqueiam a escrita. O formato antigo só é migrado por preparação explícita.

- Uma API exclusiva para operadores prepara GeoPackages registados para edição. Verifica a versão da configuração e a geração de recuperação sem ativar escritas nem substituir informações de recuperação.

- O Admin permite ativar ou desativar a edição GeoPackage. A gravação é bloqueada se o arquivo não estiver preparado ou a geração de recuperação não corresponder.

- Corrigidos os espaços de nomes, a ordem e a herança do esquema dos nomes em GML WFS 1.1/2.0 compatível com GeoServer, preservando os campos do Admin e a proteção das chaves primárias.

- O GML compatível com GeoServer segue o servidor de referência ao omitir caracteres Unicode suplementares. JSON e os valores originais são preservados.

- O Admin permite definir o conjunto de caracteres e o fuso horário do Shapefile e alterar ou redefinir as configurações existentes.

- A leitura Shapefile respeita o conjunto de caracteres explícito, preserva Latin-1 e ordena inteiros grandes sem perder precisão.

- Formatos de estado mais recentes não suportados interrompem a recuperação para evitar substituir as configurações por um backup antigo.

- O tratamento da string "null" nas respostas JSON WFS compatíveis com GeoServer foi alinhado ao servidor de referência.

- Corrigidos os tipos inteiros do GeoPackage, preservando a precisão de 64 bits de inteiros grandes e IDs de feições.

- Corrigida a ordem das colunas Shapefile e os tipos de geometria GeoPackage nos esquemas WFS.

- Corrigidos os tipos inteiros de Shapefile e a leitura de inteiros grandes para evitar valores arredondados e respostas interrompidas. Os esquemas inteiros WFS 1.0 e a saída de propriedades vazias WFS 2.0 agora seguem o GeoServer.

- Corrigidas as consultas da primeira página e por FID de Shapefiles acima do limite do índice em memória. A contagem WFS 1.1 respeita a posição inicial e o limite de resultados.

- Corrigido o carregamento e a consulta de Shapefiles contendo apenas geometria com uma tabela de atributos vazia.

- As consultas WFS rejeitam parâmetros de seleção incompatíveis com erros equivalentes aos do GeoServer. Combine condições espaciais e de atributos em um único filtro CQL/XML.

- Totais, hits e paginação agrupada do Shapefile WFS seguem o GeoServer. Contagens físicas ficam separadas das linhas retornadas, com metadados JSON consistentes.

- Corrigido o tratamento dos eixos de coordenadas em filtros WFS CQL BBOX sem CRS ou com CRS no formato URN.

- Corrigidas consultas Shapefile que associavam atributos e FID de outro registro a uma linha DBF excluída.

- As camadas Shapefile permitem ordenar atributos de texto e numéricos com filtros, paginação e seleção de propriedades. A página anterior já não se sobrepõe à atual e os campos de ordenação inválidos devolvem erros adequados à versão WFS.

- Corrigido o bloqueio indevido ao salvar feições de vários esquemas na mesma conexão PostGIS. Tabelas com nomes iguais e a visibilidade das chaves primárias permanecem distintas, e as novas tentativas mantêm a chave de recuperação original.

- Corrigido o bloqueio indevido da preparação para salvar e da consulta de resultados da camada selecionada quando há vários armazenamentos conectados.

- Corrigido o atributo fid nas inserções WFS 1.0/1.1 e o tratamento de IDs compostos existentes em nomes de camadas com pontos.

- Adicionado suporte a nomes Unicode em colunas de chave primária do PostGIS.

- As rotas REST globais de camadas permitem atualizar e excluir, rejeitando nomes ambíguos e alterações baseadas em um catálogo desatualizado.

- Foi corrigido o WFS tratar um FID diferente com prefixo de namespace como uma feição existente ao consultar, alterar ou excluir. IDs válidos retornados e caracteres de chaves compostas são preservados.

- O WFS GetFeatureById retorna o erro NotFound correspondente para destinos não resolvidos. As verificações de permissão e os resultados JSON vazios são preservados.

- As respostas de inserção WFS preservam os identificadores handle das operações e os resultados vazios de versões antigas foram corrigidos. Edições cuja resposta excede o limite de tamanho são revertidas antes da confirmação.

- Corrigidos a ordem das coordenadas GML e os nomes CRS nas consultas, filtros espaciais e edições WFS para evitar coordenadas trocadas.

- O WFS normal agora retorna o ID real da feição ao reutilizar uma chave primária excluída. O histórico de versões permanece disponível quando configurado explicitamente.

- As inserções PostGIS com um ID existente deixaram de rejeitar incorretamente componentes de texto vazios em chaves compostas.

- As edições de elementos não confirmadas podem ser restauradas a partir das suas operações de gravação sem um rascunho do navegador, mantendo a chave e a referência originais para uma nova tentativa explícita.

- As chaves compostas de texto do PostGIS preservam espaços, vírgulas e Unicode nas consultas e edições. Foram corrigidas as consultas por ID do WFS 2.0 e a descodificação dos ID nas respostas de gravação.

- Contas de somente leitura ocultam a criação do catálogo e desativam os botões de edição e exclusão.

- A edição de feições impede alterações nas chaves primárias existentes e preserva chaves inteiras grandes em rascunhos e pedidos de gravação.
- O WFS 2.0 agora aceita FEATUREID para consultar feições com chaves primárias compostas.
- Os atributos numeric do PostGIS preservam valores grandes e precisão decimal em consultas, rascunhos e pedidos de gravação.
- As inserções PostGIS distinguem chaves compostas geradas de pedidos WFS 1.1 que usam um ID existente.
- As tabelas de atributos são atualizadas após adicionar, editar ou eliminar feições.
- As inserções PostGIS rejeitam antes da confirmação IDs que não podem ser consultados novamente e IDs públicos WFS demasiado longos.
- Ao registar ou atualizar um armazenamento PostGIS, pode escolher se os atributos de chave primária são apresentados.
- Os esquemas WFS e as respostas GML preservam agora a ordem original dos atributos.
- O ícone da aplicação no Linux passa a usar o novo design de marca em 3D.

## What's new [it]

- Aggiunti recupero per database con bozze, lettura parziale TIFF e URL pubblici COG con riferimenti di autenticazione tramite variabili di ambiente.

- La ricerca diretta di voci FIX Shapefile prive di record restituisce ora un errore WFS compatibile con GeoServer per versione, anziché un successo vuoto.

- Shapefile converte le dimensioni come GeoServer: i file XY scartano Z e i file XYZ usano 0 se Z manca.

- Corretta la gestione coerente dei nomi dei campi CP1252 ed EUC-KR nelle query dello schema e nel salvataggio delle modifiche Shapefile.

- Admin separa la preparazione alla modifica Shapefile dal consenso alla scrittura, con impostazioni per codifica e fuso orario.

- La lettura Shapefile rispetta gli indici .fix di GeoServer, associando le ricerche FID alle righe corrette dopo eliminazioni e aggiunte. Le modifiche all’indice invalidano i lettori in cache.

- La modifica supporta ora i GeoPackage in modalità WAL. I dati confermati di database e WAL sono verificati insieme per mantenere coerenti elementi e risultati dopo rollback e riavvio.

- Inserimenti e modifiche GeoPackage conservano le coordinate Z. Sono applicate le regole Z obbligatorio, facoltativo o vietato; dimensioni non valide annullano il salvataggio.

- Corretta l’attivazione dei GeoPackage preparati dopo l’arresto forzato del salvataggio. Ultimo commit e generazione vengono verificati in una copia privata; le origini di sola lettura, non preparate o di altra generazione restano invariate.

- GeoPackage supporta manutenzione di ripristino, cambio di generazione e verifica del manifesto. Differenze nei dati, risultati salvati o schema bloccano le scritture. Il formato precedente viene migrato solo con una preparazione esplicita.

- Una API riservata agli operatori prepara i GeoPackage registrati alla modifica. Verifica la versione della configurazione e la generazione di ripristino senza abilitare scritture o sostituire le informazioni di ripristino.

- Admin consente di attivare o disattivare la modifica GeoPackage. Le scritture sono bloccate se il file non è preparato o la generazione di ripristino non corrisponde.

- Corretti namespace, ordine ed ereditarietà dello schema dei nomi nel GML WFS 1.1/2.0 compatibile con GeoServer, mantenendo i campi Admin e la protezione delle chiavi primarie.

- Il GML compatibile con GeoServer segue il server di riferimento nell’omissione dei caratteri Unicode supplementari. JSON e valori originali sono preservati.

- Admin consente di impostare caratteri e fuso orario degli Shapefile e modificare o ripristinare le impostazioni esistenti.

- La lettura Shapefile rispetta il set di caratteri esplicito, conserva Latin-1 e ordina grandi interi senza perdita di precisione.

- I formati di stato più recenti non supportati interrompono il ripristino, evitando di sostituire le impostazioni con un backup precedente.

- La gestione della stringa "null" nelle risposte JSON WFS compatibili con GeoServer ora corrisponde al server di riferimento.

- Corretti i tipi interi GeoPackage, mantenendo la precisione a 64 bit dei numeri grandi e degli ID delle feature.

- Corretti l’ordine delle colonne Shapefile e i tipi di geometria GeoPackage negli schemi WFS.

- Corretti i tipi interi Shapefile e la lettura degli interi grandi, evitando arrotondamenti e risposte interrotte. Gli schemi interi WFS 1.0 e le proprietà vuote WFS 2.0 ora seguono GeoServer.

- Corrette le query della prima pagina e per FID degli Shapefile oltre il limite dell’indice in memoria. I conteggi WFS 1.1 rispettano posizione iniziale e limite dei risultati.

- Corretto il caricamento e l'interrogazione di Shapefile contenenti solo geometrie con una tabella degli attributi vuota.

- Le query WFS rifiutano parametri di selezione incompatibili con errori conformi a GeoServer. Combinare le condizioni spaziali e degli attributi in un unico filtro CQL/XML.

- Totali, hits e paginazione raggruppata Shapefile WFS seguono GeoServer. I conteggi fisici restano separati dalle righe restituite, con metadati JSON coerenti.

- Corretta la gestione degli assi delle coordinate nei filtri WFS CQL BBOX senza CRS o con CRS in formato URN.

- Corrette le query Shapefile che associavano attributi e FID di un altro record a una riga DBF eliminata.

- I layer Shapefile supportano l’ordinamento degli attributi testuali e numerici con filtri, paginazione e selezione delle proprietà. La pagina precedente non si sovrappone più a quella corrente e i campi di ordinamento non validi restituiscono errori appropriati alla versione WFS.

- Corretto il blocco errato del salvataggio con più schemi sulla stessa connessione PostGIS. Le tabelle omonime e la visibilità delle chiavi primarie restano distinte; i nuovi tentativi mantengono la chiave di recupero originale.

- Corretto il blocco errato della preparazione del salvataggio e della consultazione del risultato del layer selezionato con più archivi collegati.

- Corretti l’attributo fid negli inserimenti WFS 1.0/1.1 e gli ID composti esistenti per i nomi dei layer contenenti punti.

- Aggiunto il supporto ai nomi Unicode nelle colonne di chiave primaria PostGIS.

- Le rotte REST globali dei layer supportano modifica ed eliminazione, rifiutando nomi ambigui e modifiche basate su un catalogo non aggiornato.

- Corretto il problema per cui WFS trattava un FID diverso con prefisso di namespace come una feature esistente durante letture, modifiche ed eliminazioni. Gli ID validi restituiti e i caratteri delle chiavi composte sono preservati.

- WFS GetFeatureById restituisce l’errore NotFound appropriato per le destinazioni non risolte. I controlli di accesso e i risultati JSON vuoti restano invariati.

- Le risposte di inserimento WFS conservano gli identificatori handle delle operazioni e i risultati vuoti delle versioni precedenti sono corretti. Le modifiche con risposte oltre il limite di dimensione vengono annullate prima del commit.

- Corretti l’ordine delle coordinate GML e i nomi CRS nelle query, nei filtri spaziali e nelle modifiche WFS per evitare coordinate invertite.

- Il WFS ordinario ora restituisce l’ID effettivo della feature quando viene riutilizzata una chiave primaria eliminata. La cronologia delle versioni resta disponibile se configurata esplicitamente.

- Gli inserimenti PostGIS con un ID esistente non rifiutano più erroneamente i componenti testuali vuoti delle chiavi composite.

- Le modifiche alle geometrie non confermate possono essere ripristinate dalle proprie operazioni di salvataggio senza una bozza del browser, mantenendo chiave e riferimento originali per un nuovo tentativo esplicito.

- Le chiavi composite testuali PostGIS mantengono spazi, virgole e Unicode nelle query e nelle modifiche. Corrette le query per ID WFS 2.0 e la decodifica degli ID nelle risposte di salvataggio.

- Gli account di sola lettura nascondono la creazione del catalogo e disabilitano modifica ed eliminazione.

- La modifica delle entità impedisce di cambiare le chiavi primarie esistenti e preserva le grandi chiavi intere nelle bozze e nelle richieste di salvataggio.
- WFS 2.0 ora accetta FEATUREID per interrogare entità con chiavi primarie composte.
- Gli attributi numeric di PostGIS mantengono valori grandi e precisione decimale nelle query, nelle bozze e nelle richieste di salvataggio.
- Gli inserimenti PostGIS distinguono le chiavi composte generate dalle richieste WFS 1.1 con un ID esistente.
- Le tabelle degli attributi si aggiornano dopo aggiunte, modifiche o eliminazioni delle geometrie.
- Gli inserimenti PostGIS rifiutano prima del commit gli ID non più interrogabili e gli ID WFS pubblici troppo lunghi.
- Durante la registrazione o modifica di un archivio PostGIS è possibile scegliere se mostrare gli attributi della chiave primaria.
- Gli schemi WFS e le risposte GML mantengono ora l’ordine originale degli attributi.
- L'icona dell'app su Linux usa ora il nuovo design del marchio in 3D.

## What's new [ru]

- Добавлены восстановление правок по базам с сохранением черновиков, чтение окна TIFF и публичные URL COG со ссылками на аутентификацию через переменные окружения.

- Прямой запрос оставшихся записей FIX Shapefile без строки теперь возвращает совместимую с GeoServer ошибку соответствующей версии WFS вместо пустого успешного ответа.

- Размерности Shapefile сохраняются как в GeoServer: файлы XY отбрасывают Z, а файлы XYZ используют 0 при отсутствии Z.

- Исправлена согласованная обработка имён полей CP1252 и EUC-KR при чтении схемы и сохранении изменений Shapefile.

- В Admin добавлены отдельные настройки подготовки редактирования Shapefile и разрешения записи, а также кодировки и часового пояса.

- Чтение Shapefile учитывает индексы .fix GeoServer: запросы FID находят правильные строки после удаления и добавления. Изменение индекса делает старый кеш чтения недействительным.

- Добавлена поддержка редактирования GeoPackage в режиме WAL. Зафиксированные данные базы и WAL проверяются совместно, сохраняя согласованность объектов и результатов после отката и перезапуска.

- При добавлении и изменении объектов GeoPackage сохраняются координаты Z. Учитываются обязательные, необязательные и запрещённые значения Z; неверная размерность отменяет сохранение.

- Исправлена активация подготовленных GeoPackage после принудительного завершения сохранения. Последний коммит и поколение проверяются в частной копии; исходники только для чтения, без подготовки или другого поколения не меняются.

- GeoPackage поддерживает обслуживание восстановления, смену поколения и проверку манифеста. Отличия данных, сохранённых результатов или схемы блокируют возобновление записи. Старый формат переносится только явной подготовкой.

- API только для операторов подготавливает зарегистрированные GeoPackage к редактированию. Он проверяет версию настроек и поколение восстановления, не разрешая запись и не заменяя данные восстановления.

- В Admin можно включать и отключать редактирование GeoPackage. Запись блокируется для неподготовленного файла или при несовпадении поколения восстановления.

- Исправлены пространства имён, порядок и наследование схемы имён в совместимом с GeoServer GML WFS 1.1/2.0. Сохранены поля редактирования Admin и защита первичных ключей.

- Совместимый с GeoServer GML пропускает дополнительные символы Unicode так же, как эталонный сервер. JSON и исходные значения сохранены.

- В Admin можно задать кодировку и часовой пояс Shapefile, а также изменить или сбросить настройки существующего хранилища.

- Чтение Shapefile учитывает явно заданную кодировку, сохраняет символы Latin-1 и точность сортировки больших целых чисел.

- Неподдерживаемый новый формат состояния останавливает восстановление, чтобы настройки не заменялись старой резервной копией.

- Обработка строки "null" в ответах WFS JSON, совместимых с GeoServer, приведена в соответствие с эталонным сервером.

- Исправлены типы целочисленных столбцов GeoPackage с сохранением 64-битной точности больших чисел и идентификаторов объектов.

- Исправлены порядок столбцов Shapefile и типы геометрии GeoPackage в схемах WFS.

- Исправлены целочисленные типы Shapefile и чтение больших целых чисел, чтобы избежать округления и обрыва ответов. Целочисленные схемы WFS 1.0 и вывод пустых свойств WFS 2.0 теперь соответствуют GeoServer.

- Исправлены запросы первой страницы и по FID для Shapefile, превышающих лимит индекса в памяти. Подсчёт WFS 1.1 учитывает начальную позицию и лимит результатов.

- Исправлены загрузка и запросы Shapefile, содержащих только геометрию с пустой таблицей атрибутов.

- Запросы WFS отклоняют несовместимые параметры выбора с ошибками, соответствующими GeoServer. Пространственные условия и условия атрибутов следует объединять в одном фильтре CQL/XML.

- Общие количества, hits и групповая пагинация Shapefile WFS приведены к поведению GeoServer. Физические количества отделены от возвращённых строк, метаданные счётчиков JSON согласованы.

- Исправлена обработка осей координат в фильтрах WFS CQL BBOX без CRS или с CRS в формате URN.

- Исправлена ошибка запросов Shapefile, при которой удалённой строке DBF присваивались атрибуты и FID другой записи.

- Слои Shapefile поддерживают сортировку текстовых и числовых атрибутов с фильтрами, постраничным просмотром и выбором свойств. Предыдущая страница больше не пересекается с текущей, а неверные поля сортировки возвращают ошибки в соответствии с версией WFS.

- Исправлена ошибочная блокировка сохранения объектов при работе с несколькими схемами через одно подключение PostGIS. Одноимённые таблицы и настройки видимости первичных ключей различаются, а повторные попытки сохраняют исходный ключ восстановления.

- Исправлена ошибочная блокировка подготовки сохранения и просмотра результата выбранного слоя при подключении нескольких хранилищ.

- Исправлена обработка атрибута fid при вставке WFS 1.0/1.1 и существующих составных ID для слоёв с точками в имени.

- Добавлена поддержка имён Unicode для столбцов первичного ключа PostGIS.

- Глобальные REST-маршруты слоёв поддерживают изменение и удаление, отклоняя неоднозначные имена и изменения на основе устаревшего каталога.

- Исправлено распознавание WFS другого FID с префиксом пространства имен как существующего объекта при чтении, изменении и удалении. Корректные возвращаемые ID и символы составных ключей сохранены.

- WFS GetFeatureById возвращает соответствующую ошибку NotFound для неразрешимых целей запроса. Проверки прав и пустые результаты JSON сохранены.

- Ответы вставки WFS сохраняют идентификаторы операций handle; исправлены пустые результаты вставки в старых версиях. Изменения с ответом сверх ограничения размера откатываются до фиксации.

- Исправлены порядок координат GML и обработка имён CRS в запросах, пространственных фильтрах и изменениях WFS для предотвращения перестановки координат.

- Обычный WFS теперь возвращает актуальный ID объекта при повторном использовании удалённого первичного ключа. История версий доступна при явной настройке.

- Исправлено ошибочное отклонение пустых текстовых компонентов составного ключа при вставке PostGIS с существующим ID.

- Неподтверждённые изменения объектов можно восстановить из своих операций сохранения без черновика браузера, сохранив исходный ключ и базовое состояние для явного повтора.

- Пробелы, запятые и Unicode в текстовых составных ключах PostGIS сохраняются при запросах и редактировании. Исправлены запросы по ID WFS 2.0 и декодирование ID в ответах сохранения.

- Для учётных записей только для чтения скрыто создание каталога и отключены кнопки изменения и удаления.

- Редактор объектов запрещает изменение существующих первичных ключей и точно сохраняет большие целочисленные ключи в черновиках и запросах на сохранение.
- WFS 2.0 теперь поддерживает FEATUREID для запросов объектов с составными первичными ключами.
- Атрибуты numeric PostGIS сохраняют большие значения и десятичную точность в запросах, черновиках и запросах на сохранение.
- При добавлении объектов PostGIS различаются создание составных ключей и запросы WFS 1.1 с существующим ID.
- Таблицы атрибутов обновляются после добавления, изменения или удаления объектов.
- При добавлении в PostGIS до фиксации отклоняются ID, недоступные для повторного запроса, и слишком длинные публичные ID WFS.
- При регистрации или изменении хранилища PostGIS можно выбрать, показывать ли атрибуты первичного ключа.
- Схемы WFS и ответы GML теперь сохраняют исходный порядок атрибутов.
- Значок приложения в Linux теперь выполнен в новом объёмном фирменном стиле.

## What's new [uk]

- Додано відновлення правок за базами зі збереженням чернеток, читання вікна TIFF і публічні URL COG із посиланнями на автентифікацію через змінні середовища.

- Прямий запит залишкових записів FIX Shapefile без рядка тепер повертає сумісну з GeoServer помилку відповідної версії WFS замість порожньої успішної відповіді.

- Розмірності Shapefile зберігаються як у GeoServer: файли XY відкидають Z, а файли XYZ використовують 0 за відсутності Z.

- Виправлено узгоджене оброблення назв полів CP1252 та EUC-KR під час читання схеми й збереження змін Shapefile.

- В Admin додано окремі налаштування підготовки редагування Shapefile та дозволу запису, а також кодування й часового поясу.

- Читання Shapefile враховує індекси .fix GeoServer: запити FID знаходять правильні рядки після видалення й додавання. Зміна індексу скасовує старий кеш читання.

- Додано редагування GeoPackage у режимі WAL. Зафіксовані дані бази й WAL перевіряються разом, зберігаючи узгодженість об’єктів і результатів після відкату та перезапуску.

- Додавання та зміна об’єктів GeoPackage зберігають координати Z. Дотримуються правила обов’язкового, необов’язкового й забороненого Z; неправильна розмірність скасовує збереження.

- Виправлено активацію підготовлених GeoPackage після примусового завершення збереження. Останній коміт і покоління перевіряються у приватній копії; джерела лише для читання, без підготовки або іншого покоління не змінюються.

- GeoPackage підтримує обслуговування відновлення, зміну покоління та перевірку маніфесту. Відмінності даних, збережених результатів або схеми блокують поновлення запису. Старий формат переноситься лише явною підготовкою.

- API лише для операторів готує зареєстровані GeoPackage до редагування. Він перевіряє версію налаштувань і покоління відновлення, не дозволяючи запис і не замінюючи дані відновлення.

- В Admin можна вмикати й вимикати редагування GeoPackage. Запис блокується для непідготовленого файлу або за невідповідності покоління відновлення.

- Виправлено простори імен, порядок і успадкування схеми імен у сумісному з GeoServer GML WFS 1.1/2.0. Збережено поля редагування Admin і захист первинних ключів.

- Сумісний із GeoServer GML пропускає додаткові символи Unicode так само, як еталонний сервер. JSON і початкові значення збережено.

- В Admin можна задати кодування й часовий пояс Shapefile, а також змінити або скинути налаштування наявного сховища.

- Читання Shapefile враховує явно задане кодування, зберігає символи Latin-1 і точність сортування великих цілих чисел.

- Непідтримуваний новий формат стану зупиняє відновлення, щоб налаштування не замінювалися старою резервною копією.

- Обробку рядка "null" у відповідях WFS JSON, сумісних із GeoServer, узгоджено з еталонним сервером.

- Виправлено типи цілочисельних стовпців GeoPackage зі збереженням 64-бітної точності великих чисел та ідентифікаторів об’єктів.

- Виправлено порядок стовпців Shapefile і типи геометрії GeoPackage у схемах WFS.

- Виправлено цілочисельні типи Shapefile та читання великих цілих чисел, щоб уникнути округлення значень і обриву відповідей. Цілочисельні схеми WFS 1.0 і виведення порожніх властивостей WFS 2.0 тепер відповідають GeoServer.

- Виправлено запити першої сторінки та за FID для Shapefile, що перевищують ліміт індексу в пам’яті. Підрахунок WFS 1.1 враховує початкову позицію та ліміт результатів.

- Виправлено завантаження й запити до Shapefile, які містять лише геометрію з порожньою таблицею атрибутів.

- Запити WFS відхиляють несумісні параметри вибору з помилками, що відповідають GeoServer. Просторові умови й умови атрибутів слід поєднувати в одному фільтрі CQL/XML.

- Загальні кількості, hits і групову пагінацію Shapefile WFS узгоджено з GeoServer. Фізичні кількості відокремлено від повернутих рядків, метадані лічильників JSON узгоджено.

- Виправлено обробку осей координат у фільтрах WFS CQL BBOX без CRS або з CRS у форматі URN.

- Виправлено помилку запитів Shapefile, через яку видаленому рядку DBF призначалися атрибути та FID іншого запису.

- Шари Shapefile підтримують сортування текстових і числових атрибутів із фільтрами, поділом на сторінки та вибором властивостей. Попередня сторінка більше не перекривається з поточною, а недійсні поля сортування повертають помилки відповідно до версії WFS.

- Виправлено помилкове блокування збереження об’єктів із кількох схем через одне підключення PostGIS. Однойменні таблиці та видимість первинних ключів залишаються розділеними, а повторні спроби зберігають початковий ключ відновлення.

- Виправлено помилкове блокування підготовки збереження та перегляду результату вибраного шару за підключення кількох сховищ.

- Виправлено обробку атрибута fid під час вставлення WFS 1.0/1.1 і наявних складених ID для шарів із крапками в назві.

- Додано підтримку назв Unicode для стовпців первинного ключа PostGIS.

- Глобальні REST-маршрути шарів підтримують зміну та видалення, відхиляючи неоднозначні назви й зміни на основі застарілого каталогу.

- Виправлено розпізнавання WFS іншого FID із префіксом простору імен як наявного об’єкта під час читання, зміни й видалення. Коректні повернуті ID та символи складених ключів збережено.

- WFS GetFeatureById повертає відповідну помилку NotFound для нерозпізнаних цілей запиту. Перевірки прав і порожні результати JSON збережено.

- Відповіді вставлення WFS зберігають ідентифікатори операцій handle; виправлено порожні результати вставлення у старих версіях. Зміни з відповіддю понад обмеження розміру відкочуються до фіксації.

- Виправлено порядок координат GML та обробку назв CRS у запитах, просторових фільтрах і редагуванні WFS, щоб запобігти переставленню координат.

- Звичайний WFS тепер повертає актуальний ID об’єкта при повторному використанні видаленого первинного ключа. Історія версій доступна за явного налаштування.

- Виправлено помилкове відхилення порожніх текстових компонентів складеного ключа під час вставлення PostGIS з наявним ID.

- Непідтверджені зміни об’єктів можна відновити зі своїх операцій збереження без чернетки браузера, зберігши початковий ключ і базовий стан для явного повтору.

- Пробіли, коми та Unicode у текстових складених ключах PostGIS зберігаються під час запитів і редагування. Виправлено запити за ID WFS 2.0 та декодування ID у відповідях збереження.

- Для облікових записів лише для читання приховано створення каталогу та вимкнено кнопки редагування й видалення.

- Редактор об’єктів запобігає зміні наявних первинних ключів і точно зберігає великі цілочисельні ключі в чернетках та запитах на збереження.
- WFS 2.0 тепер підтримує FEATUREID для запитів об’єктів зі складеними первинними ключами.
- Атрибути numeric PostGIS зберігають великі значення та десяткову точність у запитах, чернетках і запитах на збереження.
- Під час додавання об’єктів PostGIS розрізняє створення складених ключів і запити WFS 1.1 з наявним ID.
- Таблиці атрибутів оновлюються після додавання, редагування або видалення об’єктів.
- Під час додавання в PostGIS до фіксації відхиляються ID, недоступні для повторного запиту, і надто довгі публічні ID WFS.
- Під час реєстрації або зміни сховища PostGIS можна вибрати, чи показувати атрибути первинного ключа.
- Схеми WFS і відповіді GML тепер зберігають початковий порядок атрибутів.
- Значок застосунку в Linux тепер має новий об’ємний фірмовий дизайн.

## What's new [pl]

- Dodano odzyskiwanie edycji według bazy ze szkicami, odczyt okna TIFF i publiczne URL COG z odwołaniami uwierzytelniania do zmiennych środowiskowych.

- Bezpośrednie zapytanie o pozostałe wpisy FIX Shapefile bez rekordu zwraca teraz błąd WFS zgodny z GeoServer dla danej wersji zamiast pustego sukcesu.

- Shapefile przelicza wymiary jak GeoServer: pliki XY pomijają Z, a pliki XYZ stosują 0, gdy brakuje Z.

- Poprawiono spójne odczytywanie nazw pól CP1252 i EUC-KR w zapytaniach o schemat i podczas zapisywania zmian Shapefile.

- Admin rozdziela przygotowanie edycji Shapefile i zgodę na zapis oraz udostępnia ustawienia kodowania i strefy czasowej.

- Odczyt Shapefile respektuje indeksy .fix GeoServer, dzięki czemu zapytania FID wskazują właściwe wiersze po usunięciach i dodaniu danych. Zmiana indeksu unieważnia pamięć podręczną odczytu.

- Edycja obsługuje teraz GeoPackage w trybie WAL. Zatwierdzone dane bazy i WAL są sprawdzane razem, zachowując spójność obiektów i wyników po wycofaniu oraz ponownym uruchomieniu.

- Dodawanie i aktualizacja obiektów GeoPackage zachowują współrzędne Z. Respektowane są wymagane, opcjonalne i zabronione wartości Z; błędny wymiar wycofuje zapis.

- Naprawiono aktywację przygotowanych GeoPackage po przerwaniu zapisu. Ostatni commit i generacja są sprawdzane w prywatnej kopii; źródła tylko do odczytu, nieprzygotowane lub innej generacji pozostają bez zmian.

- GeoPackage obsługuje konserwację odzyskiwania, zmianę generacji i weryfikację manifestu. Różnice danych, zapisanych wyników lub schematu blokują zapis. Stary format jest migrowany tylko przy jawnej operacji przygotowania.

- API tylko dla operatorów przygotowuje zarejestrowane GeoPackage do edycji. Sprawdza wersję konfiguracji i generację odzyskiwania bez włączania zapisu ani zastępowania danych odzyskiwania.

- Admin pozwala włączać i wyłączać edycję GeoPackage. Zapis jest blokowany dla nieprzygotowanych plików lub niezgodnej generacji odzyskiwania.

- Poprawiono przestrzenie nazw, kolejność i dziedziczenie schematu nazw w GML WFS 1.1/2.0 zgodnym z GeoServer, zachowując pola edycji Admin i ochronę kluczy głównych.

- GML zgodny z GeoServer pomija uzupełniające znaki Unicode tak jak serwer referencyjny. JSON i oryginalne wartości są zachowane.

- Admin pozwala ustawić kodowanie i strefę czasową Shapefile oraz zmieniać lub resetować ustawienia istniejącego magazynu.

- Odczyt Shapefile respektuje jawne kodowanie, zachowuje znaki Latin-1 i precyzyjnie sortuje duże liczby całkowite.

- Nieobsługiwany nowszy format stanu zatrzymuje odzyskiwanie, aby starsza kopia zapasowa nie zastąpiła ustawień.

- Obsługę ciągu "null" w odpowiedziach WFS JSON zgodnych z GeoServer dopasowano do serwera referencyjnego.

- Poprawiono typy całkowite GeoPackage, zachowując 64-bitową precyzję dużych liczb i identyfikatorów obiektów.

- Poprawiono kolejność kolumn Shapefile i typy geometrii GeoPackage w schematach WFS.

- Poprawiono typy całkowite Shapefile i odczyt dużych liczb całkowitych, eliminując zaokrąglenia i przerwane odpowiedzi. Schematy całkowite WFS 1.0 i puste właściwości WFS 2.0 są teraz zgodne z GeoServer.

- Naprawiono zapytania o pierwszą stronę i FID dla Shapefile przekraczających limit indeksu w pamięci. Liczniki WFS 1.1 uwzględniają pozycję początkową i limit wyników.

- Naprawiono wczytywanie i odpytywanie plików Shapefile zawierających wyłącznie geometrię z pustą tabelą atrybutów.

- Zapytania WFS odrzucają niezgodne parametry wyboru z błędami zgodnymi z GeoServerem. Warunki przestrzenne i atrybutowe należy łączyć w jednym filtrze CQL/XML.

- Sumy, hits i stronicowanie grupowe Shapefile WFS są zgodne z GeoServerem. Liczby fizyczne są oddzielone od zwracanych wierszy, a metadane liczników JSON są spójne.

- Poprawiono obsługę osi współrzędnych w filtrach WFS CQL BBOX bez CRS lub z CRS w formacie URN.

- Naprawiono zapytania Shapefile, które przypisywały atrybuty i FID innego rekordu do usuniętego wiersza DBF.

- Warstwy Shapefile obsługują sortowanie atrybutów tekstowych i liczbowych wraz z filtrami, stronicowaniem i wyborem właściwości. Poprzednia strona nie nakłada się już na bieżącą, a nieprawidłowe pola sortowania zwracają błędy odpowiednie dla wersji WFS.

- Poprawiono błędne blokowanie zapisu obiektów z wielu schematów w jednym połączeniu PostGIS. Tabele o tych samych nazwach i widoczność kluczy głównych pozostają rozdzielone, a ponowienia zachowują pierwotny klucz odzyskiwania.

- Poprawiono błędne blokowanie przygotowania zapisu i sprawdzania wyniku dla wybranej warstwy przy podłączeniu wielu magazynów.

- Poprawiono obsługę atrybutu fid przy wstawianiu WFS 1.0/1.1 oraz istniejących identyfikatorów złożonych warstw z kropkami w nazwie.

- Dodano obsługę nazw Unicode w kolumnach klucza głównego PostGIS.

- Globalne ścieżki REST warstw obsługują aktualizację i usuwanie, odrzucając niejednoznaczne nazwy i zmiany oparte na nieaktualnym katalogu.

- Naprawiono traktowanie przez WFS innego FID z prefiksem przestrzeni nazw jako istniejącego obiektu przy odczycie, zmianie i usuwaniu. Prawidłowe zwracane ID i znaki kluczy złożonych są zachowane.

- WFS GetFeatureById zwraca właściwy błąd NotFound dla nierozpoznanych celów. Zachowano kontrole uprawnień i puste wyniki JSON.

- Odpowiedzi na wstawianie WFS zachowują identyfikatory operacji handle; poprawiono puste wyniki starszych wersji. Zmiany przekraczające limit rozmiaru odpowiedzi są wycofywane przed zatwierdzeniem.

- Poprawiono kolejność współrzędnych GML i obsługę nazw CRS w zapytaniach, filtrach przestrzennych i edycji WFS, aby zapobiec zamianie współrzędnych.

- Zwykły WFS zwraca teraz rzeczywisty identyfikator obiektu przy ponownym użyciu usuniętego klucza głównego. Historia wersji pozostaje dostępna po jawnym skonfigurowaniu.

- Wstawianie w PostGIS z istniejącym ID nie odrzuca już błędnie pustych składników tekstowych kluczy złożonych.

- Niepotwierdzone zmiany obiektów można przywrócić z własnych operacji zapisu bez szkicu przeglądarki, zachowując pierwotny klucz i stan bazowy do jawnego ponowienia.

- Tekstowe klucze złożone PostGIS zachowują spacje, przecinki i Unicode podczas zapytań i edycji. Poprawiono zapytania WFS 2.0 według ID oraz dekodowanie ID w odpowiedziach zapisu.

- Konta tylko do odczytu nie pokazują tworzenia katalogu i mają wyłączone przyciski edycji oraz usuwania.

- Edycja obiektów blokuje zmiany istniejących kluczy głównych i zachowuje duże klucze całkowite w szkicach oraz żądaniach zapisu.
- WFS 2.0 obsługuje teraz FEATUREID do wyszukiwania obiektów ze złożonymi kluczami głównymi.
- Atrybuty numeric PostGIS zachowują duże wartości i precyzję dziesiętną w zapytaniach, szkicach oraz żądaniach zapisu.
- Wstawianie PostGIS rozróżnia generowane klucze złożone i żądania WFS 1.1 używające istniejącego ID.
- Tabele atrybutów odświeżają się po dodaniu, edycji lub usunięciu obiektów.
- Wstawianie w PostGIS odrzuca przed zatwierdzeniem identyfikatory, których nie można ponownie wyszukać, i zbyt długie publiczne identyfikatory WFS.
- Podczas rejestrowania lub aktualizacji magazynu PostGIS można wybrać widoczność atrybutów klucza głównego.
- Schematy WFS i odpowiedzi GML zachowują teraz źródłową kolejność atrybutów.
- Ikona aplikacji w systemie Linux ma teraz nowy, trójwymiarowy wygląd marki.

## What's new [cs]

- Přidána obnova úprav podle databáze s koncepty, čtení okna TIFF a veřejné URL COG s odkazy na ověření pomocí proměnných prostředí.

- Přímý dotaz na zbylé záznamy FIX Shapefile bez řádku nyní vrací chybu WFS kompatibilní s GeoServerem podle verze místo prázdného úspěchu.

- Shapefile převádí rozměry jako GeoServer: soubory XY vynechají Z a soubory XYZ použijí 0, pokud Z chybí.

- Opraveno jednotné zpracování názvů polí CP1252 a EUC-KR při dotazování na schéma a ukládání úprav Shapefile.

- Admin odděluje přípravu úprav Shapefile a povolení zápisu a umožňuje nastavit znakovou sadu a časové pásmo.

- Čtení Shapefile respektuje identifikační indexy .fix GeoServeru, takže dotazy FID vracejí správné řádky po odstranění i přidání. Změna indexu zneplatní starou čtecí mezipaměť.

- Úpravy nyní podporují GeoPackage v režimu WAL. Potvrzená data databáze a WAL se kontrolují společně, aby prvky a výsledky zůstaly konzistentní po vrácení změn i restartu.

- Vkládání a úpravy prvků GeoPackage zachovávají souřadnice Z. Dodržují se povinné, volitelné a zakázané hodnoty Z; neplatná dimenze vrátí uložení zpět.

- Opravena aktivace připravených GeoPackage po násilném ukončení ukládání. Poslední commit a generace se ověřují v soukromé kopii; zdroje jen pro čtení, nepřipravené nebo jiné generace se nemění.

- GeoPackage podporuje údržbu obnovy, změnu generace a ověření manifestu. Rozdíly dat, uložených výsledků nebo schématu blokují zápis. Starý formát se migruje pouze výslovnou přípravou.

- API pouze pro operátory připraví registrované GeoPackage k úpravám. Ověří verzi konfigurace a generaci obnovy bez povolení zápisu či nahrazení údajů obnovy.

- Admin umožňuje zapnout či vypnout úpravy GeoPackage. Zápis je blokován u nepřipraveného souboru nebo při neshodě generace obnovy.

- Opraveny jmenné prostory, pořadí a dědičnost schématu názvů v GML WFS 1.1/2.0 kompatibilním s GeoServer. Pole Admin a ochrana primárních klíčů zůstávají zachovány.

- GML kompatibilní s GeoServer vynechává doplňkové znaky Unicode stejně jako referenční server. JSON a původní hodnoty zůstávají zachovány.

- Admin umožňuje nastavit znakovou sadu a časové pásmo Shapefile a změnit nebo obnovit nastavení stávajícího úložiště.

- Čtení Shapefile respektuje explicitní kódování, zachovává znaky Latin-1 a řadí velká celá čísla bez ztráty přesnosti.

- Nepodporovaný novější formát stavu zastaví obnovu, aby nastavení nebylo nahrazeno starší zálohou.

- Zpracování řetězce "null" v odpovědích WFS JSON kompatibilních s GeoServer nyní odpovídá referenčnímu serveru.

- Opraveny celočíselné typy GeoPackage při zachování 64bitové přesnosti velkých čísel a identifikátorů prvků.

- Opraveno pořadí sloupců Shapefile a typy geometrie GeoPackage ve schématech WFS.

- Opraveny celočíselné typy Shapefile a čtení velkých celých čísel, aby nedocházelo k zaokrouhlení a přerušení odpovědí. Celočíselná schémata WFS 1.0 a prázdné vlastnosti WFS 2.0 nyní odpovídají GeoServer.

- Opraveny dotazy na první stránku a FID u Shapefile přesahujících limit indexu v paměti. Počty WFS 1.1 zohledňují počáteční pozici a limit výsledků.

- Opraveno načítání a dotazování souborů Shapefile obsahujících pouze geometrii s prázdnou atributovou tabulkou.

- Dotazy WFS nyní odmítají neslučitelné parametry výběru chybami odpovídajícími GeoServeru. Prostorové a atributové podmínky kombinujte v jednom filtru CQL/XML.

- Celkové počty, hits a stránkování skupin Shapefile WFS odpovídají GeoServeru. Fyzické počty jsou odděleny od vrácených řádků a metadata počtů JSON jsou konzistentní.

- Opraveno zpracování souřadnicových os ve filtrech WFS CQL BBOX bez CRS nebo s CRS ve formátu URN.

- Opravena chyba dotazů Shapefile, která přiřazovala atributy a FID jiného záznamu k odstraněnému řádku DBF.

- Vrstvy Shapefile podporují řazení textových a číselných atributů s filtry, stránkováním a výběrem vlastností. Předchozí stránka se již nepřekrývá s aktuální a neplatná pole řazení vracejí chyby podle verze WFS.

- Opraveno chybné blokování ukládání prvků z více schémat v jednom připojení PostGIS. Stejnojmenné tabulky a viditelnost primárních klíčů zůstávají oddělené a opakování zachovávají původní klíč obnovy.

- Opraveno chybné blokování přípravy uložení a dotazu na výsledek vybrané vrstvy při připojení více úložišť.

- Opravena obsluha atributu fid při vkládání WFS 1.0/1.1 a existujících složených ID u vrstev s tečkami v názvu.

- Přidána podpora názvů Unicode u sloupců primárního klíče PostGIS.

- Globální REST cesty vrstev podporují úpravy a mazání a odmítají nejednoznačné názvy i změny založené na zastaralém katalogu.

- Opraveno rozpoznávání jiného FID s předponou jmenného prostoru jako existujícího prvku při čtení, změně a mazání WFS. Platná vrácená ID a znaky složených klíčů zůstávají zachovány.

- WFS GetFeatureById vrací odpovídající chybu NotFound pro nerozpoznané cíle. Kontroly oprávnění a prázdné výsledky JSON zůstávají zachovány.

- Odpovědi vložení WFS zachovávají identifikátory operací handle a prázdné výsledky starších verzí byly opraveny. Úpravy překračující limit velikosti odpovědi se vrátí před potvrzením.

- Opraveno pořadí souřadnic GML a zpracování názvů CRS v dotazech, prostorových filtrech a úpravách WFS, aby nedocházelo k záměně souřadnic.

- Běžné WFS nyní vrací skutečné ID prvku při opětovném použití odstraněného primárního klíče. Historie verzí je nadále dostupná při výslovném nastavení.

- Vkládání do PostGIS s existujícím ID již chybně neodmítá prázdné textové části složených klíčů.

- Nepotvrzené úpravy prvků lze obnovit z vlastních operací ukládání bez konceptu v prohlížeči, se zachováním původního klíče a výchozího stavu pro výslovné opakování.

- Textové složené klíče PostGIS zachovávají při dotazech a úpravách mezery, čárky a Unicode. Opraveny dotazy WFS 2.0 podle ID a dekódování ID v odpovědích na uložení.

- Účty pouze pro čtení nezobrazují vytvoření katalogu a mají vypnutá tlačítka úprav a odstranění.

- Úpravy prvků brání změnám stávajících primárních klíčů a přesně zachovávají velké celočíselné klíče v konceptech a požadavcích na uložení.
- WFS 2.0 nyní přijímá FEATUREID pro dotazy na prvky se složeným primárním klíčem.
- Atributy numeric PostGIS zachovávají velké hodnoty a desetinnou přesnost v dotazech, konceptech i požadavcích na uložení.
- Vkládání PostGIS rozlišuje generované složené klíče a požadavky WFS 1.1 s existujícím ID.
- Tabulky atributů se aktualizují po přidání, úpravě nebo odstranění prvků.
- Vkládání do PostGIS před potvrzením odmítá ID, která nelze znovu vyhledat, a příliš dlouhá veřejná ID WFS.
- Při registraci nebo úpravě úložiště PostGIS lze zvolit zobrazení atributů primárního klíče.
- Schémata WFS a odpovědi GML nyní zachovávají původní pořadí atributů.
- Ikona aplikace v Linuxu nyní používá nový 3D design značky.

## What's new [hu]

- Új: adatbázisonkénti szerkesztés-helyreállítás piszkozatokkal, TIFF-ablakolvasás és nyilvános COG URL-ek környezeti változókra mutató hitelesítési hivatkozásokkal.

- A sor nélküli, megmaradt Shapefile FIX-bejegyzések közvetlen lekérdezése üres siker helyett a verziónak megfelelő, GeoServer-kompatibilis WFS-hibát ad.

- A Shapefile mentése a GeoServer dimenziókezelését követi: az XY fájlok elhagyják a Z értéket, az XYZ fájlok hiányzó Z esetén 0-t használnak.

- A Shapefile sémalekérdezései és szerkesztéseinek mentése most egységesen kezeli a CP1252 és EUC-KR mezőneveket.

- Az Admin külön kezeli a Shapefile-szerkesztés előkészítését és az írás engedélyezését, valamint a karakterkészletet és az időzónát.

- A Shapefile-olvasás figyelembe veszi a GeoServer .fix azonosítóindexeit, így törlés és hozzáadás után is a megfelelő sorokat adja vissza a FID-keresés. Az index változása érvényteleníti a régi olvasási gyorsítótárat.

- A szerkesztés már támogatja a WAL módú GeoPackage-fájlokat. Az adatbázis és a WAL véglegesített tartalma együtt kerül ellenőrzésre, megőrizve az elemek és eredmények összhangját visszagörgetéskor és újraindításkor.

- A GeoPackage-elemek beszúrása és módosítása megőrzi a Z-koordinátákat. A kötelező, opcionális és tiltott Z-beállítások érvényesülnek; hibás dimenzió esetén a mentés visszagörgetődik.

- Javítva az előkészített GeoPackage aktiválása a mentés kényszerített leállítása után. Az utolsó commit és generáció privát másolatban ellenőrzött; az írásvédett, előkészítetlen vagy más generációjú forrás változatlan marad.

- A GeoPackage támogatja a helyreállítási karbantartást, generációváltást és jegyzékellenőrzést. Az adatok, mentett eredmények vagy séma eltérései blokkolják az írást. A régi formátum csak kifejezett előkészítéssel migrálható.

- Csak az üzemeltetőknek elérhető API készíti elő a regisztrált GeoPackage fájlokat szerkesztésre. Ellenőrzi a konfiguráció verzióját és a helyreállítási generációt, írás engedélyezése vagy a helyreállítási adatok felülírása nélkül.

- Az Admin felületen be- és kikapcsolható a GeoPackage szerkesztése. Előkészítetlen fájl vagy eltérő helyreállítási generáció esetén az írás tiltott.

- Javítottuk a nevek névterét, sorrendjét és sémaöröklését a GeoServer-kompatibilis WFS 1.1/2.0 GML-ben, megőrizve az Admin szerkesztőmezőit és az elsődleges kulcsok védelmét.

- A GeoServer-kompatibilis GML a referenciaszerverrel egyezően hagyja ki a kiegészítő Unicode-karaktereket. A JSON és az eredeti értékek megmaradnak.

- Az Adminban beállítható a Shapefile karakterkészlete és időzónája, valamint módosíthatók vagy alaphelyzetbe állíthatók a meglévő tároló beállításai.

- A Shapefile beolvasása figyelembe veszi a megadott kódolást, megőrzi a Latin-1 karaktereket és a nagy egész számok rendezési pontosságát.

- A nem támogatott újabb állapotformátum leállítja a helyreállítást, így a beállításokat nem írja felül egy régebbi biztonsági másolat.

- A GeoServer-kompatibilis WFS JSON-válaszok "null" szövegének kezelése most a referenciaszerverhez igazodik.

- Javítottuk a GeoPackage egész számoszlopainak típusát, megőrizve a nagy számok és elem-azonosítók 64 bites pontosságát.

- Javítottuk a Shapefile oszlopsorrendjét és a GeoPackage geometriatípusait a WFS-sémákban.

- Javítva a Shapefile egész típusai és a nagy egész számok olvasása, megelőzve a kerekítést és a lekérdezési válaszok megszakadását. A WFS 1.0 egész sémái és a WFS 2.0 üres tulajdonságai most a GeoServer működését követik.

- Javítva a memóriaindex korlátját meghaladó Shapefile elsőoldal- és FID-lekérdezése. A WFS 1.1 darabszámok figyelembe veszik a kezdőpozíciót és az eredménykorlátot.

- Javítottuk a csak geometriát tartalmazó, üres attribútumtáblájú Shapefile-fájlok betöltését és lekérdezését.

- A WFS-lekérdezések GeoServer-kompatibilis hibával utasítják el az összeférhetetlen kiválasztási paramétereket. A térbeli és attribútumfeltételeket egyetlen CQL/XML-szűrőben kombinálja.

- A Shapefile WFS összesítései, hits eredményei és csoportos lapozása a GeoServert követik. A fizikai darabszámok elkülönülnek a visszaadott soroktól, a JSON-számlálási metaadatok egységesek.

- Javítottuk a koordinátatengelyek kezelését a CRS nélküli vagy URN formátumú CRS-t használó WFS CQL BBOX szűrőkben.

- Javítottuk azt a Shapefile-lekérdezési hibát, amely más rekord attribútumait és FID-jét társította egy törölt DBF-sorhoz.

- A Shapefile-rétegek támogatják a szöveges és számattribútumok rendezését szűréssel, lapozással és tulajdonságválasztással. Az előző oldal már nem fedi át az aktuálisat, az érvénytelen rendezési mezők pedig a WFS-verziónak megfelelő hibát adnak.

- Javítottuk a mentés téves blokkolását, ha több séma használ egy PostGIS-kapcsolatot. Az azonos nevű táblák és az elsődleges kulcsok láthatósága elkülönül, az újrapróbálkozások pedig megőrzik az eredeti helyreállítási kulcsot.

- Javítottuk a kiválasztott réteg mentés-előkészítésének és eredménylekérdezésének téves blokkolását több csatlakoztatott adattár esetén.

- Javítottuk a WFS 1.0/1.1 beszúrások fid attribútumát és a pontot tartalmazó rétegnevek meglévő összetett azonosítóinak kezelését.

- A PostGIS elsődleges kulcsoszlopai már Unicode-neveket is támogatnak.

- A globális réteg REST útvonalak támogatják a módosítást és törlést, elutasítva a többértelmű neveket és az elavult katalóguson alapuló változtatásokat.

- Javítottuk, hogy a WFS egy névtérelőtaggal ellátott eltérő FID-t meglévő elemként kezeljen olvasáskor, módosításkor és törléskor. Az érvényes visszaadott azonosítók és az összetett kulcsok karakterei megmaradnak.

- A WFS GetFeatureById a megfelelő NotFound hibát adja vissza a fel nem oldható céloknál. A jogosultság-ellenőrzések és az üres JSON-eredmények megmaradnak.

- A WFS beszúrási válaszai megőrzik a műveletek handle azonosítóit, és javítottuk a régi verziók üres beszúrási eredményeit. A válasz méretkorlátját túllépő módosítások véglegesítés előtt visszaállnak.

- Javítottuk a GML-koordináták sorrendjét és a CRS-nevek kezelését a WFS-lekérdezésekben, térbeli szűrőkben és szerkesztésben a koordináták felcserélésének elkerülésére.

- A normál WFS most a tényleges elem azonosítóját adja vissza törölt elsődleges kulcs újrafelhasználásakor. A verzióelőzmények kifejezett beállítással továbbra is elérhetők.

- A meglévő azonosítót használó PostGIS-beszúrások már nem utasítják el tévesen az összetett kulcsok üres szöveges elemeit.

- A nem megerősített objektummódosítások böngészőpiszkozat nélkül is visszaállíthatók a saját mentési műveletekből, az eredeti kulcs és alapállapot megőrzésével, majd kifejezetten újrapróbálhatók.

- A PostGIS szöveges összetett kulcsai lekérdezés és szerkesztés közben megőrzik a szóközöket, vesszőket és Unicode-karaktereket. Javítottuk a WFS 2.0 azonosító szerinti lekérdezéseit és a mentési válaszok azonosítóinak dekódolását.

- A csak olvasható fiókok elrejtik a katalógus létrehozását, és letiltják a szerkesztés és törlés gombjait.

- Az elemek szerkesztése megakadályozza a meglévő elsődleges kulcsok módosítását, és pontosan megőrzi a nagy egész kulcsokat a piszkozatokban és mentési kérelmekben.
- A WFS 2.0 most már elfogadja a FEATUREID paramétert az összetett elsődleges kulcsú elemek lekérdezéséhez.
- A PostGIS numeric attribútumok nagy értékei és tizedes pontossága megmaradnak a lekérdezésekben, piszkozatokban és mentési kérelmekben.
- A PostGIS beszúrás megkülönbözteti a generált összetett kulcsokat a meglévő azonosítót használó WFS 1.1 kérésektől.
- Az attribútumtáblák frissülnek az elemek hozzáadása, szerkesztése vagy törlése után.
- A PostGIS beszúrás mentés előtt elutasítja az újra le nem kérdezhető és a túl hosszú nyilvános WFS-azonosítókat.
- PostGIS-tároló regisztrálásakor vagy módosításakor kiválasztható az elsődleges kulcs attribútumainak láthatósága.
- A WFS-sémák és a GML-válaszok most megőrzik az attribútumok eredeti sorrendjét.
- A Linuxos alkalmazásikon mostantól az új, térhatású márkaarculatot használja.

## What's new [ro]

- Am adăugat recuperarea editărilor pe bază cu ciorne, citirea parțială TIFF și URL-uri publice COG cu referințe de autentificare prin variabile de mediu.

- Căutarea directă a intrărilor FIX Shapefile rămase fără rând returnează acum eroarea WFS compatibilă GeoServer pentru versiunea respectivă, în loc de succes gol.

- Shapefile convertește dimensiunile ca GeoServer: fișierele XY elimină Z, iar fișierele XYZ folosesc 0 când Z lipsește.

- Numele câmpurilor CP1252 și EUC-KR sunt interpretate consecvent la interogarea schemei și salvarea modificărilor Shapefile.

- Admin separă pregătirea editării Shapefile de permisiunea de scriere și permite configurarea setului de caractere și a fusului orar.

- Citirea Shapefile respectă indicii .fix ai GeoServer, astfel încât căutările FID returnează rândurile corecte după ștergeri și adăugări. Schimbarea indicelui invalidează cititorii din cache.

- Editarea acceptă acum GeoPackage în modul WAL. Datele confirmate din bază și WAL sunt verificate împreună pentru a păstra consecvente obiectele și rezultatele după anulare și repornire.

- Inserările și actualizările GeoPackage păstrează coordonatele Z. Sunt respectate regulile Z obligatoriu, opțional sau interzis; dimensiunile invalide anulează salvarea.

- S-a corectat activarea GeoPackage pregătite după oprirea forțată a salvării. Ultimul commit și generația sunt verificate într-o copie privată; sursele doar în citire, nepregătite sau din altă generație rămân nemodificate.

- GeoPackage permite mentenanță de recuperare, schimbarea generației și verificarea manifestului. Diferențele de date, rezultate salvate sau schemă blochează scrierea. Formatul vechi se migrează doar prin pregătire explicită.

- Un API dedicat operatorilor pregătește GeoPackage-urile înregistrate pentru editare. Verifică versiunea configurației și generația de recuperare fără a activa scrierea sau a înlocui datele de recuperare.

- Admin permite activarea sau dezactivarea editării GeoPackage. Scrierea este blocată pentru fișiere nepregătite sau generații de recuperare diferite.

- Corectate spațiile de nume, ordinea și moștenirea schemei numelor în GML WFS 1.1/2.0 compatibil cu GeoServer, păstrând câmpurile Admin și protecția cheilor primare.

- GML compatibil cu GeoServer omite caracterele Unicode suplimentare la fel ca serverul de referință. JSON și valorile originale sunt păstrate.

- Admin permite configurarea setului de caractere și a fusului orar Shapefile și modificarea sau resetarea setărilor existente.

- Citirea Shapefile respectă codificarea explicită, păstrează caracterele Latin-1 și sortează numerele întregi mari fără pierderi de precizie.

- Un format de stare mai nou, neacceptat, oprește recuperarea pentru a evita înlocuirea setărilor cu o copie de rezervă veche.

- Tratarea șirului "null" în răspunsurile WFS JSON compatibile cu GeoServer a fost aliniată la serverul de referință.

- Au fost corectate tipurile întregi GeoPackage, păstrând precizia pe 64 de biți pentru numerele mari și identificatorii entităților.

- Au fost corectate ordinea coloanelor Shapefile și tipurile de geometrie GeoPackage din schemele WFS.

- Au fost corectate tipurile întregi Shapefile și citirea numerelor întregi mari, prevenind rotunjirea valorilor și întreruperea răspunsurilor. Schemele întregi WFS 1.0 și proprietățile goale WFS 2.0 urmează acum GeoServer.

- Au fost corectate interogările primei pagini și după FID pentru Shapefile peste limita indexului în memorie. Numărul WFS 1.1 respectă poziția inițială și limita rezultatelor.

- S-au corectat încărcarea și interogarea fișierelor Shapefile care conțin doar geometrie și un tabel de atribute gol.

- Interogările WFS resping parametrii de selecție incompatibili cu erori conforme cu GeoServer. Combinați condițiile spațiale și de atribute într-un singur filtru CQL/XML.

- Totalurile, hits și paginarea grupată Shapefile WFS urmează GeoServer. Numărătorile fizice sunt separate de rândurile returnate, cu metadate JSON consecvente.

- A fost corectată tratarea axelor de coordonate în filtrele WFS CQL BBOX fără CRS sau cu CRS în format URN.

- Au fost corectate interogările Shapefile care asociau atributele și FID-ul altei înregistrări cu un rând DBF șters.

- Straturile Shapefile acceptă sortarea atributelor text și numerice cu filtre, paginare și selectarea proprietăților. Pagina anterioară nu se mai suprapune cu cea curentă, iar câmpurile de sortare nevalide returnează erori potrivite versiunii WFS.

- S-a corectat blocarea eronată a salvării obiectelor din mai multe scheme prin aceeași conexiune PostGIS. Tabelele cu același nume și vizibilitatea cheilor primare rămân distincte, iar reîncercările păstrează cheia de recuperare inițială.

- S-a corectat blocarea eronată a pregătirii salvării și a consultării rezultatului stratului selectat când sunt conectate mai multe depozite.

- S-a corectat tratarea atributului fid la inserările WFS 1.0/1.1 și a ID-urilor compuse existente pentru straturi cu puncte în nume.

- A fost adăugat suport pentru nume Unicode în coloanele cheii primare PostGIS.

- Rutele REST globale pentru straturi permit modificarea și ștergerea, respingând numele ambigue și schimbările bazate pe un catalog învechit.

- S-a corectat tratarea de către WFS a unui FID diferit cu prefix de spațiu de nume ca obiect existent la citire, modificare și ștergere. ID-urile valide returnate și caracterele cheilor compuse sunt păstrate.

- WFS GetFeatureById returnează eroarea NotFound corespunzătoare pentru țintele nerezolvate. Verificările de acces și rezultatele JSON goale sunt păstrate.

- Răspunsurile de inserare WFS păstrează identificatorii handle ai operațiilor, iar rezultatele goale din versiunile vechi au fost corectate. Modificările ce depășesc limita răspunsului sunt anulate înainte de confirmare.

- Am corectat ordinea coordonatelor GML și interpretarea numelor CRS în interogări, filtre spațiale și editări WFS pentru a evita inversarea coordonatelor.

- WFS obișnuit returnează acum ID-ul real al obiectului la reutilizarea unei chei primare șterse. Istoricul versiunilor rămâne disponibil prin configurare explicită.

- Inserările PostGIS cu un ID existent nu mai resping incorect componentele textuale goale ale cheilor compuse.

- Modificările de obiecte neconfirmate pot fi restaurate din propriile operațiuni de salvare fără o ciornă în browser, păstrând cheia și starea de referință originale pentru o reîncercare explicită.

- Cheile compuse textuale PostGIS păstrează spațiile, virgulele și Unicode la interogare și editare. Au fost corectate interogările WFS 2.0 după ID și decodificarea ID-urilor din răspunsurile de salvare.

- Conturile doar pentru citire ascund crearea catalogului și dezactivează butoanele de editare și ștergere.

- Editarea obiectelor împiedică modificarea cheilor primare existente și păstrează exact cheile întregi mari în ciorne și cererile de salvare.
- WFS 2.0 acceptă acum FEATUREID pentru interogarea obiectelor cu chei primare compuse.
- Atributele numeric PostGIS păstrează valorile mari și precizia zecimală în interogări, ciorne și cereri de salvare.
- Inserările PostGIS disting cheile compuse generate de cererile WFS 1.1 care folosesc un ID existent.
- Tabelele de atribute se actualizează după adăugarea, editarea sau ștergerea elementelor.
- Inserările PostGIS resping înainte de confirmare ID-urile care nu pot fi interogate din nou și ID-urile WFS publice prea lungi.
- La înregistrarea sau modificarea unui depozit PostGIS puteți alege dacă sunt afișate atributele cheii primare.
- Schemele WFS și răspunsurile GML păstrează acum ordinea originală a atributelor.
- Pictograma aplicației în Linux folosește acum noul design 3D al mărcii.

## What's new [nl]

- Nieuw: bewerkingsherstel per database met concepten, gedeeltelijk TIFF-lezen en openbare COG-URL’s met authenticatieverwijzingen naar omgevingsvariabelen.

- Direct opvragen van achtergebleven Shapefile-FIX-vermeldingen zonder rij geeft nu de GeoServer-compatibele WFS-versiefout in plaats van leeg succes.

- Shapefile slaat dimensies op zoals GeoServer: XY-bestanden negeren Z en XYZ-bestanden gebruiken 0 als Z ontbreekt.

- Shapefile-schemaquery’s en het opslaan van wijzigingen verwerken CP1252- en EUC-KR-veldnamen nu consistent.

- Admin scheidt de voorbereiding van Shapefile-bewerking van schrijftoestemming en biedt instellingen voor tekenset en tijdzone.

- Shapefile-lezen houdt nu rekening met .fix-identiteitsindexen van GeoServer. FID-zoekopdrachten blijven na verwijderen en toevoegen aan de juiste rijen gekoppeld; indexwijzigingen maken oude leescaches ongeldig.

- Bewerken ondersteunt nu GeoPackages in WAL-modus. Vastgelegde database- en WAL-inhoud wordt samen gecontroleerd, zodat objecten en opslagresultaten consistent blijven bij terugdraaien en herstarten.

- Bij toevoegen en wijzigen van GeoPackage-objecten blijven Z-coördinaten behouden. Verplichte, optionele en verboden Z-waarden worden afgedwongen; ongeldige dimensies draaien de opslag terug.

- Activering van voorbereide GeoPackages na geforceerd stoppen van opslaan is hersteld. Laatste commit en generatie worden eerst in een privékopie gecontroleerd; alleen-lezen, onvoorbereide of anders beveiligde bronnen blijven ongewijzigd.

- GeoPackage ondersteunt herstelonderhoud, generatiewisseling en manifestcontrole. Verschillen in gegevens, opgeslagen resultaten of schema blokkeren schrijven. Het oude formaat wordt alleen via expliciete voorbereiding gemigreerd.

- Een API voor operators bereidt geregistreerde GeoPackages voor op bewerking. Deze controleert de configuratieversie en herstelgeneratie zonder schrijven in te schakelen of herstelinformatie te vervangen.

- Admin kan GeoPackage-bewerking in- of uitschakelen. Schrijven wordt geblokkeerd als het bestand niet is voorbereid of de herstelgeneratie niet overeenkomt.

- Naamruimten, volgorde en schema-overerving van namen in GeoServer-compatibele WFS 1.1/2.0 GML zijn gecorrigeerd. Admin-velden en bescherming van primaire sleutels blijven behouden.

- GeoServer-compatibele GML laat aanvullende Unicode-tekens weg zoals de referentieserver. JSON en oorspronkelijke waarden blijven behouden.

- In Admin kunt u de tekenset en tijdzone van Shapefile instellen en bestaande opslaginstellingen wijzigen of terugzetten.

- Shapefile gebruikt de expliciete tekenset, behoudt Latin-1-tekens en sorteert grote gehele getallen zonder precisieverlies.

- Een niet-ondersteund nieuwer statusformaat stopt het herstel, zodat instellingen niet door een oudere back-up worden vervangen.

- De verwerking van de tekenreeks "null" in GeoServer-compatibele WFS-JSON-antwoorden komt nu overeen met de referentieserver.

- GeoPackage-geheelgetaltypen zijn gecorrigeerd, met behoud van 64-bits nauwkeurigheid voor grote getallen en feature-ID’s.

- De Shapefile-kolomvolgorde en GeoPackage-geometrietypen in WFS-schema’s zijn gecorrigeerd.

- Shapefile-geheelgetaltypen en het lezen van grote gehele getallen zijn hersteld, zodat waarden niet worden afgerond en queryantwoorden niet worden onderbroken. WFS 1.0-geheelgetalschema’s en lege eigenschappen in WFS 2.0 volgen nu GeoServer.

- Zoekopdrachten naar de eerste pagina en FID zijn hersteld voor Shapefiles boven de geheugenindexlimiet. WFS 1.1-aantallen houden rekening met startpositie en resultaatlimiet.

- Het laden en opvragen van Shapefiles met alleen geometrie en een lege attribuuttabel is hersteld.

- WFS-query's weigeren onverenigbare selectieparameters met GeoServer-compatibele fouten. Combineer ruimtelijke en attribuutvoorwaarden in één CQL/XML-filter.

- Totalen, hits en gegroepeerde paginering van Shapefile WFS volgen GeoServer. Fysieke aantallen blijven gescheiden van geretourneerde rijen, met consistente JSON-telmetadata.

- De verwerking van coördinaatassen in WFS CQL BBOX-filters zonder CRS of met een URN-CRS is gecorrigeerd.

- Shapefile-query’s koppelen niet langer attributen en FID van een ander record aan een verwijderde DBF-rij.

- Shapefile-lagen ondersteunen het sorteren van tekst- en numerieke attributen met filters, paginering en eigenschapsselectie. De vorige pagina overlapt niet meer met de huidige; ongeldige sorteervelden geven fouten die bij de WFS-versie passen.

- Onjuiste blokkering van het opslaan bij meerdere schema’s via dezelfde PostGIS-verbinding is verholpen. Gelijknamige tabellen en de zichtbaarheid van primaire sleutels blijven gescheiden; nieuwe pogingen behouden de oorspronkelijke herstelsleutel.

- Onjuiste blokkering van opslagvoorbereiding en resultaatopvraging voor de geselecteerde laag bij meerdere verbonden opslagbronnen is verholpen.

- De verwerking van het fid-attribuut bij WFS 1.0/1.1-invoegingen en bestaande samengestelde ID’s voor laagnamen met punten is gecorrigeerd.

- Ondersteuning toegevoegd voor Unicode-namen in primaire-sleutelkolommen van PostGIS.

- Globale REST-routes voor lagen ondersteunen wijzigen en verwijderen en weigeren dubbelzinnige namen en wijzigingen op basis van een verouderde catalogus.

- WFS behandelt een afwijkende FID met naamruimtevoorvoegsel niet meer als een bestaand object bij lezen, wijzigen en verwijderen. Geldige geretourneerde ID’s en tekens in samengestelde sleutels blijven behouden.

- WFS GetFeatureById retourneert de juiste NotFound-fout voor niet-oplosbare doelen. Bestaande toegangscontroles en lege JSON-resultaten blijven behouden.

- WFS-invoegantwoorden behouden de handle-identificatie van bewerkingen en lege invoegresultaten van oudere versies zijn gecorrigeerd. Wijzigingen met te grote antwoorden worden vóór vastlegging teruggedraaid.

- De GML-coördinatenvolgorde en CRS-namen in WFS-query’s, ruimtelijke filters en bewerkingen zijn gecorrigeerd om verwisselde coördinaten te voorkomen.

- Gewone WFS retourneert nu de actuele object-ID wanneer een verwijderde primaire sleutel opnieuw wordt gebruikt. Versiegeschiedenis blijft beschikbaar bij expliciete configuratie.

- PostGIS-invoegingen met een bestaande ID weigeren lege tekstonderdelen van samengestelde sleutels niet langer ten onrechte.

- Onbevestigde objectbewerkingen kunnen zonder browserconcept vanuit de eigen opslagbewerkingen worden hersteld, met de oorspronkelijke sleutel en uitgangssituatie voor een uitdrukkelijke nieuwe poging.

- Samengestelde tekstsleutels van PostGIS behouden spaties, komma’s en Unicode bij opvragen en bewerken. WFS 2.0-query’s op ID en ID-decodering in opslagantwoorden zijn gecorrigeerd.

- Alleen-lezenaccounts verbergen het aanmaken van catalogi en schakelen de knoppen voor bewerken en verwijderen uit.

- Objectbewerking voorkomt wijzigingen aan bestaande primaire sleutels en bewaart grote gehele sleutels exact in concepten en opslagverzoeken.
- WFS 2.0 accepteert nu FEATUREID voor het opvragen van objecten met samengestelde primaire sleutels.
- PostGIS-numeric-attributen behouden grote waarden en decimale precisie in query’s, concepten en opslagverzoeken.
- PostGIS onderscheidt bij invoegen gegenereerde samengestelde sleutels van WFS 1.1-verzoeken met een bestaande ID.
- Attribuuttabellen worden vernieuwd na het toevoegen, bewerken of verwijderen van objecten.
- PostGIS-invoegingen weigeren vóór vastlegging ID’s die niet opnieuw opvraagbaar zijn en te lange openbare WFS-ID’s.
- Kies bij het registreren of wijzigen van een PostGIS-opslag of primaire sleutelattributen worden getoond.
- WFS-schema’s en GML-antwoorden behouden nu de oorspronkelijke attribuutvolgorde.
- Het app-pictogram op Linux gebruikt nu het nieuwe 3D-merkontwerp.

## What's new [sv]

- Nytt: databasspecifik återställning med utkast, fönsterläsning av TIFF och offentliga COG-URL:er med autentiseringsreferenser via miljövariabler.

- Direkt sökning efter kvarvarande Shapefile-FIX-poster utan rad ger nu ett versionsanpassat WFS-fel som matchar GeoServer i stället för ett tomt lyckat svar.

- Shapefile sparar dimensioner som GeoServer: XY-filer utelämnar Z och XYZ-filer använder 0 när Z saknas.

- Shapefile-sökningar i schemat och sparade ändringar tolkar nu CP1252- och EUC-KR-fältnamn konsekvent.

- Admin skiljer förberedelse för Shapefile-redigering från skrivbehörighet och har inställningar för teckenuppsättning och tidszon.

- Shapefile-läsning följer nu GeoServers .fix-identitetsindex så att FID-sökningar hittar rätt rader efter borttagning och tillägg. Indexändringar ogiltigförklarar gamla läscachar.

- Redigering stöder nu GeoPackage i WAL-läge. Bekräftat innehåll i databas och WAL kontrolleras tillsammans så att objekt och sparresultat förblir konsekventa vid återställning och omstart.

- Vid tillägg och ändring av GeoPackage-objekt bevaras Z-koordinater. Obligatoriska, valfria och förbjudna Z-värden respekteras; ogiltiga dimensioner återställer sparningen.

- Aktivering av förberedda GeoPackage-filer efter tvångsavslutad sparning har rättats. Senaste commit och generation kontrolleras i en privat kopia; skrivskyddade, oförberedda eller andra generationers källor ändras inte.

- GeoPackage stöder återställningsunderhåll, generationsbyte och manifestkontroll. Skillnader i data, sparade resultat eller schema blockerar skrivning. Det äldre formatet migreras endast genom uttrycklig förberedelse.

- Ett API endast för operatörer förbereder registrerade GeoPackage-filer för redigering. Det kontrollerar konfigurationsversion och återställningsgeneration utan att aktivera skrivning eller ersätta återställningsinformation.

- Admin kan aktivera eller inaktivera GeoPackage-redigering. Skrivning blockeras om filen inte är förberedd eller återställningsgenerationen inte matchar.

- Korrigerade namnrymder, ordning och schemaarv för namn i GeoServer-kompatibel WFS 1.1/2.0 GML, med bibehållna Admin-fält och primärnyckelskydd.

- GeoServer-kompatibel GML utelämnar kompletterande Unicode-tecken som referensservern. JSON och ursprungliga värden bevaras.

- I Admin kan du ange teckenuppsättning och tidszon för Shapefile samt ändra eller återställa befintliga lagringsinställningar.

- Shapefile respekterar angiven teckenkodning, bevarar Latin-1-tecken och sorterar stora heltal utan precisionsförlust.

- Nyare tillståndsformat som inte stöds stoppar återställningen så att inställningar inte ersätts med en äldre säkerhetskopia.

- Hanteringen av strängen "null" i GeoServer-kompatibla WFS JSON-svar matchar nu referensservern.

- Korrigerade heltalstyper i GeoPackage med bibehållen 64-bitars precision för stora heltal och objekt-ID:n.

- Korrigerade kolumnordningen för Shapefile och geometrityperna för GeoPackage i WFS-scheman.

- Heltalstyper i Shapefile och läsning av stora heltal har rättats för att undvika avrundade värden och avbrutna frågesvar. WFS 1.0-heltalsscheman och tomma egenskaper i WFS 2.0 följer nu GeoServer.

- Frågor om första sidan och FID har rättats för Shapefile över minnesindexgränsen. WFS 1.1-antal följer startposition och resultatgräns.

- Rättat inläsning och frågor för Shapefiler med enbart geometri och en tom attributtabell.

- WFS-frågor avvisar nu oförenliga urvalsparametrar med GeoServer-kompatibla fel. Kombinera rumsliga villkor och attributvillkor i ett CQL/XML-filter.

- Totaler, hits och grupperad sidindelning för Shapefile WFS följer GeoServer. Fysiska antal skiljs från returnerade rader och JSON-räknemetadata är konsekventa.

- Rättat hantering av koordinataxlar i WFS CQL BBOX-filter utan CRS eller med CRS i URN-format.

- Rättat Shapefile-frågor som kopplade en annan posts attribut och FID till en borttagen DBF-rad.

- Shapefile-lager stöder sortering av text- och talattribut med filter, sidindelning och val av egenskaper. Föregående sida överlappar inte längre den aktuella, och ogiltiga sorteringsfält ger fel efter WFS-versionen.

- Felaktig blockering av objektsparande med flera scheman i samma PostGIS-anslutning har rättats. Tabeller med samma namn och primärnycklarnas synlighet hålls åtskilda, och nya försök behåller den ursprungliga återställningsnyckeln.

- Felaktig blockering av förberedelse för sparande och resultatuppslagning för det valda lagret med flera anslutna datalager har rättats.

- Hanteringen av fid-attributet vid WFS 1.0/1.1-infogningar och befintliga sammansatta ID:n för lagernamn med punkter har korrigerats.

- Stöd har lagts till för Unicode-namn i primärnyckelkolumner i PostGIS.

- Globala REST-sökvägar för lager stöder ändring och borttagning och avvisar tvetydiga namn och ändringar baserade på en inaktuell katalog.

- Åtgärdat att WFS behandlade ett annat FID med namnrymdsprefix som en befintlig geografisk post vid läsning, ändring och borttagning. Giltiga returnerade ID:n och tecken i sammansatta nycklar bevaras.

- WFS GetFeatureById returnerar rätt NotFound-fel för mål som inte kan identifieras. Behörighetskontroller och tomma JSON-resultat bevaras.

- WFS-svar vid infogning behåller åtgärdernas handle-identifierare och tomma infogningsresultat i äldre versioner har korrigerats. Ändringar med för stora svar återställs innan de sparas permanent.

- Korrigerade GML-koordinatordning och CRS-namn i WFS-frågor, rumsliga filter och redigering för att förhindra omkastade koordinater.

- Vanlig WFS returnerar nu objektets aktuella ID när en borttagen primärnyckel återanvänds. Versionshistorik är fortsatt tillgänglig när den konfigureras uttryckligen.

- PostGIS-infogningar med ett befintligt ID avvisar inte längre felaktigt tomma textdelar i sammansatta nycklar.

- Obekräftade objektändringar kan återställas från dina sparåtgärder utan ett webbläsarutkast, med ursprunglig nyckel och utgångsläge för ett uttryckligt nytt försök.

- Sammansatta textnycklar i PostGIS behåller blanksteg, kommatecken och Unicode vid frågor och redigering. WFS 2.0-frågor efter ID och avkodning av ID i sparningssvar har rättats.

- Skrivskyddade konton döljer skapande av katalogposter och inaktiverar redigerings- och raderingsknappar.

- Objektredigering förhindrar ändringar av befintliga primärnycklar och bevarar stora heltalsnycklar exakt i utkast och sparbegäranden.
- WFS 2.0 stöder nu FEATUREID för frågor om objekt med sammansatta primärnycklar.
- PostGIS-numeric-attribut bevarar stora värden och decimalprecision i frågor, utkast och sparbegäranden.
- PostGIS skiljer vid infogning mellan genererade sammansatta nycklar och WFS 1.1-anrop med ett befintligt ID.
- Attributtabeller uppdateras efter att objekt lagts till, redigerats eller tagits bort.
- PostGIS-infogningar avvisar ID:n som inte kan sökas igen och för långa offentliga WFS-ID:n innan ändringen sparas.
- Välj om primärnyckelattribut ska visas när ett PostGIS-datalager registreras eller uppdateras.
- WFS-scheman och GML-svar bevarar nu attributens ursprungliga ordning.
- Appikonen i Linux använder nu den nya 3D-varumärkesdesignen.

## What's new [da]

- Nyt: databasespecifik gendannelse med kladder, delvis TIFF-læsning og offentlige COG-URL’er med godkendelsesreferencer via miljøvariabler.

- Direkte opslag af resterende Shapefile-FIX-poster uden række returnerer nu en versionsbestemt WFS-fejl som GeoServer i stedet for tom succes.

- Shapefile gemmer dimensioner som GeoServer: XY-filer udelader Z, og XYZ-filer bruger 0, når Z mangler.

- Shapefile-skemaforespørgsler og gemte ændringer fortolker nu CP1252- og EUC-KR-feltnavne ensartet.

- Admin adskiller forberedelse af Shapefile-redigering fra skrivetilladelse og har indstillinger for tegnsæt og tidszone.

- Shapefile-læsning følger nu GeoServers .fix-identitetsindeks, så FID-søgninger finder de korrekte rækker efter sletning og tilføjelse. Indeksændringer ugyldiggør gamle læsecacher.

- Redigering understøtter nu GeoPackage i WAL-tilstand. Bekræftet indhold i database og WAL kontrolleres sammen, så objekter og lagringsresultater forbliver konsistente ved tilbagerulning og genstart.

- Tilføjelse og ændring af GeoPackage-objekter bevarer Z-koordinater. Krævede, valgfrie og forbudte Z-værdier håndhæves; ugyldige dimensioner ruller lagringen tilbage.

- Aktivering af forberedte GeoPackages efter tvangsafsluttet lagring er rettet. Sidste commit og generation kontrolleres i en privat kopi; skrivebeskyttede, uforberedte eller andre generationers kilder ændres ikke.

- GeoPackage understøtter gendannelsesvedligeholdelse, generationsskift og manifestkontrol. Forskelle i data, gemte resultater eller skema blokerer skrivning. Det gamle format migreres kun ved udtrykkelig forberedelse.

- Et API kun for operatører forbereder registrerede GeoPackages til redigering. Det kontrollerer konfigurationsversion og gendannelsesgeneration uden at aktivere skrivning eller erstatte gendannelsesoplysninger.

- Admin kan aktivere eller deaktivere GeoPackage-redigering. Skrivning blokeres, hvis filen ikke er klargjort, eller gendannelsesgenerationen ikke matcher.

- Rettede navnerum, rækkefølge og skemaarv for navne i GeoServer-kompatibel WFS 1.1/2.0 GML med bevarede Admin-felter og beskyttelse af primærnøgler.

- GeoServer-kompatibel GML udelader supplerende Unicode-tegn ligesom referenceserveren. JSON og oprindelige værdier bevares.

- I Admin kan du angive tegnsæt og tidszone for Shapefile samt ændre eller nulstille eksisterende lagerindstillinger.

- Shapefile bruger den angivne tegnkodning, bevarer Latin-1-tegn og sorterer store heltal uden tab af præcision.

- Nyere tilstandsformater, der ikke understøttes, stopper gendannelsen, så indstillinger ikke erstattes af en ældre sikkerhedskopi.

- Håndteringen af strengen "null" i GeoServer-kompatible WFS JSON-svar svarer nu til referenceserveren.

- Rettet heltalstyper i GeoPackage med bevaret 64-bit-præcision for store heltal og objekt-id’er.

- Rettet kolonnerækkefølgen for Shapefile og geometrityperne for GeoPackage i WFS-skemaer.

- Shapefile-heltalstyper og læsning af store heltal er rettet for at undgå afrundede værdier og afbrudte forespørgselssvar. WFS 1.0-heltalsskemaer og tomme egenskaber i WFS 2.0 følger nu GeoServer.

- Forespørgsler på første side og FID er rettet for Shapefile over hukommelsesindeksgrænsen. WFS 1.1-antal følger startposition og resultatgrænse.

- Rettet indlæsning og forespørgsel af Shapefiles med kun geometri og en tom attributtabel.

- WFS-forespørgsler afviser nu uforenelige udvælgelsesparametre med GeoServer-kompatible fejl. Kombinér geografiske betingelser og attributbetingelser i ét CQL/XML-filter.

- Shapefile WFS-totaler, hits og grupperet sideinddeling følger GeoServer. Fysiske antal holdes adskilt fra returnerede rækker, og JSON-antalsmetadata er konsistente.

- Rettet håndtering af koordinatakser i WFS CQL BBOX-filtre med udeladt CRS eller CRS i URN-format.

- Rettet Shapefile-forespørgsler, som knyttede en anden posts attributter og FID til en slettet DBF-række.

- Shapefile-lag understøtter sortering af tekst- og talattributter med filtre, sideinddeling og valg af egenskaber. Forrige side overlapper ikke længere den aktuelle, og ugyldige sorteringsfelter giver fejl efter WFS-versionen.

- Rettet fejlagtig blokering af objektlagring med flere skemaer i samme PostGIS-forbindelse. Tabeller med samme navn og primærnøglers synlighed holdes adskilt, og nye forsøg bevarer den oprindelige gendannelsesnøgle.

- Rettet fejlagtig blokering af klargøring til lagring og resultatopslag for det valgte lag ved flere tilsluttede datalagre.

- Rettet håndtering af fid-attributten ved WFS 1.0/1.1-indsættelser og eksisterende sammensatte ID’er for lagnavne med punktummer.

- Der er tilføjet understøttelse af Unicode-navne i primærnøglekolonner i PostGIS.

- Globale REST-ruter for lag understøtter ændring og sletning og afviser tvetydige navne samt ændringer baseret på et forældet katalog.

- Rettet, at WFS behandlede et andet FID med navnerumspræfiks som et eksisterende objekt ved læsning, ændring og sletning. Gyldige returnerede ID’er og tegn i sammensatte nøgler bevares.

- WFS GetFeatureById returnerer den korrekte NotFound-fejl for mål, der ikke kan opløses. Adgangskontrol og tomme JSON-resultater bevares.

- WFS-svar ved indsættelse bevarer handlingernes handle-id’er, og tomme resultater i ældre versioner er rettet. Ændringer med svar over størrelsesgrænsen rulles tilbage før commit.

- Rettede GML-koordinatrækkefølge og CRS-navne i WFS-forespørgsler, rumlige filtre og redigering for at undgå ombyttede koordinater.

- Almindelig WFS returnerer nu objektets aktuelle ID, når en slettet primærnøgle genbruges. Versionshistorik er fortsat tilgængelig ved udtrykkelig konfiguration.

- PostGIS-indsættelser med et eksisterende ID afviser ikke længere fejlagtigt tomme tekstdele i sammensatte nøgler.

- Ubekræftede objektændringer kan gendannes fra dine lagringshandlinger uden en browserkladde med den oprindelige nøgle og udgangstilstand til et udtrykkeligt nyt forsøg.

- Sammensatte tekstnøgler i PostGIS bevarer mellemrum, kommaer og Unicode ved forespørgsler og redigering. WFS 2.0-forespørgsler efter ID og afkodning af ID i gemmesvar er rettet.

- Skrivebeskyttede konti skjuler oprettelse i kataloget og deaktiverer redigerings- og sletteknapper.

- Objektredigering forhindrer ændringer af eksisterende primærnøgler og bevarer store heltalsnøgler præcist i kladder og gemmeanmodninger.
- WFS 2.0 understøtter nu FEATUREID til forespørgsler på objekter med sammensatte primærnøgler.
- PostGIS-numeric-attributter bevarer store værdier og decimalpræcision i forespørgsler, kladder og gemmeanmodninger.
- PostGIS skelner ved indsættelse mellem genererede sammensatte nøgler og WFS 1.1-anmodninger med et eksisterende ID.
- Attributtabeller opdateres, når objekter tilføjes, redigeres eller slettes.
- PostGIS-indsættelser afviser ID’er, der ikke kan forespørges igen, og for lange offentlige WFS-ID’er før lagring.
- Vælg, om primærnøgleattributter vises ved registrering eller opdatering af et PostGIS-datalager.
- WFS-skemaer og GML-svar bevarer nu attributternes oprindelige rækkefølge.
- Appikonet i Linux bruger nu det nye 3D-branddesign.

## What's new [nb]

- Nytt: databasespesifikk gjenoppretting med utkast, delvis TIFF-lesing og offentlige COG-URL-er med autentiseringsreferanser via miljøvariabler.

- Direkte oppslag av gjenværende Shapefile-FIX-poster uten rad gir nå en versjonstilpasset WFS-feil som GeoServer i stedet for tom suksess.

- Shapefile lagrer dimensjoner som GeoServer: XY-filer utelater Z, og XYZ-filer bruker 0 når Z mangler.

- Shapefile-skjemaspørringer og lagrede endringer tolker nå CP1252- og EUC-KR-feltnavn konsekvent.

- Admin skiller klargjøring av Shapefile-redigering fra skrivetillatelse og har innstillinger for tegnsett og tidssone.

- Shapefile-lesing følger nå GeoServers .fix-identitetsindekser, slik at FID-søk finner riktige rader etter sletting og tillegg. Indeksendringer gjør gamle lesebuffere ugyldige.

- Redigering støtter nå GeoPackage i WAL-modus. Bekreftet innhold i database og WAL kontrolleres samlet, slik at objekter og lagringsresultater forblir konsistente ved tilbakerulling og omstart.

- Innsetting og endring av GeoPackage-objekter bevarer Z-koordinater. Påkrevde, valgfrie og forbudte Z-verdier håndheves; ugyldige dimensjoner ruller lagringen tilbake.

- Aktivering av klargjorte GeoPackage-filer etter tvangsavsluttet lagring er rettet. Siste commit og generasjon kontrolleres i en privat kopi; skrivebeskyttede, uklargjorte eller andre generasjoners kilder endres ikke.

- GeoPackage støtter gjenopprettingsvedlikehold, generasjonsbytte og manifestkontroll. Forskjeller i data, lagrede resultater eller skjema blokkerer skriving. Det gamle formatet migreres bare ved uttrykkelig klargjøring.

- Et API bare for operatører klargjør registrerte GeoPackage-filer for redigering. Det kontrollerer konfigurasjonsversjon og gjenopprettingsgenerasjon uten å aktivere skriving eller erstatte gjenopprettingsinformasjon.

- Admin kan aktivere eller deaktivere GeoPackage-redigering. Skriving blokkeres hvis filen ikke er klargjort eller gjenopprettingsgenerasjonen ikke samsvarer.

- Rettet navnerom, rekkefølge og skjemaarv for navn i GeoServer-kompatibel WFS 1.1/2.0 GML, med bevarte Admin-felt og primærnøkkelbeskyttelse.

- GeoServer-kompatibel GML utelater supplerende Unicode-tegn som referanseserveren. JSON og opprinnelige verdier bevares.

- I Admin kan du angi tegnsett og tidssone for Shapefile og endre eller tilbakestille eksisterende lagerinnstillinger.

- Shapefile bruker angitt tegnkoding, bevarer Latin-1-tegn og sorterer store heltall uten tap av presisjon.

- Nyere tilstandsformater som ikke støttes, stopper gjenopprettingen slik at innstillinger ikke erstattes med en eldre sikkerhetskopi.

- Håndteringen av strengen "null" i GeoServer-kompatible WFS JSON-svar samsvarer nå med referanseserveren.

- Rettet heltallstyper i GeoPackage med bevart 64-bits presisjon for store heltall og objekt-ID-er.

- Rettet kolonnerekkefølgen for Shapefile og geometritypene for GeoPackage i WFS-skjemaer.

- Shapefile-heltallstyper og lesing av store heltall er rettet for å unngå avrundede verdier og avbrutte spørringssvar. WFS 1.0-heltallsskjemaer og tomme egenskaper i WFS 2.0 følger nå GeoServer.

- Spørringer etter første side og FID er rettet for Shapefile over minneindeksgrensen. WFS 1.1-antall følger startposisjon og resultatgrense.

- Rettet innlasting og spørring av Shapefiler med bare geometri og en tom attributtabell.

- WFS-spørringer avviser nå uforenlige utvalgsparametere med GeoServer-kompatible feil. Kombiner romlige vilkår og attributtvilkår i ett CQL/XML-filter.

- Shapefile WFS-totaler, hits og gruppert paginering følger GeoServer. Fysiske antall skilles fra returnerte rader, med konsistente JSON-metadata for antall.

- Rettet håndtering av koordinatakser i WFS CQL BBOX-filtre uten CRS eller med CRS i URN-format.

- Rettet Shapefile-spørringer som knyttet en annen posts attributter og FID til en slettet DBF-rad.

- Shapefile-lag støtter sortering av tekst- og tallattributter med filtre, sideinndeling og valg av egenskaper. Forrige side overlapper ikke lenger den gjeldende, og ugyldige sorteringsfelt gir feil etter WFS-versjonen.

- Rettet feilaktig blokkering av objektlagring med flere skjemaer i samme PostGIS-tilkobling. Tabeller med samme navn og synlighet for primærnøkler holdes atskilt, og nye forsøk beholder den opprinnelige gjenopprettingsnøkkelen.

- Rettet feilaktig blokkering av lagringsforberedelse og resultatoppslag for valgt lag når flere datalagre er tilkoblet.

- Rettet håndtering av fid-attributtet ved WFS 1.0/1.1-innsettinger og eksisterende sammensatte ID-er for lagnavn med punktum.

- Lagt til støtte for Unicode-navn i primærnøkkelkolonner i PostGIS.

- Globale REST-ruter for lag støtter endring og sletting og avviser tvetydige navn og endringer basert på en utdatert katalog.

- Rettet at WFS behandlet en annen FID med navneromsprefiks som et eksisterende objekt ved lesing, endring og sletting. Gyldige returnerte ID-er og tegn i sammensatte nøkler beholdes.

- WFS GetFeatureById returnerer riktig NotFound-feil for mål som ikke kan løses. Tilgangskontroller og tomme JSON-resultater beholdes.

- WFS-svar ved innsetting bevarer handlingenes handle-identifikatorer, og tomme resultater i eldre versjoner er rettet. Endringer med svar over størrelsesgrensen rulles tilbake før commit.

- Rettet GML-koordinatrekkefølge og CRS-navn i WFS-spørringer, romlige filtre og redigering for å hindre ombyttede koordinater.

- Vanlig WFS returnerer nå objektets gjeldende ID når en slettet primærnøkkel gjenbrukes. Versjonshistorikk er fortsatt tilgjengelig ved eksplisitt konfigurering.

- PostGIS-innsettinger med en eksisterende ID avviser ikke lenger feilaktig tomme tekstdeler i sammensatte nøkler.

- Ubekreftede objektendringer kan gjenopprettes fra dine lagringsoperasjoner uten et nettleserutkast, med opprinnelig nøkkel og utgangstilstand for et uttrykkelig nytt forsøk.

- Sammensatte tekstnøkler i PostGIS bevarer mellomrom, kommaer og Unicode ved spørringer og redigering. WFS 2.0-spørringer etter ID og dekoding av ID i lagringssvar er rettet.

- Skrivebeskyttede kontoer skjuler oppretting i katalogen og deaktiverer redigerings- og sletteknapper.

- Objektredigering hindrer endringer av eksisterende primærnøkler og bevarer store heltallsnøkler nøyaktig i utkast og lagringsforespørsler.
- WFS 2.0 støtter nå FEATUREID for spørringer på objekter med sammensatte primærnøkler.
- PostGIS-numeric-attributter bevarer store verdier og desimalpresisjon i spørringer, utkast og lagringsforespørsler.
- PostGIS skiller ved innsetting mellom genererte sammensatte nøkler og WFS 1.1-forespørsler med en eksisterende ID.
- Attributtabeller oppdateres når objekter legges til, redigeres eller slettes.
- PostGIS-innsettinger avviser ID-er som ikke kan slås opp igjen, og for lange offentlige WFS-ID-er før lagring.
- Velg om primærnøkkelattributter skal vises når et PostGIS-datalager registreres eller oppdateres.
- WFS-skjemaer og GML-svar bevarer nå attributtenes opprinnelige rekkefølge.
- Appikonet i Linux bruker nå det nye 3D-merkevaredesignet.

## What's new [fi]

- Lisätty tietokantakohtainen muokkausten palautus luonnoksineen, TIFF-ikkunan luku ja julkiset COG-URL:t ympäristömuuttujien todennusviittauksilla.

- Ilman tietoriviä jääneiden Shapefile FIX -merkintöjen suora haku palauttaa nyt GeoServer-yhteensopivan WFS-version virheen tyhjän onnistumisen sijaan.

- Shapefile tallentaa ulottuvuudet kuten GeoServer: XY-tiedostot ohittavat Z:n ja XYZ-tiedostot käyttävät arvoa 0, jos Z puuttuu.

- Shapefile-skeemakyselyt ja muokkausten tallennus tulkitsevat nyt CP1252- ja EUC-KR-kenttien nimet yhtenäisesti.

- Admin erottaa Shapefile-muokkauksen valmistelun kirjoitusluvasta ja tarjoaa merkistö- ja aikavyöhykeasetukset.

- Shapefile-luku huomioi nyt GeoServerin .fix-tunnisteindeksit, joten FID-haut palauttavat oikeat rivit poistojen ja lisäysten jälkeen. Indeksimuutokset mitätöivät vanhat lukuvälimuistit.

- Muokkaus tukee nyt GeoPackage-tiedostoja WAL-tilassa. Tietokannan ja WAL:n vahvistettu sisältö tarkistetaan yhdessä, jotta kohteet ja tallennustulokset säilyvät yhtenäisinä peruutuksessa ja uudelleenkäynnistyksessä.

- GeoPackage-kohteiden lisäys ja muokkaus säilyttävät Z-koordinaatit. Pakollisia, valinnaisia ja kiellettyjä Z-arvoja noudatetaan; virheellinen ulottuvuus peruu tallennuksen.

- Korjattu valmisteltujen GeoPackage-tiedostojen käyttöönotto tallennuksen pakkopysäytyksen jälkeen. Viimeinen commit ja sukupolvi tarkistetaan yksityisessä kopiossa; kirjoitussuojatut, valmistelemattomat tai muun sukupolven lähteet säilyvät ennallaan.

- GeoPackage tukee palautushuoltoa, sukupolven vaihtoa ja luettelon tarkistusta. Tietojen, tallennettujen tulosten tai rakenteen erot estävät kirjoittamisen. Vanha muoto siirretään vain erillisellä valmistelutoiminnolla.

- Vain ylläpitäjien API valmistelee rekisteröidyt GeoPackage-tiedostot muokkausta varten. Se tarkistaa asetusten version ja palautussukupolven sallimatta kirjoituksia tai korvaamatta palautustietoja.

- Admin voi ottaa GeoPackage-muokkauksen käyttöön tai poistaa sen käytöstä. Kirjoitus estetään, jos tiedostoa ei ole valmisteltu tai palautussukupolvi ei vastaa.

- Korjattu nimien nimiavaruudet, järjestys ja skeemaperintä GeoServer-yhteensopivassa WFS 1.1/2.0 GML:ssä. Admin-muokkauskentät ja pääavainten suojaus säilyvät.

- GeoServer-yhteensopiva GML jättää täydentävät Unicode-merkit pois vertailupalvelimen tavoin. JSON ja alkuperäiset arvot säilyvät.

- Adminissa voi määrittää Shapifilen merkistön ja aikavyöhykkeen sekä muuttaa tai nollata nykyiset tallennusasetukset.

- Shapefile noudattaa määritettyä merkistöä, säilyttää Latin-1-merkit ja lajittelee suuret kokonaisluvut tarkasti.

- Uudempi tilamuoto, jota ei tueta, pysäyttää palautuksen, jotta asetuksia ei korvata vanhemmalla varmuuskopiolla.

- Merkkijonon "null" käsittely GeoServer-yhteensopivissa WFS JSON -vastauksissa vastaa nyt vertailupalvelinta.

- Korjattu GeoPackage-kokonaislukutyypit säilyttäen suurten lukujen ja kohdetunnisteiden 64-bittinen tarkkuus.

- Korjattu Shapefile-sarakkeiden järjestys ja GeoPackage-geometriatyypit WFS-skeemoissa.

- Korjattu Shapefile-kokonaislukutyypit ja suurten kokonaislukujen lukeminen, jotta arvot eivät pyöristy eivätkä kyselyvastaukset katkea. WFS 1.0:n kokonaislukuskeemat ja WFS 2.0:n tyhjät ominaisuudet vastaavat nyt GeoServeriä.

- Korjattu ensimmäisen sivun ja FID:n kyselyt muisti-indeksin rajan ylittävistä Shapefile-tiedostoista. WFS 1.1:n määrät huomioivat aloituskohdan ja tulosrajan.

- Korjattu pelkkää geometriaa sisältävien Shapefile-tiedostojen lataus ja kyselyt, kun attribuuttitaulukko on tyhjä.

- WFS-kyselyt hylkäävät nyt yhteensopimattomat valintaparametrit GeoServerin mukaisilla virheillä. Yhdistä sijainti- ja attribuuttiehdot yhteen CQL/XML-suodattimeen.

- Shapefile WFS:n kokonaismäärät, hits ja ryhmitelty sivutus noudattavat GeoServeriä. Fyysiset määrät erotetaan palautetuista riveistä ja JSON-lukumäärätiedot ovat yhtenäiset.

- Korjattu koordinaattiakselien käsittely WFS CQL BBOX -suodattimissa, kun CRS puuttuu tai on URN-muodossa.

- Korjattu Shapefile-kyselyiden virhe, jossa poistetulle DBF-riville yhdistettiin toisen tietueen ominaisuudet ja FID.

- Shapefile-tasot tukevat teksti- ja numeroattribuuttien lajittelua suodatuksen, sivutuksen ja ominaisuuksien valinnan kanssa. Edellinen sivu ei enää sisällä nykyisen sivun samoja rivejä, ja virheelliset lajittelukentät palauttavat WFS-version mukaiset virheet.

- Korjattu kohteiden tallennuksen virheellinen esto, kun useat skeemat käyttävät samaa PostGIS-yhteyttä. Samannimiset taulut ja pääavainten näkyvyys pidetään erillään, ja uudelleenyritykset säilyttävät alkuperäisen palautusavaimen.

- Korjattu valitun tason tallennuksen valmistelun ja tuloksen haun virheellinen esto, kun useita tietovarastoja on yhdistetty.

- Korjattu WFS 1.0/1.1 -lisäysten fid-attribuutin ja pisteitä sisältävien tasojen olemassa olevien yhdistelmätunnusten käsittely.

- PostGISin perusavainsarakkeisiin on lisätty tuki Unicode-nimille.

- Tasojen yleiset REST-reitit tukevat muokkausta ja poistoa sekä hylkäävät moniselitteiset nimet ja vanhentuneeseen luetteloon perustuvat muutokset.

- Korjattu WFS:n toiminta, jossa eri FID nimiavaruusetuliitteellä tulkittiin olemassa olevaksi kohteeksi luettaessa, muutettaessa ja poistettaessa. Kelvolliset palautetut tunnisteet ja yhdistelmäavainten merkit säilyvät.

- WFS GetFeatureById palauttaa oikean NotFound-virheen kohteille, joita ei voida ratkaista. Käyttöoikeustarkistukset ja tyhjät JSON-tulokset säilyvät.

- WFS-lisäysvastaukset säilyttävät toimintojen handle-tunnisteet, ja vanhojen versioiden tyhjät lisäystulokset on korjattu. Vastauksen kokorajan ylittävät muokkaukset perutaan ennen vahvistusta.

- Korjattu GML-koordinaattijärjestys ja CRS-nimien käsittely WFS-kyselyissä, paikkatietosuodattimissa ja muokkauksissa, jotta koordinaatit eivät vaihdu keskenään.

- Tavallinen WFS palauttaa nyt kohteen todellisen tunnisteen, kun poistettu pääavain käytetään uudelleen. Versiohistoria on edelleen käytettävissä erikseen määritettynä.

- PostGIS-lisäykset olemassa olevalla ID-tunnuksella eivät enää virheellisesti hylkää yhdistelmäavainten tyhjiä tekstiosia.

- Vahvistamattomat kohdemuokkaukset voi palauttaa omista tallennustoiminnoista ilman selainluonnosta. Alkuperäinen avain ja lähtötilanne säilyvät nimenomaista uudelleenyritystä varten.

- PostGISin yhdistettyjen tekstiavainten välilyönnit, pilkut ja Unicode säilyvät kyselyissä ja muokkauksessa. WFS 2.0:n ID-kyselyt ja tallennusvastausten ID-tunnusten purku on korjattu.

- Vain luku -tileiltä piilotetaan luettelon luonti ja muokkaus- sekä poistopainikkeet poistetaan käytöstä.

- Kohteiden muokkaus estää nykyisten pääavainten muuttamisen ja säilyttää suuret kokonaislukuavaimet tarkasti luonnoksissa ja tallennuspyynnöissä.
- WFS 2.0 hyväksyy nyt FEATUREID-parametrin yhdistelmäavaimella tunnistettavien kohteiden kyselyissä.
- PostGISin numeric-attribuuttien suuret arvot ja desimaalitarkkuus säilyvät kyselyissä, luonnoksissa ja tallennuspyynnöissä.
- PostGIS erottaa lisäyksissä luodut yhdistelmäavaimet WFS 1.1 -pyynnöistä, joissa käytetään olemassa olevaa tunnusta.
- Attribuuttitaulukot päivittyvät kohteiden lisäämisen, muokkaamisen ja poistamisen jälkeen.
- PostGIS-lisäykset hylkäävät ennen tallennusta tunnukset, joita ei voi hakea uudelleen, sekä liian pitkät julkiset WFS-tunnukset.
- PostGIS-tietovarastoa rekisteröitäessä tai muokattaessa voi valita pääavainattribuuttien näkyvyyden.
- WFS-skeemat ja GML-vastaukset säilyttävät nyt attribuuttien alkuperäisen järjestyksen.
- Linuxin sovelluskuvake käyttää nyt uutta 3D-brändisuunnittelua.

## What's new [el]

- Προστέθηκαν ανάκτηση αλλαγών ανά βάση με πρόχειρα, μερική ανάγνωση TIFF και δημόσια URL COG με αναφορές πιστοποίησης μέσω μεταβλητών περιβάλλοντος.

- Η άμεση αναζήτηση υπολειπόμενων εγγραφών FIX Shapefile χωρίς γραμμή επιστρέφει πλέον σφάλμα WFS συμβατό με το GeoServer ανά έκδοση, αντί για κενή επιτυχία.

- Η αποθήκευση Shapefile ακολουθεί το GeoServer: τα αρχεία XY αγνοούν το Z και τα αρχεία XYZ χρησιμοποιούν 0 όταν το Z απουσιάζει.

- Διορθώθηκε η συνεπής ερμηνεία ονομάτων πεδίων CP1252 και EUC-KR στα ερωτήματα σχήματος και στην αποθήκευση αλλαγών Shapefile.

- Το Admin διαχωρίζει την προετοιμασία επεξεργασίας Shapefile από την άδεια εγγραφής και παρέχει ρυθμίσεις συνόλου χαρακτήρων και ζώνης ώρας.

- Η ανάγνωση Shapefile ακολουθεί πλέον τα ευρετήρια ταυτότητας .fix του GeoServer, ώστε οι αναζητήσεις FID να επιστρέφουν τις σωστές γραμμές μετά από διαγραφές και προσθήκες. Οι αλλαγές ευρετηρίου ακυρώνουν την παλιά κρυφή μνήμη ανάγνωσης.

- Η επεξεργασία υποστηρίζει πλέον GeoPackage σε λειτουργία WAL. Τα οριστικοποιημένα δεδομένα βάσης και WAL ελέγχονται μαζί για συνεπή στοιχεία και αποτελέσματα μετά από αναίρεση και επανεκκίνηση.

- Η προσθήκη και ενημέρωση GeoPackage διατηρεί τις συντεταγμένες Z. Τηρούνται οι υποχρεωτικές, προαιρετικές και απαγορευμένες τιμές Z· μη έγκυρες διαστάσεις αναιρούν την αποθήκευση.

- Διορθώθηκε η ενεργοποίηση προετοιμασμένων GeoPackage μετά από αναγκαστική διακοπή αποθήκευσης. Η τελευταία καταχώριση και η γενιά ελέγχονται σε ιδιωτικό αντίγραφο· πηγές μόνο ανάγνωσης, απροετοίμαστες ή άλλης γενιάς δεν αλλάζουν.

- Το GeoPackage υποστηρίζει συντήρηση ανάκτησης, αλλαγή γενιάς και έλεγχο καταλόγου. Διαφορές δεδομένων, αποθηκευμένων αποτελεσμάτων ή σχήματος εμποδίζουν τις εγγραφές. Η παλιά μορφή μεταφέρεται μόνο με ρητή προετοιμασία.

- Ένα API μόνο για διαχειριστές προετοιμάζει τα καταχωρισμένα GeoPackage για επεξεργασία. Ελέγχει την έκδοση ρυθμίσεων και τη γενιά ανάκτησης χωρίς να επιτρέπει εγγραφές ή να αντικαθιστά πληροφορίες ανάκτησης.

- Το Admin μπορεί να ενεργοποιεί ή να απενεργοποιεί την επεξεργασία GeoPackage. Η εγγραφή αποκλείεται αν το αρχείο δεν είναι προετοιμασμένο ή η γενιά ανάκτησης δεν ταιριάζει.

- Διορθώθηκαν οι χώροι ονομάτων, η σειρά και η κληρονόμηση σχήματος των ονομάτων στο GML WFS 1.1/2.0 συμβατό με GeoServer, διατηρώντας τα πεδία Admin και την προστασία πρωτευόντων κλειδιών.

- Το GML συμβατό με GeoServer παραλείπει συμπληρωματικούς χαρακτήρες Unicode όπως ο διακομιστής αναφοράς. Το JSON και οι αρχικές τιμές διατηρούνται.

- Το Admin επιτρέπει τον ορισμό συνόλου χαρακτήρων και ζώνης ώρας Shapefile και την αλλαγή ή επαναφορά υφιστάμενων ρυθμίσεων.

- Η ανάγνωση Shapefile σέβεται τη ρητή κωδικοποίηση, διατηρεί χαρακτήρες Latin-1 και ταξινομεί μεγάλους ακεραίους χωρίς απώλεια ακρίβειας.

- Μια νεότερη μη υποστηριζόμενη μορφή κατάστασης σταματά την ανάκτηση, ώστε οι ρυθμίσεις να μην αντικατασταθούν από παλιότερο αντίγραφο ασφαλείας.

- Η διαχείριση της συμβολοσειράς "null" στις απαντήσεις WFS JSON συμβατές με GeoServer ευθυγραμμίστηκε με τον διακομιστή αναφοράς.

- Διορθώθηκαν οι ακέραιοι τύποι GeoPackage, διατηρώντας την ακρίβεια 64 bit για μεγάλους αριθμούς και αναγνωριστικά οντοτήτων.

- Διορθώθηκαν η σειρά στηλών Shapefile και οι τύποι γεωμετρίας GeoPackage στα σχήματα WFS.

- Διορθώθηκαν οι ακέραιοι τύποι Shapefile και η ανάγνωση μεγάλων ακεραίων, αποτρέποντας τη στρογγυλοποίηση τιμών και τη διακοπή απαντήσεων. Τα ακέραια σχήματα WFS 1.0 και οι κενές ιδιότητες WFS 2.0 ακολουθούν πλέον το GeoServer.

- Διορθώθηκαν τα ερωτήματα πρώτης σελίδας και FID για Shapefile πάνω από το όριο ευρετηρίου μνήμης. Οι μετρήσεις WFS 1.1 τηρούν τη θέση έναρξης και το όριο αποτελεσμάτων.

- Διορθώθηκε η φόρτωση και η αναζήτηση σε Shapefile που περιέχουν μόνο γεωμετρία και κενό πίνακα γνωρισμάτων.

- Τα ερωτήματα WFS απορρίπτουν πλέον ασύμβατες παραμέτρους επιλογής με σφάλματα συμβατά με το GeoServer. Συνδυάστε χωρικές συνθήκες και συνθήκες γνωρισμάτων σε ένα φίλτρο CQL/XML.

- Τα σύνολα, hits και η ομαδοποιημένη σελιδοποίηση Shapefile WFS ακολουθούν το GeoServer. Οι φυσικές μετρήσεις διαχωρίζονται από τις επιστρεφόμενες γραμμές, με συνεπή μεταδεδομένα JSON.

- Διορθώθηκε ο χειρισμός αξόνων συντεταγμένων στα φίλτρα WFS CQL BBOX χωρίς CRS ή με CRS σε μορφή URN.

- Διορθώθηκε η λανθασμένη συσχέτιση ιδιοτήτων και FID άλλης εγγραφής με διαγραμμένη γραμμή DBF σε ερωτήματα Shapefile.

- Τα επίπεδα Shapefile υποστηρίζουν ταξινόμηση γνωρισμάτων κειμένου και αριθμών με φίλτρα, σελιδοποίηση και επιλογή ιδιοτήτων. Η προηγούμενη σελίδα δεν επικαλύπτει πλέον την τρέχουσα και τα μη έγκυρα πεδία ταξινόμησης επιστρέφουν σφάλματα ανά έκδοση WFS.

- Διορθώθηκε ο εσφαλμένος αποκλεισμός αποθήκευσης με πολλά σχήματα στην ίδια σύνδεση PostGIS. Οι ομώνυμοι πίνακες και η ορατότητα των πρωτευόντων κλειδιών παραμένουν χωριστά και οι επαναλήψεις διατηρούν το αρχικό κλειδί ανάκτησης.

- Διορθώθηκε ο εσφαλμένος αποκλεισμός της προετοιμασίας αποθήκευσης και της αναζήτησης αποτελέσματος για το επιλεγμένο επίπεδο όταν συνδέονται πολλοί χώροι δεδομένων.

- Διορθώθηκε η διαχείριση του γνωρίσματος fid στις εισαγωγές WFS 1.0/1.1 και των υπαρχόντων σύνθετων ID για ονόματα επιπέδων με τελείες.

- Προστέθηκε υποστήριξη ονομάτων Unicode στις στήλες πρωτεύοντος κλειδιού PostGIS.

- Οι καθολικές διαδρομές REST επιπέδων υποστηρίζουν ενημέρωση και διαγραφή, απορρίπτοντας αμφίσημα ονόματα και αλλαγές βάσει παρωχημένου καταλόγου.

- Διορθώθηκε η αναγνώριση διαφορετικού FID με πρόθεμα χώρου ονομάτων ως υπάρχοντος αντικειμένου από το WFS κατά την ανάγνωση, αλλαγή και διαγραφή. Διατηρούνται τα έγκυρα επιστρεφόμενα ID και οι χαρακτήρες σύνθετων κλειδιών.

- Το WFS GetFeatureById επιστρέφει το αντίστοιχο σφάλμα NotFound για μη αναγνωρίσιμους στόχους. Οι έλεγχοι πρόσβασης και τα κενά αποτελέσματα JSON διατηρούνται.

- Οι αποκρίσεις εισαγωγής WFS διατηρούν τα αναγνωριστικά handle των ενεργειών και διορθώθηκαν τα κενά αποτελέσματα παλαιότερων εκδόσεων. Οι αλλαγές που υπερβαίνουν το όριο μεγέθους απόκρισης αναιρούνται πριν από την οριστικοποίηση.

- Διορθώθηκε η σειρά συντεταγμένων GML και η ερμηνεία ονομάτων CRS σε ερωτήματα, χωρικά φίλτρα και επεξεργασίες WFS για την αποφυγή αντεστραμμένων συντεταγμένων.

- Το κανονικό WFS επιστρέφει πλέον το πραγματικό ID της οντότητας όταν επαναχρησιμοποιείται διαγραμμένο πρωτεύον κλειδί. Το ιστορικό εκδόσεων παραμένει διαθέσιμο με ρητή ρύθμιση.

- Οι εισαγωγές PostGIS με υπάρχον ID δεν απορρίπτουν πλέον λανθασμένα κενά τμήματα κειμένου σε σύνθετα κλειδιά.

- Οι μη επιβεβαιωμένες αλλαγές αντικειμένων μπορούν να αποκατασταθούν από τις δικές σας εργασίες αποθήκευσης χωρίς πρόχειρο του προγράμματος περιήγησης, με το αρχικό κλειδί και την αρχική κατάσταση για ρητή επανάληψη.

- Τα σύνθετα κλειδιά κειμένου PostGIS διατηρούν κενά, κόμματα και Unicode σε ερωτήματα και επεξεργασία. Διορθώθηκαν τα ερωτήματα WFS 2.0 βάσει ID και η αποκωδικοποίηση ID στις αποκρίσεις αποθήκευσης.

- Οι λογαριασμοί μόνο για ανάγνωση αποκρύπτουν τη δημιουργία καταλόγου και απενεργοποιούν την επεξεργασία και τη διαγραφή.

- Η επεξεργασία οντοτήτων αποτρέπει αλλαγές στα υπάρχοντα πρωτεύοντα κλειδιά και διατηρεί με ακρίβεια μεγάλα ακέραια κλειδιά στα πρόχειρα και στα αιτήματα αποθήκευσης.
- Το WFS 2.0 δέχεται πλέον το FEATUREID για ερωτήματα οντοτήτων με σύνθετα πρωτεύοντα κλειδιά.
- Τα γνωρίσματα numeric του PostGIS διατηρούν μεγάλες τιμές και δεκαδική ακρίβεια σε ερωτήματα, πρόχειρα και αιτήματα αποθήκευσης.
- Οι εισαγωγές PostGIS διακρίνουν τα παραγόμενα σύνθετα κλειδιά από αιτήματα WFS 1.1 με υπάρχον ID.
- Οι πίνακες γνωρισμάτων ενημερώνονται μετά την προσθήκη, επεξεργασία ή διαγραφή αντικειμένων.
- Οι εισαγωγές PostGIS απορρίπτουν πριν από την καταχώριση ID που δεν μπορούν να αναζητηθούν ξανά και υπερβολικά μεγάλα δημόσια ID WFS.
- Κατά την καταχώριση ή ενημέρωση αποθήκης PostGIS μπορείτε να επιλέξετε αν εμφανίζονται τα γνωρίσματα του πρωτεύοντος κλειδιού.
- Τα σχήματα WFS και οι αποκρίσεις GML διατηρούν πλέον την αρχική σειρά γνωρισμάτων.
- Το εικονίδιο της εφαρμογής στο Linux έχει πλέον τη νέα τρισδιάστατη σχεδίαση της μάρκας.

## What's new [tr]

- Veritabanına özel düzenleme kurtarma ve taslak koruma, TIFF pencere okuması ve ortam değişkeni kimlik doğrulama referanslı genel COG URL desteği eklendi.

- Satırı olmayan artık Shapefile FIX girdilerinin doğrudan sorgusu, boş başarı yerine sürüme uygun GeoServer uyumlu WFS hatası döndürür.

- Shapefile boyutları GeoServer gibi kaydeder: XY dosyaları Z değerini atar, XYZ dosyaları Z yoksa 0 kullanır.

- Shapefile şema sorguları ve düzenleme kayıtlarında CP1252 ve EUC-KR alan adlarının tutarlı yorumlanması düzeltildi.

- Admin, Shapefile düzenleme hazırlığını yazma izninden ayırır ve karakter kümesi ile saat dilimi ayarlarını sunar.

- Shapefile okuma artık GeoServer .fix kimlik dizinlerini kullanır; FID sorguları silme ve eklemelerden sonra doğru satırları döndürür. Dizin değişiklikleri eski okuma önbelleklerini geçersiz kılar.

- Düzenleme artık WAL modundaki GeoPackage dosyalarını destekler. Veritabanı ve WAL içindeki kesinleştirilmiş içerik birlikte denetlenerek geri alma ve yeniden başlatma sırasında ögeler ve kayıt sonuçları tutarlı tutulur.

- GeoPackage ögeleri eklenirken ve güncellenirken Z koordinatları korunur. Z için zorunlu, isteğe bağlı ve yasak ayarları uygulanır; geçersiz boyutlar kaydı geri alır.

- Zorla durdurulan kaydetme sonrasında hazırlanmış GeoPackage etkinleştirmesi düzeltildi. Son commit ve nesil özel kopyada doğrulanır; salt okunur, hazırlanmamış veya başka nesildeki kaynaklar değiştirilmez.

- GeoPackage kurtarma bakımı, nesil değiştirme ve bildirim doğrulamasını destekler. Veri, kayıtlı sonuç veya şema farkları yazmayı engeller. Eski biçim yalnızca açık bir hazırlık işlemiyle taşınır.

- Yalnızca operatörlere açık API, kayıtlı GeoPackage dosyalarını düzenlemeye hazırlar. Yazmayı etkinleştirmeden veya kurtarma bilgilerini değiştirmeden yapılandırma sürümünü ve kurtarma neslini denetler.

- Admin, GeoPackage düzenlemesini açıp kapatabilir. Dosya hazırlanmamışsa veya kurtarma nesli eşleşmiyorsa yazma engellenir.

- GeoServer uyumlu WFS 1.1/2.0 GML içinde adların ad alanları, sırası ve şema kalıtımı düzeltildi. Admin düzenleme alanları ve birincil anahtar koruması korunur.

- GeoServer uyumlu GML, tamamlayıcı Unicode karakterlerini referans sunucuyla aynı şekilde atlar. JSON ve özgün değerler korunur.

- Admin üzerinden Shapefile karakter kümesi ve saat dilimi belirlenebilir, mevcut depo ayarları değiştirilebilir veya sıfırlanabilir.

- Shapefile açıkça belirtilen karakter kümesini kullanır, Latin-1 karakterlerini korur ve büyük tamsayıları hassasiyet kaybı olmadan sıralar.

- Desteklenmeyen yeni durum biçimleri kurtarmayı durdurarak ayarların eski bir yedekle değiştirilmesini önler.

- GeoServer uyumlu WFS JSON yanıtlarında "null" dizesinin işlenmesi referans sunucuyla eşleştirildi.

- GeoPackage tam sayı türleri düzeltildi; büyük tam sayıların ve özellik kimliklerinin 64 bit hassasiyeti korundu.

- WFS şemalarındaki Shapefile sütun sırası ve GeoPackage geometri türleri düzeltildi.

- Shapefile tamsayı türleri ve büyük tamsayı okumaları düzeltildi; değerlerin yuvarlanması ve sorgu yanıtlarının kesilmesi önlendi. WFS 1.0 tamsayı şemaları ve WFS 2.0 boş özellik çıktısı artık GeoServer ile uyumludur.

- Bellek dizini sınırını aşan Shapefile dosyalarında ilk sayfa ve FID sorguları düzeltildi. WFS 1.1 sayımları başlangıç konumunu ve sonuç sınırını uygular.

- Boş öznitelik tablosuna sahip, yalnızca geometri içeren Shapefile dosyalarının yüklenmesi ve sorgulanması düzeltildi.

- WFS sorguları uyumsuz seçim parametrelerini GeoServer ile uyumlu hatalarla reddeder. Mekânsal ve öznitelik koşullarını tek bir CQL/XML filtresinde birleştirin.

- Shapefile WFS toplamları, hits ve gruplu sayfalama GeoServer davranışını izler. Fiziksel sayılar döndürülen satırlardan ayrılır ve JSON sayım meta verileri tutarlıdır.

- CRS belirtilmeyen veya URN biçiminde CRS kullanılan WFS CQL BBOX filtrelerinde koordinat eksenlerinin işlenmesi düzeltildi.

- Silinmiş DBF satırına başka bir kaydın özniteliklerini ve FID değerini bağlayan Shapefile sorgu hatası düzeltildi.

- Shapefile katmanları, filtreler, sayfalama ve özellik seçimiyle metin ve sayısal özniteliklerin sıralanmasını destekler. Önceki sayfa artık mevcut sayfayla örtüşmez; geçersiz sıralama alanları WFS sürümüne uygun hatalar döndürür.

- Aynı PostGIS bağlantısında birden fazla şema kullanılırken öge kaydının yanlışlıkla engellenmesi düzeltildi. Aynı adlı tablolar ve birincil anahtar görünürlüğü ayrı tutulur; yeniden denemeler özgün kurtarma anahtarını korur.

- Birden fazla veri deposu bağlıyken seçili katmanın kaydetme hazırlığının ve sonuç sorgusunun yanlışlıkla engellenmesi düzeltildi.

- WFS 1.0/1.1 eklemelerinde fid özniteliği ve adında nokta bulunan katmanların mevcut bileşik kimliklerinin işlenmesi düzeltildi.

- PostGIS birincil anahtar sütunlarında Unicode adları için destek eklendi.

- Genel katman REST yolları güncelleme ve silmeyi destekler; belirsiz adlar ve güncel olmayan katalog durumuna dayalı değişiklikler reddedilir.

- WFS’nin ad alanı öneki eklenmiş farklı bir FID’yi okuma, güncelleme ve silme sırasında mevcut bir özellik olarak işlemesi düzeltildi. Geçerli döndürülen kimlikler ve bileşik anahtarlardaki karakterler korunur.

- WFS GetFeatureById, çözümlenemeyen hedefler için uygun NotFound hatasını döndürür. Yetki denetimleri ve boş JSON sonuçları korunur.

- WFS ekleme yanıtları işlem handle tanımlayıcılarını korur ve eski sürümlerdeki boş ekleme sonuçları düzeltildi. Yanıt boyutu sınırını aşan düzenlemeler kaydedilmeden önce geri alınır.

- Koordinatların yer değiştirmesini önlemek için WFS sorgularında, mekânsal filtrelerde ve düzenlemelerde GML koordinat sırası ve CRS adı işleme düzeltildi.

- Normal WFS artık silinen bir birincil anahtar yeniden kullanıldığında gerçek detay kimliğini döndürür. Sürüm geçmişi açıkça yapılandırıldığında kullanılabilir.

- Mevcut kimlik kullanan PostGIS eklemelerinde bileşik anahtarların boş metin bileşenlerinin yanlışlıkla reddedilmesi düzeltildi.

- Onaylanmamış nesne düzenlemeleri, tarayıcı taslağı olmadan kendi kaydetme işlemlerinizden özgün anahtar ve başlangıç durumu korunarak geri yüklenebilir ve açıkça yeniden denenebilir.

- PostGIS bileşik metin anahtarlarındaki boşluklar, virgüller ve Unicode sorgulama ve düzenleme sırasında korunur. WFS 2.0 kimlik sorguları ve kaydetme yanıtlarındaki kimlik çözümlemesi düzeltildi.

- Salt okunur hesaplarda katalog oluşturma gizlenir, düzenleme ve silme düğmeleri devre dışı bırakılır.

- Öznitelik düzenleme, mevcut birincil anahtarların değiştirilmesini engeller ve taslaklarda ve kaydetme isteklerinde büyük tamsayı anahtarlarını tam olarak korur.
- WFS 2.0 artık bileşik birincil anahtarlı detayları sorgulamak için FEATUREID parametresini kabul eder.
- PostGIS numeric öznitelikleri sorgularda, düzenleme taslaklarında ve kaydetme isteklerinde büyük değerleri ve ondalık hassasiyeti korur.
- PostGIS eklemeleri, oluşturulan bileşik anahtarları mevcut kimlik kullanan WFS 1.1 isteklerinden ayırır.
- Öznitelik tabloları, nesne ekleme, düzenleme veya silme sonrasında yenilenir.
- PostGIS eklemeleri, yeniden sorgulanamayan kimlikleri ve çok uzun genel WFS kimliklerini işlem tamamlanmadan reddeder.
- PostGIS deposunu kaydederken veya güncellerken birincil anahtar özniteliklerinin görünürlüğünü seçebilirsiniz.
- WFS şemaları ve GML yanıtları artık kaynak öznitelik sırasını korur.
- Linux uygulama simgesi artık yeni 3B marka tasarımını kullanıyor.

## What's new [id]

- Ditambahkan pemulihan edit per basis data dengan draf, pembacaan jendela TIFF, dan URL publik COG dengan referensi autentikasi melalui variabel lingkungan.

- Pencarian langsung entri FIX Shapefile tersisa tanpa baris kini mengembalikan galat WFS sesuai versi yang kompatibel dengan GeoServer, bukan hasil sukses kosong.

- Penyimpanan Shapefile mengikuti konversi dimensi GeoServer: berkas XY mengabaikan Z, sedangkan XYZ memakai 0 jika Z tidak ada.

- Memperbaiki penafsiran nama kolom CP1252 dan EUC-KR secara konsisten pada kueri skema dan penyimpanan perubahan Shapefile.

- Admin memisahkan persiapan penyuntingan Shapefile dari izin tulis, serta menyediakan pengaturan karakter dan zona waktu.

- Pembacaan Shapefile kini mengikuti indeks identitas .fix GeoServer agar pencarian FID tetap mengarah ke baris yang benar setelah penghapusan dan penambahan. Perubahan indeks membatalkan cache pembaca lama.

- Penyuntingan kini mendukung GeoPackage dalam mode WAL. Isi basis data dan WAL yang sudah dikomit diperiksa bersama agar fitur dan hasil penyimpanan tetap konsisten saat pembatalan dan mulai ulang.

- Penambahan dan pembaruan fitur GeoPackage mempertahankan koordinat Z. Aturan Z wajib, opsional, dan terlarang diterapkan; dimensi tidak valid membatalkan penyimpanan.

- Aktivasi GeoPackage yang disiapkan setelah penyimpanan dihentikan paksa telah diperbaiki. Commit terakhir dan generasi diperiksa pada salinan privat; sumber hanya-baca, belum disiapkan, atau berbeda generasi tetap tidak berubah.

- GeoPackage mendukung pemeliharaan pemulihan, pergantian generasi, dan verifikasi manifes. Perbedaan data, hasil tersimpan, atau skema memblokir penulisan. Format lama hanya dimigrasikan melalui persiapan eksplisit.

- API khusus operator menyiapkan GeoPackage terdaftar untuk diedit. API memeriksa versi konfigurasi dan generasi pemulihan tanpa mengaktifkan penulisan atau mengganti informasi pemulihan.

- Admin dapat mengaktifkan atau menonaktifkan pengeditan GeoPackage. Penulisan diblokir jika berkas belum disiapkan atau generasi pemulihan tidak cocok.

- Memperbaiki namespace, urutan, dan pewarisan skema nama dalam GML WFS 1.1/2.0 yang kompatibel dengan GeoServer, dengan mempertahankan bidang Admin dan perlindungan kunci utama.

- GML yang kompatibel dengan GeoServer mengikuti server referensi dalam menghilangkan karakter Unicode tambahan. JSON dan nilai asli tetap dipertahankan.

- Admin kini dapat mengatur set karakter dan zona waktu Shapefile serta mengubah atau mereset pengaturan penyimpanan yang ada.

- Pembacaan Shapefile memprioritaskan charset eksplisit, mempertahankan karakter Latin-1, dan mengurutkan bilangan bulat besar tanpa kehilangan presisi.

- Format status baru yang tidak didukung menghentikan pemulihan agar pengaturan tidak diganti dengan cadangan lama.

- Penanganan string "null" dalam respons WFS JSON yang kompatibel dengan GeoServer disamakan dengan server referensi.

- Memperbaiki tipe bilangan bulat GeoPackage dengan mempertahankan presisi 64 bit untuk bilangan besar dan ID fitur.

- Memperbaiki urutan kolom Shapefile dan tipe geometri GeoPackage dalam skema WFS.

- Memperbaiki tipe bilangan bulat Shapefile dan pembacaan bilangan bulat besar, mencegah pembulatan nilai dan respons kueri terputus. Skema bilangan bulat WFS 1.0 dan keluaran properti kosong WFS 2.0 kini mengikuti GeoServer.

- Memperbaiki kueri halaman pertama dan FID untuk Shapefile yang melampaui batas indeks memori. Hitungan WFS 1.1 mengikuti posisi awal dan batas hasil.

- Memperbaiki pemuatan dan kueri Shapefile yang hanya berisi geometri dengan tabel atribut kosong.

- Kueri WFS kini menolak parameter pemilihan yang tidak kompatibel dengan galat yang sesuai GeoServer. Gabungkan kondisi spasial dan atribut dalam satu filter CQL/XML.

- Total, hits, dan paginasi berkelompok Shapefile WFS mengikuti GeoServer. Jumlah fisik dipisahkan dari baris yang dikembalikan, dengan metadata jumlah JSON yang konsisten.

- Memperbaiki penanganan sumbu koordinat pada filter WFS CQL BBOX tanpa CRS atau dengan CRS berformat URN.

- Memperbaiki kueri Shapefile yang mengaitkan atribut dan FID rekaman lain dengan baris DBF yang dihapus.

- Lapisan Shapefile mendukung pengurutan atribut teks dan angka dengan filter, penomoran halaman, dan pemilihan properti. Halaman sebelumnya tidak lagi tumpang tindih dengan halaman saat ini, dan kolom pengurutan tidak valid menghasilkan galat sesuai versi WFS.

- Memperbaiki pemblokiran penyimpanan fitur yang keliru saat beberapa skema memakai satu koneksi PostGIS. Tabel bernama sama dan visibilitas kunci utama tetap terpisah, dan percobaan ulang mempertahankan kunci pemulihan asli.

- Memperbaiki pemblokiran yang keliru pada persiapan penyimpanan dan pencarian hasil lapisan terpilih saat beberapa penyimpanan terhubung.

- Memperbaiki atribut fid pada penyisipan WFS 1.0/1.1 dan pemrosesan ID gabungan yang ada untuk nama lapisan yang mengandung titik.

- Ditambahkan dukungan nama Unicode pada kolom kunci utama PostGIS.

- Rute REST lapisan global mendukung pembaruan dan penghapusan serta menolak nama ambigu dan perubahan berdasarkan katalog yang kedaluwarsa.

- Memperbaiki WFS yang memperlakukan FID berbeda dengan awalan namespace sebagai fitur yang ada saat membaca, memperbarui, dan menghapus. ID keluaran yang valid dan karakter dalam kunci gabungan tetap dipertahankan.

- WFS GetFeatureById mengembalikan kesalahan NotFound yang sesuai untuk target yang tidak dapat dikenali. Pemeriksaan izin dan hasil JSON kosong tetap dipertahankan.

- Respons penyisipan WFS mempertahankan pengenal handle operasi, dan hasil penyisipan kosong versi lama telah diperbaiki. Pengeditan yang melampaui batas ukuran respons dibatalkan sebelum commit.

- Memperbaiki urutan koordinat GML dan penanganan nama CRS dalam kueri, filter spasial, dan pengeditan WFS untuk mencegah koordinat tertukar.

- WFS biasa kini mengembalikan ID fitur yang sebenarnya saat kunci utama yang dihapus digunakan kembali. Riwayat versi tetap tersedia jika dikonfigurasi secara eksplisit.

- Penyisipan PostGIS dengan ID yang ada tidak lagi keliru menolak komponen teks kosong dalam kunci gabungan.

- Suntingan fitur yang belum terkonfirmasi dapat dipulihkan dari operasi penyimpanan sendiri tanpa draf peramban, dengan kunci dan acuan awal tetap dipertahankan untuk percobaan ulang secara eksplisit.

- Kunci teks gabungan PostGIS mempertahankan spasi, koma, dan Unicode saat kueri dan penyuntingan. Kueri ID WFS 2.0 dan dekode ID dalam respons penyimpanan telah diperbaiki.

- Akun hanya baca menyembunyikan pembuatan katalog serta menonaktifkan tombol edit dan hapus.

- Penyuntingan fitur mencegah perubahan kunci utama yang sudah ada dan mempertahankan kunci bilangan bulat besar secara tepat dalam draf dan permintaan penyimpanan.
- WFS 2.0 kini menerima FEATUREID untuk kueri fitur dengan kunci utama gabungan.
- Atribut numeric PostGIS mempertahankan nilai besar dan presisi desimal dalam kueri, draf penyuntingan, dan permintaan penyimpanan.
- Penambahan PostGIS membedakan kunci gabungan yang dibuat otomatis dari permintaan WFS 1.1 yang menggunakan ID yang ada.
- Tabel atribut diperbarui setelah fitur ditambahkan, diedit, atau dihapus.
- Penyisipan PostGIS menolak ID yang tidak dapat dicari kembali dan ID WFS publik yang terlalu panjang sebelum komit.
- Pilih apakah atribut kunci utama ditampilkan saat mendaftarkan atau memperbarui penyimpanan PostGIS.
- Skema WFS dan respons GML kini mempertahankan urutan atribut sumber.
- Ikon aplikasi di Linux kini memakai desain merek 3D yang baru.

## What's new [vi]

- Đã thêm khôi phục chỉnh sửa theo cơ sở dữ liệu và giữ bản nháp, đọc cửa sổ TIFF, URL công khai COG với tham chiếu xác thực qua biến môi trường.

- Tra cứu trực tiếp mục FIX Shapefile còn sót nhưng không có bản ghi nay trả lỗi WFS theo phiên bản tương thích GeoServer thay vì thành công rỗng.

- Shapefile lưu chiều tọa độ như GeoServer: tệp XY bỏ Z, còn tệp XYZ dùng 0 khi thiếu Z.

- Đã sửa cách giải mã nhất quán tên trường CP1252 và EUC-KR khi truy vấn lược đồ và lưu chỉnh sửa Shapefile.

- Admin tách riêng chuẩn bị chỉnh sửa Shapefile và quyền ghi, đồng thời cung cấp thiết lập bộ ký tự và múi giờ.

- Đọc Shapefile nay tuân theo chỉ mục định danh .fix của GeoServer, giúp truy vấn FID trả đúng hàng sau khi xóa và thêm. Thay đổi chỉ mục sẽ vô hiệu bộ nhớ đệm đọc cũ.

- Chỉnh sửa nay hỗ trợ GeoPackage ở chế độ WAL. Nội dung đã cam kết trong cơ sở dữ liệu và WAL được kiểm tra cùng nhau để giữ đối tượng và kết quả lưu nhất quán khi hoàn tác và khởi động lại.

- Thêm và cập nhật đối tượng GeoPackage giữ nguyên tọa độ Z. Áp dụng quy tắc Z bắt buộc, tùy chọn hoặc bị cấm; kích thước không hợp lệ sẽ hoàn tác lần lưu.

- Đã sửa việc kích hoạt GeoPackage đã chuẩn bị sau khi buộc dừng lưu. Lần commit cuối và thế hệ được kiểm tra trong bản sao riêng; nguồn chỉ đọc, chưa chuẩn bị hoặc khác thế hệ được giữ nguyên.

- GeoPackage hỗ trợ bảo trì khôi phục, chuyển thế hệ và kiểm tra bản kê. Sai khác dữ liệu, kết quả đã lưu hoặc cấu trúc sẽ chặn ghi. Định dạng cũ chỉ được chuyển đổi bằng thao tác chuẩn bị rõ ràng.

- API dành riêng cho người vận hành chuẩn bị GeoPackage đã đăng ký để chỉnh sửa. API kiểm tra phiên bản cấu hình và thế hệ khôi phục mà không bật ghi hoặc thay thế thông tin khôi phục.

- Admin có thể bật hoặc tắt chỉnh sửa GeoPackage. Ghi bị chặn nếu tệp chưa chuẩn bị hoặc thế hệ khôi phục không khớp.

- Đã sửa không gian tên, thứ tự và kế thừa lược đồ tên trong GML WFS 1.1/2.0 tương thích GeoServer, đồng thời giữ các trường chỉnh sửa Admin và bảo vệ khóa chính.

- GML tương thích GeoServer bỏ qua các ký tự Unicode bổ sung giống máy chủ tham chiếu. JSON và giá trị gốc được giữ nguyên.

- Admin cho phép đặt bộ ký tự và múi giờ Shapefile, đồng thời thay đổi hoặc đặt lại cấu hình kho hiện có.

- Đọc Shapefile ưu tiên bộ ký tự được chỉ định, giữ nguyên ký tự Latin-1 và sắp xếp số nguyên lớn mà không mất độ chính xác.

- Định dạng trạng thái mới chưa được hỗ trợ sẽ dừng khôi phục để tránh thay thế cài đặt bằng bản sao lưu cũ.

- Đã khớp cách xử lý chuỗi "null" trong phản hồi WFS JSON tương thích GeoServer với máy chủ tham chiếu.

- Đã sửa kiểu số nguyên GeoPackage, giữ nguyên độ chính xác 64 bit cho số nguyên lớn và mã đối tượng.

- Đã sửa thứ tự cột Shapefile và kiểu hình học GeoPackage trong lược đồ WFS.

- Đã sửa kiểu số nguyên Shapefile và việc đọc số nguyên lớn, tránh làm tròn giá trị và gián đoạn phản hồi truy vấn. Lược đồ số nguyên WFS 1.0 và đầu ra thuộc tính trống WFS 2.0 hiện theo GeoServer.

- Đã sửa truy vấn trang đầu và FID cho Shapefile vượt giới hạn chỉ mục bộ nhớ. Số lượng WFS 1.1 tuân theo vị trí bắt đầu và giới hạn kết quả.

- Đã sửa lỗi tải và truy vấn Shapefile chỉ chứa hình học với bảng thuộc tính trống.

- Truy vấn WFS từ chối các tham số lựa chọn không tương thích và trả lỗi phù hợp với GeoServer. Kết hợp điều kiện không gian và thuộc tính trong một bộ lọc CQL/XML.

- Tổng số, hits và phân trang theo nhóm của Shapefile WFS tuân theo GeoServer. Số lượng vật lý được tách khỏi các hàng trả về, với siêu dữ liệu số lượng JSON nhất quán.

- Đã sửa cách xử lý trục tọa độ trong bộ lọc WFS CQL BBOX khi không chỉ định CRS hoặc dùng CRS dạng URN.

- Đã sửa lỗi truy vấn Shapefile gán thuộc tính và FID của bản ghi khác cho hàng DBF đã xóa.

- Các lớp Shapefile hỗ trợ sắp xếp thuộc tính văn bản và số cùng với bộ lọc, phân trang và chọn thuộc tính. Trang trước không còn trùng hàng với trang hiện tại và trường sắp xếp không hợp lệ trả về lỗi phù hợp với phiên bản WFS.

- Đã sửa lỗi chặn nhầm việc lưu đối tượng khi nhiều lược đồ dùng chung một kết nối PostGIS. Các bảng trùng tên và thiết lập hiển thị khóa chính được phân biệt; lần thử lại giữ nguyên khóa khôi phục ban đầu.

- Đã sửa lỗi chặn nhầm bước chuẩn bị lưu và tra cứu kết quả của lớp đã chọn khi kết nối nhiều kho dữ liệu.

- Đã sửa cách xử lý thuộc tính fid khi chèn bằng WFS 1.0/1.1 và ID khóa ghép hiện có cho tên lớp chứa dấu chấm.

- Đã bổ sung hỗ trợ tên Unicode cho các cột khóa chính PostGIS.

- Các tuyến REST lớp toàn cục hỗ trợ sửa và xóa, đồng thời từ chối tên không rõ ràng và thay đổi dựa trên trạng thái danh mục đã cũ.

- Đã sửa WFS xử lý một FID khác có tiền tố không gian tên như đối tượng hiện có khi đọc, sửa và xóa. Các ID trả về hợp lệ và ký tự trong khóa ghép được giữ nguyên.

- WFS GetFeatureById trả về lỗi NotFound phù hợp cho các đích không thể xác định. Các kiểm tra quyền và kết quả JSON rỗng được giữ nguyên.

- Phản hồi chèn WFS giữ lại mã handle của thao tác và đã sửa kết quả chèn rỗng của phiên bản cũ. Các chỉnh sửa vượt giới hạn kích thước phản hồi được hoàn tác trước khi xác nhận.

- Đã sửa thứ tự tọa độ GML và cách xử lý tên CRS trong truy vấn, bộ lọc không gian và chỉnh sửa WFS để tránh đảo tọa độ.

- WFS thông thường giờ trả về ID đối tượng thực khi dùng lại khóa chính đã xóa. Lịch sử phiên bản vẫn khả dụng khi được cấu hình rõ ràng.

- Đã sửa lỗi PostGIS từ chối nhầm thành phần văn bản rỗng trong khóa ghép khi thêm bằng ID hiện có.

- Có thể khôi phục chỉnh sửa đối tượng chưa được xác nhận từ các thao tác lưu của mình mà không cần bản nháp trình duyệt, giữ nguyên khóa và trạng thái gốc để chủ động thử lại.

- Khóa văn bản ghép PostGIS giữ nguyên dấu cách, dấu phẩy và Unicode khi truy vấn và chỉnh sửa. Đã sửa truy vấn ID WFS 2.0 và giải mã ID trong phản hồi lưu.

- Tài khoản chỉ đọc ẩn thao tác tạo danh mục và vô hiệu hóa các nút chỉnh sửa, xóa.

- Chỉnh sửa đối tượng ngăn thay đổi khóa chính hiện có và giữ nguyên chính xác khóa số nguyên lớn trong bản nháp và yêu cầu lưu.
- WFS 2.0 hiện chấp nhận FEATUREID để truy vấn đối tượng có khóa chính ghép.
- Thuộc tính numeric của PostGIS giữ nguyên giá trị lớn và độ chính xác thập phân trong truy vấn, bản nháp chỉnh sửa và yêu cầu lưu.
- Khi thêm đối tượng, PostGIS phân biệt khóa tổng hợp được tạo tự động với yêu cầu WFS 1.1 dùng ID có sẵn.
- Bảng thuộc tính được cập nhật sau khi thêm, sửa hoặc xóa đối tượng.
- Thao tác thêm PostGIS từ chối ID không thể truy vấn lại và ID WFS công khai quá dài trước khi xác nhận giao dịch.
- Có thể chọn hiển thị thuộc tính khóa chính khi đăng ký hoặc cập nhật kho PostGIS.
- Lược đồ WFS và phản hồi GML hiện giữ nguyên thứ tự thuộc tính nguồn.
- Biểu tượng ứng dụng trên Linux nay dùng thiết kế thương hiệu 3D mới.
