# 다음 판에서 달라진 것

<!-- 출시 도구가 다음 출시 때 아래 목록을 docs/releases/vX.Y.Z.md 의 "## 이번 판에서 달라진 것" 절로 옮기고 이 파일을 비운다.
     한 줄 = 쓰는 사람이 알아챌 변화 하나("- " 로 시작). **굵게** · `코드` 표시는 사이트에서 떼어 낸다.
     내부 호스트 · IP · 경로 · 계획 번호 · chore/docs/test 류는 적지 않는다(적어도 출시 도구가 뺀다). 비어 있으면 절을 넣지 않는다. -->

## 이번 판에서 달라진 것

- WFS DescribeFeatureType 요청의 NAMESPACES 에 워크스페이스 접두어를 다른 주소로 적어도, GeoServer 처럼 그 워크스페이스의 스키마를 돌려줍니다(전에는 오류).
- 서버를 여러 대로 묶어 쓸 때 로그인 실패 횟수와 잠금을 모든 서버가 함께 셉니다. 서버마다 따로 세던 때처럼 서버 수만큼 더 시도할 수 없습니다.

## What's new [en]

- WFS DescribeFeatureType now returns the workspace schema, as GeoServer does, even when NAMESPACES binds the workspace prefix to a different URI (this used to fail).
- In a cluster, all servers now share the count of failed sign-ins and the lockout, so attempts no longer multiply with the number of servers.

## What's new [ja]

- WFS DescribeFeatureType で NAMESPACES がワークスペースの接頭辞を別の URI に割り当てていても、GeoServer と同じくそのワークスペースのスキーマを返すようになりました（以前はエラー）。
- クラスターでは、ログイン失敗回数とロックをすべてのサーバーで共有するようになり、サーバー数に応じて試行回数が増えなくなりました。

## What's new [zh]

- WFS DescribeFeatureType 中即使 NAMESPACES 将工作区前缀绑定到其他 URI，也会像 GeoServer 一样返回该工作区的模式（以前会报错）。
- 在集群中，所有服务器现在共享登录失败次数和锁定，尝试次数不再随服务器数量成倍增加。

## What's new [zh-hant]

- WFS DescribeFeatureType 中即使 NAMESPACES 將工作區前綴繫結到其他 URI，也會像 GeoServer 一樣傳回該工作區的結構描述（以前會出錯）。
- 在叢集中，所有伺服器現在共享登入失敗次數與鎖定，嘗試次數不再隨伺服器數量倍增。

## What's new [de]

- WFS DescribeFeatureType liefert jetzt wie GeoServer das Schema des Arbeitsbereichs, auch wenn NAMESPACES dessen Präfix an eine andere URI bindet (bisher ein Fehler).
- Im Cluster zählen jetzt alle Server fehlgeschlagene Anmeldungen und die Sperre gemeinsam, sodass sich Versuche nicht mehr mit der Serverzahl vervielfachen.

## What's new [fr]

- WFS DescribeFeatureType renvoie désormais, comme GeoServer, le schéma de l’espace de travail même si NAMESPACES lie son préfixe à une autre URI (auparavant une erreur).
- En grappe, tous les serveurs partagent désormais le nombre d’échecs de connexion et le verrouillage : les tentatives ne se multiplient plus avec le nombre de serveurs.

## What's new [es]

- WFS DescribeFeatureType ahora devuelve el esquema del espacio de trabajo, como GeoServer, aunque NAMESPACES vincule su prefijo a otra URI (antes fallaba).
- En un clúster, todos los servidores comparten ahora los intentos de inicio de sesión fallidos y el bloqueo, por lo que los intentos ya no se multiplican por el número de servidores.

## What's new [pt]

- O WFS DescribeFeatureType agora retorna o esquema do espaço de trabalho, como o GeoServer, mesmo quando NAMESPACES associa o prefixo a outra URI (antes falhava).
- Em um cluster, todos os servidores agora compartilham as falhas de login e o bloqueio, então as tentativas não se multiplicam mais pelo número de servidores.

## What's new [it]

- WFS DescribeFeatureType ora restituisce lo schema del workspace, come GeoServer, anche se NAMESPACES associa il prefisso a un altro URI (prima dava errore).
- In un cluster tutti i server condividono ora i tentativi di accesso falliti e il blocco, quindi i tentativi non si moltiplicano più per il numero di server.

## What's new [ru]

- WFS DescribeFeatureType теперь, как GeoServer, возвращает схему рабочей области, даже если NAMESPACES связывает её префикс с другим URI (раньше была ошибка).
- В кластере все серверы теперь вместе считают неудачные входы и блокировку, поэтому число попыток больше не умножается на число серверов.

## What's new [uk]

- WFS DescribeFeatureType тепер, як GeoServer, повертає схему робочої області, навіть якщо NAMESPACES пов’язує її префікс з іншим URI (раніше була помилка).
- У кластері всі сервери тепер разом рахують невдалі входи та блокування, тож кількість спроб більше не множиться на кількість серверів.

## What's new [pl]

- WFS DescribeFeatureType zwraca teraz, jak GeoServer, schemat obszaru roboczego, nawet gdy NAMESPACES wiąże jego prefiks z innym URI (wcześniej błąd).
- W klastrze wszystkie serwery wspólnie liczą teraz nieudane logowania i blokadę, więc liczba prób nie mnoży się już przez liczbę serwerów.

## What's new [cs]

- WFS DescribeFeatureType nyní stejně jako GeoServer vrací schéma pracovního prostoru, i když NAMESPACES váže jeho předponu na jiné URI (dříve chyba).
- V clusteru nyní všechny servery společně počítají neúspěšná přihlášení a zámek, takže se pokusy už nenásobí počtem serverů.

## What's new [hu]

- A WFS DescribeFeatureType most a GeoServerhez hasonlóan visszaadja a munkaterület sémáját akkor is, ha a NAMESPACES más URI-hoz köti az előtagot (korábban hiba volt).
- Fürtben a kiszolgálók mostantól közösen számolják a sikertelen bejelentkezéseket és a zárolást, így a próbálkozások nem sokszorozódnak a kiszolgálók számával.

## What's new [ro]

- WFS DescribeFeatureType returnează acum, ca GeoServer, schema spațiului de lucru chiar dacă NAMESPACES leagă prefixul de alt URI (anterior era eroare).
- Într-un cluster, toate serverele numără acum împreună autentificările eșuate și blocarea, astfel încât încercările nu se mai înmulțesc cu numărul de servere.

## What's new [nl]

- WFS DescribeFeatureType geeft nu, net als GeoServer, het schema van de werkruimte terug, ook als NAMESPACES het voorvoegsel aan een andere URI koppelt (voorheen een fout).
- In een cluster tellen alle servers mislukte aanmeldingen en de vergrendeling nu samen, zodat pogingen niet meer vermenigvuldigen met het aantal servers.

## What's new [sv]

- WFS DescribeFeatureType returnerar nu, liksom GeoServer, arbetsytans schema även när NAMESPACES binder prefixet till en annan URI (tidigare ett fel).
- I ett kluster räknar nu alla servrar misslyckade inloggningar och spärren gemensamt, så försöken mångdubblas inte längre med antalet servrar.

## What's new [da]

- WFS DescribeFeatureType returnerer nu, ligesom GeoServer, arbejdsområdets skema, selv når NAMESPACES binder præfikset til en anden URI (tidligere en fejl).
- I en klynge tæller alle servere nu mislykkede logins og spærringen sammen, så forsøg ikke længere ganges med antallet af servere.

## What's new [nb]

- WFS DescribeFeatureType returnerer nå, som GeoServer, arbeidsområdets skjema selv når NAMESPACES binder prefikset til en annen URI (tidligere en feil).
- I en klynge teller alle servere nå mislykkede pålogginger og sperringen sammen, så forsøk ikke lenger ganges med antall servere.

## What's new [fi]

- WFS DescribeFeatureType palauttaa nyt GeoServerin tavoin työtilan skeeman, vaikka NAMESPACES sitoisi etuliitteen toiseen URI:iin (aiemmin virhe).
- Klusterissa kaikki palvelimet laskevat nyt epäonnistuneet kirjautumiset ja lukituksen yhdessä, joten yritykset eivät enää moninkertaistu palvelinten määrällä.

## What's new [el]

- Το WFS DescribeFeatureType επιστρέφει πλέον, όπως το GeoServer, το σχήμα του χώρου εργασίας ακόμη κι αν το NAMESPACES δεσμεύει το πρόθεμα σε άλλο URI (παλιότερα σφάλμα).
- Σε σύμπλεγμα, όλοι οι διακομιστές μετρούν πλέον μαζί τις αποτυχημένες συνδέσεις και το κλείδωμα, ώστε οι προσπάθειες να μην πολλαπλασιάζονται με τον αριθμό διακομιστών.

## What's new [tr]

- WFS DescribeFeatureType artık GeoServer gibi, NAMESPACES ön eki başka bir URI’ye bağlasa bile çalışma alanının şemasını döndürür (önceden hata veriyordu).
- Kümede tüm sunucular artık başarısız girişleri ve kilitlemeyi birlikte sayar; denemeler sunucu sayısıyla katlanmaz.

## What's new [id]

- WFS DescribeFeatureType kini, seperti GeoServer, mengembalikan skema workspace meski NAMESPACES mengikat prefiksnya ke URI lain (sebelumnya galat).
- Dalam klaster, semua server kini menghitung bersama gagal masuk dan penguncian, sehingga percobaan tidak lagi berlipat sesuai jumlah server.

## What's new [vi]

- WFS DescribeFeatureType giờ trả về lược đồ của workspace như GeoServer, kể cả khi NAMESPACES gán tiền tố cho URI khác (trước đây báo lỗi).
- Trong cụm máy chủ, mọi máy chủ giờ cùng đếm số lần đăng nhập sai và khóa, nên số lần thử không còn nhân lên theo số máy chủ.
