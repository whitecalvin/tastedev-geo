package com.gxsoft.tastegeo.reference.cancellation;

import java.io.IOException;
import java.io.PrintWriter;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.sql.CallableStatement;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.SQLException;
import java.sql.SQLFeatureNotSupportedException;
import java.sql.Statement;
import java.util.logging.Logger;
import javax.sql.DataSource;
import org.geoserver.catalog.Catalog;
import org.geoserver.catalog.DataStoreInfo;
import org.geotools.api.data.DataAccess;
import org.geotools.jdbc.JDBCDataStore;
import org.geotools.util.decorate.Wrapper;

final class ReferenceJdbcInstrumentation {
    private ReferenceJdbcInstrumentation() {}

    static synchronized void install(Catalog catalog) {
        int instrumented = 0;
        for (DataStoreInfo store : catalog.getDataStores()) {
            try {
                DataAccess<?, ?> access = store.getDataStore(null);
                JDBCDataStore jdbc = unwrap(access);
                if (jdbc != null) {
                    if (!(jdbc.getDataSource() instanceof TrackingDataSource)) {
                        jdbc.setDataSource(new TrackingDataSource(jdbc.getDataSource()));
                    }
                    instrumented++;
                }
            } catch (IOException error) {
                throw new IllegalStateException("cannot instrument a reference JDBC store", error);
            }
        }
        if (instrumented == 0) {
            throw new IllegalStateException("reference probe found no JDBC store to instrument");
        }
    }

    private static JDBCDataStore unwrap(DataAccess<?, ?> access) {
        if (access instanceof JDBCDataStore jdbc) {
            return jdbc;
        }
        if (access instanceof Wrapper wrapper && wrapper.isWrapperFor(JDBCDataStore.class)) {
            return wrapper.unwrap(JDBCDataStore.class);
        }
        return null;
    }

    private static final class TrackingDataSource implements DataSource {
        private final DataSource delegate;

        private TrackingDataSource(DataSource delegate) {
            this.delegate = delegate;
        }

        @Override
        public Connection getConnection() throws SQLException {
            return track(delegate.getConnection());
        }

        @Override
        public Connection getConnection(String username, String password) throws SQLException {
            return track(delegate.getConnection(username, password));
        }

        private Connection track(Connection connection) {
            return (Connection) Proxy.newProxyInstance(
                    Connection.class.getClassLoader(),
                    new Class<?>[] {Connection.class},
                    (proxy, method, arguments) -> invokeConnection(connection, method, arguments));
        }

        private Object invokeConnection(Connection connection, Method method, Object[] arguments) throws Throwable {
            Object result = invoke(connection, method, arguments);
            if (result instanceof Statement statement && method.getName().startsWith("prepare")) {
                return track(statement);
            }
            if (result instanceof Statement statement && "createStatement".equals(method.getName())) {
                return track(statement);
            }
            return result;
        }

        private Statement track(Statement statement) {
            Class<?> type = statement instanceof CallableStatement
                    ? CallableStatement.class
                    : statement instanceof PreparedStatement ? PreparedStatement.class : Statement.class;
            return (Statement) Proxy.newProxyInstance(
                    Statement.class.getClassLoader(),
                    new Class<?>[] {type},
                    (proxy, method, arguments) -> invokeStatement(statement, method, arguments));
        }

        private Object invokeStatement(Statement statement, Method method, Object[] arguments) throws Throwable {
            if (!method.getName().startsWith("execute")) {
                return invoke(statement, method, arguments);
            }
            try (ConnectionStatementRegistry.Registration ignored = ConnectionStatementRegistry.register(statement)) {
                return invoke(statement, method, arguments);
            }
        }

        private static Object invoke(Object target, Method method, Object[] arguments) throws Throwable {
            try {
                return method.invoke(target, arguments);
            } catch (InvocationTargetException error) {
                throw error.getCause();
            }
        }

        @Override
        public PrintWriter getLogWriter() throws SQLException {
            return delegate.getLogWriter();
        }

        @Override
        public void setLogWriter(PrintWriter writer) throws SQLException {
            delegate.setLogWriter(writer);
        }

        @Override
        public void setLoginTimeout(int seconds) throws SQLException {
            delegate.setLoginTimeout(seconds);
        }

        @Override
        public int getLoginTimeout() throws SQLException {
            return delegate.getLoginTimeout();
        }

        @Override
        public Logger getParentLogger() throws SQLFeatureNotSupportedException {
            return delegate.getParentLogger();
        }

        @Override
        public <T> T unwrap(Class<T> type) throws SQLException {
            return type.isInstance(this) ? type.cast(this) : delegate.unwrap(type);
        }

        @Override
        public boolean isWrapperFor(Class<?> type) throws SQLException {
            return type.isInstance(this) || delegate.isWrapperFor(type);
        }
    }
}
