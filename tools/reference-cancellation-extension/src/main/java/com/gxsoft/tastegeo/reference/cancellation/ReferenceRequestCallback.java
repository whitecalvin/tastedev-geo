package com.gxsoft.tastegeo.reference.cancellation;

import jakarta.servlet.http.HttpServletRequest;
import org.geoserver.catalog.Catalog;
import org.geoserver.ows.AbstractDispatcherCallback;
import org.geoserver.ows.Request;

public final class ReferenceRequestCallback extends AbstractDispatcherCallback {
    private final Catalog catalog;

    public ReferenceRequestCallback(Catalog catalog) {
        this.catalog = catalog;
    }

    @Override
    public Request init(Request request) {
        HttpServletRequest servletRequest = request.getHttpRequest();
        boolean disconnectProbe = "disconnect".equals(servletRequest.getHeader("X-TasteGeo-Cancellation-Probe"));
        if (disconnectProbe) {
            ReferenceJdbcInstrumentation.install(catalog);
        }
        ConnectionStatementRegistry.bindJettyRequest(servletRequest, disconnectProbe);
        return request;
    }

    @Override
    public void finished(Request request) {
        ConnectionStatementRegistry.clearCurrent();
    }
}
