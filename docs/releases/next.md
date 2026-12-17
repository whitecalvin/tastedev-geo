# 다음 판에서 달라진 것

<!-- 출시 도구가 다음 출시 때 아래 목록을 docs/releases/vX.Y.Z.md 의 "## 이번 판에서 달라진 것" 절로 옮기고 이 파일을 비운다.
     한 줄 = 쓰는 사람이 알아챌 변화 하나("- " 로 시작). **굵게** · `코드` 표시는 사이트에서 떼어 낸다.
     내부 호스트 · IP · 경로 · 계획 번호 · chore/docs/test 류는 적지 않는다(적어도 출시 도구가 뺀다). 비어 있으면 절을 넣지 않는다. -->

## 이번 판에서 달라진 것

- WFS DescribeFeatureType 요청의 NAMESPACES 에 워크스페이스 접두어를 다른 주소로 적어도, GeoServer 처럼 그 워크스페이스의 스키마를 돌려줍니다(전에는 오류).

## What's new [en]

- WFS DescribeFeatureType now returns the workspace schema, as GeoServer does, even when NAMESPACES binds the workspace prefix to a different URI (this used to fail).

## What's new [ja]

- WFS DescribeFeatureType で NAMESPACES がワークスペースの接頭辞を別の URI に割り当てていても、GeoServer と同じくそのワークスペースのスキーマを返すようになりました（以前はエラー）。

## What's new [zh]

- WFS DescribeFeatureType 中即使 NAMESPACES 将工作区前缀绑定到其他 URI，也会像 GeoServer 一样返回该工作区的模式（以前会报错）。

## What's new [zh-hant]

- WFS DescribeFeatureType 中即使 NAMESPACES 將工作區前綴繫結到其他 URI，也會像 GeoServer 一樣傳回該工作區的結構描述（以前會出錯）。

## What's new [de]

- WFS DescribeFeatureType liefert jetzt wie GeoServer das Schema des Arbeitsbereichs, auch wenn NAMESPACES dessen Präfix an eine andere URI bindet (bisher ein Fehler).

## What's new [fr]

- WFS DescribeFeatureType renvoie désormais, comme GeoServer, le schéma de l’espace de travail même si NAMESPACES lie son préfixe à une autre URI (auparavant une erreur).

## What's new [es]

- WFS DescribeFeatureType ahora devuelve el esquema del espacio de trabajo, como GeoServer, aunque NAMESPACES vincule su prefijo a otra URI (antes fallaba).

## What's new [pt]

- O WFS DescribeFeatureType agora retorna o esquema do espaço de trabalho, como o GeoServer, mesmo quando NAMESPACES associa o prefixo a outra URI (antes falhava).

## What's new [it]

- WFS DescribeFeatureType ora restituisce lo schema del workspace, come GeoServer, anche se NAMESPACES associa il prefisso a un altro URI (prima dava errore).

## What's new [ru]

- WFS DescribeFeatureType теперь, как GeoServer, возвращает схему рабочей области, даже если NAMESPACES связывает её префикс с другим URI (раньше была ошибка).

## What's new [uk]

- WFS DescribeFeatureType тепер, як GeoServer, повертає схему робочої області, навіть якщо NAMESPACES пов’язує її префікс з іншим URI (раніше була помилка).

## What's new [pl]

- WFS DescribeFeatureType zwraca teraz, jak GeoServer, schemat obszaru roboczego, nawet gdy NAMESPACES wiąże jego prefiks z innym URI (wcześniej błąd).

## What's new [cs]

- WFS DescribeFeatureType nyní stejně jako GeoServer vrací schéma pracovního prostoru, i když NAMESPACES váže jeho předponu na jiné URI (dříve chyba).

## What's new [hu]

- A WFS DescribeFeatureType most a GeoServerhez hasonlóan visszaadja a munkaterület sémáját akkor is, ha a NAMESPACES más URI-hoz köti az előtagot (korábban hiba volt).

## What's new [ro]

- WFS DescribeFeatureType returnează acum, ca GeoServer, schema spațiului de lucru chiar dacă NAMESPACES leagă prefixul de alt URI (anterior era eroare).

## What's new [nl]

- WFS DescribeFeatureType geeft nu, net als GeoServer, het schema van de werkruimte terug, ook als NAMESPACES het voorvoegsel aan een andere URI koppelt (voorheen een fout).

## What's new [sv]

- WFS DescribeFeatureType returnerar nu, liksom GeoServer, arbetsytans schema även när NAMESPACES binder prefixet till en annan URI (tidigare ett fel).

## What's new [da]

- WFS DescribeFeatureType returnerer nu, ligesom GeoServer, arbejdsområdets skema, selv når NAMESPACES binder præfikset til en anden URI (tidligere en fejl).

## What's new [nb]

- WFS DescribeFeatureType returnerer nå, som GeoServer, arbeidsområdets skjema selv når NAMESPACES binder prefikset til en annen URI (tidligere en feil).

## What's new [fi]

- WFS DescribeFeatureType palauttaa nyt GeoServerin tavoin työtilan skeeman, vaikka NAMESPACES sitoisi etuliitteen toiseen URI:iin (aiemmin virhe).

## What's new [el]

- Το WFS DescribeFeatureType επιστρέφει πλέον, όπως το GeoServer, το σχήμα του χώρου εργασίας ακόμη κι αν το NAMESPACES δεσμεύει το πρόθεμα σε άλλο URI (παλιότερα σφάλμα).

## What's new [tr]

- WFS DescribeFeatureType artık GeoServer gibi, NAMESPACES ön eki başka bir URI’ye bağlasa bile çalışma alanının şemasını döndürür (önceden hata veriyordu).

## What's new [id]

- WFS DescribeFeatureType kini, seperti GeoServer, mengembalikan skema workspace meski NAMESPACES mengikat prefiksnya ke URI lain (sebelumnya galat).

## What's new [vi]

- WFS DescribeFeatureType giờ trả về lược đồ của workspace như GeoServer, kể cả khi NAMESPACES gán tiền tố cho URI khác (trước đây báo lỗi).
