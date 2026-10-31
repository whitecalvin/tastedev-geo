from pathlib import Path
notes={
'ko':'WMS·WFS·WCS 요청의 서비스·작업·버전 값에 붙은 공백을 처리하며 레이어 이름은 변경하지 않습니다.',
'en':'WMS, WFS and WCS accept surrounding spaces in service, operation and version values without changing layer names.',
'ja':'WMS・WFS・WCSのサービス・操作・バージョン値の前後の空白を処理し、レイヤー名は変更しません。',
'zh':'WMS、WFS 和 WCS 可处理服务、操作及版本值前后的空格，图层名称保持不变。',
'zh-hant':'WMS、WFS 與 WCS 可處理服務、操作及版本值前後的空白，圖層名稱保持不變。',
'de':'WMS, WFS und WCS akzeptieren umgebende Leerzeichen in Dienst-, Operations- und Versionswerten, ohne Layernamen zu ändern.',
'fr':'WMS, WFS et WCS acceptent les espaces entourant les valeurs de service, opération et version sans modifier les noms des couches.',
'es':'WMS, WFS y WCS aceptan espacios alrededor de los valores de servicio, operación y versión sin cambiar los nombres de capa.',
'it':'WMS, WFS e WCS accettano spazi attorno ai valori di servizio, operazione e versione senza modificare i nomi dei layer.',
'pt':'WMS, WFS e WCS aceitam espaços ao redor dos valores de serviço, operação e versão sem alterar os nomes das camadas.',
'nl':'WMS, WFS en WCS accepteren spaties rond service-, bewerkings- en versiewaarden zonder laagnamen te wijzigen.',
'sv':'WMS, WFS och WCS accepterar omgivande blanksteg i tjänste-, åtgärds- och versionsvärden utan att ändra lagernamn.',
'da':'WMS, WFS og WCS accepterer mellemrum omkring tjeneste-, handlings- og versionsværdier uden at ændre lagnavne.',
'nb':'WMS, WFS og WCS godtar mellomrom rundt tjeneste-, operasjons- og versjonsverdier uten å endre lagnavn.',
'fi':'WMS, WFS ja WCS hyväksyvät palvelu-, toiminto- ja versioarvojen ympärillä olevat välilyönnit muuttamatta tasojen nimiä.',
'pl':'WMS, WFS i WCS akceptują spacje wokół wartości usługi, operacji i wersji bez zmiany nazw warstw.',
'cs':'WMS, WFS a WCS přijímají mezery kolem hodnot služby, operace a verze, aniž by měnily názvy vrstev.',
'hu':'A WMS, WFS és WCS elfogadja a szolgáltatás-, művelet- és verzióértékek körüli szóközöket a rétegnevek módosítása nélkül.',
'ro':'WMS, WFS și WCS acceptă spații în jurul valorilor de serviciu, operație și versiune fără a modifica numele straturilor.',
'el':'Τα WMS, WFS και WCS δέχονται κενά γύρω από τις τιμές υπηρεσίας, λειτουργίας και έκδοσης χωρίς να αλλάζουν τα ονόματα επιπέδων.',
'ru':'WMS, WFS и WCS принимают пробелы вокруг значений сервиса, операции и версии, не изменяя имена слоёв.',
'uk':'WMS, WFS і WCS приймають пробіли навколо значень служби, операції та версії, не змінюючи назв шарів.',
'tr':'WMS, WFS ve WCS, katman adlarını değiştirmeden hizmet, işlem ve sürüm değerlerinin çevresindeki boşlukları kabul eder.',
'id':'WMS, WFS, dan WCS menerima spasi di sekitar nilai layanan, operasi, dan versi tanpa mengubah nama lapisan.',
'vi':'WMS, WFS và WCS chấp nhận khoảng trắng quanh giá trị dịch vụ, thao tác và phiên bản mà không thay đổi tên lớp.'}
p=Path('docs/releases/next.md');s=p.read_text(encoding='utf-8')
for lang,note in notes.items():
    header='## 이번 판에서 달라진 것' if lang=='ko' else f"## What's new [{lang}]"
    assert s.splitlines().count(header)==1
    if note not in s:s=s.replace('\n'+header+'\n','\n'+header+'\n\n- '+note+'\n',1)
p.write_bytes((s.rstrip()+'\n').encode());assert len(notes)==25
