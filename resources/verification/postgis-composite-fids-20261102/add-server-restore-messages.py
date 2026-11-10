from pathlib import Path
import json
keys=['저장 복구 기록을 확인하지 못했습니다.','완료 결과가 없습니다. 쓰기를 실행하지 않았습니다. 필요하면 같은 요청으로 명시적으로 재시도하세요.']
translations={
 'en':['Could not verify the save recovery record.','No completed result exists. No write was performed. Explicitly retry the same request if needed.'],
 'ja':['保存復旧記録を確認できませんでした。','完了結果がありません。書き込みは行っていません。必要に応じて同じリクエストを明示的に再試行してください。'],
 'zh':['无法验证保存恢复记录。','没有已完成的结果。未执行写入。如有需要，请明确重试同一请求。'],
 'zh-hant':['無法驗證儲存復原記錄。','沒有已完成的結果。未執行寫入。如有需要，請明確重試同一請求。'],
 'de':['Der Wiederherstellungsdatensatz des Speichervorgangs konnte nicht geprüft werden.','Es liegt kein abgeschlossenes Ergebnis vor. Es wurde nichts geschrieben. Wiederholen Sie bei Bedarf ausdrücklich dieselbe Anfrage.'],
 'fr':['Impossible de vérifier le journal de récupération de la sauvegarde.','Aucun résultat terminé. Aucune écriture effectuée. Relancez explicitement la même requête si nécessaire.'],
 'es':['No se pudo verificar el registro de recuperación del guardado.','No hay un resultado completado. No se realizó ninguna escritura. Si es necesario, reintente explícitamente la misma solicitud.'],
 'pt':['Não foi possível verificar o registo de recuperação da gravação.','Não existe um resultado concluído. Não foi efetuada qualquer escrita. Se necessário, repita explicitamente o mesmo pedido.'],
 'it':['Impossibile verificare il registro di recupero del salvataggio.','Non esiste un risultato completato. Nessuna scrittura eseguita. Se necessario, riprovare esplicitamente la stessa richiesta.'],
 'ru':['Не удалось проверить запись восстановления сохранения.','Завершённого результата нет. Запись не выполнялась. При необходимости явно повторите тот же запрос.'],
 'uk':['Не вдалося перевірити запис відновлення збереження.','Завершеного результату немає. Запис не виконувався. За потреби явно повторіть той самий запит.'],
 'pl':['Nie udało się zweryfikować rekordu odzyskiwania zapisu.','Brak ukończonego wyniku. Nie wykonano zapisu. W razie potrzeby jawnie ponów to samo żądanie.'],
 'cs':['Záznam obnovení uložení se nepodařilo ověřit.','Dokončený výsledek neexistuje. Zápis nebyl proveden. V případě potřeby výslovně zopakujte stejný požadavek.'],
 'hu':['A mentés helyreállítási rekordja nem ellenőrizhető.','Nincs befejezett eredmény. Nem történt írás. Szükség esetén kifejezetten ismételje meg ugyanazt a kérést.'],
 'ro':['Înregistrarea de recuperare a salvării nu a putut fi verificată.','Nu există un rezultat finalizat. Nu s-a efectuat nicio scriere. Dacă este necesar, reîncercați explicit aceeași cerere.'],
 'nl':['De herstelregistratie van de opslag kon niet worden gecontroleerd.','Er is geen voltooid resultaat. Er is niets geschreven. Probeer indien nodig uitdrukkelijk hetzelfde verzoek opnieuw.'],
 'sv':['Återställningsposten för sparningen kunde inte verifieras.','Inget slutfört resultat finns. Ingen skrivning utfördes. Försök uttryckligen med samma begäran igen vid behov.'],
 'da':['Gendannelsesposten for lagringen kunne ikke bekræftes.','Der er intet fuldført resultat. Der blev ikke skrevet noget. Gentag udtrykkeligt samme anmodning, hvis det er nødvendigt.'],
 'nb':['Gjenopprettingsposten for lagringen kunne ikke bekreftes.','Det finnes ikke noe fullført resultat. Ingen skriving ble utført. Prøv uttrykkelig samme forespørsel på nytt ved behov.'],
 'fi':['Tallennuksen palautustietuetta ei voitu vahvistaa.','Valmista tulosta ei ole. Mitään ei kirjoitettu. Yritä tarvittaessa samaa pyyntöä uudelleen nimenomaisesti.'],
 'el':['Δεν ήταν δυνατή η επαλήθευση της εγγραφής ανάκτησης αποθήκευσης.','Δεν υπάρχει ολοκληρωμένο αποτέλεσμα. Δεν έγινε εγγραφή. Αν χρειάζεται, επαναλάβετε ρητά το ίδιο αίτημα.'],
 'tr':['Kaydetme kurtarma kaydı doğrulanamadı.','Tamamlanmış bir sonuç yok. Yazma işlemi yapılmadı. Gerekirse aynı isteği açıkça yeniden deneyin.'],
 'id':['Catatan pemulihan penyimpanan tidak dapat diverifikasi.','Belum ada hasil yang selesai. Tidak ada penulisan yang dilakukan. Jika perlu, ulangi permintaan yang sama secara eksplisit.'],
 'vi':['Không thể xác minh bản ghi khôi phục lưu.','Không có kết quả hoàn tất. Chưa thực hiện thao tác ghi. Nếu cần, hãy chủ động thử lại cùng yêu cầu.'],
}
base=Path('apps/admin/lib/i18n/messages')
assert {p.stem for p in base.glob('*.json')}==set(translations)
for lang,values in translations.items():
 p=base/(lang+'.json');old=json.loads(p.read_text(encoding='utf-8'));new={**old,**dict(zip(keys,values,strict=True))};assert all(new[k]==v for k,v in old.items());p.write_text(json.dumps(new,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
print('Two recovery messages added in 24 translations; existing messages preserved')
