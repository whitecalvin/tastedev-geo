import java.net.InetSocketAddress;
import java.nio.file.Files;
import java.nio.file.Path;
import org.eclipse.jetty.server.Server;
import org.eclipse.jetty.server.ServerConnector;
import org.eclipse.jetty.ee10.webapp.WebAppContext;

/** Local-only fixture host for the existing, unchanged GeoServer WAR. */
public class ReferenceServer {
    public static void main(String[] args) throws Exception {
        Server server = new Server(new InetSocketAddress("127.0.0.1", 0));
        WebAppContext web = new WebAppContext();
        web.setContextPath("/geoserver");
        web.setWar(args[0]);
        web.setTempDirectory(Path.of(args[1]).toFile());
        web.setMaxFormContentSize(1024 * 1024 * 5);
        web.setMaxFormKeys(2000);
        server.setHandler(web);
        Runtime.getRuntime().addShutdownHook(new Thread(() -> {
            try { server.stop(); } catch (Exception ignored) { }
        }));
        server.start();
        int port = ((ServerConnector)server.getConnectors()[0]).getLocalPort();
        Files.writeString(Path.of(args[2]), Integer.toString(port));
        server.join();
    }
}
