import java.net.URI;
import java.net.URLDecoder;
import java.nio.charset.StandardCharsets;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.Statement;
import java.util.Properties;

final class PostgisLockFixture {
    private static final String IDENTIFIER = "[a-z][a-z0-9_]{0,62}";

    public static void main(String[] args) {
        if (args.length != 3
                || !(args[0].equals("create") || args[0].equals("drop"))
                || !args[1].matches(IDENTIFIER)
                || !args[2].matches(IDENTIFIER)) {
            System.exit(2);
        }
        String url = System.getenv("POSTGIS_URL");
        if (url == null || url.isBlank()) {
            System.exit(2);
        }
        try {
            ConnectionSpec spec = connectionSpec(url);
            try (Connection connection = DriverManager.getConnection(spec.url, spec.properties)) {
                connection.setAutoCommit(false);
                try (Statement statement = connection.createStatement()) {
                    statement.setQueryTimeout(15);
                    if (args[0].equals("create")) {
                        create(statement, args[1], args[2]);
                    } else {
                        statement.execute("DROP SCHEMA IF EXISTS " + args[1] + " CASCADE");
                    }
                    connection.commit();
                } catch (Exception error) {
                    connection.rollback();
                    throw error;
                }
            }
            System.exit(0);
        } catch (Exception ignored) {
            System.exit(1);
        }
    }

    private static void create(Statement statement, String schema, String prefix) throws Exception {
        String tokens = schema + "." + prefix + "_tokens";
        String features = schema + "." + prefix + "_features";
        String mutations = schema + "." + prefix + "_mutations";
        statement.execute("CREATE SCHEMA " + schema);
        statement.execute("CREATE TABLE " + tokens
                + " (token text PRIMARY KEY, owner text NOT NULL, duration_seconds bigint NOT NULL"
                + " CHECK (duration_seconds > 0), expires_at timestamptz NOT NULL)");
        statement.execute("CREATE TABLE " + features
                + " (type_name text NOT NULL, feature_id text NOT NULL, token text NOT NULL REFERENCES "
                + tokens + "(token) ON DELETE CASCADE, owner text NOT NULL, expires_at timestamptz NOT NULL,"
                + " PRIMARY KEY (type_name, feature_id))");
        statement.execute("CREATE TABLE " + mutations
                + " (type_name text NOT NULL, feature_id text NOT NULL, permit_id text NOT NULL,"
                + " expires_at timestamptz NOT NULL, PRIMARY KEY (type_name, feature_id))");
        statement.execute("CREATE INDEX " + prefix + "_tokens_expires_idx ON " + tokens + " (expires_at)");
        statement.execute("CREATE INDEX " + prefix + "_features_expires_idx ON " + features + " (expires_at)");
        statement.execute("CREATE INDEX " + prefix + "_mutations_expires_idx ON " + mutations + " (expires_at)");
        statement.execute("CREATE INDEX " + prefix + "_mutations_permit_idx ON " + mutations + " (permit_id)");
    }

    private static ConnectionSpec connectionSpec(String value) throws Exception {
        URI uri = URI.create(value);
        String authority = uri.getRawAuthority();
        if (authority == null) {
            throw new IllegalArgumentException();
        }
        String endpoint = authority;
        Properties properties = new Properties();
        int separator = authority.lastIndexOf('@');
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
        return new ConnectionSpec(
                "jdbc:postgresql://" + endpoint + uri.getRawPath() + query,
                properties);
    }

    private record ConnectionSpec(String url, Properties properties) {}
}
