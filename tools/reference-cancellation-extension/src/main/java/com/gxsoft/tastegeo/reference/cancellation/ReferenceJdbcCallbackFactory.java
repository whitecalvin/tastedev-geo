package com.gxsoft.tastegeo.reference.cancellation;

import java.sql.Statement;
import org.geotools.jdbc.JDBCCallbackFactory;
import org.geotools.jdbc.JDBCFeatureReader;
import org.geotools.jdbc.JDBCReaderCallback;

public final class ReferenceJdbcCallbackFactory implements JDBCCallbackFactory {
    public static final String NAME = "tastegeo-disconnect";

    @Override
    public String getName() {
        return NAME;
    }

    @Override
    public JDBCReaderCallback createReaderCallback() {
        return new Callback();
    }

    private static final class Callback implements JDBCReaderCallback {
        private ConnectionStatementRegistry.Registration registration;

        @Override
        public void beforeQuery(Statement statement) {
            registration = ConnectionStatementRegistry.register(statement);
        }

        @Override
        public void queryError(Exception error) {
            release();
        }

        @Override
        public void finish(JDBCFeatureReader reader) {
            release();
        }

        private void release() {
            if (registration != null) {
                registration.close();
                registration = null;
            }
        }
    }
}
