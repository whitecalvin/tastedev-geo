# 검증 원문 바이트 보존

공백 검사에 걸린 과거 검증 원문 93개를 `original-evidence.zip`에 원본 그대로 보존했습니다. 원래 작업 디렉터리의 파일도 수정·삭제하지 않았습니다. 개별 텍스트 대신 압축 원문과 SHA256·크기 manifest를 추적합니다. 기존 receipt·로그·당시 판정은 다시 쓰지 않습니다.

새 checkout에서 원래 경로가 필요하면 제품 루트에서 다음을 실행합니다.

```powershell
python -B resources/verification/evidence-byte-preservation-20261031/restore.py --restore
```

기본 실행은 압축 파일과 모든 항목의 해시만 검증하고 파일을 쓰지 않습니다. 복원은 없는 파일만 생성하며, 기존 파일의 해시가 다르면 덮어쓰지 않고 중단합니다. 압축 해제나 검증은 제품 실행·빌드·설치를 수행하지 않습니다.
