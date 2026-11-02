from pathlib import Path
import json,os,subprocess,sys,time
R=Path.cwd();E=Path(__file__).resolve().parent;env=dict(os.environ,PYTHONUTF8='1')
end=time.monotonic()+5400
while not (E/'release-gate.json').exists():
 assert time.monotonic()<end,'native gates deadline'
 for m in ['debug','clippy']:
  if (E/(m+'-gate.json')).exists():
   code=json.loads((E/(m+'-gate.json')).read_text())['exit']
   if m=='debug' and code==101 and (E/'debug-resume-progress.json').exists():assert all(x['exit']==0 for x in json.loads((E/'debug-resume-progress.json').read_text()))
   else:assert code==0,m
 time.sleep(2)
for command in [[sys.executable,'-B',str(E/'qualify-current.py')],[sys.executable,'-B','tools/product_roadmap.py','--source','D:/works/projects/GXSOFT/TASTEGEO/sources/v1.0/tastegeo-server/geoserver/geoserver'],[sys.executable,'-B',str(E/'finalize-docs.py')],[sys.executable,'-B',str(E/'cleanup-owned-tmp.py')],[sys.executable,'-B',str(E/'audit-current.py')]]:
 p=subprocess.run(command,env=env);assert p.returncode==0,command[2]
tasks=R.parents[2]/'agents/dev-01/TASKS.md';text=tasks.read_text(encoding='utf-8');title='## TASTEGEO Native0.2.33 공통 계약 재검증 — 2026-11-02';assert title not in text
idx=json.loads((E/'documentation-index.json').read_text());s=json.loads((E/'summary.json').read_text())
entry=f'''\n\n{title}

SCOPED_REFERENCE3_COMMON_REVALIDATED. HEAD{s['baselineCommit'][:8]}/0.2.33 Native5053c9943ddc 기존 컴파일 영수증·소스·SHA 확인후 개발용 복사본 재사용. 다른세션 버전/출시변경·운영데이터 보존. 고정3.x 소스43aad8a/WARfbf8bbc9·297JAR·런처 불변. 실제행렬627=597동일/기존차이30·이전판정변화0·XML안전9, 공통168/설정117+6/가시성126+6/워크스페이스282/레거시6 PASS. 버전변경입력으로 GP/Server Debug412/Release412(각9 ignored)·엄격Clippy 새검증, 불변 WFS/OWS134 의존폐쇄·잠금그래프/도구증명으로 재사용. artifacts/build의 독립 Admin0.2.33 소스복사본에서380테스트/린트/webpack production개발빌드·HTTP63/Chromium응답주입3 PASS, 빌드ID{s['adminBuildId']}. 누락된oracle/Turbopack junction/검증래퍼 실패원본 보존·실패게이트만재개·부모종료된소유 Native1개 경로확인후종료. 신규제품결함/제품코드변경0, 기존출시원고 유지. 정본 sources/v1.0/tastedev-geo/resources/verification/reference3-primary-schema-current-20261102/{{RESULT.ko.md,summary.json,checkpoint.json,final-audit.json,temporary-cleanup.json}}. 현재공통13 제한바인딩·상태4문서/생성표 갱신, 다음 {idx['next']}; PostGIS/전체UI/확장/community/공식QA·전체완료 별도. 패키지·설치·운영배포·버전태그·커푸 없음.
'''
tasks.write_text(text.rstrip()+entry,encoding='utf-8',newline='\n')
print('FINAL_CURRENT_REFERENCE3_DEV_VERIFIED',flush=True)
