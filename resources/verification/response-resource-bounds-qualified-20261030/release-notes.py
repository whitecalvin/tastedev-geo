from pathlib import Path
import re

notes = {
'ko':'서버 응답의 크기와 대기 시간을 제한하고, 큰 다운로드는 임시 파일로 처리합니다. 연결이 변경되면 이전 대상의 응답을 차단합니다.',
'en':'Server responses enforce size and time limits; large downloads use temporary files. Responses from an earlier target are blocked when the connection changes.',
'ja':'サーバー応答のサイズと待機時間を制限し、大きなダウンロードは一時ファイルで処理します。接続変更時は以前の対象からの応答を遮断します。',
'zh':'限制服务器响应大小和等待时间，并使用临时文件处理大型下载。连接更改时阻止旧目标的响应。',
'zh-hant':'限制伺服器回應大小與等待時間，並使用暫存檔處理大型下載。連線變更時阻擋舊目標的回應。',
'de':'Serverantworten haben Größen- und Zeitlimits; große Downloads nutzen temporäre Dateien. Bei Verbindungsänderungen werden Antworten des vorherigen Ziels blockiert.',
'fr':'Les réponses du serveur sont limitées en taille et en durée ; les téléchargements volumineux utilisent des fichiers temporaires. Un changement de connexion bloque les réponses de la cible précédente.',
'es':'Las respuestas del servidor tienen límites de tamaño y tiempo; las descargas grandes usan archivos temporales. Al cambiar la conexión se bloquean las respuestas del destino anterior.',
'it':'Le risposte del server hanno limiti di dimensione e tempo; i download grandi usano file temporanei. Cambiare connessione blocca le risposte della destinazione precedente.',
'pt':'As respostas do servidor têm limites de tamanho e tempo; downloads grandes usam arquivos temporários. Alterar a conexão bloqueia respostas do destino anterior.',
'nl':'Serverantwoorden hebben grootte- en tijdslimieten; grote downloads gebruiken tijdelijke bestanden. Bij een verbindingswijziging worden antwoorden van het vorige doel geblokkeerd.',
'sv':'Serversvar har storleks- och tidsgränser; stora nedladdningar använder tillfälliga filer. När anslutningen ändras blockeras svar från det tidigare målet.',
'da':'Serversvar har størrelses- og tidsgrænser; store downloads bruger midlertidige filer. Ved ændring af forbindelsen blokeres svar fra det tidligere mål.',
'nb':'Serversvar har størrelses- og tidsgrenser; store nedlastinger bruker midlertidige filer. Når tilkoblingen endres, blokkeres svar fra det forrige målet.',
'fi':'Palvelinvastauksilla on koko- ja aikarajat; suuret lataukset käyttävät väliaikaistiedostoja. Yhteyden vaihtuessa edellisen kohteen vastaukset estetään.',
'pl':'Odpowiedzi serwera mają limity rozmiaru i czasu; duże pliki są pobierane z użyciem plików tymczasowych. Zmiana połączenia blokuje odpowiedzi poprzedniego celu.',
'cs':'Odpovědi serveru mají omezenou velikost a dobu čekání; velká stahování používají dočasné soubory. Změna připojení blokuje odpovědi předchozího cíle.',
'hu':'A szerverválaszok mérete és várakozási ideje korlátozott; a nagy letöltések ideiglenes fájlokat használnak. A kapcsolat változása blokkolja az előző cél válaszait.',
'ro':'Răspunsurile serverului au limite de dimensiune și timp; descărcările mari folosesc fișiere temporare. Schimbarea conexiunii blochează răspunsurile destinației anterioare.',
'el':'Οι αποκρίσεις διακομιστή έχουν όρια μεγέθους και χρόνου· οι μεγάλες λήψεις χρησιμοποιούν προσωρινά αρχεία. Η αλλαγή σύνδεσης αποκλείει αποκρίσεις του προηγούμενου προορισμού.',
'ru':'Ответы сервера ограничены по размеру и времени; большие загрузки используют временные файлы. При изменении подключения ответы предыдущей цели блокируются.',
'uk':'Відповіді сервера обмежені за розміром і часом; великі завантаження використовують тимчасові файли. Зміна підключення блокує відповіді попередньої цілі.',
'tr':'Sunucu yanıtlarına boyut ve süre sınırları uygulanır; büyük indirmeler geçici dosyalar kullanır. Bağlantı değiştiğinde önceki hedefin yanıtları engellenir.',
'id':'Respons server dibatasi ukuran dan waktunya; unduhan besar menggunakan berkas sementara. Perubahan koneksi memblokir respons dari target sebelumnya.',
'vi':'Phản hồi máy chủ có giới hạn kích thước và thời gian; bản tải xuống lớn dùng tệp tạm. Khi kết nối thay đổi, phản hồi từ đích trước đó sẽ bị chặn.'}
p=Path('docs/releases/next.md')
s=p.read_text(encoding='utf-8')
for lang,note in notes.items():
    header='## 이번 판에서 달라진 것' if lang=='ko' else f"## What's new [{lang}]"
    assert s.splitlines().count(header)==1
    if note not in s: s=s.replace('\n'+header+'\n','\n'+header+'\n\n- '+note+'\n',1)
p.write_bytes((s.rstrip()+'\n').encode())
assert len(notes)==25
