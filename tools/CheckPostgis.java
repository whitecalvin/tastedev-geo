import java.sql.DriverManager;
import java.sql.SQLException;
import java.net.UnknownHostException;
import java.net.ConnectException;
import java.net.SocketTimeoutException;
import java.net.URI;
import java.net.URLDecoder;
import java.nio.charset.StandardCharsets;
import java.util.Properties;

final class CheckPostgis {
    public static void main(String[] args) {
        String url = System.getenv("POSTGIS_URL");
        if (url == null || url.isBlank()) {
            System.exit(2);
        }
        try {
            URI uri = URI.create(url);
            String authority = uri.getRawAuthority();
            String endpoint = authority;
            Properties properties = new Properties();
            int separator = authority == null ? -1 : authority.lastIndexOf('@');
            if (separator >= 0) {
                endpoint = authority.substring(separator + 1);
                String userInfo = authority.substring(0, separator);
                int colon = userInfo.indexOf(':');
                String user = colon < 0 ? userInfo : userInfo.substring(0, colon);
                String password = colon < 0 ? "" : userInfo.substring(colon + 1);
                properties.setProperty("user", URLDecoder.decode(user, StandardCharsets.UTF_8));
                properties.setProperty("password", URLDecoder.decode(password, StandardCharsets.UTF_8));
            }
            String query = uri.getRawQuery() == null ? "" : "?" + uri.getRawQuery();
            String jdbcUrl = "jdbc:postgresql://" + endpoint + uri.getRawPath() + query;
            try (var connection = DriverManager.getConnection(jdbcUrl, properties);
             var statement = connection.prepareStatement("SELECT PostGIS_Version()")) {
                statement.setQueryTimeout(5);
                try (var result = statement.executeQuery()) {
                    System.exit(result.next() ? 0 : 1);
                }
            }
        } catch (SQLException error) {
            for (Throwable cause = error; cause != null; cause = cause.getCause()) {
                if (cause instanceof UnknownHostException) System.exit(14);
                if (cause instanceof ConnectException) System.exit(15);
                if (cause instanceof SocketTimeoutException) System.exit(16);
            }
            String detail = error.toString().toLowerCase();
            for (Throwable cause = error.getCause(); cause != null; cause = cause.getCause()) {
                detail += " " + cause.toString().toLowerCase();
            }
            if (detail.contains("unknown host") || detail.contains("name or service not known")) System.exit(14);
            if (detail.contains("connection refused")) System.exit(15);
            if (detail.contains("timed out") || detail.contains("timeout")) System.exit(16);
            String state = error.getSQLState();
            if (state != null && state.startsWith("28")) System.exit(11);
            if (state != null && state.startsWith("3D")) System.exit(12);
            if (state != null && state.equals("42883")) System.exit(13);
            if (state != null && state.startsWith("08")) System.exit(10);
            System.exit(1);
        } catch (Exception ignored) {
            System.exit(1);
        }
    }
}
