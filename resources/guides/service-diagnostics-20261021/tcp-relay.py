import socketserver
import subprocess
import threading

# Byte-for-byte TCP transport to the isolated container; no response synthesis or auth handling.
class Handler(socketserver.BaseRequestHandler):
    def handle(self):
        code = "const s=require('net').connect(3360,'127.0.0.1');process.stdin.pipe(s);s.pipe(process.stdout);s.on('error',()=>process.exit(1));s.on('end',()=>process.exit(0));"
        process = subprocess.Popen(['docker', 'exec', '-i', 'tastegeo-service-diagnostics-20261021', '/usr/local/bin/node24', '-e', code], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        self.request.settimeout(45)
        def upload():
            try:
                while True:
                    data = self.request.recv(65536)
                    if not data:
                        break
                    process.stdin.write(data)
                    process.stdin.flush()
            except (OSError, ValueError):
                pass
            finally:
                try:
                    process.stdin.close()
                except (OSError, ValueError):
                    pass
        threading.Thread(target=upload, daemon=True).start()
        try:
            while True:
                data = process.stdout.read1(65536)
                if not data:
                    break
                self.request.sendall(data)
        except OSError:
            pass
        finally:
            process.terminate()
            process.wait(timeout=10)

class Server(socketserver.ThreadingTCPServer):
    allow_reuse_address = True
    daemon_threads = True

with Server(('127.0.0.1', 13361), Handler) as server:
    server.serve_forever()
