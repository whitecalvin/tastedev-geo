# Durable state backup and recovery

## Boundary

`GEOSERVER_RS_STATE_PATH` is an absolute file outside `GEOSERVER_DATA_DIR`. The data directory is
read-only source configuration; durable REST state is single-writer candidate-owned state. The
primary and its `.bak` sibling are opaque documents and must be copied together without editing.
Database backup and rollback are separate operator procedures.

WFS transaction correlation labels are part of new recoverable edit results, not feature IDs.
The WFS2 result broker commits those labels and the data change in the same database transaction.
An existing result without label metadata remains readable and is replayed as originally stored;
retrying its key does not add labels or execute the edit again. Legacy WFS1.x transactions still
use the direct OWS endpoint rather than the WFS2 recoverable-edit broker.

Direct WFS responses preserve insertion `handle` labels using the first label in each consecutive
insert batch. WFS1.0 also returns the transaction's root `handle`. Attribute values are escaped,
including attribute whitespace; malformed XML emitted by the reference is not reproduced.
Before committing a new HTTP transaction, Native verifies that its successful response fits the
configured output limit. An oversized response rolls back the edit. Explicit history profiles
reserve space for the longest version-counter representation before committing, so a request
close to the limit may be rejected conservatively. This is a Native resource-safety policy.

`GEOSERVER_RS_FEATURE_HISTORY_PATH` is a second absolute file with the same outside-data-directory
boundary. It retains bounded WFS version snapshots across process restart and is reused by catalog
reload, REST rebuild, and durable-state recovery. Back up and restore it together with the catalog
state at the same drained write boundary. A history file must never be combined with a catalog or
database snapshot from a different checkpoint.

## Reader compatibility

State without file decoding options keeps schema version 1. A catalog carrying explicit file
charset or timezone options requires version 2. Every runtime snapshot and exported backup must
use the required version; changing the option cannot bypass this requirement through another
save route. Once persisted at version 2, later saves keep that reader floor even if options are
removed. Before replacing the primary, the previous committed backup is sealed with the same
reader requirement. Its catalog and revision remain the previous committed values.

Explicit `file_store_options[store].writable=true` requires state schema version 3.
Versions 1 and 2 remain readable and do not enable file writes. The write-consent flag
defaults to false and is omitted when false. A later disable does not lower the persisted
reader floor: the primary and last-known-good backup retain version 3. Older readers must
reject this state rather than fall back to a pre-consent backup.

WFS stored queries created by clients require version 4. Older readers must reject such a state
rather than fall back to a backup without them.

File-write consent is configuration, not file preparation or recovery approval. Server
assembly currently activates an explicitly prepared GeoPackage only when its private
fence matches the operator's `TASTEGEO_EDIT_RECOVERY_GENERATION`. It never creates a
missing fence, changes a restored generation, or silently enables an imported source.
Unprepared or mismatched stores remain inactive with a bounded diagnostic. Operator
preparation now has an explicit Native-only REST action; the full maintenance/restore
workflow is still being integrated. The setting alone does not qualify that workflow.
Original reference files must remain preserved.

### Explicit GeoPackage preparation

`POST /rest/workspaces/{workspace}/datastores/{name}/edit-preparation.json`
prepares the already registered, currently write-disabled GeoPackage. It requires
`Administer` permission on that workspace's `datastores` collection, the current
`x-tastegeo-catalog-version` from a datastore GET, and `x-tastegeo-edit-generation`
matching the operator's external generation. No client-supplied filesystem path is
accepted. The default administrator policy includes this permission; ordinary
datastore write permission does not.

Preparation and write consent are separate actions. Preparation keeps consent
disabled and refreshes the file reader after committing private metadata. It never
rotates an existing fence, exits maintenance, or repairs corrupt recovery state.
A repeated request accepts an already matching prepared file. Refresh the datastore
and its catalog version before retrying a lost response; a stale version returns
412 and a missing version returns 428. Generation mismatch or rejected preparation
returns 409. A prepared file whose reader refresh failed remains write-disabled;
retry preparation after resolving the failure. A dropped response does not release
the catalog lease before the SQLite operation and reader refresh finish.

Scoped developer acceptance for preparation and consent is recorded in
`resources/verification/local-vector-write-20261110/checkpoint.json`: Native
`ba4413ee` and compiled Admin `-z313agqIyuW_MYHBNkjK` passed actual HTTP and
Chrome/Edge preparation, stale-version/rebase, consent and viewer-denial cases.
This does not qualify the full maintenance, restore or two-browser feature-editing
workflow. Preserve that distinction when reusing the scoped evidence.

### Restart after an interrupted GeoPackage save

The current editable-file open path handles a remaining SQLite rollback journal by
first pinning a private copy of the database and its sidecars. SQLite recovers that
copy, whose committed generation, recovery metadata and GeoPackage structure must
validate before the source is opened for SQLite recovery. Source identity and the
unchanged original bundle are checked before recovery; the recovered source must
match the private committed copy byte for byte. A live SQLite writer retains its
lock and is not treated as a crashed process.

This path applies to matching prepared editable files and explicit preparation.
Ordinary read-only open does not recover the original file. Missing preparation or
a different external generation rejects the operation before changing the source.
It does not rotate a generation, discard receipts, or approve a restored backup.

Native `85939842` passed the scoped actual restore/restart/concurrent-resume flow,
then failed the separate hot-journal crash scenario. That failure and its raw file,
journal and pre/post-restart responses are retained in
`resources/verification/local-vector-write-20261110/crash-failure-85939842`.
The fix has actual subprocess-kill regression evidence; corrected Native acceptance
passed on corrected Native `41296234`: actual restore HTTP41 and crash/restart HTTP7, bound in `resources/verification/local-vector-write-20261110/RECOVERY-QUALIFICATION-41296234.json`. This closes only the recovery defect unit; full Admin recovery and GeoServer write parity remain unqualified. Historical candidates remain separate.

### GeoPackage Z coordinate editing

The explicit writable adapter now encodes standard ISO Z WKB for required-Z
columns (`gpkg_geometry_columns.z=1`) and for homogeneous XYZ input in optional-Z
columns (`z=2`). Required-Z empty geometries retain a three-dimensional WKB type.
XY input remains supported for optional-Z and prohibited-Z (`z=0`) columns.
The writer rejects missing required Z, prohibited Z and mixed XY/XYZ coordinates
instead of dropping or inventing ordinates. Failed batches use the existing
transaction rollback; receipt identity and recovery-generation contracts are unchanged.
Development evidence is scoped separately under
`resources/verification/local-vector-write-20261110/xyz/checkpoint.json`.
This XYZ qualification does not establish WAL or Shapefile write support.

### GeoPackage WAL editing

The writable adapter accepts existing DELETE and WAL journal modes and preserves the
configured mode. It does not silently switch journal modes. Ordinary file stores stay
read-only until the separate preparation and writable-consent steps succeed.
For WAL files, preparation and transaction entry compare complete committed SQLite
images, including WAL pages, under the SQLite transaction. Deferred read transactions
pin their database view before validation. Rollback uses the same committed-image
comparison so checkpoint layout or an uncommitted WAL tail cannot hide changed data.
The comparison uses SQLite's backup API on immutable private bundles, with the existing
2 GiB source limit, bounded page steps and cancellation. It never checkpoints the source
to make verification pass. Other generations are rejected in the private view before
opening the source for writable preparation.
External commits or checkpoints still invalidate cached source bundles; they do not
silently refresh an old edit target. All file/WAL copies belong to the same local file
bundle; this adds no multi-file transaction or network-filesystem guarantee.
Evidence for this existing write-profile scope is recorded separately in
`resources/verification/local-vector-write-20261110/wal/checkpoint.json`.
Implementation basis: [SQLite backup API](https://www.sqlite.org/backup.html) and
[WAL commit/checkpoint behavior](https://www.sqlite.org/wal.html).

### Shapefile stable identity prerequisite

The read-only Shapefile adapter includes an optional GeoTools FIX v1 `.fix` file
in its pinned source bundle. It resolves feature IDs through that index instead of
assuming that a feature ID always equals physical record position plus one.
The same mapping is used for full scans, direct FID/OR predicates and sorted pages.
Malformed, duplicate, unordered or incomplete indexes are rejected rather than
silently reverting to ordinal IDs. The index is limited to one million entries;
its version, exact byte length and SHX positions are checked before use. Index
creation, removal or replacement invalidates existing cached readers.

The fixed GeoServer writer can retain one dangling FIX entry after deleting its
last physical row. Live rows retain their original IDs; Native never maps the
dangling ID to another row. GeoServer's version-specific XML exceptions for that
deleted ID are recorded separately from Native's current empty-result behavior.
That exception compatibility remains incomplete. This reader implementation does
not enable Shapefile writes, prepare mutable bundles or establish multi-file
commit/receipt recovery. Those remain in the existing write-profile scope.
Evidence: `resources/verification/local-vector-write-20261110/shapefile/checkpoint.json`.

### GeoPackage recovery control (current development)

New preparation writes private file control format 2. The same explicit preparation
action can migrate a matching legacy format-1 fence in one SQLite transaction.
Ordinary open never migrates it. Migration rejects unknown control columns,
custom triggers/indexes and inbound foreign keys rather than dropping user-owned
dependencies. A format-2 file missing its recovery metadata is corrupt; preparation
does not recreate it. Older readers which do not support format 2 must refuse it.

The existing operator recovery API now reaches the file backend through a separate
recovery transaction. Feature inserts/updates/deletes and receipt writes are refused
on this channel. Ordinary writes still require the matching external generation and
normal phase. State and recovery audit events commit together with a CAS revision.
Only one supported physical connection scope may be resumed; read-only files do not
expand the editable target list. Ambiguous mixed writable connections fail closed.

The intended procedure remains begin maintenance, capture the original manifest,
retain it outside the backup, restore the matched backup/catalog, confirm the trusted
recovery set, rotate, restart with the new external generation, verify, then explicitly
resume. Verify and resume each recompute the logical snapshot. Reusing a generation
already present in recovery events is rejected. A failed content/catalog/target/set
check keeps writes closed; restored data cannot be approved by capturing a new
baseline when an external set anchor is configured.

The version-3 manifest uses `sqlite-value-bytes-v1` row encoding. It includes physical
tables, saved edit receipts, GeoPackage metadata, sequences and schema definitions;
recovery control/state/events are excluded so transitions do not invalidate their own
baseline. Typed row hashes preserve null/text/blob/integer/float distinctions and
duplicate rows. Limits are 32 tables, 100,000 rows per table, 16 MiB total row bytes,
512 schema objects and 256 KiB manifest/schema. Exceeding a limit rejects the check
instead of silently omitting data. This is a logical consistency check, not certification
of an arbitrary whole-file backup.

Current source has backend/API regression evidence. Actual consistent/inconsistent
file restore, process interruption, restart and Admin recovery acceptance must still
be bound to the new Native candidate; the prior preparation candidate is not that
evidence. Follow the current checkpoint rather than treating this procedure as a
completed operational acceptance.

Opt-in file transactions share the catalog mutation lease through their buffered result.
The handler retains that lease and its authenticated edit intent until completion even
if the HTTP response is dropped. Requests waiting behind a disable resolve the current
handler after the catalog lease, rather than using the previous writable handler.

An unsupported primary schema is a compatibility error, not corruption: recovery must stop rather
than activate an older backup and silently lose settings. Corrupt documents can still recover
from a validated compatible backup. File decoding option administration and source decoding are
being integrated; schema support alone does not qualify that workflow.

## Backup

Ordinary WFS instances without an explicitly configured history manager use live feature IDs,
including after a key is deleted and reused. They advertise neither feature versioning nor
version navigation. Configuring `GEOSERVER_RS_FEATURE_HISTORY_PATH` explicitly enables the
history extension; keep that setting and its matched history file when resuming a versioned
instance. This profile choice does not migrate, remove, or rewrite an existing history file.

1. Stop administrative writes or drain the candidate instance.
2. Run `catalog-diagnostics` against the configured state path. Continue only when it reports a
   valid primary or validated backup without revealing paths or contents.
3. Copy primary, backup, and the WFS history file to access-controlled storage and record independent checksums.
4. Resume traffic only after the copy and checksum verification complete.

## Isolated restore rehearsal

1. Restore both files into a new directory owned by the runtime UID and not beneath the source
   data directory.
2. Start an isolated candidate with the restored absolute state path, read-only source data, and
   no administrative traffic.
3. Require readiness, catalog diagnostics, and representative WMS/WFS/WMTS/WCS safe reads to
   succeed before promotion.
4. Corrupt a copy of the primary and verify validated last-known-good recovery. Corrupt both copies
   and verify fail-closed startup.

Rollback restores the previous immutable application image and the matched primary/backup pair.
It never rewrites the original GeoServer data directory and never implicitly rolls back PostGIS.

## Shapefile 쓰기 어댑터 — 기존 C 항목 구현 진행 중

`EditableShapefileStore`는 명시적으로 준비한 Shapefile만 수정한다. 일반
`ShapefileStore`는 계속 조회 전용이며 원장을 생성하거나 복구하지 않는다.
공개 Rust API에서 점 피처 추가·수정·삭제·롤백, 동일 키 결과 재사용과
계정 범위 불일치 거부를 격리된 실제 파일로 확인했다. 이 결과는 WFS나
Admin을 통한 쓰기 인수가 아니다. Server·Admin의 준비·동의·운영자 복구
경로와 고정 GeoServer 3.x의 실제 쓰기 비교·프로세스 중단 인수는 남아 있다.

- 준비 API는 원본 레코드를 바꾸지 않고 같은 디렉터리에
  `<stem>.tastegeo-edit.sqlite`를 새로 만든다. 다른 세대의 원장을 덮어쓰지 않는다.
- 쓰기 트랜잭션은 설정된 복구 세대를 `QueryContext.recovery_generation`으로
  확인하고 원본 대신 비공개 파일 묶음을 편집한다. 수정하지 않은 행의
  SHP·DBF 원시 바이트를 보존하며 수정·삭제 대상은 ID만 순차 수집한다.
- 파일 묶음과 명시적으로 기록한 계정 범위 결과는 같은 SQLite 트랜잭션으로
  저장한다. 일반 WFS 쓰기를 위해 가상의 계정 결과나 임의 복구 키를 만들지 않는다.
- 물리 파일 반영 중 조회를 차단하고, 알려진 이전/새 해시 조합만 재개한다.
  외부에서 바뀐 파일이나 다른 세대는 덮어쓰지 않는다.
- 이전 결과를 재사용하는 트랜잭션과 실패한 변경 그룹은 추가 변경을 커밋하지 못한다.

현재 범위와 근거는
`resources/verification/local-vector-write-20261110/shapefile/checkpoint.json`을 따른다.
다른 기하·DBF 형식·문자 인코딩과 GeoTools FIX 경계 조건의 전체 쓰기
동등성을 위의 점 피처 검사로 대신하지 않는다.

Shapefile의 Rust `begin_recovery` 경로에는 기존 파일 복구의 유지보수·
외부 신뢰 세트 확인·세대 전환·version3 내용/카탈로그 점검·명시적 재개
정책이 연결되었다. 복구 상태/이벤트는 내용 해시에서 제외하고, 원본 파일과
원장의 커밋 이미지 및 저장 결과를 포함해 비교한다. 현재 메타데이터가
유실되면 준비 재시도로 재생성하지 않는다. 이전 개발 원장은 외부 세대와
원본 일치를 확인한 명시적 준비에서만 이행한다.

이 Rust 정책 검사는 실제 백업 전체 복원·프로세스 종료 시험이나
Server/Admin 인수를 대신하지 않는다. 특히 불일치 복원본을 재시작 후
운영자 점검으로 진입시키는 경로와 문자/시간대 설정 연결이 남아 있다.
현재 근거는 `shapefile/RECOVERY-POLICY-PROGRESS.json`을 따른다.

이전 Shapefile 원장 이행은 유지보수 상태에서 시작한다. 준비 완료만으로
쓰기를 허용하지 않으며, 외부 신뢰 세트와 세대 전환·점검·명시적 재개를
거쳐야 한다. 이행 전후 원본 SHP/SHX/DBF/FIX 레코드는 바꾸지 않는다.

현재 소스는 Shapefile 준비·쓰기 동의·복구 대상을 Server와 Admin에
연결한다. 문자셋·시간대를 준비부터 저장까지 유지하고, 원본 불일치나
누락 상태에서도 커밋 이미지의 스키마와 운영자 점검 경로를 열 수 있다.
이때 일반 피처 조회·쓰기는 실패하며 스키마 대체를 실제 데이터 복원이나
정상 조회로 취급하지 않는다. 재개체화 검사는 실제 OS 프로세스 종료
인수와 구분한다. 새 Native/HTTP/브라우저 인수 범위와 실행 중 게이트는
`shapefile/SERVER-ADMIN-INTEGRATION-PROGRESS.json` 및 checkpoint를 따른다.
