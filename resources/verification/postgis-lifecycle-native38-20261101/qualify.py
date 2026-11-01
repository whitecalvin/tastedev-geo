"""Bind only current Native38 lifecycle behavior and verified reusable gates."""
from pathlib import Path
import ast,hashlib,json,re,subprocess,zipfile
R=Path.cwd();E=Path(__file__).resolve().parent;Q=R/'resources/verification/reference3-raster-current-20261101'
def read(p):return json.loads(p.read_text(encoding='utf-8'))
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def rel(p):return p.relative_to(R).as_posix()
def save(p,x):p.write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
a=read(E/'artifact.json');assert sha(R/a['path'])==a['sha256'];assert all(sha(R/n)==h for n,h in a['source'].items())
reuse=read(E/'preservation-reuse.json')
for group in ['adminInputs','adminOutputs','historicalCanonicalFiles']:
 for n,h in reuse[group].items():assert sha(R/n)==h,(group,n)
assert sha(R/'docs/releases/next.md')==reuse['releaseNotesUnchangedSha256']
common=read(Q/'a-reference3-revalidation-receipt.json')
for group in ['inputs','outputs']:
 for n,h in common[group].items():assert sha(R/n)==h,('current common reuse',n)
lint=read(E/'lint-reuse.json')
for group in ['inputs','logs']:
 for n,h in lint[group].items():assert sha(R/n)==h,n
java=read(E/'java-probe-binding.json');assert sha(R/java['classPath'])==java['classSha256'];assert sha(E/'LifeProbe.java')==java['sourceSha256'];assert sha(R/java['jdbcPath'])==java['jdbcSha256']
gates=read(E/'native-gates-final.json');assert len(gates)==4 and all(x['exit']==0 for x in gates)
counts={}
for mode in ['debug','release']:
 counts[mode]={}
 for prefix in ['components','lifecycle']:
  p=E/(prefix+'-'+mode+'.log');text=p.read_text(encoding='utf-8',errors='strict');counts[mode][prefix]=sum(map(int,re.findall(r'test result: ok\. (\d+) passed',text)))
 assert counts[mode]=={'components':34,'lifecycle':2},counts
http=read(E/'candidate-http-results.json');tls=read(E/'tls-results.json');nh=read(E/'tls-http-results.json');rh=read(E/'reference-tls-http-results.json');deadline=read(E/'reference-timeouts.json')
assert len(http['cases'])==14 and len(tls['cases'])==8 and len(nh['cases'])==5 and len(rh['cases'])==6 and len(deadline['cases'])==2
assert all(x['dataUnchanged'] for x in [http,tls,nh,rh]);assert not http['oldMetadataDefectObserved'];assert http['nativeSha256']==a['sha256']==nh['nativeSha256']
for phase in ['before','restarted']:
 rows=[c for c in http['cases'] if c['phase']==phase and c['operation']=='GetFeature'];assert len(rows)==2 and rows[0]['features']==rows[1]['features']
assert all(c['success'] for c in http['cases'] if c['operation']=='DescribeFeatureType')
assert all(not c['success'] for c in http['cases'] if c['phase']=='down' and c['operation']=='GetFeature')
assert next(x for x in http['disconnects'] if x['product']=='native')['cancelledBeforeLockRelease']
for c in tls['cases']:
 assert c['nativePassed'] and c['referenceJdbc']['connected']==c['nativeExpectedConnected']
 if c['nativeExpectedConnected']:assert c['referenceJdbc']['cancelState']=='57014' and c['referenceJdbc']['followup']
for c in deadline['cases']:assert not c['connected'] and c['elapsedMs']>=750 and c['processMs']<4000
for c in rh['cases']:
 if c['success']:assert c['nativeFeaturesEqual']
 else:assert c['actualTlsFailure']
for name,key in [('candidate-shutdown.json','ownedNativeExited'),('tls-http-shutdown.json','ownedNativeExited'),('owned-shutdown.json','ownedPostgisStopped'),('reference-live-shutdown.json','ownedReferenceExited'),('reference-tls-live-shutdown.json','ownedReferenceExited')]:assert read(E/name)[key]
before=read(E/'fixture-before.json');after=read(E/'fixture-after.json');assert before['rowSha256']==after['rowSha256'];assert after['dataUnchanged']
for flag in ['rolsuper','rolcreatedb','rolcreaterole','rolbypassrls']:assert not before['ordinaryRole'][flag]
diagnostic=(E/'reference-tls/server.log').read_text(encoding='utf-8',errors='replace')
causes=[line.rstrip() for line in diagnostic.splitlines() if 'Caused by:' in line and any(x in line.lower() for x in ['pkix','hostnameverifier','sslhandshakeexception','certificateexception'])]
assert causes
(E/'reference-tls-causes.txt').write_text('\n'.join(causes)+'\n',encoding='utf-8')
summary={'status':'SCOPED_POSTGIS_LIFECYCLE_CURRENT_REVALIDATED','findingId':'A-POSTGIS-CONNECTION-LIFECYCLE','baselineCommit':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),'version':'0.2.32','nativeSha256':a['sha256'],'reference':read(E/'input-audit.json'),'freshNativeTests':counts,'tlsNativeJdbcPairs':8,'jdbcSilentDeadlines':2,'actualHttpChecks':25,'httpBreakdown':{'dbStopRestartDisconnect':14,'nativeTls':5,'referenceTls':6},'disconnects':http['disconnects'],'reusedNativeCommonDebug':436,'reusedNativeCommonRelease':436,'reusedNativeCommonIgnoredEach':8,'freshComponentIgnoredEach':17,'unrunDirectDbEditDiscoveryEach':14,'tlsPositiveJdbcLoginTimeout':5,'silentJdbcLoginTimeout':1,'nativeTlsConnectTimeout':2,'harnessResume':'resume-correction.json','adminTestsReused':380,'adminBuildId':reuse['adminBuildId'],'postgisLintFormatReused':True,'oldWholeLifecycleReceiptReused':False,'sourceChanged':False,'newProductDefectsObserved':0,'dataUnchanged':True,'allOwnedProcessesStopped':True,'historicalCanonicalFilesPreserved':len(reuse['historicalCanonicalFiles']),'referenceDifferences':['GeoTools Connection timeout is pool wait; Native uses bounded whole connection/initialization.','Native cancels disconnected blocked SQL before lock release; reference outcome and time recorded separately.','DB outage HTTP status/XML error differences remain.','Native require verifies CA+hostname; compared to JDBC VERIFY_FULL, not JDBC require.','GeoServer reload explicitly clears pools; Native reads process-local CA for new connections.'],'excluded':['Connection pool sizing/equivalence','DDL automatic rediscovery','Current-candidate WFS write/recovery profiles and full UI acceptance','Full JSON/XML/media error equivalence','Whole product and official QA'],'packageInstallDeployment':False}
save(E/'summary.json',summary)
save(E/'reuse-binding.json',{'currentCommonReceipt':{'path':rel(Q/'a-reference3-revalidation-receipt.json'),'sha256':sha(Q/'a-reference3-revalidation-receipt.json')},'postgisLint':lint,'nativeArtifact':a,'adminBuildId':reuse['adminBuildId'],'policy':'Current source/log/output hashes verified. No old whole-candidate lifecycle, PG50/50 or WFS-write qualification inferred.'})
next_unit=next(x['id'] for x in read(R/'docs/compatibility/product-roadmap.json')['backlog'] if x['executable'] and x['id']!=summary['findingId'])
paragraphs=[
'## Native38 PostGIS 연결 생명주기 재검증 — 2026-11-01',
'**SCOPED_POSTGIS_LIFECYCLE_CURRENT_REVALIDATED · A-POSTGIS-CONNECTION-LIFECYCLE**. 기준 커밋82d685e/0.2.32의 Native38a1ac1c와 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9를 검증했습니다. 원본 트리·297 JAR·런처15입력/클래스와 Native 입력·산출물 해시를 확인했고 새 루프백 PostGIS와 두 GeoServer 사본만 사용했습니다. 기존/운영 DB·원본 샘플·OS 신뢰 저장소는 변경하지 않았습니다.',
'전송/저장소 구성 요소34건과 연결 획득 취소·메타데이터 세션 단절2건이 Debug/Release 각각36건 통과했습니다. 별도로 Native/고정 JDBC TLS8쌍, JDBC 무응답 인증/TLS 제한 시간2조건과 실제 HTTP25건(DB 중단·재시작·연결 종료14,Native TLS5,GeoServer TLS6)이 통과했습니다. 정상 재조회 값이 일치했고 신뢰/호스트 거부·인증서 교체·잘못된 CA 후 같은 프로세스 복구와 전후 행 해시 동일성을 확인했습니다. Native의 연결 종료 취소와 GeoServer 관찰 결과·소요 시간을 별도로 기록했습니다.',
'TLS 양성 JDBC 대조의2초 로그인 예산에서08001/2265ms 실패를 보존했습니다. 진단 대조는2초/5초 모두 성공했고 양성 대조 예산만5초로 조정해 TLS 실패 단계부터 재개했습니다. 이를 제품 결함이나 TLS 거부 성공으로 계산하지 않았고 Native2초·무응답 JDBC1초 제한과 통과한 검증은 유지했습니다.',
'새 제품 결함/회귀가 없어 실행 소스와25언어 사용자 변경 사항 원고는 유지했습니다. 변경 없는 Native 공통436/436·Clippy·Format·Release 실행파일과 Admin380/린트/빌드를 실제 해시로 재사용했습니다. PostGIS Clippy/Format은 변경 없는 지역 의존성 입력과 원본 로그 해시로 재사용했습니다. GeoTIFF2파일 변경은 이 의존성 범위 밖입니다. 기존 PostGIS50/50이나 쓰기/잠금/복구 전체를 이번36/36과 합쳐 현재 합격으로 승계하지 않습니다.',
f'과거 정본{len(reuse["historicalCanonicalFiles"])}개·원본/샘플242·초안/복구 키·캐시·이전 실행파일을 보존했습니다. 소유 Native·두 GeoServer·PostGIS를 종료했고 근거를 새 receipt에 연결했습니다. GeoTools 풀 대기와 Native 전체 연결 제한, JDBC require와 Native 검증 TLS, DB 오류 상태/XML, 풀 reload와 새 연결 CA 적용 방식의 차이는 유지합니다. 풀 동등성·DDL 자동 재발견·전체 WFS 쓰기/복구/UI·확장/community·전체 제품/공식 QA는 미완료입니다. 다음 실행 단위는 **{next_unit}**입니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.',
'근거: resources/verification/postgis-lifecycle-native38-20261101/{RESULT.ko.md,summary.json,native-gates-final.json,candidate-http-results.json,tls-results.json,reference-timeouts.json,checkpoint.json}.'
]
body='\n\n'.join(paragraphs)+'\n\n'
(E/'RESULT.ko.md').write_text('# Native38 PostGIS 생명주기 재검증 결과\n\n'+body+'## 재현과 범위\n\nsetup.py는 새로운 검증 전용 cluster와 CA:false localhost 서버 인증서를 생성합니다. 매 DB 중지/재시작·인증서 변경 전 data_directory/소유 marker를 확인합니다. native-gates.py,reference-timeouts.py,http-lifecycle.py,tls-probes.py,tls-http.py,reference-tls-http.py를 구분해 실행했습니다. 연결 실패는 인증서 원인/hostname 전후 정상 대조와 실제 servlet TLS 진단으로 확인했으며 단순 설정 실패를 TLS 거부로 계산하지 않았습니다. JDBC 보조 프로브는 이전 소스-클래스 해시 연결이 없어 해당 보조 코드만 새로 컴파일하고 java-probe-binding.json에 연결했습니다. Native Release 실행파일은 재빌드하지 않았습니다.\n\n원시 로그·응답·스크립트 원문은 raw-evidence.zip, 정규화본 연결은 raw-evidence-manifest.json에 보존합니다. private DB·키·CA 파일·사용자/연결 상태·서버 로그 폴더는 공개 archive에 포함하지 않습니다. 소유 PG 설정 변경은 새 cluster에만 적용하고 서버 인증서를 원래 검증 인증서로 복원했습니다. 새 제품 소스 변경이 없어 릴리스 노트에 별도 항목을 만들지 않았습니다.\n',encoding='utf-8',newline='\n')
paths=['IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md','docs/PRODUCT_COMPLETION_PLAN.md']
for name in paths:
 p=R/name;p.write_text(body+p.read_text(encoding='utf-8'),encoding='utf-8',newline='\n')
save(E/'documentation-index.json',{'documents':{n:sha(R/n) for n in paths},'next':next_unit,'userFacingSourceChange':False,'releaseNotesChanged':False,'reason':'No new product runtime defect/source change; existing 25-language notes preserved.'})
bootstrap=read(E/'bootstrap-manifest.json')
bootstrap['finalScripts']={p.name:sha(p) for p in E.iterdir() if p.suffix in ['.py','.java']};save(E/'bootstrap-manifest.json',bootstrap)
for p in E.glob('*.py'):ast.parse(p.read_text(encoding='utf-8'),filename=p.name)
top=[p for p in E.iterdir() if p.is_file() and p.name not in ['checkpoint.json','raw-evidence.zip','raw-evidence-manifest.json','final-audit.json']];raw={p.name:sha(p) for p in top}
with zipfile.ZipFile(E/'raw-evidence.zip','w',zipfile.ZIP_DEFLATED) as z:
 for p in top:z.write(p,p.name)
normal={}
for p in top:
 if p.suffix=='.bin':continue
 text=p.read_text(encoding='utf-8');text='\n'.join(re.sub(r'^ +\t','    ',line.rstrip(' \t')) for line in text.splitlines()).rstrip('\n')+'\n' if text.strip() else '';p.write_text(text,encoding='utf-8',newline='\n');normal[p.name]={'rawSha256':raw[p.name],'reviewSha256':sha(p)}
save(E/'raw-evidence-manifest.json',{'archiveSha256':sha(E/'raw-evidence.zip'),'entries':raw,'normalization':normal,'scope':'Public top-level proof only; all runtime/auth/cert/key/DB directories excluded.'})
scope=read(R/'docs/compatibility/product-scope.json');finding=next(f for f in scope['findings'] if f['id']==summary['findingId']);prior=R/finding['receipt'];receipt=E/'a-postgis-connection-lifecycle-receipt.json';inputs=common['inputs'];inputs.update({n:h for n,h in lint['inputs'].items()})
outputs={rel(p):sha(p) for p in E.iterdir() if p.is_file() and p.name not in ['checkpoint.json','final-audit.json']};outputs[a['path']]=a['sha256'];outputs[java['classPath']]=java['classSha256']
names={'live-http','admin-tests','admin-lint','admin-production-build',*finding.get('requiredGates',[])}
save(receipt,{'schemaVersion':1,'findingId':finding['id'],'baseline':summary['baselineCommit'],'reference':{k:scope['reference'][k] for k in ['version','commit']}|{'binding':rel(E/'input-audit.json'),'bindingSha256':sha(E/'input-audit.json'),'runtimeRevision':summary['reference']['runtimeRevision']},'inputs':inputs,'outputs':outputs,'gates':[{'name':n,'exit':0,'evidence':'summary.json; native-gates-final.json; candidate-http-results.json; tls-results.json; reuse-binding.json','scope':'Fresh current Native38 lifecycle36/36, TLS8, JDBC silent2, HTTP25; exact unchanged common/Admin/lint/Release executable reused. No PG50/50, whole write/UI or pool equivalence claim.'} for n in sorted(names)],'scope':summary,'historicalReceipt':{'path':rel(prior),'sha256':sha(prior),'policy':'Historical original retained; current limited lifecycle result only.'}})
finding['receipt']=rel(receipt);finding['qualificationScope']='Current Native38 fresh lifecycle36 Debug/36 Release, TLS8 pairs, JDBC silent2 and actual HTTP25. Common/Admin/lint/Release artifact unchanged and hash-reused; pool/error policy differences explicit.';scope['candidateBaselineCommit']=summary['baselineCommit'];save(R/'docs/compatibility/product-scope.json',scope)
save(E/'checkpoint.json',{'status':summary['status'],'finding':finding['id'],'baseline':summary['baselineCommit'],'nativeSha256':a['sha256'],'next':next_unit,'allOwnedProcessesStopped':True,'overallComplete':False,'packageInstallDeployment':False})
print(json.dumps({'freshNativeTests':counts,'tlsPairs':8,'jdbcSilent':2,'http':25,'newProductDefects':0,'nextExpected':next_unit}))
