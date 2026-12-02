# Third-Party Notices (Draft)

이 파일은 GeoServer-Rust에 실제 포함되거나 배포되는 제3자 코드와 자산의 고지를 수집하기 위한 초안이다. Phase 7의 전체 전이 의존성 판정 전까지 완성된 배포 고지로 사용해서는 안 된다.

## Reference implementation

GeoServer는 동작 호환성의 기준 구현으로만 사용한다. 기준 소스는 GPL v2 이상과 저장소에 명시된 결합 예외에 따라 배포된다. GeoServer 소스, 테스트, 문서 또는 자산을 Rust 배포물에 직접 포함하는 경우 해당 원문 고지와 의무를 이 파일 및 `LICENSES/`에 연결해야 한다.

## Included components

현재 렌더링 경로에서 직접 사용하는 구성요소는 다음과 같다. 전체 전이 의존성 고지는 Phase 7에서 `Cargo.lock`과 배포 산출물을 기준으로 생성한다.

- `font8x8` 0.3.1 — MIT; 결정적 core-profile bitmap glyph 데이터와 조회 코드
- `jpeg-encoder` 0.6.1 — `(MIT OR Apache-2.0) AND IJG`; JPEG 인코딩
- `png` 0.17.16 — MIT OR Apache-2.0; PNG 인코딩
- `tiff` 0.11.3 — MIT; bounded GeoTIFF/로컬 COG 디코딩
- `yaml-rust2` 0.11.1 — MIT OR Apache-2.0; GeoServer YSLD 스타일 읽기(의존: `hashlink` 0.11.1, `arraydeque` 0.5.1 — MIT OR Apache-2.0)
- `parquet` 60.0.0 — Apache-2.0; GeoParquet 읽기 · 쓰기(압축: `snap` BSD-3-Clause, `lz4_flex` MIT, `zstd` MIT, `flate2` MIT OR Apache-2.0)
- `reqwest` 0.13.4 — MIT OR Apache-2.0; allowlisted HTTPS COG byte-range 전송과 rustls TLS

## Release requirements

릴리스 전에 다음을 자동 또는 수동으로 검증한다.

- `Cargo.lock` 기반 직접·전이 의존성 목록과 SPDX 식별자
- 라이선스 텍스트 또는 NOTICE 포함 의무
- 정적 링크, 동적 링크, FFI 및 데이터 번들링 영향
- 폰트, 아이콘, 스타일, 테스트 데이터와 스키마 provenance
- 미승인·미식별·비호환 라이선스가 없는지 여부
- SBOM과 실제 OCI/바이너리 내용의 일치

완료되지 않은 항목은 릴리스 준비 문서에서 차단 항목으로 유지한다.
