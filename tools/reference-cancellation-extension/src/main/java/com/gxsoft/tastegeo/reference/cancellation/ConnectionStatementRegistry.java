package com.gxsoft.tastegeo.reference.cancellation;

import jakarta.servlet.ServletRequest;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.nio.ByteBuffer;
import java.nio.channels.ReadableByteChannel;
import java.sql.SQLException;
import java.sql.Statement;
import java.util.Collections;
import java.util.EventListener;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ConcurrentMap;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicReference;
import java.util.function.Consumer;
import java.util.logging.Logger;

final class ConnectionStatementRegistry {
    private static final Logger LOGGER = Logger.getLogger(ConnectionStatementRegistry.class.getName());
    private static final int MAX_STATEMENTS_PER_CONNECTION = 64;
    private static final long PROBE_WATCH_MILLIS = 60_000;
    private static final ConcurrentMap<Object, ConnectionState> STATES = new ConcurrentHashMap<>();
    private static final ThreadLocal<ConnectionState> CURRENT = new ThreadLocal<>();

    private ConnectionStatementRegistry() {}

    static void bindJettyRequest(ServletRequest servletRequest, boolean disconnectProbe) {
        try {
            ClassLoader loader = servletRequest.getServletContext().getClass().getClassLoader();
            Class<?> contextRequestType =
                    Class.forName("org.eclipse.jetty.ee11.servlet.ServletContextRequest", false, loader);
            Method unwrap = contextRequestType.getMethod("getServletContextRequest", ServletRequest.class);
            Object contextRequest = unwrap.invoke(null, servletRequest);
            Object metadata =
                    contextRequestType.getMethod("getConnectionMetaData").invoke(contextRequest);
            Object connection = metadata.getClass().getMethod("getConnection").invoke(metadata);
            Class<?> listenerType = Class.forName("org.eclipse.jetty.io.Connection$Listener", false, loader);
            bindRequest(connection, listenerType, contextRequest);
            if (disconnectProbe) {
                Object endpoint = connection.getClass().getMethod("getEndPoint").invoke(connection);
                Object transport = endpoint.getClass().getMethod("getTransport").invoke(endpoint);
                if (!(transport instanceof ReadableByteChannel channel)) {
                    throw new IllegalStateException("reference probe requires a readable transport");
                }
                armProbeDisconnect(channel);
            }
        } catch (ReflectiveOperationException | LinkageError error) {
            throw new IllegalStateException("reference cancellation requires the pinned Jetty runtime", error);
        }
    }

    static ConnectionState bindConnection(Object connection, Class<?> listenerType) {
        ConnectionState fresh = new ConnectionState();
        ConnectionState state = STATES.putIfAbsent(connection, fresh);
        if (state == null) {
            state = fresh;
            try {
                EventListener listener = newConnectionListener(listenerType, connection, state);
                connection
                        .getClass()
                        .getMethod("addEventListener", EventListener.class)
                        .invoke(connection, listener);
            } catch (ReflectiveOperationException | LinkageError error) {
                STATES.remove(connection, state);
                throw new IllegalStateException("cannot attach the Jetty connection listener", error);
            }
        }
        CURRENT.set(state);
        return state;
    }

    static void bindRequest(Object connection, Class<?> listenerType, Object request) {
        ConnectionState state = bindConnection(connection, listenerType);
        Consumer<Throwable> failureListener = ignored -> state.close();
        try {
            request.getClass().getMethod("addFailureListener", Consumer.class).invoke(request, failureListener);
        } catch (ReflectiveOperationException | LinkageError error) {
            clearCurrent();
            throw new IllegalStateException("cannot attach the Jetty request failure listener", error);
        }
    }

    static void clearCurrent() {
        ConnectionState state = CURRENT.get();
        if (state != null) {
            state.stopProbeWatch();
        }
        CURRENT.remove();
    }

    static void armProbeDisconnect(ReadableByteChannel channel) {
        ConnectionState state = CURRENT.get();
        if (state == null) {
            throw new IllegalStateException("reference probe has no request binding");
        }
        state.armProbeWatch(channel);
    }

    static Registration register(Statement statement) {
        ConnectionState state = CURRENT.get();
        if (state == null) {
            return Registration.noop(statement);
        }
        Registration registration = state.register(statement);
        if (state.startArmedProbeWatch()) {
            LOGGER.info("TASTEGEO_REFERENCE_PROBE_STATEMENT_REGISTERED");
        }
        return registration;
    }

    private static EventListener newConnectionListener(
            Class<?> listenerType, Object connection, ConnectionState state) {
        InvocationHandler handler = (proxy, method, arguments) -> {
            switch (method.getName()) {
                case "onClosed" -> {
                    state.close();
                    STATES.remove(connection, state);
                    return null;
                }
                case "onOpened" -> {
                    return null;
                }
                case "hashCode" -> {
                    return System.identityHashCode(proxy);
                }
                case "equals" -> {
                    return proxy == arguments[0];
                }
                case "toString" -> {
                    return "TasteGeoReferenceCancellationListener";
                }
                default -> throw new UnsupportedOperationException(method.getName());
            }
        };
        Object listener = Proxy.newProxyInstance(listenerType.getClassLoader(), new Class<?>[] {listenerType}, handler);
        return (EventListener) listener;
    }

    static final class Registration implements AutoCloseable {
        private final ConnectionState state;
        private final Statement statement;
        private final AtomicBoolean closed = new AtomicBoolean();

        private Registration(ConnectionState state, Statement statement) {
            this.state = state;
            this.statement = statement;
        }

        private static Registration noop(Statement statement) {
            return new Registration(null, statement);
        }

        @Override
        public void close() {
            if (closed.compareAndSet(false, true)) {
                if (state != null) {
                    state.statements.remove(statement);
                }
            }
        }
    }

    private static final class ConnectionState {
        private final Set<Statement> statements =
                Collections.newSetFromMap(new ConcurrentHashMap<Statement, Boolean>());
        private final AtomicBoolean closed = new AtomicBoolean();
        private final AtomicBoolean probeWatchActive = new AtomicBoolean();
        private final AtomicReference<ReadableByteChannel> armedProbeChannel = new AtomicReference<>();

        Registration register(Statement statement) {
            if (closed.get()) {
                cancel(statement);
                return new Registration(this, statement);
            }
            if (statements.size() >= MAX_STATEMENTS_PER_CONNECTION || !statements.add(statement)) {
                cancel(statement);
                throw new IllegalStateException("reference connection statement registry limit reached");
            }
            Registration registration = new Registration(this, statement);
            if (closed.get() && statements.remove(statement)) {
                cancel(statement);
            }
            return registration;
        }

        void close() {
            if (closed.compareAndSet(false, true)) {
                probeWatchActive.set(false);
                armedProbeChannel.set(null);
                for (Statement statement : statements) {
                    cancel(statement);
                }
                statements.clear();
            }
        }

        void armProbeWatch(ReadableByteChannel channel) {
            if (!armedProbeChannel.compareAndSet(null, channel)) {
                throw new IllegalStateException("reference probe watcher is already active");
            }
        }

        boolean startArmedProbeWatch() {
            ReadableByteChannel channel = armedProbeChannel.getAndSet(null);
            if (channel == null) {
                return false;
            }
            if (!probeWatchActive.compareAndSet(false, true)) {
                throw new IllegalStateException("reference probe watcher is already active");
            }
            Thread watcher = new Thread(() -> watch(channel), "tastegeo-reference-disconnect-probe");
            watcher.setDaemon(true);
            watcher.start();
            LOGGER.info("TASTEGEO_REFERENCE_PROBE_WATCH_BOUND");
            return true;
        }

        void stopProbeWatch() {
            probeWatchActive.set(false);
            armedProbeChannel.set(null);
        }

        private void watch(ReadableByteChannel channel) {
            ByteBuffer byteBuffer = ByteBuffer.allocate(1);
            long deadline = System.nanoTime() + PROBE_WATCH_MILLIS * 1_000_000;
            try {
                Thread.sleep(25);
                while (probeWatchActive.get() && System.nanoTime() < deadline) {
                    byteBuffer.clear();
                    int read = channel.read(byteBuffer);
                    if (read != 0) {
                        LOGGER.info("TASTEGEO_REFERENCE_PROBE_TRANSPORT_CLOSED");
                        close();
                        return;
                    }
                    Thread.sleep(25);
                }
            } catch (Exception error) {
                LOGGER.info("TASTEGEO_REFERENCE_PROBE_TRANSPORT_FAILURE");
                close();
            } finally {
                probeWatchActive.set(false);
            }
        }

        private void cancel(Statement statement) {
            try {
                statement.cancel();
            } catch (SQLException ignored) {
                // Connection failure can race JDBC cancellation. The backend probe verifies the outcome.
            }
        }
    }
}
