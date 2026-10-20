# 검증 재현

business-complete.mjs는 대화상자 대기를 수정한 전체 재현 하네스입니다. 제품 루트에서 다음처럼 실행합니다. 격리 Native6980/Admin3350 포트가 비어 있어야 하며 기존 .runtime/workspace-drafts-final-20261020 production 빌드와 검증된 target/release/tastegeo-server.exe가 필요합니다. 원본/산출물 해시는 checkpoint와 입력 manifest에 있습니다.

```powershell
node --import ./apps/admin/node_modules/tsx/dist/loader.mjs resources/guides/workspace-drafts-20261020/business-complete.mjs actual-new
```

새 실행 자료는 추적용 guides가 아닌 resources/verification/workspace-drafts-20261020/actual-new에 남습니다. 이미 존재하는 실행 폴더는 덮어쓰지 않으므로 새 이름을 사용합니다. 이 전체 통합 하네스는 구문 검사만 추가했으며 실제 합격 근거는 동일 본문의 actual-3 통과12개와 수정된 대화상자 대기를 사용한 actual-4 나머지6개, actual-5 화면 근거입니다. 앞서 통과한 업무 검사를 합본 검증이라는 이유로 반복하지 않았습니다.
