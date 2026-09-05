import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.net.URI;
import java.net.URLDecoder;
import java.net.URLEncoder;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.Statement;
import java.time.Duration;
import java.util.Properties;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionException;

public final class BackendCancellationProbe {
    private static final Duration HTTP_TIMEOUT = Duration.ofSeconds(45);
    private static final long OBSERVE_MILLIS = 8_000;
    private static final long CANCEL_MILLIS = 8_000;
    private static volatile String responseCategory = "none";

    private BackendCancellationProbe() {}

    public static void main(String[] args) throws Exception {
        if (args.length != 5) throw new IllegalArgumentException("five bounded arguments are required");
        String mode = args[0];
        String schema = identifier(args[1]);
        String relation = identifier(args[2]);
        String typeName = qualifiedName(args[3]);
        String database = requiredEnvironment("POSTGIS_URL");
        String base;
        String authorization;
        if ("reference".equals(mode)) {
            base = requiredEnvironment("REFERENCE_URL");
            authorization = requiredEnvironment("REFERENCE_READER_AUTHORIZATION");
        } else if ("candidate".equals(mode)) {
            base = requiredEnvironment("CANDIDATE_URL");
            authorization = "Bearer " + requiredEnvironment("TASTEGEO_DIFF_READER_TOKEN");
        } else {
            throw new IllegalArgumentException("probe mode is invalid");
        }
        if (!"disconnect".equals(args[4])) throw new IllegalArgumentException("probe kind is invalid");

        Properties properties = new Properties();
        String jdbcUrl = jdbcUrl(database, properties);
        boolean observed = false;
        boolean cancelled = false;
        boolean recovered = false;
        String earlyStatus = "none";
        String earlyFailure = "none";
        try (Connection lock = DriverManager.getConnection(jdbcUrl, properties);
                Connection observer = DriverManager.getConnection(jdbcUrl, properties)) {
            lock.setAutoCommit(false);
            try (Statement statement = lock.createStatement()) {
                statement.execute("LOCK TABLE \"" + schema + "\".\"" + relation + "\" IN ACCESS EXCLUSIVE MODE");
            }
            HttpClient client = HttpClient.newBuilder()
                    .connectTimeout(Duration.ofSeconds(10))
                    .followRedirects(HttpClient.Redirect.NEVER)
                    .build();
            try (DisconnectingRequest request = DisconnectingRequest.start(
                    wfsUri(base, typeName), authorization)) {
                CompletableFuture<Integer> pending = request.completion();
                observed = waitForCount(observer, relation, true, OBSERVE_MILLIS);
                if (observed) {
                    request.disconnect();
                    cancelled = waitForCount(observer, relation, false, CANCEL_MILLIS);
                } else if (!observed && pending.isDone()) {
                    try {
                        earlyStatus = Integer.toString(pending.join());
                    } catch (CompletionException error) {
                        earlyFailure = failureCategory(error.getCause());
                    }
                }
                if (!pending.isDone()) pending.cancel(true);
            } finally {
                lock.rollback();
            }
            recovered = followup(client, base, authorization);
        } finally {
            properties.clear();
            database = null;
            authorization = null;
        }
        System.out.println("BACKEND_LOCK_WAIT_OBSERVED=" + observed);
        System.out.println("BACKEND_DISCONNECT_CANCELLATION_OBSERVED=" + cancelled);
        System.out.println("BACKEND_FOLLOWUP_RECOVERED=" + recovered);
        System.out.println("BACKEND_REQUEST_EARLY_STATUS=" + earlyStatus);
        System.out.println("BACKEND_REQUEST_EARLY_FAILURE=" + earlyFailure);
        System.out.println("BACKEND_REQUEST_EARLY_CATEGORY=" + responseCategory);
        if (!observed || !cancelled || !recovered) System.exit(2);
        System.out.println("BACKEND_DISCONNECT_CANCELLATION_GATE=PASS");
    }

    private static String failureCategory(Throwable error) {
        if (error instanceof java.net.http.HttpTimeoutException) return "timeout";
        if (error instanceof java.util.concurrent.CancellationException) return "cancelled";
        if (error instanceof java.io.IOException) return "transport";
        return "other";
    }

    private static final class DisconnectingRequest implements AutoCloseable {
        private static final int MAX_STATUS_LINE_BYTES = 256;
        private final Socket socket;
        private final CompletableFuture<Integer> completion;

        private DisconnectingRequest(Socket socket, CompletableFuture<Integer> completion) {
            this.socket = socket;
            this.completion = completion;
        }

        static DisconnectingRequest start(URI uri, String authorization) throws IOException {
            if (!"http".equals(uri.getScheme()) || uri.getHost() == null || uri.getUserInfo() != null) {
                throw new IllegalArgumentException("probe endpoint must be an HTTP URI without user info");
            }
            if (authorization.indexOf('\r') >= 0 || authorization.indexOf('\n') >= 0) {
                throw new IllegalArgumentException("authorization header is invalid");
            }
            int port = uri.getPort() >= 0 ? uri.getPort() : 80;
            Socket socket = new Socket();
            socket.connect(new InetSocketAddress(uri.getHost(), port), 10_000);
            socket.setSoTimeout((int) HTTP_TIMEOUT.toMillis());
            String target = uri.getRawPath();
            if (target == null || target.isEmpty()) target = "/";
            if (uri.getRawQuery() != null) target += "?" + uri.getRawQuery();
            String host = uri.getHost() + (uri.getPort() >= 0 ? ":" + uri.getPort() : "");
            String headers = "GET " + target + " HTTP/1.1\r\nHost: " + host
                    + "\r\nAuthorization: " + authorization
                    + "\r\nX-TasteGeo-Cancellation-Probe: disconnect"
                    + "\r\nConnection: close\r\nAccept: application/xml\r\n\r\n";
            OutputStream output = socket.getOutputStream();
            output.write(headers.getBytes(StandardCharsets.ISO_8859_1));
            output.flush();
            CompletableFuture<Integer> completion = CompletableFuture.supplyAsync(() -> readResponse(socket));
            return new DisconnectingRequest(socket, completion);
        }

        CompletableFuture<Integer> completion() {
            return completion;
        }

        void disconnect() throws IOException {
            socket.setSoLinger(true, 0);
            socket.close();
        }

        @Override
        public void close() throws IOException {
            socket.close();
            completion.cancel(true);
        }

        private static int readResponse(Socket socket) {
            try {
                InputStream input = socket.getInputStream();
                byte[] status = new byte[MAX_STATUS_LINE_BYTES];
                int statusLength = 0;
                boolean firstLineComplete = false;
                byte[] buffer = new byte[8_192];
                ByteArrayOutputStream body = new ByteArrayOutputStream();
                int value;
                while ((value = input.read()) >= 0) {
                    if (!firstLineComplete) {
                        if (value == '\n') {
                            firstLineComplete = true;
                        } else if (value != '\r') {
                            if (statusLength >= status.length) throw new IOException("HTTP status line is too long");
                            status[statusLength++] = (byte) value;
                        }
                    } else {
                        int count;
                        while ((count = input.read(buffer)) >= 0) {
                            if (body.size() < 65_536) {
                                body.write(buffer, 0, Math.min(count, 65_536 - body.size()));
                            }
                        }
                        break;
                    }
                }
                String line = new String(status, 0, statusLength, StandardCharsets.ISO_8859_1);
                String[] parts = line.split(" ", 3);
                if (parts.length < 2 || !parts[0].startsWith("HTTP/")) {
                    throw new IOException("HTTP status line is invalid");
                }
                responseCategory = responseCategory(body.toString(StandardCharsets.UTF_8));
                return Integer.parseInt(parts[1]);
            } catch (IOException | NumberFormatException error) {
                throw new CompletionException(error);
            }
        }

        private static String responseCategory(String body) {
            if (body.contains("FeatureCollection")) return "feature-collection";
            if (body.contains("ExceptionReport") || body.contains("ServiceException")) {
                java.util.regex.Matcher code = java.util.regex.Pattern
                        .compile("(?:exceptionCode|code)=\\\"([A-Za-z0-9_.-]{1,64})\\\"")
                        .matcher(body);
                return code.find() ? "ogc-" + code.group(1) : "ogc-exception";
            }
            return body.isBlank() ? "empty" : "other";
        }
    }

    private static boolean waitForCount(Connection observer, String relation, boolean present, long ceiling)
            throws Exception {
        long deadline = System.nanoTime() + Duration.ofMillis(ceiling).toNanos();
        String sql = "SELECT count(*) FROM pg_stat_activity "
                + "WHERE pid <> pg_backend_pid() AND state = 'active' "
                + "AND wait_event_type = 'Lock' AND query ILIKE ?";
        try (PreparedStatement statement = observer.prepareStatement(sql)) {
            statement.setString(1, "%" + relation + "%");
            while (System.nanoTime() < deadline) {
                try (ResultSet result = statement.executeQuery()) {
                    result.next();
                    boolean current = result.getInt(1) > 0;
                    if (current == present) return true;
                }
                Thread.sleep(50);
            }
        }
        return false;
    }

    private static boolean followup(HttpClient client, String base, String authorization) {
        try {
            String query = "SERVICE=WFS&REQUEST=GetCapabilities&VERSION=2.0.0";
            URI uri = URI.create(base.replaceAll("/+$", "") + "/wfs?" + query);
            HttpRequest request = HttpRequest.newBuilder(uri)
                    .timeout(Duration.ofSeconds(10))
                    .header("Authorization", authorization)
                    .GET()
                    .build();
            return client.send(request, HttpResponse.BodyHandlers.discarding()).statusCode() == 200;
        } catch (Exception ignored) {
            return false;
        }
    }

    private static URI wfsUri(String base, String typeName) {
        String encoded = URLEncoder.encode(typeName, StandardCharsets.UTF_8).replace("+", "%20");
        return URI.create(base.replaceAll("/+$", "")
                + "/wfs?SERVICE=WFS&REQUEST=GetFeature&VERSION=1.1.0&MAXFEATURES=1&TYPENAME=" + encoded);
    }

    private static String jdbcUrl(String value, Properties properties) {
        int schemeEnd = value.indexOf("://");
        String scheme = schemeEnd > 0 ? value.substring(0, schemeEnd) : "";
        if (!"postgresql".equals(scheme) && !"postgres".equals(scheme)) {
            throw new IllegalArgumentException("database transport is invalid");
        }
        int authorityStart = schemeEnd + 3;
        int pathStart = value.indexOf('/', authorityStart);
        int identityEnd = pathStart > authorityStart ? value.lastIndexOf('@', pathStart) : -1;
        if (identityEnd <= authorityStart) throw new IllegalArgumentException("database identity is missing");
        String rawUserInfo = value.substring(authorityStart, identityEnd);
        String endpoint = value.substring(identityEnd + 1);
        int endpointPath = endpoint.indexOf('/');
        if (endpointPath <= 0) throw new IllegalArgumentException("database endpoint is invalid");
        String authority = endpoint.substring(0, endpointPath);
        String pathAndQuery = endpoint.substring(endpointPath + 1);
        int queryStart = pathAndQuery.indexOf('?');
        String rawDatabase = queryStart >= 0 ? pathAndQuery.substring(0, queryStart) : pathAndQuery;
        String rawQuery = queryStart >= 0 ? pathAndQuery.substring(queryStart + 1) : null;
        String[] identity = rawUserInfo.split(":", 2);
        properties.setProperty("user", decode(identity[0]));
        if (identity.length == 2) properties.setProperty("password", decode(identity[1]));
        properties.setProperty("ApplicationName", "TasteGeoCancellationObserver");
        String database = decode(rawDatabase);
        String sslMode = "disable";
        if (rawQuery != null) {
            for (String pair : rawQuery.split("&")) {
                String[] entry = pair.split("=", 2);
                if (decode(entry[0]).equals("sslmode") && entry.length == 2) sslMode = decode(entry[1]);
            }
        }
        if (!sslMode.equals("disable") && !sslMode.equals("require")) {
            throw new IllegalArgumentException("database transport policy is invalid");
        }
        return "jdbc:postgresql://" + authority + "/" + database + "?sslmode=" + sslMode;
    }

    private static String decode(String value) {
        return URLDecoder.decode(value.replace("+", "%2B"), StandardCharsets.UTF_8);
    }

    private static String requiredEnvironment(String name) {
        String value = System.getenv(name);
        if (value == null || value.isBlank()) throw new IllegalArgumentException(name + " is missing");
        return value;
    }

    private static String identifier(String value) {
        if (!value.matches("[A-Za-z_][A-Za-z0-9_]{0,62}")) {
            throw new IllegalArgumentException("database identifier is invalid");
        }
        return value;
    }

    private static String qualifiedName(String value) {
        if (!value.matches("[A-Za-z_][A-Za-z0-9_.-]{0,62}:[A-Za-z_][A-Za-z0-9_.-]{0,62}")) {
            throw new IllegalArgumentException("feature type is invalid");
        }
        return value;
    }
}
