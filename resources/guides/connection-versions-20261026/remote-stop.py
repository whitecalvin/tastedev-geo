import pathlib,os,signal,time,socket,json
root='/mnt/data/build/tastegeo-connection-versions-20261026'
pid=173127
proc=pathlib.Path('/proc')/str(pid)/'cmdline'
owned=proc.exists() and root+'/reference-data' in proc.read_bytes().decode().replace('\0',' ') and 'start.jar' in proc.read_bytes().decode()
if proc.exists():
 assert owned,'refuse unrelated pid'
 os.kill(pid,signal.SIGTERM)
for i in range(100):
 s=socket.socket();s.settimeout(.1);closed=s.connect_ex(('127.0.0.1',19003))!=0;s.close()
 if closed:break
 time.sleep(.1)
assert closed
print(json.dumps({'ownedPid':pid,'ownershipVerified':owned,'port19003Closed':closed,'dataRetained':pathlib.Path(root+'/reference-data').is_dir()}))
