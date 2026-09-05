# ADR 0068: WFS 2.0 root and service identification contract

## 상태

승인 — core profile implemented and live-captured

## 결정

- WFS 2.0 Capabilities root는 prefixed WFS namespace와 함께 WFS 2.0 default namespace를 선언한다.
- XSI namespace와 공식 OGC WFS 2.0 schema location을 발행한다. candidate 자체에 존재하지 않는 schema endpoint를 광고하지 않는다.
- ServiceIdentification은 기존 bounded title/abstract 및 negotiated version 뒤에 `Fees=NONE`, `AccessConstraints=NONE`을 발행한다.
- provider/contact/keywords, updateSequence와 실행하지 않는 Transaction/LockFeature operation은 근거 없이 생성하거나 광고하지 않는다.

## 검증

captured reference core marker와 단위 회귀에서 default WFS namespace, XSI/schemaLocation, Fees와 AccessConstraints를 동시에 검증한다. current data_dir loopback live capture에서도 네 marker가 모두 확인됐다.

## 제한

전체 body는 비활성/미발견 vector store로 인한 FeatureTypeList 차이, provider/contact/keywords, operation parameter/constraint 및 production WFS-T capability 차이 때문에 아직 일치하지 않는다. WFS-001은 부분 지원을 유지한다.
