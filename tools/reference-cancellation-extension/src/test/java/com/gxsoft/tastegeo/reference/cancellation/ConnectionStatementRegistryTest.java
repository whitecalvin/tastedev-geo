package com.gxsoft.tastegeo.reference.cancellation;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.lang.reflect.Proxy;
import java.nio.ByteBuffer;
import java.nio.channels.ReadableByteChannel;
import java.sql.Statement;
import java.util.EventListener;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.function.Consumer;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;

public class ConnectionStatementRegistryTest {
    interface TestConnectionListener extends EventListener {
        void onOpened(Object connection);

        void onClosed(Object connection);
    }

    public static final class TestConnection {
        private TestConnectionListener listener;

        public void addEventListener(EventListener listener) {
            this.listener = (TestConnectionListener) listener;
        }

        void close() {
            listener.onClosed(this);
        }
    }

    public static final class TestRequest {
        private Consumer<Throwable> failureListener;

        public void addFailureListener(Consumer<Throwable> listener) {
            failureListener = listener;
        }

        void fail() {
            failureListener.accept(new IllegalStateException("test transport failure"));
        }
    }

    public static final class TestReadableChannel implements ReadableByteChannel {
        private volatile boolean disconnected;

        @Override
        public int read(ByteBuffer destination) {
            return disconnected ? -1 : 0;
        }

        @Override
        public boolean isOpen() {
            return !disconnected;
        }

        @Override
        public void close() {
            disconnected = true;
        }
    }

    @AfterEach
    public void clearThreadBinding() {
        ConnectionStatementRegistry.clearCurrent();
    }

    @Test
    public void jdbcWorkOutsideAnOwsRequestIsNotCancelled() {
        AtomicInteger cancellations = new AtomicInteger();
        Statement statement = statement(cancellations);

        try (ConnectionStatementRegistry.Registration ignored = ConnectionStatementRegistry.register(statement)) {
            assertEquals(0, cancellations.get());
        }

        assertEquals(0, cancellations.get());
    }

    @Test
    public void connectionCloseCancelsRunningStatement() {
        TestConnection connection = new TestConnection();
        AtomicInteger cancellations = new AtomicInteger();
        Statement statement = statement(cancellations);

        ConnectionStatementRegistry.bindConnection(connection, TestConnectionListener.class);
        ConnectionStatementRegistry.Registration registration = ConnectionStatementRegistry.register(statement);
        connection.close();

        assertEquals(1, cancellations.get());
        registration.close();
    }

    @Test
    public void requestFailureCancelsRunningStatement() {
        TestConnection connection = new TestConnection();
        TestRequest request = new TestRequest();
        AtomicInteger cancellations = new AtomicInteger();

        ConnectionStatementRegistry.bindRequest(connection, TestConnectionListener.class, request);
        ConnectionStatementRegistry.Registration registration =
                ConnectionStatementRegistry.register(statement(cancellations));
        request.fail();

        assertEquals(1, cancellations.get());
        registration.close();
    }

    @Test
    public void dedicatedProbeTransportDisconnectCancelsRunningStatement() throws Exception {
        TestConnection connection = new TestConnection();
        TestReadableChannel channel = new TestReadableChannel();
        AtomicInteger cancellations = new AtomicInteger();

        ConnectionStatementRegistry.bindConnection(connection, TestConnectionListener.class);
        ConnectionStatementRegistry.armProbeDisconnect(channel);
        channel.close();
        ConnectionStatementRegistry.Registration registration =
                ConnectionStatementRegistry.register(statement(cancellations));
        long deadline = System.nanoTime() + 1_000_000_000L;
        while (cancellations.get() == 0 && System.nanoTime() < deadline) {
            Thread.sleep(10);
        }

        assertEquals(1, cancellations.get());
        registration.close();
    }

    @Test
    public void finishedStatementIsNotCancelled() {
        TestConnection connection = new TestConnection();
        AtomicInteger cancellations = new AtomicInteger();

        ConnectionStatementRegistry.bindConnection(connection, TestConnectionListener.class);
        ConnectionStatementRegistry.Registration registration =
                ConnectionStatementRegistry.register(statement(cancellations));
        registration.close();
        connection.close();

        assertEquals(0, cancellations.get());
    }

    @Test
    public void registrationAfterCloseCancelsImmediately() {
        TestConnection connection = new TestConnection();
        AtomicInteger cancellations = new AtomicInteger();

        ConnectionStatementRegistry.bindConnection(connection, TestConnectionListener.class);
        connection.close();
        ConnectionStatementRegistry.register(statement(cancellations)).close();

        assertEquals(1, cancellations.get());
    }

    private static Statement statement(AtomicInteger cancellations) {
        return (Statement) Proxy.newProxyInstance(
                Statement.class.getClassLoader(), new Class<?>[] {Statement.class}, (proxy, method, arguments) -> {
                    if (method.getName().equals("cancel")) {
                        cancellations.incrementAndGet();
                        return null;
                    }
                    if (method.getName().equals("hashCode")) {
                        return System.identityHashCode(proxy);
                    }
                    if (method.getName().equals("equals")) {
                        return proxy == arguments[0];
                    }
                    if (method.getReturnType().equals(boolean.class)) {
                        return false;
                    }
                    if (method.getReturnType().isPrimitive()) {
                        return 0;
                    }
                    return null;
                });
    }
}
