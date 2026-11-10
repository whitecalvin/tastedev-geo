from pathlib import Path
import re
path = Path('docs/releases/next.md')
notes = {
'ko':'일반 WFS에서 삭제한 기본키를 다시 사용해도 실제 피처 ID를 반환하도록 수정했습니다. 버전 이력은 명시적으로 설정한 경우에 사용합니다.',
'en':'Ordinary WFS now returns the live feature ID when a deleted primary key is reused. Version history remains available when explicitly configured.',
'ja':'通常のWFSで削除済みの主キーを再利用した場合も、実際のフィーチャIDを返すよう修正しました。バージョン履歴は明示的に設定した場合に利用できます。',
'zh':'修复了普通 WFS 在重用已删除主键时返回的要素 ID。现在返回实际要素 ID，版本历史仅在明确配置后启用。',
'zh-hant':'修正一般 WFS 重用已刪除主鍵時回傳的圖徵 ID。現在會回傳實際圖徵 ID，版本歷程僅在明確設定後啟用。',
'de':'Bei der Wiederverwendung eines gelöschten Primärschlüssels liefert normales WFS nun die aktuelle Objekt-ID. Die Versionshistorie bleibt bei expliziter Konfiguration verfügbar.',
'fr':'Le WFS standard renvoie désormais l’identifiant réel de l’entité lors de la réutilisation d’une clé primaire supprimée. L’historique des versions reste disponible sur configuration explicite.',
'es':'WFS normal ahora devuelve el ID real de la entidad al reutilizar una clave primaria eliminada. El historial de versiones sigue disponible mediante configuración explícita.',
'pt':'O WFS normal agora retorna o ID real da feição ao reutilizar uma chave primária excluída. O histórico de versões permanece disponível quando configurado explicitamente.',
'it':'Il WFS ordinario ora restituisce l’ID effettivo della feature quando viene riutilizzata una chiave primaria eliminata. La cronologia delle versioni resta disponibile se configurata esplicitamente.',
'ru':'Обычный WFS теперь возвращает актуальный ID объекта при повторном использовании удалённого первичного ключа. История версий доступна при явной настройке.',
'uk':'Звичайний WFS тепер повертає актуальний ID об’єкта при повторному використанні видаленого первинного ключа. Історія версій доступна за явного налаштування.',
'pl':'Zwykły WFS zwraca teraz rzeczywisty identyfikator obiektu przy ponownym użyciu usuniętego klucza głównego. Historia wersji pozostaje dostępna po jawnym skonfigurowaniu.',
'cs':'Běžné WFS nyní vrací skutečné ID prvku při opětovném použití odstraněného primárního klíče. Historie verzí je nadále dostupná při výslovném nastavení.',
'hu':'A normál WFS most a tényleges elem azonosítóját adja vissza törölt elsődleges kulcs újrafelhasználásakor. A verzióelőzmények kifejezett beállítással továbbra is elérhetők.',
'ro':'WFS obișnuit returnează acum ID-ul real al obiectului la reutilizarea unei chei primare șterse. Istoricul versiunilor rămâne disponibil prin configurare explicită.',
'nl':'Gewone WFS retourneert nu de actuele object-ID wanneer een verwijderde primaire sleutel opnieuw wordt gebruikt. Versiegeschiedenis blijft beschikbaar bij expliciete configuratie.',
'sv':'Vanlig WFS returnerar nu objektets aktuella ID när en borttagen primärnyckel återanvänds. Versionshistorik är fortsatt tillgänglig när den konfigureras uttryckligen.',
'da':'Almindelig WFS returnerer nu objektets aktuelle ID, når en slettet primærnøgle genbruges. Versionshistorik er fortsat tilgængelig ved udtrykkelig konfiguration.',
'nb':'Vanlig WFS returnerer nå objektets gjeldende ID når en slettet primærnøkkel gjenbrukes. Versjonshistorikk er fortsatt tilgjengelig ved eksplisitt konfigurering.',
'fi':'Tavallinen WFS palauttaa nyt kohteen todellisen tunnisteen, kun poistettu pääavain käytetään uudelleen. Versiohistoria on edelleen käytettävissä erikseen määritettynä.',
'el':'Το κανονικό WFS επιστρέφει πλέον το πραγματικό ID της οντότητας όταν επαναχρησιμοποιείται διαγραμμένο πρωτεύον κλειδί. Το ιστορικό εκδόσεων παραμένει διαθέσιμο με ρητή ρύθμιση.',
'tr':'Normal WFS artık silinen bir birincil anahtar yeniden kullanıldığında gerçek detay kimliğini döndürür. Sürüm geçmişi açıkça yapılandırıldığında kullanılabilir.',
'id':'WFS biasa kini mengembalikan ID fitur yang sebenarnya saat kunci utama yang dihapus digunakan kembali. Riwayat versi tetap tersedia jika dikonfigurasi secara eksplisit.',
'vi':'WFS thông thường giờ trả về ID đối tượng thực khi dùng lại khóa chính đã xóa. Lịch sử phiên bản vẫn khả dụng khi được cấu hình rõ ràng.'}
text = path.read_text(encoding='utf-8')
for lang, note in notes.items():
    header = '## 이번 판에서 달라진 것' if lang == 'ko' else "## What's new [" + lang + ']'
    assert text.splitlines().count(header) == 1
    if '- ' + note not in text:
        text = text.replace(header + '\n', header + '\n\n- ' + note + '\n', 1)
path.write_text(text, encoding='utf-8', newline='\n')
assert len(re.findall(r'^## ',text,re.M)) == len(notes) == 25
print('25 release-note sections updated; existing notes preserved')
