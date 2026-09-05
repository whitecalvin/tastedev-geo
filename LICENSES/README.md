# 라이선스 인벤토리

이 디렉터리는 GeoServer-Rust 배포물의 라이선스 증거를 추적한다. 이 문서는 법률 자문이 아닌 기술적 컴플라이언스 초안이다.

## 현재 확인된 기준 자료

| 출처/자산 | 저장소 근거 | 분류 | 처리 원칙 |
|---|---|---|---|
| GeoServer 소스 | `geoserver/geoserver/LICENSE.md`, `src/pom.xml` | GPL v2 이상 및 명시된 라이브러리 결합 예외 | Java 코드를 복사·번역하지 않고 외부 동작을 독립 구현한다. 직접 재사용 시 별도 검토한다. |
| GeoServer 고지 묶음 | `geoserver/geoserver/licenses/NOTICE.md` | 다중 저작권·고지 의무 | 재사용한 자산에 해당하는 고지를 추적하고 배포물에 포함한다. |
| GeoTools/JTS 등 Java 의존성 | GeoServer notice와 Maven 모델 | LGPL 또는 개별 라이선스 | Rust 배포물에 실제 포함되는지 SBOM 기준으로 다시 판정한다. |
| OGC/W3C 문서·스키마 | `licenses/OGC.md`, `licenses/W3C.md` | 문서/소프트웨어 고지 및 상표 제한 | 규격 동작은 참고 가능하나 텍스트·스키마 복사 시 출처와 변경 고지를 보존한다. |
| EPSG 자료 | `licenses/EPSG.md` | 데이터 사용 조건 | CRS 데이터베이스 선택 시 재배포 조건을 별도 검토한다. |
| 샘플 스타일·색상·이미지 | `LICENSE.md`, `COLORBREWER.md`, 기타 개별 고지 | 자산별 상이 | 출처가 확인된 최소 fixture만 사용하고 고지와 provenance를 기록한다. |
| 향후 Rust crate | 아직 없음 | 미분류 | `Cargo.lock`과 SBOM 생성 후 SPDX 식별자, 링크 방식, 배포 의무를 검사한다. |

## 기준 소스가 보유한 라이선스 자료

기준 소스에는 GPL, LGPL, Apache 1.1/2.0, EPL 1.0, MPL 2.0, PostgreSQL, HSQL, netCDF, OGC, W3C, EPSG, IBM IPLA, Oracle FUTC, Creative Commons Attribution 및 개별 자산 고지가 있다. 파일의 존재만으로 Rust 배포물에 해당 라이선스가 적용된다고 판단하지 않으며 실제 재사용·의존 관계로 연결한다.

## 미확정 항목

- Rust 프로젝트 자체 라이선스와 배포 정책
- 선택할 Rust crate 및 네이티브/FFI 라이브러리
- GeoServer 테스트 fixture, XML schema, 아이콘 및 폰트의 개별 재사용 범위
- `data_dir`에서 가져온 사용자 콘텐츠의 권리와 재배포 가능성
- 제품명과 UI에서 GeoServer 상표를 사용하는 방식

각 미확정 항목은 의존성 또는 자산이 도입되는 변경에서 릴리스 차단 여부를 다시 판정한다.
