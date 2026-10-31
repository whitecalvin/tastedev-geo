param(
    [string]$SourceRoot = (Join-Path $PSScriptRoot '..\geoserver\geoserver'),
    [string]$OutputDirectory = (Join-Path $PSScriptRoot '..\docs\compatibility'),
    [string]$TargetVersion
)

$ErrorActionPreference = 'Stop'
$source = (Resolve-Path -LiteralPath $SourceRoot).Path
$src = Join-Path $source 'src'
if (-not (Test-Path -LiteralPath (Join-Path $src 'pom.xml'))) {
    throw 'GeoServer source root does not contain src/pom.xml'
}
[xml]$sourcePom = Get-Content -LiteralPath (Join-Path $src 'pom.xml') -Raw
$sourceVersion = [string]$sourcePom.SelectSingleNode("/*[local-name()='project']/*[local-name()='version']").InnerText
if ([string]::IsNullOrWhiteSpace($sourceVersion)) { throw 'GeoServer source version is missing' }
if ($TargetVersion -and $TargetVersion -cne $sourceVersion) { throw 'GeoServer source version differs from the requested target; inventory was not written' }
$TargetVersion = $sourceVersion

function New-Feature {
    param(
        [string]$Id,
        [string]$Name,
        [string]$Category,
        [string]$JavaEvidence,
        [string]$Protocol,
        [string]$Input,
        [string]$Output,
        [string]$Dependencies,
        [string]$Priority,
        [string]$RustCrate,
        [string]$TestMethod,
        [string]$Profile = 'core'
    )
    [pscustomobject][ordered]@{
        feature_id = $Id
        name = $Name
        category = $Category
        geoserver_version = $TargetVersion
        java_evidence = $JavaEvidence.Replace('\', '/')
        protocol_version = $Protocol
        input = $Input
        output = $Output
        dependencies = $Dependencies
        priority = $Priority
        rust_crate = $RustCrate
        status = 'unanalyzed'
        compatibility = 'unclassified'
        test_method = $TestMethod
        profile = $Profile
    }
}

$features = [Collections.Generic.List[object]]::new()
$core = @(
    @('OWS-001','OWS KVP parsing and version negotiation','OGC common','src/ows','OWS Common 1.x','HTTP KVP/XML','negotiated service request or OGC exception','catalog,config','P0','ogc-common','unit,differential,conformance'),
    @('OWS-002','OWS exception reports','OGC common','src/ows','OWS Common 1.x','internal error model','XML/JSON exception response','security','P0','ogc-common','unit,differential,schema'),
    @('WMS-001','WMS GetCapabilities','WMS','src/wms1_1;src/wms1_3','WMS 1.1.1;1.3.0','KVP/XML','capabilities XML','catalog,style,crs','P0','wms','unit,differential,schema,conformance'),
    @('WMS-002','WMS GetMap','WMS','src/wms-core;src/wms1_1;src/wms1_3','WMS 1.1.1;1.3.0','KVP','PNG/JPEG or OGC exception','datastore,style,render,crs','P0','wms','unit,differential,golden,load,security'),
    @('WMS-003','WMS GetFeatureInfo','WMS','src/wms-core;src/wms1_1;src/wms1_3','WMS 1.1.1;1.3.0','KVP','text,HTML,JSON,GML or exception','datastore,render','P0','wms','unit,differential,security'),
    @('WMS-004','WMS DescribeLayer and GetLegendGraphic','WMS','src/wms-core;src/wms1_1;src/wms1_3','WMS 1.1.1;1.3.0','KVP','XML/image or exception','catalog,style,render','P1','wms','unit,differential,golden'),
    @('WFS-001','WFS GetCapabilities','WFS','src/wfs-core;src/wfs1_x;src/wfs2_x','WFS 1.0.0;1.1.0;2.0.0','KVP/XML','capabilities XML','catalog,filter','P0','wfs','unit,differential,schema,conformance'),
    @('WFS-002','WFS DescribeFeatureType','WFS','src/wfs-core;src/wfs1_x;src/wfs2_x','WFS 1.0.0;1.1.0;2.0.0','KVP/XML','XSD','catalog,datastore','P0','wfs','unit,differential,schema'),
    @('WFS-003','WFS GetFeature','WFS','src/wfs-core;src/wfs1_x;src/wfs2_x','WFS 1.0.0;1.1.0;2.0.0','KVP/XML','GML,GeoJSON,CSV or exception','datastore,filter,crs','P0','wfs','unit,differential,streaming,security'),
    @('WFS-004','WFS Transaction and LockFeature','WFS','src/wfs-core;src/wfs1_x;src/wfs2_x','WFS 1.0.0;1.1.0;2.0.0','XML','transaction/lock response','datastore,security,audit','P1','wfs','integration,differential,concurrency,failure-injection'),
    @('WMTS-001','WMTS capabilities and tile operations','WMTS','src/gwc;src/gwc-rest','WMTS 1.0.0','KVP/REST','capabilities XML,tile,feature info','render,tile-cache','P0','wmts','unit,differential,golden,conformance'),
    @('WCS-001','WCS capabilities and coverage operations','WCS','src/wcs;src/wcs2_0','WCS 1.0.0;2.0.x','KVP/XML','XML,GeoTIFF or exception','raster-store,crs','P0','wcs','unit,differential,numeric,streaming,conformance'),
    @('REST-001','Catalog and service configuration REST API','REST','src/rest;src/restconfig*','GeoServer REST','HTTP JSON/XML','JSON/XML resources and errors','catalog,config,security','P0','rest-api','unit,differential,integration,security'),
    @('CAT-001','Catalog and configuration model','Catalog','src/main;src/platform','internal/data_dir','XML/resources','validated catalog snapshot','config,security','P0','catalog','unit,integration,migration'),
    @('SEC-001','Authentication and resource authorization','Security','src/security','HTTP/GeoServer security','credentials and policy','principal,decision,audit','catalog,config','P0','security','unit,integration,matrix,security'),
    @('STORE-001','PostGIS vector store','Data store','src/main/src/main/java/org/geoserver/catalog/ResourcePool.java;src/restconfig/src/main/java/org/geoserver/rest/catalog/DataStoreController.java;src/restconfig/src/main/java/org/geoserver/rest/catalog/FeatureTypeController.java','SQL/PostGIS','query plan','streamed features','datastore-api,filter,crs','P0','store-postgis','unit,integration,differential,security'),
    @('STORE-002','GeoPackage and Shapefile stores','Data store','GeoTools file stores','GeoPackage;Shapefile','query plan','streamed features','datastore-api,filter,crs','P1','store-geopackage;store-shapefile','unit,integration,differential,security'),
    @('STORE-003','GeoTIFF and COG raster stores','Data store','GeoTools coverage stores;src/community/cog','GeoTIFF;COG','window/range query','streamed raster','datastore-api,crs','P0','store-geotiff','unit,integration,differential,security'),
    @('STYLE-001','SLD and SE parsing','Style','src/wms-core','SLD 1.0;SE 1.1','XML','validated style IR','filter,security','P0','style','unit,differential,fuzz,security'),
    @('RENDER-001','Map rendering pipeline','Rendering','src/wms-core','WMS rendering','render plan','encoded image','datastore,style,crs','P0','render','unit,golden,load,security'),
    @('CACHE-001','Tile cache','Caching','src/gwc','GWC/WMTS','canonical tile request','cached tile','render,config','P0','tile-cache','unit,integration,concurrency,failure-injection'),
    @('MIG-001','Read-only data_dir analyzer and migration','Migration','data;src/main','GeoServer data_dir','source directory','report and separate migrated directory','catalog,config,security','P0','config','unit,integration,security,rollback'),
    @('PLUGIN-001','Versioned extension API','Extension','src/extension;src/community','internal extension points','plugin descriptor/calls','capability result','datastore,auth,style','P1','plugin-api','unit,integration,failure-isolation')
)
foreach ($row in $core) { $features.Add((New-Feature @row)) }

# Evidence-backed implementation state. Keep this deliberately explicit: generated discovery
# must never infer completion merely because a Rust crate exists.
$evidenceState = @{
    'OWS-001' = @{ Status = 'verified'; Compatibility = 'partial' }
    'OWS-002' = @{ Status = 'verified'; Compatibility = 'partial' }
    'CAT-001' = @{ Status = 'verified'; Compatibility = 'partial' }
    'SEC-001' = @{ Status = 'verified'; Compatibility = 'partial' }
    'STORE-001' = @{ Status = 'verified'; Compatibility = 'partial' }
    'STORE-002' = @{ Status = 'verified'; Compatibility = 'partial' }
    'STYLE-001' = @{ Status = 'verified'; Compatibility = 'partial' }
    'RENDER-001' = @{ Status = 'verified'; Compatibility = 'partial' }
    'WMS-001' = @{ Status = 'verified'; Compatibility = 'partial' }
    'WMS-002' = @{ Status = 'verified'; Compatibility = 'partial' }
    'WMS-003' = @{ Status = 'verified'; Compatibility = 'partial' }
    'WMS-004' = @{ Status = 'verified'; Compatibility = 'partial' }
    'STORE-003' = @{ Status = 'verified'; Compatibility = 'partial' }
    'WFS-001' = @{ Status = 'verified'; Compatibility = 'partial' }
    'WFS-002' = @{ Status = 'verified'; Compatibility = 'partial' }
    'WFS-003' = @{ Status = 'verified'; Compatibility = 'partial' }
    'WFS-004' = @{ Status = 'verified'; Compatibility = 'partial' }
    'CACHE-001' = @{ Status = 'verified'; Compatibility = 'partial' }
    'WMTS-001' = @{ Status = 'verified'; Compatibility = 'partial' }
    'WCS-001' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-001' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-001' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-003' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-004' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-005' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-006' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-008' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-009' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-012' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-013' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-015' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-016' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-018' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-019' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-020' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-021' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-022' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-024' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-025' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-026' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-027' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-030' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-031' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-032' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-033' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-034' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-035' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-040' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-045' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-047' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-050' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-051' = @{ Status = 'verified'; Compatibility = 'partial' }
    'REST-DISC-052' = @{ Status = 'verified'; Compatibility = 'partial' }
    'MIG-001' = @{ Status = 'verified'; Compatibility = 'partial' }
    'PLUGIN-001' = @{ Status = 'verified'; Compatibility = 'partial' }
}

$evidenceNotes = @{
    'OWS-002' = 'bounded escaped XML exception contract plus captured WMS 1.3 JSON exception alias/schema/status/message parity, opaque BGCOLOR BLANK generation, and source-derived version-correct INIMAGE advertisement/rendering verified; duplicate common KVP failures preserve bounded conflicting values and match the live lower-case locator, diagnostic and OWS 1.0.0 schema envelope exactly; INIMAGE accepts 1.3 shorthand and the 1.1.1 MIME alias for bounded PNG/JPEG, uses deterministic capped embedded glyphs with non-disclosing public error text, and falls back to XML for invalid image contexts; store error families preserve unknown-resource, invalid-data, resource-ceiling and backend-processing semantics, with injected WFS schema and WMS query failures proving fixed non-disclosing OperationProcessingFailed/NoApplicableCode wire responses instead of false TYPENAMES/LayerNotDefined errors; committed BLANK reference/candidate image has zero pixel/MAE difference and SSIM 1.0, while live INIMAGE pixel differential, backend outage/cancellation differential and broader service-specific exception formats remain pending'
    'CAT-001' = 'validated immutable catalog and atomic OWS snapshot publication with bounded service metadata and serialized admin/file-change reload triggers verified; virtual services and distributed reload coordination pending'
    'SEC-001' = 'default-deny OGC/REST authorization, constant-time zeroizing reader/administrator bearer, bounded local user/role store with Argon2id PHC import, Basic lockout/timing equalization, non-browser REST/admin CSRF and deny-CORS boundary, bounded per-resolved-client request rate, exact ADMIN reload write grant, audit outcomes, bounded trusted-proxy RFC 7239 Forwarded/X-Forwarded-For client address resolution, exact project .env import allowlists, inherited GEOSERVER_RS_* reset for all owned candidate tool processes and non-disclosing live differential runner failures verified; Basic requires protected transport, while OIDC/mTLS/rotation, distributed edge limiting and durable audit export remain pending'
    'STORE-001' = 'named-relation PK plus generated/default/identity discovery, parameterized read path, multi-resource public routing, direct dedicated-connection mutations and fail-closed Rustls/platform-root transport policy implemented; one bounded PostGIS catalog backend now discovers all relations for a datastore and delegates their complete write contract through one database transaction, while mixed backend identities remain read-only; live Unicode function parity, rollback-only temporary-table WFS serialization in GeoJSON/GML/CSV, generated identity insert rollback, advisory deadlock classification and mid-statement cancellation verified; current environment has no compatible persistent spatial relation, so live multi-relation routed writes, TLS/private-CA/rotation, pool/restart recovery and reference differential remain pending'
    'STORE-002' = 'GeoServer-relative file:data Shapefile and GeoPackage URLs, including the GeoTools GeoPackage database parameter when url is absent, are canonicalized as exact allowlisted source files below the read-only data-dir root instead of losing the filename; Shapefile NullShape remains nullable and unindexed, no-measure PointZ/MultiPointZ/PolyLineZ/PolygonZ preserves bounded height while M/Multipatch remains rejected, and source topology is structurally bounded without rejecting preserved self-intersections while parser/generated geometry remains topology-strict; legacy directory endpoints remain supported and exact selection is not confused by an invalid sibling GeoPackage; multipart PolyLine/Polygon schema semantics, DBF/CPG decoding, paging/projection/filtering and all configured same-data-dir feature routes are verified with exact GeoJSON plus default/projected/filtered GML semantic differentials; an isolated standards-shaped GeoPackage with required GPKG application ID and supported 1.0.x-1.4.x five-digit user_version traverses catalog assembly, active pruning, WFS 2.0 authority-axis BBOX, parameterized CQL, sort/count and exact GeoJSON coordinates without source modification or SQLite sidecars, while missing and future container versions fail activation; activation requires the three required core metadata objects to be ordinary main-schema tables with GeoPackage 1.4 base column/type/nullability/default/primary/unique/foreign-key definitions, required -1/0/4326 SRS records, exact lowercase feature contents types and UTC-millisecond last_change values, and bidirectional completeness between lowercase features contents and geometry metadata, reads at most 257 joined metadata rows and rejects containers above the 256 feature-type core ceiling, requires matching gpkg_contents/gpkg_geometry_columns SRS and an existing matching EPSG authority record, rejects duplicate feature geometry metadata, rejects feature tables wider than 1,024 attributes, requires one main rowid table with a declared INTEGER rowid-alias primary key and no PK backing index, advertises it as non-null and uses that quoted column consistently for public IDs, parameterized ResourceId predicates, default order and explicit-sort tie-breaking while rejecting missing, non-integer, composite, descending-indexed or WITHOUT ROWID keys; geometry metadata must be uppercase and exactly equal the feature column declared SQL type, while attributes use only the Requirement 5 core declaration allowlist or positive TEXT(n)/BLOB(n); row decoding accounts public ID, selected names and raw SQLite values against a 12 MiB checked aggregate budget before owned conversion, enforces raw BOOLEAN 0/1, signed narrow-integer and exact finite f32 value-set representability while preserving over-declared informational TEXT/BLOB values, and rejects oversized text/blob before copying plus null non-nullable, non-finite float, invalid DATE and non-UTC-millisecond DATETIME values before predicate evaluation or publication; unimplemented read-write extensions that affect the package, core metadata or published contents fail activation and custom declared types are never inferred through SQLite affinity without an explicit reader codec; top-level and predicate BBOX are evaluated against decoded geometry under the independent scan budget so stale or missing optional RTree data cannot produce successful false negatives; streamed GeoPackage binary headers validate version/flags/endian SRS against declared geometry metadata, reject row-level CRS drift, require finite ordered XY envelopes to match decoded geometry and the empty bit to match actual emptiness, accept standard/ISO-Z WKB while rejecting root or nested EWKB provenance, embedded SRID and root/nested declared-dimension mismatch including empty members, enforce all eight base geometry_type_name values against each decoded WKB kind while rejecting unsupported extension metadata, and enforce standard prohibited/mandatory/optional Z declarations from the preserved root WKB dimension including empty geometry while rejecting unsupported nonzero M metadata at activation; a shared independent scan budget makes GeoPackage/Shapefile non-pushdown predicates find later matches or return ScanLimitExceeded instead of incomplete success, while Shapefile no longer materializes the full unindexed record range or RTree match set and retains only the smallest budget+1 indexes in file order; OWS bootstrap configures that ceiling independently, the executable accepts only a bounded strict-decimal deployment override, WFS/WMS HTTP query contexts receive it, and injected store-limit HTTP regressions prove pre-feature bounded non-disclosing WFS OperationProcessingFailed and WMS MaxMemoryExceeded responses; exact integer-to-float filter promotion is bounded by a round-trip precision guard; future GeoPackage version review, deployment workload approval of fixed catalog/scalar/row ceilings, leap-second/extension temporal profiles, actual extension attribute type codecs, custom/undefined GeoPackage SRS, remaining extension-specific non-feature contents data rules and CRS definition syntax, deployment RTree workload tuning, live reference natural-order differential, M-bearing data and extension geometry, broader CRS/filter/raster/REST scope, workload-approved scan values, dynamic external-process/WASM plugin isolation and production plugin evidence remain pending'
    'STORE-003' = 'bounded local GeoTIFF, strict remote COG and read-only ImageMosaic decode, overview selection, public coverage routing and catalog assembly verified; ImageMosaic confines a maximum of 256 non-symlink TIFF tiles below the data directory, requires compatible CRS/bands/resolution, intersects requested windows, offsets streamed chunks deterministically and hashes bounded tile content for cache revisions. The configured catalog activates all five raster stores and all 24 resources/layers without store issues; heterogeneous mosaics, external files, credentials, metatile optimization and live image reference differential remain pending'
    'WMS-001' = 'bounded capabilities, global data_dir title/abstract plus allowlisted contact import, MAP/WMS/GEOSERVER keywords, WMS ContactInformation, NONE fees/access constraints, GetCapabilities GET/POST service KVP endpoints, core 4326/3857/5179/5186 output CRS and root layer abstract with escaped atomic snapshot publication verified; bounded data_dir layer-group ID import preserves NAMED/SINGLE modes: NAMED members are nested and hidden from the root, SINGLE groups are flat requestable layers, both modes expand bounded GetMap/GetFeatureInfo requests, and each advertises its synthetic default-style group contract; all 24 configured resources retain bounded title/abstract/keywords/native and geographic bounds, WMS 1.3 publishes EX_GeographicBoundingBox plus CRS:84 BoundingBox and homogeneous named-group native aggregation, and the captured reference/candidate cardinalities match exactly at Layer 29, Style 50, Name 79, Title 80, geographic extents 29, BoundingBox 57 and layer KeywordList 28; every group publishes the observed empty KeywordList without invented values and orders native CRS before geographic/native bounds, with all four direct group signatures exact; safe bounded HTTPS HTML metadata links publish ten exact MetadataURL elements across five resources and their group, while source-absent DataURL and unsupported link kinds are not synthesized; bounded SLD UserStyle Title/Abstract import plus deterministic qualified group metadata makes all 50 style title instances exact and all 50 style abstract presence/text comparisons exact, with 41 published abstracts on each side; WMS-only empty coverage abstract handling makes abstract element presence exact for all 28 shared named layers without changing WFS/WMTS/WCS presence; all 50 catalog and synthetic group styles advertise an executable 20x20 PNG LegendURL, with group requests resolving at most 64 member SLDs into one bounded render plan; all 28 shared named layers have exact direct native/CRS:84 sequences while root inherited CRS remains limited to executable transforms; live reference/candidate Service sections share all eight ordered children, one contact, three keywords and the same three WMS 1.3 operation names, while broad inherited CRS advertisement, source-absent DataURL, virtual services and full document differential remain pending'
    'WMS-003' = 'local vector paths support bounded text/HTML/JSON/GML, property projection and render-hit semantics; queryable external WMS routes text/JSON/GML through bounded RasterFeatureInfoQuery values with version-correct axis/pixel KVP, advertised media enforcement, cancellation, response ceiling and safe JSON/XML validation; sibling coverages in one external WMS store share one grouped backend and preserve native layer order in a single upstream LAYERS/QUERY_LAYERS request without rewriting the opaque response, while duplicate/mismatched/over-64/cross-backend batches fail closed; untrusted external HTML, cross-upstream aggregation and live reference differential remain pending'
    'WFS-001' = 'bounded capabilities, WFS 2.0 default/XSI schema namespaces, OWS fees/access constraints, global data_dir title/abstract/keywords and allowlisted contact-to-ServiceProvider import, supported operation parameters plus truthful ResourceId/scalar comparison/spatial FES capability advertisement and escaped atomic snapshot publication verified; the implemented scalar Date/DateTime profile additionally advertises TimeInstant/TimePeriod operands, During/Before/After/TEquals and minimum/additional temporal conformance; WFS 1.1 advertises only executable Envelope/Point/LineString/Polygon, BBOX/Intersects/Disjoint/Within/Contains/DWithin/Beyond, logical/nine comparison/simple arithmetic/three allowlisted functions and FID/EID through authenticated HTTP while omitting unsupported topology operators; WFS 1.0 separately uses the bundled FE 1.0 underscored grammar to advertise only executable Disjoint/DWithin/Beyond/Intersect/Within/Contains/BBOX, logical/simple comparisons/Between/Like/NullCheck/simple arithmetic and three functions, including the standard Intersects-request/Intersect-capability spelling distinction, with unsupported topology and the schema-absent Id section omitted; live reference/candidate documents share all five top-level sections and one provider while inaccessible feature cardinality, live 1.x filter-capability parity, reference parity for the temporal declarations, unsupported write/stored-query/resolve operations, virtual services and full body differential remain pending'
    'WFS-002' = 'bounded selected/default DescribeFeatureType with safe namespace imports and datastore-provided closed schema hints verified; same-data-dir sf:roads XSD exactly matches all WFS 2.0/GML3.2, WFS 1.1/GML3.1 and WFS 1.0/GML2 reference contracts for import path, media type, feature namespace, substitution group, element order/cardinality, zero-scale DBF Numeric xsd:long and versioned Shapefile multipart typing; selected heterogeneous namespaces are grouped in request order into version-correct bounded xsd:import wrappers, WFS 1.0 omits the heterogeneous target namespace, WFS 1.1/2.0 retain the first namespace, only WFS 2.0 imports declare the GML 3.2 output format, bounded XML POST TypeName lists share the same path, and catalog/public schema QNames must be XML-safe with reserved schema prefixes rejected case-insensitively before serialization; broader PostGIS/GeoPackage physical precision hints and live multi-namespace differential remain pending'
    'WFS-003' = 'typed KVP and bounded XML POST projection/shared logical-comparison-spatial/distance/ResourceId plus allowlisted one-argument string-function AST/sort, parameterized stores, bounded GeoJSON/GML/CSV serialization and six-request live WFS error-boundary semantic differential verified; same-data-dir sf:roads DescribeFeatureType, GeoJSON, default/projected/filtered/combined filtered-projected WFS 2.0 GML, version-specific WFS 1.1 GML3.1/WFS 1.0 GML2 and all three versioned hits documents have exact semantic parity, including public namespace, projection omission, versioned member/count/ID/CRS/coordinate/hits-link contracts, geometry-first order and deterministic GML 3.2 IDs, while all feature formats use bounded count-aware per-feature HTTP chunks with fail-closed cumulative output limits; schema TypeNotFound alone maps to the public unknown-type client error while injected backend schema failure remains a bounded non-locating OperationProcessingFailed without internal details; actual PostGIS rows traverse discovery/query/public-ID serialization in all three formats in a rollback-only integration test, and an isolated GeoPackage traverses catalog assembly through WFS 2.0 authority-axis BBOX, CQL, sort/count and exact GeoJSON; broader versioned geometry/DescribeFeatureType conformance, deployment stores/operators/functions and CQL distance remain pending'
    'WFS-004' = 'bounded schema-aware WFS 2.0 Insert/Update/Delete, multi-query/type LockFeature ALL/SOME/refresh, and single-query GetFeatureWithLock ALL/GML 3.2 XML profiles, authorized handlers, cross-type atomic executor, direct PostGIS mutations, opt-in durable leases, and fail-closed Rustls transport policy verified; production assembly delegates and advertises Transaction for any non-empty route set sharing one complete atomic PostGIS datastore backend, advertises locking operations only with an explicit backend plus vector store, and rejects unavailable operations before parsing; write operations advertise XML POST only, Transaction GML 3.2 plus releaseAction ALL/SOME, GetFeatureWithLock GML 3.2 plus lockAction ALL, and LockFeature lockAction ALL/SOME without unsupported KVP or release modes; LockFeature resolves all bounded multi-query candidate IDs, acquires ALL/SOME, then re-runs the same queries and requires an identical aggregate ID set or cleans the whole token without a partial response; GetFeatureWithLock reads bounded candidate IDs, atomically leases all of them, then re-runs the same bounded query and returns only the lease-protected current GML snapshot; changed attributes use their current values while any changed ID set releases the token and fails without a partial response; Transaction lockId is bounded and authenticated-owner-bound, Update/Delete targets are resolved inside the datastore transaction before mutation, and an atomic bounded mutation permit reserves all targets across datastore commit so another cooperating writer or LockFeature cannot enter after authorization; process-local reservations share the lease mutex and PostGIS reservations use operator-migrated durable rows under the advisory serialization boundary; active leases block tokenless writes, ALL releases the complete covering token, and SOME atomically releases only resolved mutation keys while retaining unused leases and token metadata; failed post-commit token, subset, or permit cleanup keeps the successful public result while fail-closed expiry and separate non-disclosing counters provide recovery and observation; checked token, subset, and mutation-permit cleanup distinguish success from operational backend failures and retry only failures at most three times, including PostGIS DB failure propagation; live connection-local PostGIS lock tables additionally verify ALL/SOME acquisition, subset release, multi-type keys, authorization, mutation reservation, refresh, release and expiry while advisory deadlock classification/cancellation pass; immediate durable release-intent reconciliation, LockFeature/GetFeatureWithLock insert-phantom or external-writer distributed coordination, broader GetFeatureWithLock query/output profiles, shared persistent-table multi-process/restart/live-TLS evidence, non-cooperating external writer coordination, cross-datastore coordination, live multi-relation routed write and reference differential remain pending'
    'CACHE-001' = 'canonical render-affecting tile keys, bounded checksum-verified file entries, atomic immutable publication, serialized aggregate quota enforcement, deterministic oldest-publication eviction, occupancy/eviction metrics, corruption recovery, HTTP WMTS hit path, process-local per-key miss coalescing, reload-time layer/style/store/resource revision isolation, bounded raster source-content revision isolation, atomic active-revision transition with stale publication suppression, checksum-verified digest-only restart manifest, shared-root advisory mutation locking with bounded contention wait and stale-handle conflict rejection, subprocess timeout/crash lock-release recovery, native Windows write-ACL denial and same-process recovery, and data-dir watcher reload with capped exponential retry plus aggregate reload metrics verified; metatiling, notification outside the watched bounded data directory, read-only mount/device-full behavior, non-cooperating writers, network filesystem/cross-host coordination and distributed cache pending'
    'WMTS-001' = 'strict GeoServer EPSG:900913 GetTile and queryable-layer GetFeatureInfo planning, levels 0-24 capabilities with bounded catalog style inventories, legacy style-ID resolution, cache-optional direct rendering and bounded file-cache hit path verified; queryable publication requires catalog opt-in and either an active feature resource or an active raster store advertising RasterFeatureInfo with an EPSG:3857 coverage schema matching the fixed lowering CRS, with production external-WMS coverage capabilities-to-WMTS-to-WMS-to-upstream JSON execution verified while unsupported, CRS-incompatible or opt-out coverage remains unadvertised; PNG and JPEG are both normalized, lowered to the executable WMS renderer, isolated in cache keys and returned with matching media types, and all 24 shared live layers have the reference two-format set; default and alternate catalog styles are accepted by the tile planner and passed canonically to the renderer, and each publishes an executable absolute same-origin 20x20 PNG WMS legend link; GeoWebCache automatic STYLES ordering is reproduced with Java UTF-16 TreeSet alternate ordering plus default-last semantics, so shared reference/candidate style count, legend count, default identifier, style set and exact sequence are all 24/24, while reference-variable legend dimensions remain a partial difference; KVP and RESTful bindings share the same bounded planner, authorization, renderer, cache and cancellation path; Capabilities advertises PNG/JPEG REST tile templates for active layers and six REST FeatureInfo templates only for queryable executable layers while omitting unsupported TileJSON, and two captured REST level-zero PNGs pass the live reference SSIM/MAE/pixel-difference gate; the original two KVP level-zero PNGs also pass after native raster reprojection, sparse outside-coverage transparency and default SLD color-map ramp interpolation; official ETS WMTS 1.0 r9 accounts for 62 CTL assertions with 45 passes, 17 official optional-profile skips and zero direct or inherited failures; four inactive reference layers, additional reference matrix sets, live FeatureInfo body parity while the reference diagnostic extension intercepts it, cross-upstream or mixed feature-info semantics, metatiling, regional SSIM and broader dimensions remain pending'
    'WCS-001' = 'bounded WCS 2.0.1 KVP plus namespace-validated XML POST GetCapabilities/DescribeCoverage/GetCoverage, scalar, RGB/RGBA and one-to-256 homogeneous multiband EPSG routes verified with named ordered RANGESUBSET and inclusive native-order range intervals, unspecified TIFF extra samples for non-visual layouts, native-grid trim and numeric slice SUBSET, open trim bounds, EPSG:3857 E/N and geographic Long/Lat spatial labels plus three standard OGC axis URI prefixes, SCALESIZE/SCALEFACTOR/per-axis SCALEAXES, bounded non-native SUBSETTINGCRS lowering, adaptive GeoTools-compatible OUTPUTCRS coordinate warp with nearest, typed no-data-aware linear, or ImageN Bicubic2-compatible cubic sampling and GeoTIFF spatial/value round-trip; XML POST normalizes AcceptVersions, one CoverageId, ordered spatial trims/slices, GeoTIFF format, ScaleByFactor, ScaleToSize, ScaleAxesByFactor, inclusive-span ScaleToExtent, uniform nearest/linear/cubic interpolation plus losslessly equal-method XML/KVP axes whose Lat/Long or E/N identities are preserved and validated against the coverage CRS, RangeSubset component/interval items and CRS extension fields through the shared request/security/limit path while rejecting namespace spoofing and invalid extension cardinality; DescribeCoverage emits E/N for EPSG:3857, latitude-first Lat/Long bounds/origin/offsets for EPSG:4326, Long/Lat for CRS84, i/j grid axes, one SWE Quantity per unique band with sample-type interval/optional no-data and image/tiff native format; six live GeoTIFF fixtures cover RGB native/subset/half-scale/EPSG:3857 output, scalar native output and published Red band range selection with every decoded sample plus normalized affine/CRS semantics matching; datastore chunks are incrementally assembled and encoded TIFF is hard-limited into an anonymous file then streamed through a cancellation-aware two-by-64KiB producer channel without a buffered body, with slow-reader/client-drop deadline cleanup; differing-method or temporal-axis interpolation, heterogeneous types, custom unit/measured-range/category metadata, temporal/elevation/string slices, per-dimension CRS, broader projected axis metadata and constant-memory scanline reprojection remain pending'
    'REST-001' = 'default-deny JSON workspace/namespace, redacted stores, configured resources, workspace layer/style/group, live global WMS/WFS/WMTS/WCS settings lifecycle, bounded authenticated About module status JSON/XML/HTML plus case-insensitive single-module lookup, bounded static About version/manifest JSON/XML/HTML with name/range/property filtering, the authenticated 31-entry non-collecting system-status fallback, bounded CRS:84/EPSG:4326/3857/5179/5186 discovery/WKT/JSON lookup, truthful deterministic embedded-font JSON/XML listing, an effective disabled/non-stdout logging JSON/XML/HTML read profile, administrator-only actual authenticator role/per-user role, enabled-user and non-conflated group JSON/XML inspection, a bounded authenticated HTML index of reviewed literal core GET routes, authenticated POST/PUT atomic reload plus stateless core reset boundaries, canonical-root-confined read-only data-directory resource GET/HEAD/list/metadata with bounded deadline-cancelled streaming, confined global/workspace template list/read, administrator-only fixed CHALLENGE catalog-mode inspection/idempotent strict PUT, and non-disclosing effective UTF-8/non-verbose global plus inherited workspace settings read profiles verified; global WMS/WFS/WMTS/WCS settings and workspace, namespace, vector datastore, GeoTIFF coverage-store, core coverage, core feature-type, workspace layer, ordered layer-group and style metadata lifecycle additionally support bounded safe XML with exact media-type routing, output escaping, DTD/entity/nesting/duplicate rejection and shared atomic catalog publication; raw style SLD remains separately validated, PostGIS XML accepts only secret references, file/raster XML retain canonical data_dir confinement, and resource graph/recursive-delete invariants are preserved; backend discovery, full global/workspace settings/contact mutation and runtime integration, runtime logging profile/stdout mutation, non-empty group source and role/group/user mutation and service-specific role/user stores, HIDE/MIXED catalog filtering/activation, dynamic extension route discovery and reset hooks, arbitrary Java classpath manifest equivalence, Java-only regex equivalence, privileged system metric collection, full EPSG/user projection registry, system/custom fonts, files beyond configured total ceilings/resource and template mutation/store-resource template scopes, remaining REST resource XML/HTML, detailed metadata and authenticated reference differential pending'
    'REST-DISC-001' = 'authenticated HTML aliases expose a sorted unique compile-time list of reviewed literal core REST GET routes and exclude templated and operational paths; dynamic extension/plugin route discovery and reference differential pending'
    'REST-DISC-003' = 'authenticated WCS global settings GET uses extension/Accept JSON/XML/HTML negotiation and bounded strict JSON/XML PUT atomically updates live capabilities/runtime enablement; workspace-local create/delete, full fields, persistence and reference differential pending'
    'REST-DISC-004' = 'authenticated WFS global settings GET uses extension/Accept JSON/XML/HTML negotiation and bounded strict JSON/XML PUT atomically updates title, abstract, service level, feature limit and runtime enablement; workspace-local create/delete, full fields, persistence and reference differential pending'
    'REST-DISC-005' = 'authenticated WMS global settings GET uses extension/Accept JSON/XML/HTML negotiation and bounded strict JSON/XML PUT atomically updates live capabilities/runtime enablement; workspace-local create/delete, full fields, persistence and reference differential pending'
    'REST-DISC-006' = 'authenticated WMTS global settings GET uses extension/Accept JSON/XML/HTML negotiation and bounded strict JSON/XML PUT atomically updates live capabilities/runtime enablement; workspace-local create/delete, full fields, persistence and reference differential pending'
    'REST-DISC-008' = 'authenticated bounded static version and manifest JSON/XML/HTML resources implement name/property/range filtering without scanning classpaths or exposing host/build metadata; arbitrary Java manifests, Java-only regex and reference differential pending'
    'REST-DISC-009' = 'authenticated bounded module status JSON/XML/HTML plus case-insensitive single-module lookup reports only compiled core components; dynamic extension/plugin status and reference differential pending'
    'REST-DISC-012' = 'workspace coverage list/get/create/update/delete validates store/resource/layer graph and recursive deletion before atomic publication with bounded JSON/XML; broader coverage metadata and reference differential pending'
    'REST-DISC-013' = 'workspace coverage-store list/get/create/update/delete confines GeoTIFF sources below data_dir, redacts output and atomically rebuilds raster routes with bounded JSON/XML; mosaics, external sources, upload endpoints and reference differential pending'
    'REST-DISC-015' = 'authenticated bounded CRS authority/list paging and substring filtering plus CRS:84/EPSG:4326/3857/5179/5186 WKT/JSON definitions verified; full GeoTools/EPSG registry, user projections, exact WKT dialect/extents and reference differential pending'
    'REST-DISC-016' = 'workspace datastore list/get/create/update/delete supports secret-reference-only PostGIS and canonical confined file stores, redacted JSON/XML and atomic route publication; backend discovery, upload endpoints and reference differential pending'
    'REST-DISC-018' = 'workspace feature-type list/get/create/update/delete validates vector store/resource/layer graph and recursive deletion before atomic publication with bounded JSON/XML; native schema discovery and reference differential pending'
    'REST-DISC-019' = 'workspace layer list/get/update/delete validates resource, style, queryability and recursive graph semantics before atomic publication with bounded JSON/XML; full layer metadata and reference differential pending'
    'REST-DISC-020' = 'workspace layer-group list/get/create/update/delete validates ordered member/style graph before atomic publication with bounded JSON/XML; modes, bounds and reference differential pending'
    'REST-DISC-021' = 'namespace list/get/create/update/delete maintains workspace linkage and reference safety before atomic publication with bounded JSON/XML; isolated namespace mutation and reference differential pending'
    'REST-DISC-022' = 'the marker contract is implemented as one shared async gate covering every catalog REST mutation before optional rebuild/stage/persist/publication; concurrent no-rebuilder regression proves maximum active mutation one, while absent security-controller mutations and distributed serialization remain pending'
    'REST-DISC-024' = 'workspace style list/get/create/update/delete validates bounded SLD, escapes metadata and protects layer/layer-group references before atomic publication with JSON/XML metadata; raw style format breadth and reference differential pending'
    'REST-DISC-025' = 'authenticated global/workspace .ftl list and direct read use catalog validation, canonical data-dir confinement, bounded sorted representations and deadline-cancelled streaming; store/resource scopes, writable overlay CRUD, evaluation compatibility and reference differential pending'
    'REST-DISC-026' = 'authenticated workspace-wide and external-WMS-store-scoped configured WMS layer list/get expose deterministic bounded JSON/XML with escaped native name, workspace, redacted store identity, persisted enabled state and CRS while unknown workspace/store/layer returns not found; validated external-WMS publication durably retains at most 256 safe unique discovered and disabled native names, with legacy durable catalogs defaulting both inventories to empty; source-shaped available XML/JSON subtracts configured resource native names deterministically without upstream I/O; strict bounded JSON/safe XML POST requires an existing namespace/external-WMS store plus explicit native name and supported CRS, atomically creates resource and publishing layer as enabled, and returns a scope-correct Location; PUT preserves path/workspace/store identity and atomically updates represented non-empty native name, canonical supported CRS and enabled state, while calculate fails with not implemented; disabled resources remain configured, are not available again, and are excluded from runtime assembly; item DELETE refuses a published resource without recurse and atomically removes its publishing layer, resource and stale disabled marker with recurse=true while retaining the external WMS store; source-compatible configured/default and Boolean quietOnNotFound syntax are accepted; automatic metadata/bounds, periodic discovery refresh, HTML and live reference differential remain pending'
    'REST-DISC-027' = 'bounded JSON/XML WMSStore and WFSStore CRUD is verified with redacted locations, literal credential rejection, environment-only credentialReference, default-deny workspace authorization, URL-check preflight, bounded discovery, runtime rebuild, generation-checked atomic publication and explicit recursive deletion; resolved credentials are bounded Basic/Bearer sensitive headers on every approved redirect hop without logging; WFS creation validates every WFS 2.0 DescribeFeatureType XSD before publication and read routes support projection, paging, version-correct BBOX axis KVP, validated sort KVP and bounded FES 2.0 ResourceId/scalar/between/LIKE/null/BBOX/logical, four typed arithmetic and three allowlisted string-function predicate XML; simultaneous query BBOX and predicate are combined as one FES And with a version-axis GML Envelope instead of conflicting KVPs; validated non-empty XY standard geometries support Intersects/Disjoint/Within/Contains/DWithin/Beyond as bounded axis-correct GML 3.2 while Z, invalid, over-limit geometry, invalid distance, arbitrary functions and transactions are rejected; WMS creation normalizes version-specific bounds and activates PNG-preferred or JPEG-fallback bounded RGBA routes, with JPEG normalized to opaque alpha; GetMap/GetFeature/GetFeatureInfo downloads use cancellation-aware chunk streams with checked aggregate ceilings while bounded PNG/JPEG/GeoJSON/feature-info buffers remain; queryable external WMS layers support axis-correct text, JSON/GeoJSON and safe bounded GML GetFeatureInfo through the public HTTP route, and sibling resources in one WMSStore preserve native order in one bounded upstream multi-layer request; HTML is rejected before transport, DTD/entity GML after download, and duplicate/mismatched/over-64/cross-store batches fail closed; cross-upstream or vector/raster mixed feature info, HTML sanitization, additional auth/map formats, decoder/parser-level constant-memory processing, full reload/cache semantics and reference differential remain pending'
    'REST-DISC-030' = 'workspace list/get/create/update/delete validates names, namespace and catalog references before sequential atomic snapshot publication with bounded JSON/XML; virtual workspaces and reference differential pending'
    'REST-DISC-031' = 'authenticated POST/PUT reload invokes exactly one serialized validate-before-publish trigger and preserves the active snapshot on failure; reset is distinct and is an audited no-op for the current immutable/stateless core runtime; future cache/plugin reset hooks and reference differential pending'
    'REST-DISC-032' = 'authenticated deterministic JSON/XML list advertises only the embedded font8x8 Basic renderer font; system/custom fonts, fallback/family selection, broader Unicode and reference differential pending'
    'REST-DISC-033' = 'authenticated workspace-scoped JSON/XML/HTML GET verifies active catalog membership and exposes only inherited UTF-8/non-verbose effective values; override CRUD, decimal/contact/proxy integration, persistence and reference differential pending'
    'REST-DISC-034' = 'authenticated JSON/XML/HTML GET reports the actual core binary state as OFF_LOGGING.xml with stdout disabled without reflecting RUST_LOG or exposing a location; runtime logger/profile installation, PUT persistence and reference differential pending'
    'REST-DISC-035' = 'authenticated bounded GET/HEAD supports canonical-root-confined regular files with 64KiB/capacity-two deadline-cancelled streaming, sorted directory JSON/XML/HTML and metadata while rejecting traversal/symlink escape and active HTML/JavaScript MIME; files beyond the configured total ceiling, timestamps/parent links, full MIME equivalence, writes/copy/move/delete and reference differential pending'
    'REST-DISC-040' = 'administrator-only JSON/XML GET reports fixed CHALLENGE mode matching pre-dispatch authorization and unfiltered authorized catalog listings; bounded strict JSON/XML PUT accepts only idempotent CHALLENGE and rejects XXE/unknown structure or unenforced modes; HIDE/MIXED filtering/activation, persistence and reference differential pending'
    'REST-DISC-045' = 'administrator-only sorted JSON/XML role list and per-user role lookup read actual bounded bearer/local authenticator metadata without credential/hash access; unknown/invalid subjects and ordinary reader/anonymous boundaries verified, while role association CRUD, groups, named role services, persistence and reference differential pending'
    'REST-DISC-047' = 'authenticated ordered regex URL-check CRUD uses bounded non-backtracking full-location matching, default-deny policy and atomic snapshots; outbound policy composes exact HTTPS host/port, bounded DNS, all-answer public-IP validation, address pinning, proxy/automatic-redirect denial, redirect revalidation, metadata/body ceilings, cancellation-aware aggregate-limited body streams and optional zeroizing Basic/Bearer sensitive headers; safe GET retries only DNS/request failures and 429/502/503/504 up to a bounded attempt count, revalidating every attempt, while a per-runtime consecutive-failure circuit opens for bounded cooldown and automatically recovers; each client exposes endpoint-label-free saturating logical-request, transport-attempt, accepted-response, transient-failure, circuit-rejection, streamed-byte and mutually exclusive stream completion/failure/abandonment counters shared by discovery/sibling routes; active-handler-only saturating aggregation is exposed through reload-safe unlabeled Prometheus counters; WMS capabilities/map, WFS capabilities/schema/GetFeature and external-store REST activate only after rebuilt runtime validation; per-store health, Java regex breadth, additional auth schemes and live reference differential remain pending'
    'REST-DISC-050' = 'administrator-only sorted JSON/XML enabled-user list reads actual bounded bearer/local authenticator subjects without accessing or serializing tokens, passwords, hashes or lockout state; group list and known-user group lookup truthfully return the empty group capability without conflating authorization roles, unknown groups are 404, and reader/anonymous boundaries are verified; non-empty group sources and associations, user/group CRUD, password policy, named user services, persistence and reference differential pending'
    'REST-DISC-051' = 'shared service-settings contract is verified for global WMS/WFS/WMTS/WCS extension and Accept-negotiated JSON/XML/HTML GET plus bounded atomic JSON/XML PUT; workspace-local GET/PUT/DELETE inheritance, complete service fields, persistence and reference differential pending'
    'REST-DISC-052' = 'authenticated JSON/XML/HTML global settings read exposes only effective UTF-8 and non-verbose error/exception invariants while omitting unapplied or deployment-sensitive values; PUT/contact, decimal/JAI/coverage/workspace runtime integration and reference differential pending'
    'MIG-001' = 'bounded analyzer, separate-directory checkpoint/resume/rollback, real data_dir rehearsal, native feature/coverage catalog import, global WMS/WFS metadata and vector/raster registry assembly verified; layer groups, virtual service settings, external raster files and reference differential pending'
    'PLUGIN-001' = 'versioned source-level Rust API with exact major/minor compatibility, bounded identifiers/capabilities/request/response/concurrency/deadline policy, lifecycle state machine, caller-controlled cooperative cancellation, atomic call-drain/stop exclusion, callback panic isolation and bounded heterogeneous process registry with duplicate/capacity/active-unregister denial verified; no unstable Rust ABI is exposed, while dynamic loading, external-process or WASM isolation, durable registry and production plugin implementations remain pending'
}

$evidenceNotes['SEC-001'] += '; environment administrator bearer identities carry additive administrator and reader roles, preserving OGC reads while retaining least-privilege REST grants; bounded Basic/Bearer reference authorization and distinct candidate reader/admin capture contracts plus real reference/candidate HTTP role probes are verified with distinct configured identities across six live cases'
$evidenceNotes['SEC-001'] += '; DIFF-015 now requires reader/admin WMS, WFS, WMTS and WCS GetCapabilities plus REST authorization for ten decisions and eight fail-closed capabilities structural comparisons; the earlier six-case live PASS is historical and a fresh clean immutable 10-case run remains required'
$evidenceNotes['SEC-001'] += '; DIFF-015 matrix details now bind ordered identities and five service/operation/version/structural request profiles; the live runner validates its manifest against that contract before network access, and same-identity component evidence materializes the exact contract, execution case, structural count and matrix execution digest with malformed-detail rejection self-test; a new signed live component remains required'
$evidenceNotes['SEC-001'] += '; exact-commit hosted evidence executes one signed saved OCI archive as non-root/read-only/network-none on two independent runners, signs each bounded node record, verifies distinct environment/runner identities and common source/image/archive in a signed aggregate, and reproduces canonical UTF-8/LF aggregate bytes cross-platform; production edge/IDP/shared-state/registry/mount/rollback controls remain pending'
$evidenceNotes['SEC-001'] += '; hosted fuzz release evidence requires three bounded campaign summaries signed after success and bound to the exact source/main workflow; exact-commit hosted push/manual runs and the downloaded three-target artifact pass, the independent verifier requires the canonical Cosign 3.0.6 bundle media type and rejects the legacy spelling, and six checksum-verified Sigstore bundles pass independent verify-blob, resolving FUZZ-002 while production distributed and native/FFI external checks remain pending'
$evidenceNotes['SEC-001'] += '; a dedicated production distributed gate now binds exact deployment, identity, edge and rollback digests to distinct nodes/failure domains and fail-closed safe-read, identity, edge-limit, shared-state, node-failure, partition and automatic immutable rollback observations; verifier tests pass but actual production observations and signed component evidence remain pending'
$evidenceNotes['SEC-001'] += '; production distributed schema 2 distinguishes not-observed identity/shared-state controls, not-injected failure/partition recovery and not-triggered rollback from observed regressions, so the checked-in zero-observation operator template deterministically returns HOLD without materializing a report while performed bypass, failed recovery and manual rollback remain FAIL; DIST-004 passes and actual DIST-001 production observations remain pending'
$evidenceNotes['SEC-001'] += '; a dedicated native/FFI semantic-audit gate binds exact source, image, Cargo.lock and inventory to an independent auditor statement/signature and four fixed review scopes, rejects builder self-review and unresolved high/critical findings, persists PASS only, and keeps the checked-in operator template on HOLD; FFI-003 passes while actual external signed FFI-001 evidence remains pending'
$evidenceNotes['SEC-001'] += '; signed component assembly now requires a live Sigstore verify-blob success over exact PASS evidence, rehashes evidence/bundle/verifier/policy/trust-root snapshots, binds non-disclosing certificate identity/issuer digests and emits structured final fragment/result bytes; self-tests pass while actual external component signatures remain pending'
$evidenceNotes['SEC-001'] += '; immutable final bundle assembly now derives the exact logical artifact set from bounded common documents and nine PASS fragments, copies stable bytes into deterministic portable paths, reparses cross-bound signature results and emits only a schema-3 input ready for independent final verification; actual complete external bundle remains pending'
$evidenceNotes['SEC-001'] += '; final component evidence now uses a compiled and checked-in exact nine-component check policy, hashes one distinct bounded artifact per required check, rejects incomplete/extra/aliased/mutated inventories, persists PASS only, and requires the signature verifier to repeat the exact fixed check set; automated supply-chain case SUPPLY-009 passes while actual external component observations and signatures remain pending'
$evidenceNotes['SEC-001'] += '; final acceptance schema 4 materializes the exact common component policy and reparses all nine signed component reports against its actual digest, source/image/decision and fixed check sets before and after deterministic 67-artifact assembly; SUPPLY-010 passes while actual external package inputs remain pending'
$evidenceNotes['SEC-001'] += '; a workflow-dispatch hosted-build component job revalidates exact build/runtime/SBOM bytes and job identity into four distinct fixed-policy checks, persists only the component gate PASS report, and signs it with pinned Cosign; SUPPLY-011 and prior-artifact input-shape diagnostics pass; current exact-commit hosted-build report, fuzz and two-node/aggregate manifests pass local Cosign 3.0.6 verification, fixed-policy report and aggregate bytes reproduce exactly, while production controls and the remaining signed final components remain pending'
$evidenceNotes['SEC-001'] += '; hosted-build fixed checks now materialize the complete strict-validated network build evidence and 28-subject SBOM manifest, then compare both nested documents exactly to accepted snapshots before publication instead of signing only aggregate digests and subject count'
$evidenceNotes['SEC-001'] += '; the hosted-build writer self-test now executes the actual generic component gate against the four materialized artifacts and sends the exact PASS report through the independent signature-input verifier, while the production workflow retains a separate explicit gate and signer step'
$evidenceNotes['SEC-001'] += '; the shared environment preflight now loads and requires all six core plus four authenticated-role settings through one bounded dotenv lookup, reports only name presence and distinct reader/admin booleans, and is protected by a Phase-0 static disclosure-policy regression'
$evidenceNotes['SEC-001'] += '; license-review component evidence binds strict hosted source/image, GPL/NOTICE/workspace identity, pinned cargo-deny, 357 dependency license records and a 528-entry exact corresponding-source archive into four distinct fixed-policy checks; local report and duplicate/splice/overwrite rejection pass, while the new pinned-Cosign workflow job must still produce and preserve the signed exact-source artifact'
$evidenceNotes['SEC-001'] += '; cost-bounded hosted CI restricts automatic pull-request and main-push events to the fast Rust/OGC gate, cancels obsolete same-PR runs, schedules read-only dependency audit and unsigned fuzz weekly without OIDC permission, and reserves SBOM generation, network-isolated OCI, OIDC signing, component and hosted-node evidence for explicit exact-main workflow dispatch; SUPPLY-012 mutation tests enforce this separation without waiving release evidence'
$evidenceNotes['SEC-001'] += '; current local revision 4e9aee6535ec revalidated the complete automated live differential matrix with 17 runners, 72 requests and zero pending cases, including distinct reader/administrator identity, reference-backed PostGIS result parity, backend lock-wait/disconnect cancellation/follow-up recovery and WMTS REST tile parity; this local evidence closes the live differential dependency only and does not replace exact-source hosted, production distributed, independent native/FFI, manual endurance or final immutable-bundle evidence'
$evidenceNotes['SEC-001'] += '; exact-main aefdd5f revalidated all ten environment names, distinct reference/candidate reader-admin identities, reference HTTP and PostGIS reachability, then passed the complete 17-case 76-request release differential matrix with zero pending; a clean isolated checkout generated a non-sensitive 4-reference/2-PostGIS/4-runner identity and a bounded 28.69 MiB release Candidate, while absent Docker/hosted image identity keeps component assembly and signing HOLD'
$evidenceNotes['SEC-001'] += '; the same exact-main checkpoint passes the complete Phase 0 aggregate with 13 contracts, 15 sanitized fixtures, PostGIS rehearsal, Clippy, workspace unit/doc tests and PHASE0_GATE=PASS; ignored environment-specific tests remain explicitly gated rather than counted as executed'
$evidenceNotes['SEC-001'] += '; differential release evidence now uses a strict machine-readable known-difference policy and a clean-source producer that binds the exact source/image/reference environment/PostGIS fixture/runner identities, complete 17-case/72-request live matrix and separate PostGIS result parity into the five fixed component checks; synthetic policy/assembler/independent-verifier compatibility passes, while a new actual live report and cryptographic signature remain HOLD'
$evidenceNotes['SEC-001'] += '; differential fixed checks now materialize complete sorted matrix case contracts and per-case request observations, repeat the exact DIFF-016 cancellation contract and execution, and preserve complete approved/pending/resolved known-difference records, with exact nested comparison to accepted immutable inputs before publication'
$evidenceNotes['SEC-001'] += '; DIFF-016 evidence now binds both reference and candidate lock-wait, disconnect-cancellation, follow-up-recovery and exact bounded early status/failure/category observations; the runner rejects early-outcome drift and the component self-test rejects mismatched observations before artifact creation'
$evidenceNotes['SEC-001'] += '; authorized release publication rebased the two net-new DIST intake and CI-cost commits onto current main while preserving the previously verified source tree byte-for-byte, published revision 794cdc1cce0a, and merged PR 3 as exact-main revision e2b12baf63a3; feature push produced zero runs, while the single PR run and single merge-push run each passed only the fast test job with eight release-only jobs skipped, leaving manual dispatch at zero and DIST-001, FFI-001 and a valid 86,400-second summary absent'
$evidenceNotes['SEC-001'] += '; the explicitly approved exact-main manual run 32545776531 executed exactly once and all nine release jobs succeeded; twelve retained artifacts with 64 files passed independent Cosign verification for six subject manifests and two component reports, 37 signed-subject byte bindings, exact hosted-build and two-node aggregate reproduction, 570-entry license source-content reproduction, and automated security 49 plus hosted fuzz FUZZ-002, while DIST-001, FFI-001, the remaining seven production components and the operator-owned 86,400-second summary remain HOLD'
$evidenceNotes['SEC-001'] += '; the explicitly approved PR 4 exact-main manual run 32599271128 executed exactly once at full source 78bf98e8f568cccff738ad8efd4960e1f60dd9c4 with nine successful release jobs, one designed scheduled-only skip and twelve retained artifacts containing 64 logical files; isolated pinned Cosign 3.0.6 verification passed for six subject manifests and two component reports, all 37 signed subjects, exact hosted-build six-file and distributed two-file reproduction, retained license policy-report reproduction and 638-entry corresponding-source content reproduction; automated security 80 and hosted fuzz FUZZ-002 pass while actual DIST-001 and FFI-001 remain pending, and the Node 20-targeted pinned v4 Actions forced onto Node 24 are tracked as a non-blocking maintenance update'
$evidenceNotes['SEC-001'] += '; hosted build-trace policy verification now treats the workflow line ending independently from the required trailing shell continuation, with explicit LF and CRLF self-tests; the Windows security matrix therefore executes all 49 automated cases without weakening the network-none, read-only-source, locked/offline, trace or CA-binding policy'
$evidenceNotes['SEC-001'] += '; security external evidence intake now strictly validates paired production-distributed and independent native/FFI PASS-only reports against one source/image, exact schemas, cardinalities, verified-auditor independence, four reviewed scopes and aggregate counters; a clean-source producer snapshots complete hosted fuzz and external inputs, requires all 49 automated plus three external cases with zero pending, and assembles exactly the five fixed security component checks, while actual DIST-001/FFI-001 reports and cryptographic signature remain HOLD'
$evidenceNotes['SEC-001'] += '; security fixed checks now materialize the complete sorted attack matrix and supply-chain subset, portable path/size/digest inventories for hosted fuzz evidence and attestation trees, and complete strict-validated production distributed and native/FFI reports, with exact nested comparison to immutable accepted inputs before publication'
$evidenceNotes['SEC-001'] += '; one clean-source production handoff preparer binds the same source/image identities into OGC, distributed, OCI, rollout and migration templates, proves all typed inputs remain HOLD with no report, emits a deterministic non-release manifest only outside the source tree and rejects overwrite; schema 2 now adds a source/image-bound OGC runner statement support file and a separate strict verifier rechecks the exact seven-file inventory, every manifest digest, duplicate-free UTF-8 JSON, identity/HOLD semantics, exact statement-to-manifest report binding and verification-time mutation, enforced as SUPPLY-013 without dispatching Actions or endurance work; the earlier exact-main 78bf98e six-file HOLD handoff is preserved as historical evidence but is superseded for current source and does not promote any external gate'
$evidenceNotes['SEC-001'] += '; production handoff negative supply-chain regressions reject input-byte mutation, duplicate manifest keys, an unexpected seventh file and source identity drift even after recomputing both input and manifest digests; ADR 0444 additionally validates the public final output path before staging and rejects every existing entry, closing the gap between the internal writer guard and operator-facing command'
$evidenceNotes['SEC-001'] += '; clean local source b98e652 passes exactly one restricted local OCI execution whose schema-2 evidence binds the exact source, candidate image and saved runtime archive; one source/image-consistent seven-file production handoff passes independent exact inventory, digest, identity, OGC runner-statement and six-record HOLD/no-report verification; both remain release-ineligible local evidence, and local commit 5605958 suppresses Docker build stdout and stderr while a static regression requires the non-disclosing call site'
$evidenceNotes['SEC-001'] += '; local commit 5014b21 preserves seven distinct official OGC CITE suite reports across four service cases and derives every TEAM Engine and ETS version/commit from the checked-in ogc-cite-suite-policy bytes; manifest, signed execution statement, four external component artifacts and HOLD handoff all bind the recomputed policy SHA-256, and consistent policy drift, suite-version drift, relabel, missing report and provenance mutation fail closed under SUPPLY-046; internal OGC 10 and automated security 83 pass while seven real external reports, runner signature and signed component remain HOLD'
$evidenceNotes['SEC-001'] += '; native/FFI audit schema 2 replaces the ambiguous generic inventory binding with independently rehashed Cargo.lock, unsafe/FFI inventory and native-source inventory bytes; a clean-source preparer emits only a create-new HOLD-safe auditor handoff and the strict release intake rejects schema-1 or source-inventory drift, while the actual external audit and verified signature remain required'
$evidenceNotes['CFG-001'] += '; a typed production migration/recovery gate binds exact source/image and opaque data-dir inventory, migration-plan, backup-policy and recovery-environment identities, requires equal positive migration/backup/restore/rollback cardinality, zero errors, integrity, read-only source, isolated target and approved RTO/RPO, persists PASS only, and keeps the checked-in unobserved template on HOLD; a clean-source producer re-evaluates that input, snapshots input/report/source invariants and maps PASS into the five fixed migration component checks with independent-verifier compatibility and missing-check rejection'
$evidenceNotes['CFG-001'] += '; migration fixed checks now materialize each accepted operation observation digest, error/integrity/duration, source read-only and isolated-target controls, minimum cardinality and maximum RTO/RPO policy, then compare those signed artifact details back to the typed input before publication instead of relying on aggregates and a detached digest alone'
$evidenceNotes['OPS-001'] += '; production OCI evidence uses three-state controls bound to exact source/final-image/archive and deployment/data/cache/state identities, requires at least two instances, safe reads and authorized writes plus immutable/non-root/read-only/network-isolated hardening, mount integrity/restart stability, health and bounded graceful shutdown; a clean producer independently revalidates the hosted archive/evidence tree and typed production PASS before emitting the six fixed OCI checks, while the local release-ineligible rehearsal and unobserved template remain HOLD'
$evidenceNotes['OPS-001'] += '; OCI fixed checks now materialize every accepted typed policy and observation field across immutable image, non-root, read-only root, network/capability/no-new-privileges, data/cache/state integrity and restart, health and termination artifacts, then compare the complete detail projection back to the input before publication instead of signing only aggregates and a detached digest'
$evidenceNotes['OPS-001'] += '; production rollout evidence now binds exact source, candidate/previous image, deployment and traffic-policy identities to observed shadow/canary counters, automatic immutable rollback, bounded recovery, preserved readiness and exact pre/post state; regressions fail, unobserved controls hold, PASS-only persistence and a clean-source four-check component producer prevent local or synthetic rollout results from becoming release evidence'
$evidenceNotes['OPS-001'] += '; rollout fixed checks now materialize the accepted typed input stage observation digests and mismatch/error/security counters, rollback trigger/restored image/recovery/readiness/state/post-read details, both state digests and applicable policy thresholds, then compare them back to the input before publication instead of signing only aggregates and a detached digest'
$evidenceNotes['OPS-001'] += '; the production distributed PASS-only producer re-evaluates the original schema-2 input from exact clean source, validates source/image/deployment/identity/edge/previous-image and positive node/control cardinalities, and emits the fixed five-check distributed-runtime component with immutable input/report bindings; synthetic verifier tests do not satisfy DIST-001'
$evidenceNotes['OPS-001'] += '; distributed fixed checks now materialize the accepted typed input details for node/failure-domain inventory, per-node safe-read/identity/edge observations, identity revocation, shared-state controls, injected node-failure/partition recovery and automatic rollback, then compare those signed artifact details back to the input before publication instead of relying on a detached digest and aggregates alone'
$evidenceNotes['OPS-001'] += '; aggregate performance/endurance/fault release evidence now accepts only a stable non-empty non-symlink regular input at most 128 MiB and persists create-new synced output only for PASS; HOLD/FAIL and overwrite produce no report, fixed by SUPPLY-014 and SUPPLY-015 while the actual 86,400-second evidence remains manual HOLD'
$evidenceNotes['OPS-001'] += '; the checked remote-Windows revision 4 runbook assigns exact-main qualification to a host with local deployed ImageN/data-dir access and preserved failure checkpoints, fixes WMS/WCS to 10000 iterations each, Mixed to 1000 iterations across four workloads for exactly 4000 requests, paired zero-error to 300 seconds and transfers only the exact prebuilt binary plus complete five-artifact final manifest to the endurance host; task-contract policy enforces zero budgets, memory floors, SkipBuild, capture/preflight and no remote rebuild without starting qualification or endurance work'
$evidenceNotes['OPS-001'] += '; a create-new remote-host transfer bundle now binds exact source, Candidate and all five qualification artifacts in a secret-free eight-file inventory; its destination verifier rejects filesystem links, unexpected or missing files/directories, byte mutation, source mismatch and overwrite, reuses the release qualification contract, and passes a synthetic fail-closed self-test without starting revision 4'
$evidenceNotes['OPS-001'] += '; local branch 4b1ce96 fixes a reproduced orchestration-current-directory cargo vendor failure by binding the explicit Cargo manifest; a clean checkout passes the actual pinned offline/network-none build, fixed non-root read-only capability-free runtime, health/graceful stop and two-instance production-mount restart with stable WMTS cache, state and read-only data, while all outputs remain explicitly local and release-ineligible pending publication and hosted evidence'
$evidenceNotes['OPS-001'] += '; the same local evidence-bound image and a distinct prior immutable image pass an actual isolated previous-current-previous rehearsal across three restricted instances with readiness, WMS/WFS/WMTS, durable catalog state, WMTS cache, read-only source bytes, graceful stop and zero-container cleanup preserved; the result explicitly remains release-ineligible and operator-directed rather than evidence of production traffic-controller automatic rollback, hosted registry identity, attestation or signing'
$evidenceNotes['SEC-001'] += '; local commit ecc80da restores the runbook-referenced shadow/canary launcher under a failure-first policy: one bounded Candidate starts two owned isolated processes, four WMS/WFS/WMTS/WCS safe reads advance shadow and canary, injected canary process loss yields rollback, a process-local stable route preserves all four reads, create-new output and cleanup pass, and the categorical result remains explicitly non-release evidence rather than production traffic-controller observation'
$evidenceNotes['SEC-001'] += '; local commit 4d2c8e5 closes the standalone release-runbook source inventory by importing twelve parent-only executable references and three helpers with only nine repository-root path adaptations; a derived policy resolves all 34 active references, helper and dependency closure, PowerShell parsing, exact mechanical comparison, container policy and automated security 90/90 pass, while three actual external cases remain pending and no operational or revision-4 runner was executed'
$evidenceNotes['SEC-001'] += '; local commit 4bbb2ea connects the 34-reference source-closure policy directly to the bounded pull-request fast job; a failure-first CI-cost mutation policy requires the exact network-free step while release-only jobs remain manual or scheduled, and the complete local fast sequence passes fmt, all-target/all-feature Clippy warnings denied, workspace all-feature unit/doc tests, internal OGC matrix and runbook closure without dispatching hosted work'
$evidenceNotes['STORE-001'] += '; exact-main live reference-backed PostGIS parity passes for the configured type with identical HTTP status, XML media type and matched cardinality 3 on reference and Candidate; the same release matrix observes lock wait, disconnect cancellation and successful follow-up recovery on both sides, while hosted image binding remains HOLD'
$evidenceNotes['SEC-001'] += '; local branch 4b1ce96 binds its actual local OCI image, clean 4-reference/2-PostGIS/4-runner identity and bounded Candidate into a five-check differential component PASS, then passes fmt, all-target/all-feature Clippy warnings denied and workspace unit/doc tests; it is unpublished, unsigned and release-ineligible and therefore does not satisfy hosted or exact-main component gates'
$evidenceNotes['OPS-001'] += '; acceptance source/image/measurement/distributed-node binding now accepts only a stable non-empty non-symlink regular input at most 1 MiB and persists validated output with create-new/write-all/sync semantics, fixed by SUPPLY-016 and SUPPLY-017 without replacing cryptographic verification or production measurements'
$evidenceNotes['OPS-001'] += '; local shadow/canary rollout intake now accepts only a stable non-empty non-symlink regular input at most 1 MiB and preserves advance/rollback/hold decisions with create-new/write-all/sync semantics, fixed by SUPPLY-018 and SUPPLY-019 without claiming production rollout observation'
$evidenceNotes['OPS-001'] += '; migration/recovery, native/FFI, OCI runtime, production distributed and production rollout gates now share a caller-bounded non-empty non-symlink regular-file intake that caps one-handle reads at ceiling plus one and rechecks handle/path type and length, fixed by SUPPLY-020 through SUPPLY-022 without creating external evidence'
$evidenceNotes['OPS-001'] += '; aggregate release evidence, acceptance binding and local rollout now use the same ceiling-plus-one stable reader instead of unbounded read_to_end after their initial precheck, fixed by SUPPLY-023 while preserving their distinct persistence and exit contracts'
$evidenceNotes['OPS-001'] += '; final bundle artifact copy and its second hash pass now count bytes with checked arithmetic and reject a concurrent-growth chunk before hashing or staging beyond the per-artifact ceiling, fixed by SUPPLY-024 while preserving create-new/sync/double-digest and whole-output error cleanup'
$evidenceNotes['OPS-001'] += '; immutable evidence intake now detects same-length in-place mutation with a same-handle second bounded digest pass, and final bundle structured intake uses that shared reader with post-read confined-chain revalidation, fixed by SUPPLY-025 and SUPPLY-026'
$evidenceNotes['OPS-001'] += '; final-acceptance and component-evidence verifiers now use shared two-pass bounded read/digest intake for their input, policy, captured structured artifacts and streamed artifact inventories, rejecting same-length rewrite under SUPPLY-027 and SUPPLY-028 while preserving exact inventory and PASS-only persistence'
$evidenceNotes['OPS-001'] += '; final and component gates re-read their input/policy and revalidate the complete expected artifact set or final inventory after semantic evaluation and immediately before any result output, closing the post-inventory mutation window under SUPPLY-029'
$evidenceNotes['OPS-001'] += '; final bundle assembly now syncs and closes every destination before a shared bounded double digest comparison with its source and rereads final-bundle.json for exact canonical byte identity before READY, fixed by SUPPLY-030 with whole-output failure cleanup'
$evidenceNotes['OPS-001'] += '; all ten Rust release-gate report outputs now use one verified create-new writer that syncs, closes, rereads under the exact body ceiling, compares persisted bytes, removes only newly created partial output on failure and preserves existing output, fixed by SUPPLY-031 and SUPPLY-032; shared evidence intake/digest additionally binds the open handle to the current path OS file identity before and after reading, and verified writer cleanup removes a failed output only while that created identity still owns the path, fixed by SUPPLY-033 through SUPPLY-035; every shared evidence read/digest validates an absolute link-free directory ancestor chain before and after access and the writer validates it before create-new, rejecting symlink/junction-parent traversal under SUPPLY-036 and SUPPLY-037; verified gate reports flush their parent directory after successful persistence and identity-owned cleanup, while final bundle assembly flushes its complete directory tree and output parent before READY under SUPPLY-038 through SUPPLY-040, with actual platform directory-handle execution under SUPPLY-041; final bundle materialization and directory sync share one failure result and cleanup removes recursively only while the created output directory identity still owns the path, preserving replacements under SUPPLY-042 and SUPPLY-043'
$ogcCiteEvidenceNote = '; external OGC CITE evidence schema 2 binds exactly four WMS/WFS/WMTS/WCS TEAM Engine XML reports to the exact source commit, candidate image, runner environment, pinned suite identity, byte length and SHA-256 through a separately signed runner execution statement; strict duplicate-free statement/manifest intake requires verified signature status, distinct opaque runner/verifier identities and trust-root binding, rejects suite relabelling, and retains bounded DTD-disabled TestNG, CTL and EARL verdict parsing; the PASS-only assembler snapshots and materializes the complete statement, attestation and signature bytes with the 10-internal/4-external matrix into five fixed-policy OGC component checks and its report passes the independent signature verifier identity/check-set path, while actual external reports, runner signature and component signature remain HOLD'
$ogcCiteEvidenceNote += '; each OGC service check now materializes the complete mapped internal matrix records and external CITE manifest record plus matrix schema/profile/release marker, and compares the nested details exactly to the immutable accepted snapshots before publication instead of relying on case IDs and selected report aggregates alone'
$ogcCiteEvidenceNote += '; the SUPPLY-049 candidate-set orchestrator fixes the exact ordered seven-suite cardinality to one clean source revision and one caller-pinned candidate binary, rechecks candidate/source/source-preparation/policy/environment-file immutability throughout, validates each official zero-error CTL/EARL publication and preserves any partial failure as non-resumable release-ineligible evidence; exact qualified total/pass/official-skip result cardinalities are required for every suite so an unavailable combined fixture cannot shrink conditional assertions into a false PASS; the environment file is never materialized, and no aggregate run can start until the isolated combined fixture is available'
$ogcCiteEvidenceNote += '; bounded embedded GML/XLink publication plus timezone-bearing XML Schema date comparison, split CQL/FES exception mapping and profile-correct continuation links restore WFS 1.0 to 290/290, WFS 1.1 to 99/99 and WFS 2.0 to 290 applicable passes with 522 official skips and zero failures; exact local source 1fd71b5 now passes environment identity 4/2/4, the complete 17-case differential, reference-backed PostGIS parity and one fresh ordered seven-suite set, whose 21 report/summary/execution-manifest bindings were independently rehashed; the local manifest remains release-ineligible until hosted image and verified runner/component signatures exist'
foreach ($ogcFeature in @('WMS-001', 'WFS-001', 'WMTS-001', 'WCS-001')) {
    $evidenceNotes[$ogcFeature] += $ogcCiteEvidenceNote
}
$evidenceNotes['WFS-001'] += '; the pinned GeoServer source WFS 1.0 CITE fixture is now fail-closed validated as 102 bounded files, ten exact cdf/cgf public/native types and fourteen SQL table identities with an explicit destructive boundary; SUPPLY-050 resolves the source Compose model without deployment and requires exactly three services, six pinned bind sources, distinct available ports and zero existing project containers/networks/volumes; SUPPLY-051 requires explicit Apply, local-only no-build/no-pull images, an exact postgres/geoserver start set, bounded health wait and volume-preserving failure cleanup, while its default invocation proves HOLD with zero resource delta; SUPPLY-052 admits live readiness only from a separate bounded task environment whose distinct identities and loopback endpoint exactly bind the isolated published port and exact postgres/geoserver running set before ten-present/zero-missing validation; actual authenticated live readiness remains HOLD until Apply, and the operator runbook forbids modifying the shared reference environment'
$evidenceNotes['WFS-001'] += '; the first authorized isolated Apply was invoked once and failed without retry because the Windows-mounted PostgreSQL init script had sixteen CRLF endings, producing exit 126 after GeoServer became healthy; cleanup retained two diagnostic volumes, and SUPPLY-050 now rejects any init script without a bounded regular shebang, BOM-free/NUL-free LF-only byte contract before a future zero-state attempt'
$evidenceNotes['WFS-001'] += '; SUPPLY-053 makes the retained failure-volume cleanup explicit-Apply only and binds it to exact nonzero attempt records, zero project containers/networks, exact two Compose logical labels, exact two unused project-labeled volumes and one non-forced complete-set removal; actual default validation is HOLD with zero volume delta, so cleanup and retry remain separately approved'
$evidenceNotes['WFS-001'] += '; the first separately approved cleanup removed exactly two unused volumes and the next zero-state preflight passed, but the single approved launcher attempt 2 encountered a Docker Desktop engine restart after both containers started; bounded cleanup preserved two new diagnostic volumes, no retry or live request occurred, and actual ten-present/zero-missing readiness remains HOLD pending new approval'
$evidenceNotes['WFS-001'] += '; SUPPLY-051 now also requires the launcher to classify bounded Compose failure output into one of four non-secret enums, with synthetic authorization-bearing and oversized-tail self-tests plus static rejection of raw start-output disclosure; this is diagnostic hardening rather than live readiness evidence'
$evidenceNotes['WFS-001'] += '; SUPPLY-053 now binds failed-volume validation and create-new cleanup evidence to an explicit attempt index, rejects cross-index and unbound future records, and actual attempt 2 validate-only proves exact two unused volumes with zero deletion'
$evidenceNotes['WFS-001'] += '; SUPPLY-051 now makes future Apply evidence launcher-owned: an explicit attempt number produces create-new fsynced project-bound attempt/result records immediately around the single mutation path, rejects overwrite and non-Apply numbering, and interoperates with SUPPLY-053 future-attempt cleanup validation'
$evidenceNotes['WFS-001'] += '; approved indexed cleanup and launcher-owned attempt 3 now produce actual isolated fixture readiness with exact postgres/geoserver running set, anonymous WFS reader, denied anonymous administrator, accepted isolated administrator and all ten required cdf/cgf types present with zero missing; SUPPLY-052 enforces the bounded authorization boundary, while official WFS 1.0 CITE and signed aggregate evidence remain pending'
$evidenceNotes['WFS-001'] += '; the first valid single-candidate checkpoint passed WMS 1.1 and WMS 1.3 before WFS 1.0 exposed missing legacy postgisng, implicit public schema, dedicated fixture-database and multiple-geometry catalog semantics; actual isolated catalog/store integration and a rebuilt diagnostic candidate now activate all ten types with representative DescribeFeatureType/GetFeature success, while the failed set remains non-resumable and a fresh exact-commit set is still required'
$evidenceNotes['WFS-001'] += '; fresh live reference and candidate ServiceProvider descendant names, order and cardinality are exact at 15 through the common bounded OWS contact model'
$evidenceNotes['WFS-001'] += '; WFS 2.0 GetFeature truthfully advertises the executable GML 3.2 media alias and passive resolve=none, matching all three live reference parameter names without advertising unsupported active resolve'
$evidenceNotes['WFS-001'] += '; production WFS 2.0 GetFeature publishes exactly one CountDefault derived from the same effective runtime max_features ceiling used by execution'
$evidenceNotes['WFS-001'] += '; WFS 2.0 GetPropertyValue is advertised with exact live GET/POST binding and resolve/outputFormat parameter order, while allowed values remain an executable reference subset'
$evidenceNotes['WFS-001'] += '; WFS 2.0 global QueryExpressions advertises exactly the executable wfs:Query and fixed wfs:StoredQuery classes; fresh HTTP constraint cardinality and ordered allowed values match the configured reference without enabling managed stored-query operations'
$evidenceNotes['WFS-001'] += '; bounded data-dir service metadata accepts GeoServer historical wfs.xml abstrct and canonical abstract spellings, rejects conflicting dual values, and preserves the configured WFS service abstract; sanitized fixture parity is verified while a fresh live differential waits for the uninterrupted endurance run'
$evidenceNotes['STORE-001'] += '; configured live PostGIS now passes five rollback or temporary-object function/WFS/insert/fault/lock cases plus two discovery and multi-route cases against a transactionally created and finally removed runner-owned spatial relation, with operator data untouched'
$evidenceNotes['STORE-001'] += '; reference-backed differential evidence now materializes one bounded result per feature type with sequential index, strict exact flags, status, base media type and matched count, requiring reference/candidate equality and aggregate cardinality before artifact creation; current-source live execution and signature remain required'
$evidenceNotes['STORE-001'] += '; ASSESS-STORE-001 decomposes PostGIS into observable connection/discovery/read/write/lock/recovery contracts; single-column primary-key discovery excludes INCLUDE payload columns and automatic discovery rejects composite-key prefixes; isolated ordinary-role INCLUDE FID/read/update/rollback and explicit composite/no-key rejection are covered, while complete composite identifiers, locale-specific filter parity, connection lifecycle/TLS/private-CA/restart and extended type profiles remain explicit backlog items (resources/verification/store-contract-20261031/ASSESSMENT.ko.md)'
$evidenceNotes['WCS-001'] += '; all three advertised WCS 2.0 operations expose the implemented KVP GET and namespace-validated XML POST as two independent DCP bindings, exactly matching live reference method cardinality'
$evidenceNotes['WCS-001'] += '; bounded repeated wcs.xml service keywords survive safe data-dir import and publish one live OWS Keywords container with four Keyword children, exactly matching the configured reference cardinality without logging values'
$evidenceNotes['WCS-001'] += '; validated resource title, optional abstract, bounded keywords and complete geographic bounds populate active coverage summaries; all five live summaries exactly match reference direct-child structure, keyword cardinality and WGS84-box presence'
$evidenceNotes['WCS-001'] += '; one global PostEncoding XML allowed-value constraint follows all advertised operations and exactly matches the live OperationsMetadata direct structure without advertising unsupported encodings'
$evidenceNotes['WCS-001'] += '; CRS service metadata advertises only the four EPSG identifiers backed by the built-in transform engine; all are a live-reference inventory subset and the extension direct-child structure is exact while the external full registry remains intentionally unsupported'
$evidenceNotes['WMTS-001'] += '; bounded service keywords and validated resource title, optional abstract and complete geographic bounds populate active WMTS layers; service keyword cardinality and all 24 shared live layer abstract/WGS84-box presence match reference without synthesizing four inactive layers'
$evidenceNotes['WFS-001'] += '; validated resource title, optional abstract, bounded keywords and complete geographic bounds populate all 19 active feature types; live identifiers, abstract presence, keyword cardinality and WGS84-box presence exactly match reference'
$evidenceNotes['WMS-001'] += '; bounded direct layer-group title and abstract metadata survive safe XML import, including validated entity fragments; all 28 named live layers retain exact keyword cardinality and abstract presence improves to 26/28 without synthesizing two source-absent descriptions'
$evidenceNotes['WMS-001'] += '; all 46 catalog-backed live styles and four synthetic group styles publish form-encoded executable 20x20 PNG GetLegendGraphic links; group legend composition resolves bounded member styles into one deterministic render plan'
$evidenceNotes['WMS-001'] += '; pinned official TEAM Engine WMS 1.3 run r15 passes all 338 assertions with zero leaf or inherited failures after exact capabilities, map, feature-info and legend corrections; this is current local-source conformance evidence and does not replace the remaining six official suites or signed immutable component evidence'
$evidenceNotes['WMS-001'] += '; exact-main dbf5170 retained OCI archive now passes one restricted seven-suite Candidate set with all fixed cardinalities, and a create-new preparer rehashes all seven execution manifests and raw EARL reports into exact schema-2 runner statement bytes while preserving awaiting-signature and release-ineligible state; independent runner signature, schema-3 intake and signed OGC component remain HOLD'
$evidenceNotes['WMS-002'] += '; local vector rendering accepts structurally safe source geometries even when source topology is invalid, while preserving strict bounds and topology for valid inputs; exact tiger-ny world-bounds GetMap and raster non-overlap transparent output pass real data_dir integration and official WMS 1.3 r15'
$evidenceNotes['WMS-003'] += '; local raster feature-info performs capability-negotiated bounded 1x1 window sampling with schema, CRS, band type and nodata validation, then shares deterministic text, HTML, JSON and GML encoders with vector hits; mixed local vector/raster query order is preserved and exact tiger-ny plus raster requests pass real data_dir integration and official WMS 1.3 r15'
$evidenceNotes['WMS-004'] += '; GetLegendGraphic honors the exact requested output dimensions, composites bounded heterogeneous raster/vector group symbols, supports the common circle/square/star/triangle/cross/x marks and uses a deterministic no-feature fallback for expression-valued marks; five exact 20x20 real data_dir legends and official WMS 1.3 r15 pass'
$evidenceNotes['WMTS-001'] += '; global contact metadata now publishes the observed OWS ServiceProvider and ProviderSite structure with exact live descendant cardinality 10'
$evidenceNotes['WMTS-001'] += '; configured topp:states validates native-CRS BBOX lowering, source-CRS click prefilter and the default population SLD predefined-entity/text-placement path; application/json, application/vnd.ogc.gml, application/vnd.ogc.gml/3.1.1 and text/xml probes have exact reference/candidate status, media type and normalized empty-body parity 4/4, while capabilities advertise the six unique executable reference InfoFormats only on runtime-capable queryable resources'
$evidenceNotes['WMTS-001'] += '; validated non-colliding catalog layer groups are now executable WMTS resources lowered through the shared WMS group renderer; group cache revisions bind the ordered group/member layer-resource-store-style contracts and raster source bytes, and reload invalidation propagates member changes to groups; the expanded authenticated live differential passes 10 authorization decisions and 8 structural comparisons, while signed clean-source component evidence remains required'
$evidenceNotes['WCS-001'] += '; bounded wcs.xml contact metadata now publishes the observed OWS ServiceProvider, ProviderSite and OnlineResource structure with exact live descendant cardinality 13'
$evidenceNotes['WCS-001'] += '; application/gml+xml and text/plain reuse the bounded typed GetCoverage pipeline and execute for configured RGB/scalar coverages with exact status/media, required grid structure, and fixed-size text samples 4/4; standard i/j comma SCALESIZE/SCALEAXES is accepted, while reference-advertised PNG/JPEG are not advertised because configured reference execution fails internally for both coverage classes'
$evidenceNotes['WCS-001'] += '; WCS Capabilities emits interpolation extension elements in the configured-reference HTTPS namespace while the bounded XML request parser retains the separate GeoServer request-extension namespace; fresh HTTP expanded-name comparison passes without copying the external 7,952-entry CRS registry or advertising non-executable profiles'

$evidenceNotes['REST-001'] += '; ordered regex URL-check JSON/XML/HTML read and bounded JSON/XML CRUD now persist atomically with full-string non-backtracking matching, default deny and write-authorization regression evidence, while bounded read-only data_dir import preserves its existing global/rule enablement and rejects unsafe or ambiguous XML without source mutation; global toggle REST, Java regex breadth, outbound resolver/redirect enforcement and live reference differential remain pending'
$evidenceNotes['OWS-001'] += '; dedicated core capabilities comparison requires the same service and negotiated version, exact resource identifiers, every required core operation and no candidate-only operation while allowing reference-only optional/write operations; five unit cases and four stored authenticated WMS/WFS reader/admin capture pairs pass, and the current DIFF-015 contract requires eight WMS/WFS/WMTS/WCS structural decisions while a fresh clean immutable live run remains required'
$getFeatureWithLockEvidence = $evidenceNotes['WFS-004'].Replace('single-query GetFeatureWithLock ALL/GML 3.2 XML profiles', 'bounded multi-query GetFeatureWithLock ALL/SOME/GML 3.2 XML profiles')
$evidenceNotes['WFS-004'] = $getFeatureWithLockEvidence.Replace('GetFeatureWithLock GML 3.2 plus lockAction ALL,', 'GetFeatureWithLock GML 3.2 plus lockAction ALL/SOME,')
$evidenceNotes['WFS-004'] += '; GetFeatureWithLock SOME validates a complete disjoint acquisition partition, re-runs the bounded query, and returns only currently matching features held by the new token while preserving conflicting owner leases'
$evidenceNotes['WFS-004'] = $evidenceNotes['WFS-004'].Replace('broader GetFeatureWithLock query/output profiles', 'multi-query/non-GML GetFeatureWithLock profiles')
$evidenceNotes['WFS-004'] += '; authorized GetFeatureWithLock XML query shaping supports bounded count/startIndex, schema-checked projection and unique-property ascending/descending sort, applies the identical shaped query before and after acquisition, and serializes only the projected revalidated page without double-applying its offset'
$evidenceNotes['WFS-004'] = $evidenceNotes['WFS-004'].Replace('multi-query/non-GML GetFeatureWithLock profiles', 'non-GML, join, custom-stored-query and active-resolve GetFeatureWithLock profiles')
$evidenceNotes['WFS-004'] += '; bounded GetFeatureWithLock multi-query applies root paging once across query-order results, rejects aggregate over-limit and cross-query duplicate keys, atomically leases selected cross-type IDs, revalidates ALL equality or SOME inclusion, and emits one multi-namespace GML FeatureCollection and token'
$evidenceNotes['WFS-004'] = $evidenceNotes['WFS-004'].Replace('write operations advertise XML POST only, Transaction', 'Transaction and LockFeature advertise XML POST only; GetFeatureWithLock additionally accepts a bounded KVP query set with a GML token response; Transaction')
$evidenceNotes['WFS-004'] += '; bounded GetFeatureWithLock KVP supports WFS 2.0 type/filter/bbox/projection/sort/paging, positive second-based expiry and ALL/SOME while rejecting non-GML or hits responses, and the authenticated HTTP boundary denies cross-origin browser mutation requests before acquiring a lease'
$evidenceNotes['OWS-001'] += '; default/legacy/XML OWS exception profiles measured on frozen GeoServer3.x; reader metadata and executable service identity are separate from exception envelope selection; virtual resource errors, namespace aliases and auth boundaries are tested; selected HTTP/MIME/XML fields only, not complete normal payload/schema equality (resources/verification/ows-exception-profiles-qualified-20261031/RESULT.ko.md)'
$evidenceNotes['WFS-004'] += '; current routed write profile: target-scoped transactions on one instantiated atomic backend remain available in mixed read-only catalogs; explicit PostGIS secretReference mapping prevents ambiguous default endpoint collapse; same-backend multi-store commit/rollback and independent-backend preflight rejection verified on frozen GeoServer3.x with198 cases per product, FID18 plus HTTP reads18, ownership33 and recoverable safety18; recoverable edits require one unique writable backend to preserve the existing key namespace, initial/retry results match; distributed recovery and complete XML/error parity remain pending (resources/verification/wfs-routed-write-qualified-20261031/RESULT.ko.md)'
$evidenceNotes['WFS-003'] += '; WFS 2.0 RESOURCEID KVP accepts one bounded same-type ID list, infers a missing type from qualified IDs, normalizes public prefixes before datastore lowering, and rejects legacy use, mixed/unsafe IDs, conflicting explicit types, duplicate type parameters and competing filter forms; HTTP GeoJSON verifies exact inferred-ID selection'
$evidenceNotes['WFS-004'] += '; GetFeatureWithLock KVP uses the same bounded RESOURCEID inference and normalization before atomic lease acquisition'
$evidenceNotes['WFS-004'] += '; GetFeatureWithLock XML extracts only bounded namespace and direct Query type identity before write authorization, canonicalizes every QName by namespace URI plus local name, reuses that identity for planning and lock acquisition, and rejects spoofed XML bindings or forged KVP XMLNS before acquiring a lease'
$evidenceNotes['WFS-004'] += '; query-bearing LockFeature applies the same bounded namespace-aware canonical identity to conjunctive write authorization and the authorized query planner before lease acquisition; alternate prefixes use canonical grants while spoofed XML bindings and forged KVP XMLNS fail without a lease'
$evidenceNotes['WFS-004'] += '; Transaction extracts only bounded Update/Delete typeName and direct Insert feature QNames before authorization, resolves every operation to canonical public layers conjunctively, preserves raw Insert element QNames for the authorized parser, and rejects spoofed XML bindings or forged KVP XMLNS before property, geometry, filter, or datastore processing'
$evidenceNotes['WFS-004'] += '; token-only LockFeature refresh and ReleaseLock resolve bounded active feature keys through an authenticated-owner-bound non-refreshing backend lookup, validate exact published catalog types, and require conjunctive write grants before changing leases; missing, expired, foreign, oversized, unknown-type, and backend-failed tokens fail closed without public distinction'
$evidenceNotes['WFS-004'] += '; a Transaction carrying lockId validates owner and operation-layer membership before semantic parsing; releaseAction SOME authorizes only mutation layers and retains other leases, while omitted/ALL conjunctively authorizes the bounded union of mutation and every token layer before whole-token release'
$evidenceNotes['WFS-004'] += '; GetFeatureWithLock KVP accepts 1..32 ordered one-type parenthesized query groups with GeoServer querySet alignment for projection/filter/sort/SRS values, applies root paging once, canonicalizes every authorization layer, and reuses the XML multi-query atomic lease, revalidation, duplicate-key, scan ceiling, and one-token GML 3.2 response path'
$evidenceNotes['WFS-004'] += '; GetFeatureWithLock KVP and XML accept passive resolve=none, reject local/active traversal plus depth/timeout before datastore or lease work, and advertise only the implemented none value; active association traversal remains pending'
$evidenceNotes['WFS-004'] += '; GetFeatureWithLock KVP and XML reject every STOREDQUERY_ID with InvalidParameterValue before datastore or lease work, matching two live reference cases without a waiver; ordinary GetFeature fixed GetFeatureById and Query-based GetFeatureWithLock remain supported'
$evidenceNotes['WFS-004'] += '; explicit environment administrator identities receive WFS write grants required by Transaction and lock operations while reader identities remain denied by default'
$evidenceNotes['WFS-004'] = $evidenceNotes['WFS-004'].Replace('KVP multi-query, non-GML token encoding', 'non-GML token encoding')
$evidenceNotes['WFS-004'] += '; current bounded legacy profile: WFS1.0/1.1 Insert/Update/Delete, direct LockId, XML/KVP locks, minute expiry, default GML2/GML3.1 and strict EPSG axis handling verified against frozen GeoServer3.x on isolated minimum-role PostGIS; 108 workflows plus24 extra and10 FID/reprojection cases per product, selected legacy responses60 equal/48 intentional permission-envelope differences, capabilities12 equal; WFS2-only recoverable-save API rejects legacy before mutation; shared-backend routing, full schema/format/error parity remain partial (resources/verification/wfs-legacy-write-qualified-20261031/RESULT.ko.md)'
$evidenceNotes['WFS-003'] += '; WFS 1.0/1.1 FEATUREID KVP uses the same bounded same-type list and type inference contract, is mutually exclusive with RESOURCEID and other filters, binds its inferred type to HTTP authorization, and has exact GeoJSON row-selection evidence'
$evidenceNotes['WFS-003'] += '; WFS 2.0 executes only the standard GetFeatureById stored query identifiers with one bounded qualified ID lowered to ResourceId, binds the inferred layer independently at authorization, rejects arbitrary or competing query forms, has exact GeoJSON row-selection evidence, and emits one bare GML 3.2 feature or pre-commit HTTP 404 NotFound; mutable/custom stored-query execution remains pending'
$evidenceNotes['WFS-003'] += '; WFS 2.0 capabilities advertises bounded ListStoredQueries and DescribeStoredQueries for exactly the fixed GetFeatureById definition, derives return types from the public catalog, serves KVP and strict bounded XML POST through authenticated HTTP, and keeps ManageStoredQueries false; SOAP and mutable/custom definitions remain pending'
$evidenceNotes['WFS-003'] += '; WFS 2.0 standard GetFeatureById XML POST accepts exactly one StoredQuery and case-insensitive ID Parameter, lowers through the shared fixed-query planner, rejects mixed/missing/repeated/unknown selections, and has authenticated exact bare-GML row evidence'
$evidenceNotes['WFS-003'] += '; the HTTP boundary expands up to 256 distinct WMS/WFS layer, parenthesized type-group and qualified feature-ID resources and requires authorization for every one before dispatch; this is the fail-closed prerequisite for grouped execution'
$evidenceNotes['WFS-003'] += '; WFS 2.0 nested KVP accepts up to 32 one-type query groups, aligns projection/CQL/XML-filter/sort/SRSNAME values with GeoServer querySet semantics, applies one aggregate page, and streams ordered GeoJSON or multi-namespace GML with bounded aggregate hits; bounded WFS 1.0/1.1/2.0 XML POST accepts the same 1..32 query-local groups, carries arbitrary filter text in repeated internal parameters without delimiter ambiguity, applies conjunctive authorization and request-wide paging, and streams versioned GML2/GML3.1/GML3.2 collection envelopes; query-local CRS:84 and EPSG 4326/3857/5179/5186 output reprojection preserves geometry structure under a coordinate ceiling and rejects unsupported pairs before response commitment; source-derived multi-query CSV compatibility streams only the first feature collection, including header-only output when the global offset passes it; joins, deployment-wide CRS and live differential remain pending'
$evidenceNotes['WFS-003'] += '; WFS 2.0 bounded native joins accept 2..8 same-backend public types from KVP or XML POST with explicit aliases, connected property-to-property scalar/spatial FES predicates, qualified sort/paging, typed capability negotiation and schema/tuple validation; routed stores rewrite public/native names without allowing cross-backend joins, PostGIS builds quoted catalog-derived SQL with bound paging, and authenticated HTTP emits bounded GML 3.2 wfs:Tuple results or exact hits while advertising only runtime-backed standard/spatial join capabilities; temporal/local-literal/projection/reprojection/non-GML/self-join convenience and live PostGIS/reference differential remain pending'
$evidenceNotes['WFS-003'] += '; the same join profile supports FES Before/After/TEquals property joins, qualified scalar literal predicates bound separately from PostGIS SQL, source-qualified PROPERTYNAME projection, and bounded per-member SRSNAME reprojection; TemporalJoins is advertised only for a runtime backend with the native capability'
$evidenceNotes['WFS-003'] += '; spatial property-to-GML-literal join predicates require an explicit schema-matching CRS and bind WKB/SRID separately from PostGIS SQL; omitted aliases include bounded no-alias self-joins with stable internal source aliases; join results stream GML Tuple, alias-nested GeoJSON member Features, or RFC 4180 CRLF flattened CSV through authenticated HTTP with projection/reprojection and cumulative byte/feature ceilings, allowlisted CSVSEPARATOR options and bounded safe public-type attachment filenames; GetFeature accepts only omitted resolve or resolve=none and rejects active resolve/depth/timeout before datastore access, while interval temporal relations, broader format options and live PostGIS/reference differential remain pending'
$evidenceNotes['WFS-003'] += '; explicit-alias joins canonicalize unique local type names and bounded XML namespace declarations allow an alternate QName prefix only when its URI and local type uniquely match the public catalog; the OWS authorization boundary evaluates those canonical public names conjunctively before handler execution and spoofed namespace bindings fail with a bounded OGC exception before datastore access'
$evidenceNotes['WFS-003'] += '; single and multi-query XML type QNames now share the same canonical catalog identity boundary before authorization and planning; even a canonical-looking prefix bound to a spoofed URI is rejected, trusted XML encoding is protocol-adapter metadata rather than a parameter, and forged KVP XMLNS values cannot activate XML namespace resolution'
$evidenceNotes['WFS-003'] += '; FES 2.0 scalar Date/DateTime filtering accepts bounded GML TimeInstant Before/After/TEquals and strict TimePeriod During, maps instant Before/After period to its begin/end, validates same-kind ordered ISO/RFC 3339 bounds, rejects indeterminate, mixed, reversed, literal-first and unsupported operand shapes, lowers period values to separate PostGIS bind parameters or the shared file-store evaluator, and advertises only TimeInstant/TimePeriod with During/Before/After/TEquals plus minimum/additional temporal conformance; authenticated HTTP XML POST traverses the WFS planner and real shared evaluator into bounded GeoJSON, selecting only the inside row while excluding outside and boundary rows; an external WFS adapter validates the same lowered Date period against the discovered schema, serializes both strict comparisons to FES 2.0 and URL-encodes the filter; period-valued properties, the remaining ISO 19108 relations and live differential remain pending'
$evidenceNotes['WFS-003'] += '; standard URL-decoded FILTER KVP is accepted for one GetFeature query and for repeated or parenthesized WFS 2.0 querySet values under existing query and byte ceilings, routes through the shared bounded FES parser, and splits grouped XML only after each parsed root plus protocol parenthesis so literal or attribute text containing `)(` cannot alter query alignment while truncated groups fail closed; it is mutually exclusive with CQL_FILTER, private XML adapter values, feature identifiers and stored queries, and has authenticated HTTP GET evidence selecting the same strict temporal row as XML POST; live reference differential remains pending'
$evidenceNotes['WFS-003'] += '; legacy Filter Encoding FeatureId/fid and GmlObjectId/gml:id plus FES 2.0 ResourceId/rid use one bounded identity AST, require the identity-specific safe empty-body identifier, combine multiple identities with Or, plan through WFS 1.0/1.1 standard FILTER KVP, and have authenticated WFS 1.1 HTTP exact-row evidence; FES 2.0 ResourceId additionally validates optional safe previousRid, token/positive-integer/dateTime version or a paired nondecreasing dateTime range and then ignores selectors for the declared non-versioned store profile; namespace/version-strict rejection, historic-resource navigation and live reference differential remain pending'
$evidenceNotes['WFS-003'] += '; the bounded Filter XML tree rejects duplicate normalized attribute local names before semantics, preventing namespace-qualified aliases such as fid plus foreign x:fid from order-dependent overwrite; parser and authenticated WFS 1.1 HTTP regressions reject the ambiguity while the valid identity still selects the exact row; non-namespace attribute URI validation remains pending'
$evidenceNotes['WFS-003'] += '; the Filter XML tree resolves element namespaces, rejects foreign/undeclared/mixed filter namespaces, enforces FES 2.0 versus OGC 1.x vocabulary and matching GML 3.2 versus legacy GML elements, and validates standalone GML roots; every ordinary attribute must be unbound while namespaced GML id must exactly match its owning GML element namespace, so foreign rid/id/srsName/uom and duplicate-local aliases fail before semantics; WFS XML POST makes extracted Filters self-contained by copying bounded inherited namespace declarations before shared parsing, and authenticated HTTP rejects a foreign-namespace FeatureId while valid OGC selection remains exact; broader schema and live differential remain pending'
$evidenceNotes['WFS-003'] += '; WFS 2.0 GetPropertyValue accepts KVP and bounded XML POST for one direct valueReference, reuses projection/filter/bbox/sort/paging/cancellation ceilings, canonicalizes the public type before authorization, and streams exact-count GML ValueCollection members with escaped scalar, nil, base64 and validated geometry values; nested paths, additional encodings, stored-query extraction and reference-backed result differential remain pending'
$evidenceNotes['WFS-001'] += '; official WFS 1.0 TEAM Engine r4 passes all 8 GetCapabilities leaf assertions with legacy request metadata, operation bindings, GML2 result format, XMLSCHEMA description language, query advertisement and version clamping'
$evidenceNotes['WFS-002'] += '; WFS 1.0 validates omitted/XMLSCHEMA DescribeFeatureType output format and emits the legacy ogc:ServiceExceptionReport envelope for unsupported formats and unknown single or mixed type names; official r4 passes those 3 error assertions, while the remaining 5 schema assertions are HOLD because the deployed data_dir lacks the required cdf/cgf CITE feature types'
$evidenceNotes['WFS-003'] += '; WFS 1.0 preserves the official legacy unknown-outputFormat fallback to bounded GML while newer versions fail closed; the official r4 GetFeature/filter groups remain HOLD because all 125 leaf assertions require the absent cdf/cgf CITE fixture rather than the deployment feature inventory'
$evidenceNotes['WFS-003'] += '; read-only WFS publication preserves structurally safe bounded legacy source topology while mutation paths remain topology-strict; the full data-dir GET/POST regression covers poly_landmarks, join QName segments are namespace-validated before lowering, and GetFeatureWithLock accepts only passive resolve=none; fresh official ETS WFS 2.0 r15 accounts for all 1,209 assertions with 555 applicable passes, 654 official optional-profile skips and zero direct or inherited failures, while immutable seven-suite binding and signatures remain HOLD'
$evidenceNotes['STYLE-001'] += '; SLD/SE Rule Filter extraction preserves bounded inherited namespace declarations before invoking the shared namespace-strict Filter parser, accepts a valid inherited OGC filter, rejects a foreign namespace, and rejects conflicting declarations rather than selecting by parse order; broader live SLD/SE differential remains pending'

$evidenceNotes['SEC-001'] += '; a reusable local OCI diagnostic gate builds the full locked release workspace with a pinned builder under network-none/read-only-source isolation, then runs the runtime-only image with fixed non-root identity, read-only root, network none, all capabilities dropped, no-new-privileges, bounded tmpfs, health and graceful SIGTERM checks; exact local revision 4e9aee6535ec passed a fresh execution, but its machine-readable evidence is explicitly release-ineligible until an exact-main commit produces independently retained and verified hosted artifacts'
$evidenceNotes['SEC-001'] += '; a second local production-mount rehearsal applies CPU, memory, PID and init limits to two fresh restricted runtime instances, mounts data read-only plus dedicated writable cache/state, executes authenticated core safe reads and five bounded GeoTIFF catalog mutations, materializes a real WMTS PNG cache entry, then proves exact durable-state recovery and byte-identical tile/cache reuse without source-data drift in the replacement instance and leaves zero owned containers; registry-backed volumes, previous-image/matched-state rollback and clean hosted repetition remain pending'
$evidenceNotes['SEC-001'] += '; a local immutable image/state rollback rehearsal resolves distinct previous/current image IDs and runs previous-current-previous restricted instances against matched data/cache/state, proving identical WMTS tile, cache, durable state and source bytes with graceful cleanup; it is explicitly operator-directed and release-ineligible, so production traffic-controller automatic rollback, registry signing and clean hosted binding remain pending'
$evidenceNotes['SEC-001'] += '; exact local commit 983f766 passes a pinned-builder network-none read-only-source locked/offline full-workspace OCI build and a fixed non-root, read-only-root, network-disabled, capability-dropped, no-new-privileges runtime health and graceful SIGTERM gate with a saved archive; the evidence is explicitly release-ineligible and does not replace hosted artifact identity, attestation or registry verification'
$evidenceNotes['SEC-001'] += '; exact local commit 983f766 revalidates all 80 automated security cases and three 30-second sanitizer-backed local fuzz targets for geometry parsers, GeoTIFF open and service parsers; hosted fuzz attestation, DIST-001 and independent FFI-001 remain the three external pending cases'
$evidenceNotes['SEC-001'] += '; the regenerated fuzz-specific Cargo.lock is authoritative: local campaigns require pinned-nightly locked metadata, offline resolution and an unchanged pre/post lock digest, while hosted enforcement repeats locked metadata validation and rejects any tracked lock diff; a fresh 30-second campaign for each of the three targets passes these controls, but hosted FUZZ-002 summary and OIDC attestation remain pending'
$evidenceNotes['SEC-001'] += '; exact local commit 983f766 passes a fresh two-instance restricted production-mount rehearsal with 10 safe reads, five authorized catalog writes, two authorized state reads, real WMTS cache materialization, restart-stable tile/cache/state bytes and unchanged source data; the evidence remains explicitly release-ineligible and does not replace production traffic, registry identity or a signed OCI component'
$evidenceNotes['SEC-001'] += '; exact PR head 090c3d6 has one authorized pull-request fast-gate run 32578838278 whose sole executing job passes formatting, Linux all-target/all-feature Clippy with warnings denied, workspace all-feature unit and documentation tests and the internal OGC profile matrix; eight release-only jobs are intentionally skipped, so hosted OCI, fuzz, distributed and component evidence remain pending'
$evidenceNotes['SEC-001'] += '; PR 4 merges as exact main commit 78bf98e after a Ready transition that creates no workflow, and exactly one automatic push run 32596189046 passes the same hosted fast gate with one successful job, eight skipped release-only jobs, no other result and no active workflow; manual release, signing and endurance remain unexecuted'
$evidenceNotes['SEC-001'] += '; exact local revision 5679ebb0a274 passes a pinned network-none read-only-source restricted OCI runtime gate but remains release-ineligible; an observed non-disclosing environment identity binds four authenticated reference probes, two PostGIS fixture probes and four runner/toolchain observations to a local unsigned differential component whose five checks, 17 cases, 76 requests, one-feature-type PostGIS exact result, four cancellation requests and zero pending known differences pass independently, while hosted signature, external CITE, DIST-001, FFI-001 and manual endurance remain required'
$evidenceNotes['SEC-001'] += '; exact local revision 73482fec755a rejects foreign-host differential candidate bytes before live environment setup by requiring a bounded complete PE signature on Windows or ELF magic on Linux; SUPPLY-045 and ADR 0448 fix the ordering, automated security 82/82 passes, and a fresh current-source release-ineligible OCI run plus unsigned environment-bound differential component independently pass five checks, 17 cases, 76 requests, one PostGIS type and four cancellation requests with zero pending or sensitive materialization, while external CITE, production DIST-001, independent FFI-001, signatures and manual endurance remain required'
$evidenceNotes['SEC-001'] += '; the embedded-schema workspace custom-build target is now the 55th exact locked inventory entry: it validates 66 bounded XSD inputs, emits one binary blob and a deterministic path-offset table, and has no process, network or build-entry include surface; unsafe/FFI inventory and mutation self-tests, automated security 90, fmt, all-target/all-feature Clippy, workspace unit and documentation tests pass, while hosted fuzz, production DIST-001 and independent FFI-001 remain three external pending cases'
$evidenceNotes['SEC-001'] += '; current branch publication preflight classifies 167 tracked files including 72 official schemas and 42 ADRs with zero binary diff, forbidden runtime/target path or detected credential pattern; the single active workflow admits only the bounded fast Rust/OGC job on pull requests while release, OCI, hosted fuzz and distributed jobs remain schedule/manual-only, and the CI cost-policy gate passes without creating a PR, push or workflow run'
$evidenceNotes['SEC-001'] += '; exact head 400e61b was published with one authorized push and one draft PR, producing exactly one automatic pull-request run whose sole executing fast job passed fmt, all-target/all-feature Clippy warnings denied, workspace unit/doc tests and the internal OGC matrix in 9m56s while eight release-only jobs skipped; the draft remains unmerged and hosted OCI, fuzz, production distributed/FFI, exact-main signing and revision 4 remain HOLD'
$evidenceNotes['SEC-001'] += '; PR 5 merge preflight reports the open draft MERGEABLE/CLEAN with exact local/remote head 400e61b and main base 78bf98e, one successful fast check, eight release-only skips, zero reviews, zero duplicate runs and zero active Actions; the sole main-only commit is the earlier merge commit, so no synchronization push or additional runner spend is required before separately approved Ready/merge'
$evidenceNotes['SEC-001'] += '; merge-strategy preflight selects one merge commit for PR 5 to match the two-parent PR 4 precedent and preserve all 37 exact-source commits instead of rewriting evidence through squash/rebase; Ready transition has no matching automatic workflow type, merge should produce one main-push fast gate, branch auto-delete is disabled and no GitHub state changed during the audit'
$evidenceNotes['SEC-001'] += '; PR 5 Ready transition occurred once with no extra run, then exact base 78bf98e and verified head 400e61b were joined by one two-parent exact-main merge commit 9fdb6b8; exactly one automatic main-push fast run passed fmt, all-target/all-feature Clippy warnings denied, workspace unit/doc tests and internal OGC in 10m01s while eight release-only jobs skipped, exact-main manual runs and active Actions remained zero and revision 4 was not started'
$evidenceNotes['SEC-001'] += '; exact-main 9fdb6b8 manual-release preflight passed from a clean detached worktree: CI cost, binary provenance, hosted-build component, hosted distributed, network-isolated build, hosted runtime and component-signature verifier policy/self-tests passed with pinned Cosign 3.0.6, a writable isolated evidence area and sufficient disk; manual dispatch cardinality and active Actions remained zero and revision 4 was not started'
$evidenceNotes['SEC-001'] += '; continuation audit reread all governing documents, found all ten required environment names present, preserved distinct reference/candidate identities, confirmed source/project/data access, target/source version equality and reference/PostGIS reachability without materializing values; revision 4 remained idle with no future trigger or established endurance/candidate process, exact-main manual runs and active Actions remained zero, and absent signed production and 86,400-second evidence stayed HOLD'
$evidenceNotes['SEC-001'] += '; exact-main manual-release graph audit found eight expected manual job families and eleven unique upload declarations expanding to twelve retained artifacts through the two-node matrix, with all 35 external Action uses immutable-SHA pinned and Cosign 3.0.6 pinned across signing paths; hosted-fuzz evidence and component-signature self-tests passed, but manual cardinality remained zero so hosted evidence stayed HOLD'
$evidenceNotes['SEC-001'] += '; after three consecutive continuation audits, exact-main remained unchanged, manual and active workflow counts and established endurance worker count remained zero, revision 4 stayed idle without a future trigger, and the next dependency gate was retained as HOLD pending explicit authorization for one paid remote manual release dispatch'
$evidenceNotes['SEC-001'] += '; authorized exact-main 9fdb6b8 manual run 32792374316 executed exactly once and is preserved as failure: test, hosted fuzz, network-isolated runtime, two nodes and aggregate succeeded, while supply-chain exposed untracked-parent security tooling and skipped hosted-build/license components; eight partial artifacts passed repository runtime/binary/fuzz/distributed verification, pinned Cosign 3.0.6 verified five manifests and 9/9 signed subjects, but four release artifacts remained absent; local commits baa1b13 and 6af413d make the helper and eight WFS qualification tools repository-local, and a clean detached checkout passes focused policies plus automated security 90/90, but these commits are unpushed and no second workflow or revision 4 run occurred'
$evidenceNotes['SEC-001'] += '; repair publication preflight found exact main unchanged, no intended remote branch or matching PR, zero active Actions and the single failed manual run preserved; local head 6af413d is two commits ahead with a main-relative 13-text-file diff comprising 12 PowerShell tools and one ADR, no Rust/binary/runtime/sensitive-literal diff, and clean-checkout CI cost policy plus mutation self-test passed; no remote mutation or revision 4 action occurred'
$evidenceNotes['SEC-001'] += '; exact repair head 6af413d was published to codex/hosted-security-self-contained with one authorized push and one draft PR 6 against main; the push produced zero runs and the single pull-request run 32798026233 passed only the bounded fast test while eight release-only jobs skipped, leaving the PR open/draft with zero active or branch-manual runs and no merge, manual release or revision 4 execution'
$evidenceNotes['SEC-001'] += '; PR 6 read-only merge preflight confirms exact main/base and 6af413d head binding, MERGEABLE/CLEAN state, the expected ordered two commits and 13 text-only files with local/remote set equality, clean diff and zero runtime/binary/credential-literal scope; all ten environment names, distinct identities, paths, target/source binding and PostGIS pass, while the reference endpoint is connection-refused with no owned process, active workflow, endurance worker or candidate process, so Ready/merge, live differential, manual release and revision 4 remain separately gated'
$evidenceNotes['SEC-001'] += '; a second authorization/external audit leaves PR 6 unchanged and finds the reference endpoint connection-refused with zero listener/Java process, one stopped manual-start service and no future task trigger; actual production-distributed PASS, native/FFI PASS, qualified 86,400-second zero-error summary, completed component PASS and final-bundle PASS counts are all zero, so no external gate is promoted and no Ready/merge, service start, workflow or revision 4 action is inferred'
$evidenceNotes['SEC-001'] += '; after a third consecutive identical audit, PR 6 remains an exact MERGEABLE/CLEAN open draft with zero active Actions and the reference remains connection-refused with no matching process while PostGIS is reachable and revision 4 has no trigger or worker; the goal is therefore blocked pending explicit Ready/merge authority plus operator reference start, without extending that authority to manual release or revision 4'
$evidenceNotes['SEC-001'] += '; explicit approval transitioned PR 6 Ready once and merged it once as exact two-parent main aefdd5f from base 9fdb6b8 and repair 6af413d; the single automatic exact-main run 32802209734 passed only the bounded fast test while eight release-only jobs skipped, with zero exact-head manual runs, active Actions or endurance workers; the revision 4 manual runbook now supports a separate Windows host through exact source/binary/qualification transfer or requalification, secret-free environment recreation and one-task/no-resume evidence return without starting manual release or endurance work'
$evidenceNotes['SEC-001'] += '; exact-main aefdd5f executes the repaired repository-local security matrix at automated 90/90 PASS with three real external cases pending; the separate-host 86,400-second binding probe is fail-closed as source/manifest identity mismatch with unchanged checkpoint/summary and zero listener, and none of three retained final qualification sets matches the current Candidate digest, requiring full exact-main WMS 10000, WCS 10000, mixed 4000 and paired 300-second requalification before any remote revision 4 start'
$evidenceNotes['SEC-001'] += '; clean exact-main aefdd5f passes local manual-release readiness for CI cost/mutation policy, binary provenance, hosted-build component, hosted distributed, container source, hosted runtime artifact and hosted fuzz evidence in addition to security 90/90; this produces no hosted artifact or signature and exact-head manual cardinality remains zero pending a specific dispatch authorization, with revision 4 separately remote/manual'
$evidenceNotes['SEC-001'] += '; local branch codex/hosted-security-self-contained was created at verified head 6af413d with no upstream or remote-tracking branch, exactly the two expected repair commits, the audited 13-file scope and zero tracked dirt; untracked runtime evidence and derby.log were preserved and no push, PR, Action or revision 4 work occurred'
$evidenceNotes['SEC-001'] += '; after three consecutive continuations at the same remote-publication authorization boundary, local branch and head remained exact and tracked-clean without upstream while intended remote branch, matching PR and active Actions remained absent; all safe local work was complete and the objective stayed HOLD pending explicit one-push/draft-PR fast-gate authority'
$evidenceNotes['SEC-001'] += '; current local OGC runner-signature hardening requires policy-bound pinned Cosign 3.0.6 verify-blob over the exact schema-2 statement, rejects verifier/trust/identity/version drift, and adds a create-new schema-3 finalizer that accepts only the preserved awaiting-signature non-release request, rehashes seven reports, runs strict intake and publishes atomically; unsigned input creates no output, automated security 94/94 and internal OGC 10/10 pass, while the real independent signature and signed component remain HOLD'
$evidenceNotes['SEC-001'] += '; the OGC runner verification-policy preparer reads certificate identity and issuer only from process environment, pins actual Cosign 3.0.6 and trust-root bytes, persists only four SHA-256 bindings in a create-new directory, reparses its output and rejects raw identity materialization or overwrite; SUPPLY-058, runbook closure 38 and automated security 95/95 pass, while the two signature-only variables, approved trust root and real signature remain external HOLD inputs'
$evidenceNotes['SEC-001'] += '; three consecutive external-input audits retain zero returned runner signature/result, production DIST-001 report, independent FFI-001 report, qualified completed 86400-second summary and final-bundle READY artifact, with no running task/process/container/Action; all safe local producer/verifier/finalizer paths pass and the clean branch has no upstream, so the goal is blocked without promoting release state until approved signer/trust inputs, real production observations, explicit hosted authority or operator-manual endurance evidence arrives'

$previousContentsEvidence = 'exact lowercase feature contents types and UTC-millisecond last_change values'
$allContentsEvidence = 'at most 1,024 bounded contents rows that each name a main table/view, use exact UTC-millisecond last_change, reference an existing SRS when non-null and spell core features/tiles/attributes types in lowercase while allowing bounded implementer-defined types'
if (-not $evidenceNotes['STORE-002'].Contains($previousContentsEvidence)) {
    throw 'STORE-002 contents evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $previousContentsEvidence,
    $allContentsEvidence
).Replace(
    'remaining non-feature contents data rules',
    'remaining extension-specific non-feature contents rules'
)
$extensionEvidenceAnchor = 'while allowing bounded implementer-defined types'
$extensionEvidence = 'while allowing bounded implementer-defined types; an optional gpkg_extensions object must be an ordinary standard-definition table with at most 1,024 deterministic rows, NULL-safe logical uniqueness, valid case-insensitive table/view and column references, bounded case-sensitive custom or allowlisted reserved names, document references and exact lowercase scope'
if (-not $evidenceNotes['STORE-002'].Contains($extensionEvidenceAnchor)) {
    throw 'STORE-002 extension evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $extensionEvidenceAnchor,
    $extensionEvidence
).Replace(
    'extension declaration validation, remaining extension-specific non-feature contents rules',
    'extension-specific tables, triggers, encodings and remaining non-feature contents rules'
)
$crsWktEvidenceAnchor = 'document references and exact lowercase scope'
$crsWktEvidence = 'document references and exact lowercase scope; declared gpkg_crs_wkt metadata requires the exact standard extension target, compatible non-null TEXT column, bounded deterministic SRS rows, modern-definition priority with legacy fallback, special undefined rows and bounded structural WKT1/WKT2 syntax'
if (-not $evidenceNotes['STORE-002'].Contains($crsWktEvidenceAnchor)) {
    throw 'STORE-002 CRS WKT evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $crsWktEvidenceAnchor,
    $crsWktEvidence
).Replace(
    'CRS definition syntax',
    'full semantic CRS equivalence and custom/undefined SRS transformation'
)
$rtreeEvidenceAnchor = 'special undefined rows and bounded structural WKT1/WKT2 syntax'
$rtreeEvidence = 'special undefined rows and bounded structural WKT1/WKT2 syntax; a registered standard-named RTree becomes a request-BBOX or positive conjunctive filter-BBOX exclusion hint, never an OR/NOT-derived hint, only after bounded full validation of at most 100,000 feature/index rows and 256 MiB geometry payload, requiring conservative coverage of every decoded non-empty geometry envelope, no null/empty row and no orphan ID, while any incomplete, stale, malformed or over-limit index falls back to the authoritative bounded decoded scan and every candidate remains decoded-postfiltered; every exact standard-named RTree geometry object requires a matching gpkg_rtree_index row, whose target and write-only scope bind an exact SQLite virtual-table plus container-version-compatible maintenance-trigger contract; an unrelated custom-name SQLite RTree is allowed as an application object but never inferred as a hint and cannot substitute for the standard-name objects when the standard extension is declared'
if (-not $evidenceNotes['STORE-002'].Contains($rtreeEvidenceAnchor)) {
    throw 'STORE-002 RTree evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $rtreeEvidenceAnchor,
    $rtreeEvidence
)
$schemaEvidenceAnchor = 'container-version-compatible maintenance-trigger contract'
$schemaEvidence = 'container-version-compatible maintenance-trigger contract; gpkg_schema requires version-aware exact declarations and bounded standard data-column/constraint tables whose references, BLOB-only bounded MIME values and range/enum/glob values are validated before publication, while write-path constraint application remain pending'
if (-not $evidenceNotes['STORE-002'].Contains($schemaEvidenceAnchor)) {
    throw 'STORE-002 schema extension evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $schemaEvidenceAnchor,
    $schemaEvidence
)
$metadataEvidenceAnchor = 'write-path constraint application remain pending'
$metadataEvidence = 'write-path constraint application remain pending; gpkg_metadata requires version-aware declarations, exact bounded metadata/reference tables, five scope-specific table/column/row targets, UTC timestamps, valid distinct metadata hierarchy references and an acyclic bounded file-to-parent graph; JSON and +json metadata receives non-materializing bounded syntax validation under 128-depth and 100,000-token ceilings, XML and +xml receives one-document UTF-8 validation under 128-depth, 100,000-node and 256-attribute ceilings with DTD and undefined-entity rejection, and all other valid MIME payloads remain bounded opaque TEXT; a digest-identified GeoServer deployment GeoPackage passes read-only container, extension, metadata, schema, tile, RTree and bounded feature streaming validation while media-specific schemas, non-UTF-8 structured encodings and live differentials remain pending'
if (-not $evidenceNotes['STORE-002'].Contains($metadataEvidenceAnchor)) {
    throw 'STORE-002 metadata extension evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $metadataEvidenceAnchor,
    $metadataEvidence
)
$tileMetadataEvidenceAnchor = 'UTC timestamps, valid distinct metadata hierarchy references and an acyclic bounded file-to-parent graph'
$tileMetadataEvidence = 'UTC timestamps, valid distinct metadata hierarchy references and an acyclic bounded file-to-parent graph; core tiles contents require paired exact gpkg_tile_matrix_set/gpkg_tile_matrix tables, one finite ordered SRS-consistent matrix set per tile pyramid and at most 10,000 deterministic non-negative zoom rows with positive dimensions, extent-consistent finite pixel sizes and non-increasing resolution; tile tables/views require the five standard typed columns and at most 100,000 rows with unique in-range matrix coordinates plus non-empty bounded SQLite BLOB payloads, and tile views additionally require unique non-null runtime INTEGER key-like values; PNG/JPEG and exactly registered WebP frames are fully decoded under a 64 MiB ceiling with exact matrix dimensions after bounded RIFF/chunk/VP8 structural validation; adjacent zoom metadata for pyramids containing tiles requires default factor-two pixel sizes unless an exact gpkg_zoom_other tile_data read-write declaration is present'
if (-not $evidenceNotes['STORE-002'].Contains($tileMetadataEvidenceAnchor)) {
    throw 'STORE-002 tile metadata evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $tileMetadataEvidenceAnchor,
    $tileMetadataEvidence
)
$attributesEvidenceAnchor = 'unless an exact gpkg_zoom_other tile_data read-write declaration is present'
$attributesEvidence = 'unless an exact gpkg_zoom_other tile_data read-write declaration is present; attributes contents require bounded table/view objects, tables with only core declared types and one INTEGER rowid-alias primary key, and views with a first declared INTEGER whose runtime values are non-null and unique, with deterministic 1,024-column and 100,000-row ceilings; validated attributes tables and views are published as geometry-free read-only feature types under the combined 256-type ceiling and support bounded scalar projection/filter/sort/paging/ResourceId streaming through catalog-routed WFS GeoJSON without source writes or SQLite sidecars; the production reloadable REST catalog lists attributes with sibling geometry resources, returns exact native/store/namespace identity and an empty SRS, and rejects mutation by a read-only principal while preserving the source'
if (-not $evidenceNotes['STORE-002'].Contains($attributesEvidenceAnchor)) {
    throw 'STORE-002 attributes evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $attributesEvidenceAnchor,
    $attributesEvidence
)
$sqlitePolicyEvidenceAnchor = 'while preserving the source'
$sqlitePolicyEvidence = 'while preserving the source; each adapter connection combines the SQLite read-only handle with query_only enabled, trusted_schema disabled and foreign-key enforcement enabled before inspecting untrusted schema objects, and fails closed if the defensive policy cannot be applied; full integrity_check and foreign_key_check execute before publication under a five-second or approximately fifty-million-VM-instruction progress-handler ceiling, reject corruption or orphan references, and never treat an interrupted unverified scan as success'
if (-not $evidenceNotes['STORE-002'].Contains($sqlitePolicyEvidenceAnchor)) {
    throw 'STORE-002 SQLite policy evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $sqlitePolicyEvidenceAnchor,
    $sqlitePolicyEvidence
)
$srsAliasEvidenceAnchor = 'never treat an interrupted unverified scan as success'
$srsAliasEvidence = 'never treat an interrupted unverified scan as success; feature SRS discovery preserves the positive package-local srs_id for exact contents, geometry-metadata and binary-header integrity while independently mapping a positive EPSG organization_coordsys_id to the public CRS, so a validated local alias reads as its authority CRS without relabelling geometry bytes; non-EPSG, undefined and invalid authority identifiers remain fail-closed'
if (-not $evidenceNotes['STORE-002'].Contains($srsAliasEvidenceAnchor)) {
    throw 'STORE-002 SRS alias evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $srsAliasEvidenceAnchor,
    $srsAliasEvidence
).Replace(
    'full semantic CRS equivalence and custom/undefined SRS transformation',
    'full semantic CRS equivalence and custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktAuthorityEvidenceAnchor = 'non-EPSG, undefined and invalid authority identifiers remain fail-closed'
$wktAuthorityEvidence = 'non-EPSG, undefined and invalid authority identifiers remain fail-closed; published EPSG feature SRS selects validated modern WKT before legacy WKT, requires the bounded structural definition to agree with metadata whenever the root has direct ID or legacy AUTHORITY children, examines at most 16 root identifiers without confusing nested component IDs, and permits an identifier-free structurally valid CRS as required by the optional WKT identifier grammar'
if (-not $evidenceNotes['STORE-002'].Contains($wktAuthorityEvidenceAnchor)) {
    throw 'STORE-002 WKT authority evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktAuthorityEvidenceAnchor,
    $wktAuthorityEvidence
).Replace(
    'full semantic CRS equivalence and custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'full WKT grammar and datum/parameter semantic equivalence plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktRootEvidenceAnchor = 'permits an identifier-free structurally valid CRS as required by the optional WKT identifier grammar'
$wktRootEvidence = 'permits an identifier-free structurally valid CRS as required by the optional WKT identifier grammar; the built-in EPSG profile additionally requires a geographic WKT root for 4326 and projected WKT roots for 3857, 5179 and 5186 while leaving other EPSG codes unclassified rather than guessing'
if (-not $evidenceNotes['STORE-002'].Contains($wktRootEvidenceAnchor)) {
    throw 'STORE-002 WKT root-family evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktRootEvidenceAnchor,
    $wktRootEvidence
).Replace(
    'full WKT grammar and datum/parameter semantic equivalence plus custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'full WKT grammar and axis/unit/datum/parameter semantic equivalence plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktUnitEvidenceAnchor = 'while leaving other EPSG codes unclassified rather than guessing'
$wktUnitEvidence = 'while leaving other EPSG codes unclassified rather than guessing; modern built-in definitions require one direct ellipsoidal-2D coordinate system for EPSG:4326 or Cartesian-2D coordinate system for EPSG:3857/5179/5186 and exactly two direct axes with 4326 north/east, 3857 east/north and 5179/5186 north/east direction order, accept either omitted order on both axes or complete ORDER 1/2, and require either one shared coordinate-system unit or matching typed units on every axis; degree pi/180 applies to 4326 and metre factor 1 to the projected profiles, legacy UNIT is limited to WKT1, and nested base-CRS coordinate systems, axes and units do not replace projected root semantics'
if (-not $evidenceNotes['STORE-002'].Contains($wktUnitEvidenceAnchor)) {
    throw 'STORE-002 WKT axis/unit evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktUnitEvidenceAnchor,
    $wktUnitEvidence
).Replace(
    'full WKT grammar and axis/unit/datum/parameter semantic equivalence plus custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'full WKT grammar and datum/ellipsoid/conversion-method/parameter semantic equivalence plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktDatumEvidenceAnchor = 'nested base-CRS coordinate systems, axes and units do not replace projected root semantics'
$wktDatumEvidence = 'nested base-CRS coordinate systems, axes and units do not replace projected root semantics; the built-in geodetic model follows only the direct root or projected-base-geographic to datum-or-ensemble to ellipsoid path, accepts WGS 84 datum or ensemble EPSG 6326 with ellipsoid 7030 and 6378137/298.257223563 for 4326/3857, requires KGD2002 datum 6737 with GRS 1980 ellipsoid 7019 and 6378137/298.257222101 for 5179/5186, validates optional component identifiers and explicit metre units, and rejects missing, duplicate, conflicting or nested-spoofed components under a documented 1e-12 relative numeric tolerance'
if (-not $evidenceNotes['STORE-002'].Contains($wktDatumEvidenceAnchor)) {
    throw 'STORE-002 WKT datum/ellipsoid evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktDatumEvidenceAnchor,
    $wktDatumEvidence
).Replace(
    'full WKT grammar and datum/ellipsoid/conversion-method/parameter semantic equivalence plus custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'full WKT grammar and prime-meridian/conversion-method/parameter semantic equivalence plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktPrimeMeridianEvidenceAnchor = 'rejects missing, duplicate, conflicting or nested-spoofed components under a documented 1e-12 relative numeric tolerance'
$wktPrimeMeridianEvidence = 'rejects missing, duplicate, conflicting or nested-spoofed components under a documented 1e-12 relative numeric tolerance; for the same built-in profile an optional direct prime meridian must be Greenwich longitude zero, carry matching EPSG 8901 when identified, and use degree ANGLEUNIT when a modern unit is explicit, while duplicate, non-finite, nonzero, conflicting-authority and wrong-unit declarations fail closed'
if (-not $evidenceNotes['STORE-002'].Contains($wktPrimeMeridianEvidenceAnchor)) {
    throw 'STORE-002 WKT prime-meridian evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktPrimeMeridianEvidenceAnchor,
    $wktPrimeMeridianEvidence
).Replace(
    'full WKT grammar and prime-meridian/conversion-method/parameter semantic equivalence plus custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'full WKT grammar and conversion-method/parameter semantic equivalence plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktMethodEvidenceAnchor = 'while duplicate, non-finite, nonzero, conflicting-authority and wrong-unit declarations fail closed'
$wktMethodEvidence = 'while duplicate, non-finite, nonzero, conflicting-authority and wrong-unit declarations fail closed; built-in projected definitions additionally require exactly one direct modern CONVERSION to METHOD or legacy PROJECTION, restrict 3857 to EPSG method 1024 with the established legacy Mercator_1SP alias and 5179/5186 to Transverse Mercator EPSG 9807, validate optional method identifiers, and reject missing, duplicate, conflicting or nested-spoofed methods'
if (-not $evidenceNotes['STORE-002'].Contains($wktMethodEvidenceAnchor)) {
    throw 'STORE-002 WKT conversion-method evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktMethodEvidenceAnchor,
    $wktMethodEvidence
).Replace(
    'full WKT grammar and conversion-method/parameter semantic equivalence plus custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'full WKT grammar and conversion-parameter semantic equivalence plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktParameterEvidenceAnchor = 'reject missing, duplicate, conflicting or nested-spoofed methods'
$wktParameterEvidence = 'reject missing, duplicate, conflicting or nested-spoofed methods; direct modern conversion or legacy projected parameters are bounded to eight and must exactly match the complete 3857, 5179 or 5186 profile, with optional EPSG 8801/8802/8805/8806/8807 identifiers, finite tolerant values and matching modern degree, unity or metre typed units while missing, unknown, duplicate, wrong and non-finite parameters fail closed'
if (-not $evidenceNotes['STORE-002'].Contains($wktParameterEvidenceAnchor)) {
    throw 'STORE-002 WKT conversion-parameter evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktParameterEvidenceAnchor,
    $wktParameterEvidence
).Replace(
    'full WKT grammar and conversion-parameter semantic equivalence plus custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'full WKT grammar plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktSyntaxEvidenceAnchor = 'while missing, unknown, duplicate, wrong and non-finite parameters fail closed'
$wktSyntaxEvidence = 'while missing, unknown, duplicate, wrong and non-finite parameters fail closed; every selected WKT definition is also consumed as one bounded element tree with an allowed quoted-name root, matching delimiters, non-empty quoted, nested or bare arguments and exact comma separation, rejecting empty, repeated, trailing or whitespace-joined arguments, empty children, mixed brackets, semicolons and trailing statements independently of EPSG profile'
if (-not $evidenceNotes['STORE-002'].Contains($wktSyntaxEvidenceAnchor)) {
    throw 'STORE-002 bounded WKT syntax evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktSyntaxEvidenceAnchor,
    $wktSyntaxEvidence
).Replace(
    'full WKT grammar plus custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'keyword-specific WKT productions and custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktTerminalEvidenceAnchor = 'rejecting empty, repeated, trailing or whitespace-joined arguments, empty children, mixed brackets, semicolons and trailing statements independently of EPSG profile'
$wktTerminalEvidence = 'rejecting empty, repeated, trailing or whitespace-joined arguments, empty children, mixed brackets, semicolons and trailing statements independently of EPSG profile; each bare terminal is additionally restricted to one ASCII alphanumeric-or-underscore identifier or a completely parsed finite signed decimal/exponent number, rejecting punctuation, mixed numeric text, non-finite spellings and numeric overflow'
if (-not $evidenceNotes['STORE-002'].Contains($wktTerminalEvidenceAnchor)) {
    throw 'STORE-002 WKT bare-terminal evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktTerminalEvidenceAnchor,
    $wktTerminalEvidence
).Replace(
    'keyword-specific WKT productions and custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktIdentifierEvidenceAnchor = 'rejecting punctuation, mixed numeric text, non-finite spellings and numeric overflow'
$wktIdentifierEvidence = 'rejecting punctuation, mixed numeric text, non-finite spellings and numeric overflow; all ID and legacy AUTHORITY elements are bounded to 256 per document, AUTHORITY requires exactly two non-empty quoted values, and ID requires quoted authority plus numeric-or-quoted code followed only by optional scalar version, CITATION and URI in standard order with strict nested arity'
if (-not $evidenceNotes['STORE-002'].Contains($wktIdentifierEvidenceAnchor)) {
    throw 'STORE-002 WKT identifier-production evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktIdentifierEvidenceAnchor,
    $wktIdentifierEvidence
).Replace(
    'keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'remaining keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktUnitEvidenceAnchor = 'with strict nested arity'
$wktUnitProductionEvidence = 'with strict nested arity; all UNIT, ANGLEUNIT, LENGTHUNIT, SCALEUNIT, PARAMETRICUNIT, TIMEUNIT and TEMPORALQUANTITY elements are bounded to 256 per document and require a non-empty quoted name and at most 16 strict identifiers; conversion factor is unsigned finite positive and mandatory except for temporal units where WKT2:2019 makes it conditional, with typed units limited to ID and backward-compatible UNIT also accepting AUTHORITY'
if (-not $evidenceNotes['STORE-002'].Contains($wktUnitEvidenceAnchor)) {
    throw 'STORE-002 WKT unit-production evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktUnitEvidenceAnchor,
    $wktUnitProductionEvidence
)
$wktCsEvidenceAnchor = 'with typed units limited to ID and backward-compatible UNIT also accepting AUTHORITY'
$wktCsEvidence = 'with typed units limited to ID and backward-compatible UNIT also accepting AUTHORITY; all CS and ORDER elements are separately bounded to 256, CS requires one of fourteen WKT2:2019 standard bare types, unsigned dimension 1 through 3 and at most 16 strict IDs, while ORDER requires exactly one positive unsigned integer'
if (-not $evidenceNotes['STORE-002'].Contains($wktCsEvidenceAnchor)) {
    throw 'STORE-002 WKT CS/ORDER production evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktCsEvidenceAnchor,
    $wktCsEvidence
)
$wktAxisEvidenceAnchor = 'while ORDER requires exactly one positive unsigned integer'
$wktAxisEvidence = 'while ORDER requires exactly one positive unsigned integer; all AXIS elements are bounded to 256 and require a non-empty quoted name plus one of 40 WKT2:2019 standard bare directions, direction-scoped finite MERIDIAN or mandatory BEARING where applicable, then optional ORDER, one common unit and at most 16 strict IDs in standard order; geographic and ellipsoidal-geodetic axes require north-east-optional-up, geocentric Cartesian axes require geocentricX-geocentricY-geocentricZ, and direct projected Cartesian 2D axes require one north-or-south plus one east-or-west axis or a polar same-north-or-south pair with distinct explicit meridians'
if (-not $evidenceNotes['STORE-002'].Contains($wktAxisEvidenceAnchor)) {
    throw 'STORE-002 WKT AXIS production evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktAxisEvidenceAnchor,
    $wktAxisEvidence
).Replace(
    'remaining keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'remaining non-axis keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktEllipsoidEvidenceAnchor = 'then optional ORDER, one common unit and at most 16 strict IDs in standard order'
$wktEllipsoidEvidence = 'then optional ORDER, one common unit and at most 16 strict IDs in standard order; all ELLIPSOID and legacy SPHEROID elements are bounded together to 256 and require a non-empty quoted name, unsigned finite positive semi-major axis, unsigned finite non-negative inverse flattening, optional LENGTHUNIT and at most 16 strict IDs, with legacy SPHEROID alternatively allowing exactly one trailing AUTHORITY without mixing identifier forms'
if (-not $evidenceNotes['STORE-002'].Contains($wktEllipsoidEvidenceAnchor)) {
    throw 'STORE-002 WKT ellipsoid production evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktEllipsoidEvidenceAnchor,
    $wktEllipsoidEvidence
).Replace(
    'remaining non-axis keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'remaining non-axis/non-ellipsoid keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktPrimeMeridianEvidenceAnchor = 'with legacy SPHEROID alternatively allowing exactly one trailing AUTHORITY without mixing identifier forms'
$wktPrimeMeridianEvidence = 'with legacy SPHEROID alternatively allowing exactly one trailing AUTHORITY without mixing identifier forms; all PRIMEM/PRIMEMERIDIAN elements are bounded together to 256 and require a non-empty quoted name, finite signed longitude, optional ANGLEUNIT and at most 16 strict IDs, alternatively allowing exactly one trailing legacy AUTHORITY without mixing or reordering identifier forms; both aliases share built-in EPSG semantic selection and mixed duplicates fail closed'
if (-not $evidenceNotes['STORE-002'].Contains($wktPrimeMeridianEvidenceAnchor)) {
    throw 'STORE-002 WKT prime-meridian production evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktPrimeMeridianEvidenceAnchor,
    $wktPrimeMeridianEvidence
).Replace(
    'remaining non-axis/non-ellipsoid keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'remaining non-axis/non-ellipsoid/non-prime-meridian keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktMethodProductionEvidenceAnchor = 'alternatively allowing exactly one trailing legacy AUTHORITY without mixing or reordering identifier forms'
$wktMethodProductionEvidence = 'alternatively allowing exactly one trailing legacy AUTHORITY without mixing or reordering identifier forms; METHOD and legacy PROJECTION are bounded together to 256, require a non-empty quoted name, and permit respectively at most 16 strict IDs or one strict trailing AUTHORITY while rejecting cross-version and unrelated suffixes'
if (-not $evidenceNotes['STORE-002'].Contains($wktMethodProductionEvidenceAnchor)) {
    throw 'STORE-002 WKT method production evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktMethodProductionEvidenceAnchor,
    $wktMethodProductionEvidence
).Replace(
    'remaining non-axis/non-ellipsoid/non-prime-meridian keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktParameterProductionEvidenceAnchor = 'while rejecting cross-version and unrelated suffixes'
$wktParameterProductionEvidence = 'while rejecting cross-version and unrelated suffixes; all PARAMETER elements are bounded to 256 and require a non-empty quoted name, finite signed value, optional typed angle/length/scale/time/parametric unit and at most 16 strict IDs in standard order'
if (-not $evidenceNotes['STORE-002'].Contains($wktParameterProductionEvidenceAnchor)) {
    throw 'STORE-002 WKT parameter production evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktParameterProductionEvidenceAnchor,
    $wktParameterProductionEvidence
).Replace(
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktDatumProductionEvidenceAnchor = 'and at most 16 strict IDs in standard order'
$wktDatumProductionEvidence = 'and at most 16 strict IDs in standard order; geodetic DATUM/GEODETICDATUM/TRF, ENSEMBLE, MEMBER, ENSEMBLEACCURACY, ANCHOR and legacy TOWGS84 are each bounded to 256, datums require a named ellipsoid followed by optional anchor and strict identifiers, legacy DATUM alone may carry a bounded three-or-seven-value TOWGS84 and one alternative authority, and ensembles require 2–256 named members, optional geodetic ellipsoid, mandatory non-negative finite accuracy and strict IDs in order'
if (-not $evidenceNotes['STORE-002'].Contains($wktDatumProductionEvidenceAnchor)) {
    throw 'STORE-002 WKT datum/ensemble production evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktDatumProductionEvidenceAnchor,
    $wktDatumProductionEvidence
).Replace(
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-geodetic-datum keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktNonGeodeticDatumEvidenceAnchor = 'mandatory non-negative finite accuracy and strict IDs in order'
$wktNonGeodeticDatumEvidence = 'mandatory non-negative finite accuracy and strict IDs in order; vertical VDATUM/VRF/VERTICALDATUM, engineering EDATUM/ENGINEERINGDATUM and parametric PDATUM/PARAMETRICDATUM require a quoted name, optional quoted ANCHOR and strict IDs, while TDATUM/TIMEDATUM permits ordered quoted CALENDAR, validated date/date-time or quoted TIMEORIGIN and strict IDs, with every family and child production bounded to 256'
if (-not $evidenceNotes['STORE-002'].Contains($wktNonGeodeticDatumEvidenceAnchor)) {
    throw 'STORE-002 WKT non-geodetic datum production evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktNonGeodeticDatumEvidenceAnchor,
    $wktNonGeodeticDatumEvidence
).Replace(
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-geodetic-datum keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-datum keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktDynamicEvidenceAnchor = 'with every family and child production bounded to 256'
$wktDynamicEvidence = 'with every family and child production bounded to 256; DYNAMIC requires exactly one unsigned lexical FRAMEEPOCH and at most one MODEL or VELOCITYGRID with a quoted name and 16 strict IDs, while GEOIDMODEL requires a quoted name and at most one strict ID, and all four production groups are independently bounded to 256'
if (-not $evidenceNotes['STORE-002'].Contains($wktDynamicEvidenceAnchor)) {
    throw 'STORE-002 WKT dynamic-frame production evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktDynamicEvidenceAnchor,
    $wktDynamicEvidence
).Replace(
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-datum keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-datum/non-dynamic keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktUsageEvidenceAnchor = 'and all four production groups are independently bounded to 256'
$wktUsageEvidence = 'and all four production groups are independently bounded to 256; USAGE, SCOPE, AREA, BBOX, VERTICALEXTENT, TIMEEXTENT and REMARK are each bounded to 256, usage requires quoted scope and one to four distinct standard-ordered extents, geographic and vertical ranges are finite and bounded/ordered, temporal endpoint types match and numeric year-month/date/date-time endpoints increase on a normalized timeline'
if (-not $evidenceNotes['STORE-002'].Contains($wktUsageEvidenceAnchor)) {
    throw 'STORE-002 WKT usage/extent production evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktUsageEvidenceAnchor,
    $wktUsageEvidence
).Replace(
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-datum/non-dynamic keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-datum/non-dynamic/non-usage keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktConversionEvidenceAnchor = 'temporal endpoint types match and numeric year-month/date/date-time endpoints increase on a normalized timeline'
$wktConversionEvidence = 'temporal endpoint types match and numeric year-month/date/date-time endpoints increase on a normalized timeline; CONVERSION and DERIVINGCONVERSION require a quoted name then one method, followed by at most 256 ordered parameters or deriving-only parameter files and at most 16 strict IDs, while PARAMETERFILE requires two quoted values and at most 16 strict IDs and every production group is independently bounded to 256; direct placement is restricted respectively to projected CRS, derived projected CRS and deriving conversion parents without interpreting quoted text as structure'
if (-not $evidenceNotes['STORE-002'].Contains($wktConversionEvidenceAnchor)) {
    throw 'STORE-002 WKT conversion-container production evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktConversionEvidenceAnchor,
    $wktConversionEvidence
).Replace(
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-datum/non-dynamic/non-usage keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-datum/non-dynamic/non-usage/non-conversion keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktBaseCrsEvidenceAnchor = 'direct placement is restricted respectively to projected CRS, derived projected CRS and deriving conversion parents without interpreting quoted text as structure'
$wktBaseCrsEvidence = 'direct placement is restricted respectively to projected CRS, derived projected CRS and deriving conversion parents without interpreting quoted text as structure; BASEGEOGCRS, BASEGEODCRS and the compatibility BASEGEODETICCRS alias are bounded together to 256 and require a quoted name, optional dynamic frame, one geodetic datum or static ensemble, datum-only optional prime meridian, optional angular unit and at most 16 strict IDs in order'
if (-not $evidenceNotes['STORE-002'].Contains($wktBaseCrsEvidenceAnchor)) {
    throw 'STORE-002 WKT base-CRS production evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktBaseCrsEvidenceAnchor,
    $wktBaseCrsEvidence
).Replace(
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-datum/non-dynamic/non-usage/non-conversion keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-datum/non-dynamic/non-usage/non-conversion/non-base-crs keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktBaseProjectedEvidenceAnchor = 'BASEGEOGCRS, BASEGEODCRS and the compatibility BASEGEODETICCRS alias are bounded together to 256 and require a quoted name, optional dynamic frame, one geodetic datum or static ensemble, datum-only optional prime meridian, optional angular unit and at most 16 strict IDs in order'
$wktBaseProjectedEvidence = 'BASEGEOGCRS, BASEGEODCRS and the compatibility BASEGEODETICCRS alias are bounded together to 256 and require a quoted name, optional dynamic frame, one geodetic datum or static ensemble, datum-only optional prime meridian, optional angular unit and at most 16 strict IDs in order; BASEPROJCRS is bounded to 256, requires a quoted name, one validated base geodetic or geographic CRS, one map conversion and at most 16 strict IDs, is restricted to a direct DERIVEDPROJCRS parent and permits its conversion as a direct child'
if (-not $evidenceNotes['STORE-002'].Contains($wktBaseProjectedEvidenceAnchor)) {
    throw 'STORE-002 WKT base-projected-CRS production evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktBaseProjectedEvidenceAnchor,
    $wktBaseProjectedEvidence
).Replace(
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-datum/non-dynamic/non-usage/non-conversion/non-base-crs keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-datum/non-dynamic/non-usage/non-conversion/non-base-crs/non-base-projected-crs keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktBaseNonGeodeticEvidenceAnchor = 'BASEPROJCRS is bounded to 256, requires a quoted name, one validated base geodetic or geographic CRS, one map conversion and at most 16 strict IDs, is restricted to a direct DERIVEDPROJCRS parent and permits its conversion as a direct child'
$wktBaseNonGeodeticEvidence = 'BASEPROJCRS is bounded to 256, requires a quoted name, one validated base geodetic or geographic CRS, one map conversion and at most 16 strict IDs, is restricted to a direct DERIVEDPROJCRS parent and permits its conversion as a direct child; BASEVERTCRS, BASEENGCRS, BASEPARAMCRS and BASETIMECRS are each bounded to 256, require quoted names, matching static datum families or a dynamic vertical frame and at most 16 strict IDs, are restricted to matching derived roots, and deriving conversions are permitted directly under every supported WKT2 derived CRS root family'
if (-not $evidenceNotes['STORE-002'].Contains($wktBaseNonGeodeticEvidenceAnchor)) {
    throw 'STORE-002 WKT base non-geodetic CRS production evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktBaseNonGeodeticEvidenceAnchor,
    $wktBaseNonGeodeticEvidence
).Replace(
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-datum/non-dynamic/non-usage/non-conversion/non-base-crs/non-base-projected-crs keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-datum/non-dynamic/non-usage/non-conversion/non-base-crs/non-base-projected-crs/non-base-non-geodetic-crs keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktDerivedProjectedEvidenceAnchor = 'deriving conversions are permitted directly under every supported WKT2 derived CRS root family'
$wktDerivedProjectedEvidence = 'deriving conversions are permitted directly under every supported WKT2 derived CRS root family; DERIVEDPROJCRS is bounded to 256 and requires a quoted name, validated base projected CRS, deriving conversion, an allowed one-to-three-dimensional coordinate-system family with exactly matching axes, complete-or-absent sequential orders, ordinal-without-units or spatial all-axis-versus-one-common-unit selection, ordered usage or legacy extent metadata, at most 16 strict IDs and an optional final remark'
if (-not $evidenceNotes['STORE-002'].Contains($wktDerivedProjectedEvidenceAnchor)) {
    throw 'STORE-002 derived projected CRS evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktDerivedProjectedEvidenceAnchor,
    $wktDerivedProjectedEvidence
).Replace(
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-datum/non-dynamic/non-usage/non-conversion/non-base-crs/non-base-projected-crs/non-base-non-geodetic-crs keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-datum/non-dynamic/non-usage/non-conversion/non-base-crs/non-base-projected-crs/non-base-non-geodetic-crs/non-derived-projected-root keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktDerivedVerticalEvidenceAnchor = 'at most 16 strict IDs and an optional final remark'
$wktDerivedVerticalEvidence = 'at most 16 strict IDs and an optional final remark; VERTCRS and VERTICALCRS roots marked by a direct base vertical CRS or deriving conversion are bounded to 256 and require the complete ordered derived production with vertical one-dimensional CS, exactly one up/down axis, absent-or-one order, exactly one axis-or-common length unit and the shared bounded CRS metadata tail'
if (-not $evidenceNotes['STORE-002'].Contains($wktDerivedVerticalEvidenceAnchor)) {
    throw 'STORE-002 derived vertical CRS evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktDerivedVerticalEvidenceAnchor,
    $wktDerivedVerticalEvidence
).Replace(
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-datum/non-dynamic/non-usage/non-conversion/non-base-crs/non-base-projected-crs/non-base-non-geodetic-crs/non-derived-projected-root keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-datum/non-dynamic/non-usage/non-conversion/non-base-crs/non-base-projected-crs/non-base-non-geodetic-crs/non-derived-projected-root/non-derived-vertical-root keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktRemainingDerivedEvidenceAnchor = 'exactly one up/down axis, absent-or-one order, exactly one axis-or-common length unit and the shared bounded CRS metadata tail'
$wktRemainingDerivedEvidence = 'exactly one up/down axis, absent-or-one order, exactly one axis-or-common length unit and the shared bounded CRS metadata tail; marked engineering, parametric, temporal, geodetic and geographic roots are bounded per family to 256 and require ordered matching base, deriving conversion, family-compatible CS dimensions, exact axes, typed unit placement and the same root tail, including temporal date-time versus count/measure unit rules and geographic north-east-up angle/length composition'
if (-not $evidenceNotes['STORE-002'].Contains($wktRemainingDerivedEvidenceAnchor)) {
    throw 'STORE-002 remaining derived CRS evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktRemainingDerivedEvidenceAnchor,
    $wktRemainingDerivedEvidence
).Replace(
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-datum/non-dynamic/non-usage/non-conversion/non-base-crs/non-base-projected-crs/non-base-non-geodetic-crs/non-derived-projected-root/non-derived-vertical-root keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-datum/non-dynamic/non-usage/non-conversion/non-base-crs/non-base-projected-crs/non-base-non-geodetic-crs/non-derived-root keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktDirectNonGeodeticEvidenceAnchor = 'including temporal date-time versus count/measure unit rules and geographic north-east-up angle/length composition'
$wktDirectNonGeodeticEvidence = 'including temporal date-time versus count/measure unit rules and geographic north-east-up angle/length composition; unmarked direct vertical, engineering, parametric and temporal roots are bounded per family to 256 and require ordered matching datum or reference frame, family-compatible coordinate system, exact axes, typed units and the shared root tail, with vertical-only dynamic frame and optional geoid-model placement'
if (-not $evidenceNotes['STORE-002'].Contains($wktDirectNonGeodeticEvidenceAnchor)) {
    throw 'STORE-002 direct non-geodetic CRS evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktDirectNonGeodeticEvidenceAnchor,
    $wktDirectNonGeodeticEvidence
).Replace(
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-datum/non-dynamic/non-usage/non-conversion/non-base-crs/non-base-projected-crs/non-base-non-geodetic-crs/non-derived-root keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-datum/non-dynamic/non-usage/non-conversion/non-base-crs/non-base-projected-crs/non-base-non-geodetic-crs/non-derived-root/non-direct-non-geodetic-root keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktDirectGeodeticProjectedEvidenceAnchor = 'with vertical-only dynamic frame and optional geoid-model placement'
$wktDirectGeodeticProjectedEvidence = 'with vertical-only dynamic frame and optional geoid-model placement; unmarked direct geodetic and geographic roots plus direct projected roots are bounded per family to 256 and require ordered datum or static ensemble, optional prime meridian, family-compatible coordinate systems, exact axes and typed units, while projected roots additionally require a validated base geodetic or geographic CRS and map conversion before Cartesian two-dimensional axes'
if (-not $evidenceNotes['STORE-002'].Contains($wktDirectGeodeticProjectedEvidenceAnchor)) {
    throw 'STORE-002 direct geodetic/projected CRS evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktDirectGeodeticProjectedEvidenceAnchor,
    $wktDirectGeodeticProjectedEvidence
).Replace(
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-datum/non-dynamic/non-usage/non-conversion/non-base-crs/non-base-projected-crs/non-base-non-geodetic-crs/non-derived-root/non-direct-non-geodetic-root keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-datum/non-dynamic/non-usage/non-conversion/non-base-crs/non-base-projected-crs/non-base-non-geodetic-crs/non-derived-root/non-direct-crs-root keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktCompoundEvidenceAnchor = 'before Cartesian two-dimensional axes'
$wktCompoundEvidence = 'before Cartesian two-dimensional axes; COMPOUNDCRS is bounded to 256 elements and 16 components per root and requires a quoted name, at least two complete non-compound and non-bound single WKT2 CRSs, no case-or-structural-whitespace-equivalent repeated component, ISO 19111-compatible spatial combinations without redundant horizontal or vertical axes, parametric association only with a horizontal 2D spatial component when spatial components are present, and the shared root tail'
if (-not $evidenceNotes['STORE-002'].Contains($wktCompoundEvidenceAnchor)) {
    throw 'STORE-002 compound CRS evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktCompoundEvidenceAnchor,
    $wktCompoundEvidence
).Replace(
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-datum/non-dynamic/non-usage/non-conversion/non-base-crs/non-base-projected-crs/non-base-non-geodetic-crs/non-derived-root/non-direct-crs-root keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-datum/non-dynamic/non-usage/non-conversion/non-base-crs/non-base-projected-crs/non-base-non-geodetic-crs/non-derived-root/non-direct-crs-root/non-compound-root keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktBoundEvidenceAnchor = 'and the shared root tail'
$wktBoundEvidence = 'and the shared root tail; BOUNDCRS is the sole accepted non-name-first root and is bounded to 256 elements with ordered source and target wrappers containing exactly one complete single or compound WKT2 CRS, one abridged transformation and the shared tail; abridged transformations are bounded to 256 and require a quoted name, optional quoted version, one method, at most 256 unitless finite parameters or parameter files and the shared tail, with direct-child placement enforced; Annex F EPSG methods 1031, 1032, 1033, 1034, 9615, 9613, 1075, 9616 and 9601 require their complete unordered parameter-or-file kind, normalized name and optional matching EPSG parameter identifiers, with a positive finite abridged scale ratio'
if (-not $evidenceNotes['STORE-002'].Contains($wktBoundEvidenceAnchor)) {
    throw 'STORE-002 bound CRS evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktBoundEvidenceAnchor,
    $wktBoundEvidence
).Replace(
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-datum/non-dynamic/non-usage/non-conversion/non-base-crs/non-base-projected-crs/non-base-non-geodetic-crs/non-derived-root/non-direct-crs-root/non-compound-root keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-datum/non-dynamic/non-usage/non-conversion/non-base-crs/non-base-projected-crs/non-base-non-geodetic-crs/non-derived-root/non-direct-crs-root/non-compound-root/non-bound-root keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)
$wktLegacyVerticalLocalEvidenceAnchor = 'with direct-child placement enforced'
$wktLegacyVerticalLocalEvidence = 'with direct-child placement enforced; legacy VERT_DATUM and LOCAL_DATUM require a quoted name, finite datum type and optional single authority, while VERT_CS and LOCAL_CS are bounded per family to 256 and require a quoted name, matching datum, legacy unit, optional one name-plus-OGC-01-009-direction axis and optional final authority, with vertical axes restricted to up or down; legacy GEOGCS and GEOCCS require ordered datum, prime meridian and unit with either no axes or exactly two or three axes respectively, PROJCS requires one complete GEOGCS, projection, at most 256 ordered parameters, unit and either no axes or exactly two axes, and COMPD_CS requires exactly two complete non-compound WKT1 CRS components; when explicit axes exist GEOGCS and PROJCS require one north-or-south plus one east-or-west direction while GEOCCS requires other, east-or-west and north-or-south in sequence; WKT2-only directions and axis suffixes are rejected in WKT1; all four root families are independently bounded to 256 and permit at most one final authority'
if (-not $evidenceNotes['STORE-002'].Contains($wktLegacyVerticalLocalEvidenceAnchor)) {
    throw 'STORE-002 legacy vertical/local CRS evidence anchor is missing'
}
$evidenceNotes['STORE-002'] = $evidenceNotes['STORE-002'].Replace(
    $wktLegacyVerticalLocalEvidenceAnchor,
    $wktLegacyVerticalLocalEvidence
).Replace(
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-datum/non-dynamic/non-usage/non-conversion/non-base-crs/non-base-projected-crs/non-base-non-geodetic-crs/non-derived-root/non-direct-crs-root/non-compound-root/non-bound-root keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile',
    'remaining non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter/non-datum/non-dynamic/non-usage/non-conversion/non-base-crs/non-base-projected-crs/non-base-non-geodetic-crs/non-derived-root/non-direct-crs-root/non-compound-root/non-bound-root/non-legacy-crs-root keyword-specific WKT terminal domains and productions plus custom/undefined SRS transformation beyond the verified EPSG alias profile'
)

$moduleGroups = @(
    @{ Name = 'core'; Pom = 'pom.xml'; Prefix = 'MOD-CORE'; Priority = 'P1'; Profile = 'core' },
    @{ Name = 'extension'; Pom = 'extension/pom.xml'; Prefix = 'MOD-EXT'; Priority = 'P2'; Profile = 'extension' },
    @{ Name = 'community'; Pom = 'community/pom.xml'; Prefix = 'MOD-COM'; Priority = 'P3'; Profile = 'future' }
)
$moduleRustCrates = @{
    'gwc' = 'wmts;tile-cache'; 'gwc-rest' = 'wmts;rest-api'; 'main' = 'server;catalog;config'
    'ows' = 'ogc-common'; 'platform' = 'catalog;config'; 'release' = 'server'
    'rest' = 'rest-api'; 'restconfig' = 'rest-api'; 'restconfig-wcs' = 'rest-api;wcs'
    'restconfig-wfs' = 'rest-api;wfs'; 'restconfig-wms' = 'rest-api;wms'
    'restconfig-wmts' = 'rest-api;wmts'; 'security' = 'security'; 'wcs' = 'wcs'
    'wcs2_0' = 'wcs'; 'wfs-core' = 'wfs'; 'wfs1_x' = 'wfs'; 'wfs2_x' = 'wfs'
    'wms-core' = 'wms;render;style'; 'wms-gml' = 'wms'; 'wms1_1' = 'wms'; 'wms1_3' = 'wms'
    'community' = 'unassigned'; 'extension' = 'plugin-api'; 'theme' = 'unassigned'; 'web' = 'unassigned'
}
foreach ($group in $moduleGroups) {
    $pomPath = Join-Path $src $group.Pom
    if (-not (Test-Path -LiteralPath $pomPath)) { continue }
    [xml]$pom = Get-Content -LiteralPath $pomPath -Raw
    $modules = @($pom.SelectNodes("//*[local-name()='module']") | ForEach-Object { $_.InnerText.Trim() } | Where-Object { $_ } | Sort-Object -Unique)
    $index = 1
    foreach ($module in $modules) {
        $id = '{0}-{1:D3}' -f $group.Prefix, $index
        $evidence = 'src/{0}' -f ($(if ($group.Name -eq 'core') { $module } else { "$($group.Name)/$module" }))
        $profile = $group.Profile
        if ($group.Name -eq 'core' -and $module -eq 'community') { $profile = 'future' }
        if ($group.Name -eq 'core' -and $module -eq 'extension') { $profile = 'extension' }
        if ($group.Name -eq 'core' -and $module -in @('theme', 'web')) { $profile = 'future' }
        $rustCrate = if ($moduleRustCrates.ContainsKey($module)) { $moduleRustCrates[$module] } else { 'unassigned' }
        if ($rustCrate -cne 'unassigned') {
            $rustCrate = (($rustCrate -split ';') | ForEach-Object { "tastegeo-$_" }) -join ';'
        }
        $feature = New-Feature $id "$($group.Name) module: $module" 'Module' $evidence 'internal/module' 'module configuration' 'module capabilities' 'GeoServer platform' $group.Priority $rustCrate 'inventory,build; analyzed as an aggregate module boundary and mapped to explicit feature contracts; module discovery does not imply full compatibility' $profile
        $feature.status = 'analyzed'
        $feature.compatibility = 'partial'
        $features.Add($feature)
        $index++
    }
}

$restRoots = @('rest','restconfig','restconfig-wms','restconfig-wfs','restconfig-wcs','restconfig-wmts')
$controllers = foreach ($module in $restRoots) {
    $root = Join-Path $src "$module\src\main\java"
    if (-not (Test-Path -LiteralPath $root)) { continue }
    Get-ChildItem -LiteralPath $root -Recurse -Filter '*Controller.java' | ForEach-Object {
        [pscustomobject]@{ Module = $module; File = $_ }
    }
}
$index = 1
foreach ($controller in @($controllers | Sort-Object { $_.File.FullName })) {
    $relative = [IO.Path]::GetRelativePath($source, $controller.File.FullName).Replace('\','/')
    $id = 'REST-DISC-{0:D3}' -f $index
    $feature = New-Feature $id $controller.File.BaseName 'REST controller' $relative 'GeoServer REST' 'HTTP JSON/XML' 'HTTP response' 'catalog,config,security' 'P1' 'rest-api' 'contract,differential,security; analyzed and mapped to REST-001 aggregate support, with unsupported controller-specific behavior retained as partial' 'core'
    $feature.status = 'analyzed'
    $feature.compatibility = 'partial'
    $features.Add($feature)
    $index++
}

foreach ($feature in $features) {
    if ($evidenceState.ContainsKey($feature.feature_id)) {
        $feature.status = $evidenceState[$feature.feature_id].Status
        $feature.compatibility = $evidenceState[$feature.feature_id].Compatibility
    }
    if ($evidenceNotes.ContainsKey($feature.feature_id)) {
        $feature.test_method = "$($feature.test_method); $($evidenceNotes[$feature.feature_id])"
    }
}

New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null
$inventoryPath = Join-Path $OutputDirectory 'feature-inventory.csv'
$features | Sort-Object feature_id | Export-Csv -LiteralPath $inventoryPath -NoTypeInformation -Encoding utf8

$counts = $features | Group-Object category | Sort-Object Name
$profileCounts = $features | Group-Object profile | Sort-Object Name
$matrix = [Collections.Generic.List[string]]::new()
$matrix.Add('# GeoServer 호환성 기능 매트릭스')
$matrix.Add('')
$matrix.Add('이 문서는 `tools/generate-feature-inventory.ps1`로 생성된다. 수동 편집하지 않는다.')
$matrix.Add('')
$matrix.Add('## 요약')
$matrix.Add('')
$matrix.Add("- 전체 기능/발견 항목: $($features.Count)")
foreach ($group in $profileCounts) { $matrix.Add(('- 프로파일 `{0}`: {1}' -f $group.Name, $group.Count)) }
$matrix.Add('')
$matrix.Add('| 범주 | 항목 수 |')
$matrix.Add('|---|---:|')
foreach ($group in $counts) { $matrix.Add("| $($group.Name) | $($group.Count) |") }
$matrix.Add('')
$matrix.Add('## 핵심 계약 기능')
$matrix.Add('')
$matrix.Add('| ID | 기능 | 우선순위 | Rust crate | 상태 | 호환 수준 |')
$matrix.Add('|---|---|---|---|---|---|')
foreach ($feature in $features | Where-Object { $_.feature_id -notlike 'MOD-*' -and $_.feature_id -notlike 'REST-DISC-*' } | Sort-Object feature_id) {
    $status = switch ($feature.status) { 'verified' { '검증' } 'analyzed' { '분석' } default { '미분석' } }
    $compatibility = switch ($feature.compatibility) { 'partial' { '부분 지원' } 'unsupported' { '미지원' } default { '미분류' } }
    $matrix.Add("| $($feature.feature_id) | $($feature.name) | $($feature.priority) | $($feature.rust_crate) | $status | $compatibility |")
}
$matrix.Add('')
$matrix.Add('## 해석 규칙')
$matrix.Add('')
$matrix.Add('- `core`: 첫 릴리스 핵심 필수 프로파일의 분석 대상')
$matrix.Add('- `extension`: 공식 확장 모듈이며 핵심 의존성이 있는 경우 우선순위를 재평가')
$matrix.Add('- `future`: community 모듈로 첫 릴리스 완료 조건에서 제외하되 누락 없이 추적')
$matrix.Add('- 자동 발견 행은 구현 완료를 의미하지 않으며 계약 단계에서 기능 단위로 분해')
$matrix.Add('- 전체 제품 완료에는 extension 및 future/community도 포함한다. 첫 릴리스 프로파일과 전체 완료는 구분한다.')
$matrix.Add('- 현재 소스 기준 전체 격차·실행 순서는 product-roadmap.md 및 product-roadmap.json을 사용한다. 과거 verified 문구는 현재 후보의 검증 증명이 아니다.')
$matrix | Set-Content -LiteralPath (Join-Path $OutputDirectory 'feature-matrix.md') -Encoding utf8

Write-Output "FEATURE_COUNT=$($features.Count)"
Write-Output "REST_CONTROLLER_COUNT=$(@($controllers).Count)"
Write-Output "CORE_UNANALYZED_COUNT=$(@($features | Where-Object { $_.profile -eq 'core' -and $_.status -eq 'unanalyzed' }).Count)"
Write-Output "CORE_UNCLASSIFIED_COUNT=$(@($features | Where-Object { $_.profile -eq 'core' -and $_.compatibility -eq 'unclassified' }).Count)"
Write-Output "INVENTORY_WRITTEN=True"
