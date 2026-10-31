from pathlib import Path
import re

notes = {
'ko': '로그인·복원·관리 요청의 본문을 읽는 동안 바이트 크기와 시간을 제한합니다. 권한 확인 전에 감사용 본문을 읽지 않으며, 큰 본문과 불완전한 JSON은 감사 기록에서 생략합니다.',
'en': 'Login, restore and management requests enforce byte and time limits while reading. Audit capture starts after authorization and omits oversized bodies and incomplete JSON.',
'cs': 'Přihlášení, obnova a správa omezují při čtení počet bajtů i čas. Audit čte tělo až po ověření oprávnění a vynechává příliš velká těla a neúplný JSON.',
'da': 'Login, gendannelse og administration begrænser bytes og læsetid. Audit læser først efter adgangskontrol og udelader store indhold og ufuldstændig JSON.',
'de': 'Anmeldung, Wiederherstellung und Verwaltung begrenzen Bytes und Lesezeit. Audit erfasst Inhalte erst nach der Berechtigungsprüfung und lässt zu große Inhalte sowie unvollständiges JSON aus.',
'el': 'Η σύνδεση, επαναφορά και διαχείριση περιορίζουν τα byte και τον χρόνο ανάγνωσης. Η καταγραφή ελέγχου ξεκινά μετά την εξουσιοδότηση και παραλείπει μεγάλα σώματα και ελλιπές JSON.',
'es': 'El inicio de sesión, la restauración y la administración limitan los bytes y el tiempo de lectura. La auditoría comienza tras autorizar y omite cuerpos demasiado grandes y JSON incompleto.',
'fi': 'Kirjautuminen, palautus ja hallinta rajoittavat tavuja ja lukuaikaa. Tarkastusloki lukee sisällön vasta käyttöoikeuksien tarkistuksen jälkeen ja ohittaa liian suuren sisällön sekä keskeneräisen JSONin.',
'fr': 'La connexion, la restauration et la gestion limitent les octets et le temps de lecture. La capture d’audit commence après autorisation et omet les contenus trop volumineux et le JSON incomplet.',
'hu': 'A bejelentkezés, visszaállítás és felügyelet korlátozza a bájtokat és az olvasási időt. A naplózás csak jogosultságvizsgálat után olvas, és kihagyja a túl nagy tartalmat és a hiányos JSON-t.',
'id': 'Login, pemulihan, dan pengelolaan membatasi byte serta waktu baca. Audit membaca setelah otorisasi dan mengabaikan isi terlalu besar atau JSON tidak lengkap.',
'it': 'Accesso, ripristino e gestione limitano byte e tempo di lettura. La registrazione di controllo inizia dopo l’autorizzazione e omette corpi troppo grandi e JSON incompleto.',
'ja': 'ログイン・復元・管理リクエストの読み取り中にバイト数と時間を制限します。監査用本文は権限確認後に読み、大きな本文や不完全なJSONは記録から省略します。',
'nb': 'Innlogging, gjenoppretting og administrasjon begrenser byte og lesetid. Revisjonsloggen leser først etter tilgangskontroll og utelater store innhold og ufullstendig JSON.',
'nl': 'Aanmelden, herstellen en beheren begrenzen bytes en leestijd. Auditregistratie leest pas na autorisatie en laat te grote inhoud en onvolledige JSON weg.',
'pl': 'Logowanie, przywracanie i zarządzanie ograniczają liczbę bajtów i czas odczytu. Audyt odczytuje treść dopiero po autoryzacji, pomijając zbyt duże dane i niekompletny JSON.',
'pt': 'Login, restauração e gerenciamento limitam bytes e tempo de leitura. A auditoria lê após a autorização e omite corpos muito grandes e JSON incompleto.',
'ro': 'Autentificarea, restaurarea și administrarea limitează octeții și timpul de citire. Auditul citește după autorizare și omite corpurile prea mari și JSON incomplet.',
'ru': 'Вход, восстановление и управление ограничивают байты и время чтения. Аудит читает тело после проверки прав и пропускает слишком большие данные и неполный JSON.',
'sv': 'Inloggning, återställning och administration begränsar byte och lästid. Granskningsloggen läser först efter behörighetskontroll och utelämnar stora innehåll och ofullständig JSON.',
'tr': 'Oturum açma, geri yükleme ve yönetim istekleri bayt ve okuma süresini sınırlar. Denetim kaydı yetkilendirmeden sonra okur; büyük gövdeleri ve eksik JSON verilerini atlar.',
'uk': 'Вхід, відновлення та керування обмежують байти й час читання. Аудит читає тіло після перевірки прав і пропускає завеликі дані та неповний JSON.',
'vi': 'Đăng nhập, khôi phục và quản lý giới hạn số byte và thời gian đọc. Nhật ký kiểm toán chỉ đọc sau khi cấp quyền và bỏ qua nội dung quá lớn hoặc JSON chưa hoàn chỉnh.',
'zh': '登录、恢复和管理请求在读取过程中限制字节数及耗时。审计仅在权限确认后读取正文，并省略过大的正文与不完整的 JSON。',
'zh-hant': '登入、還原及管理請求在讀取過程中限制位元組數與耗時。稽核僅在權限確認後讀取本文，並省略過大的本文與不完整的 JSON。',
}
p = Path('docs/releases/next.md')
s = p.read_text(encoding='utf-8')
for locale, note in notes.items():
    heading = '## 이번 판에서 달라진 것' if locale == 'ko' else f"## What's new [{locale}]"
    assert len(re.findall('^' + re.escape(heading) + '$', s, re.M)) == 1
    if note not in s:
        s = re.sub('^' + re.escape(heading) + '$', lambda m: m[0] + '\n\n- ' + note, s, flags=re.M)
p.write_bytes(s.encode())
