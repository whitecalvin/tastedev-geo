from pathlib import Path
r=Path.cwd()
p=r/'crates/tastegeo-server/src/lib.rs';s=p.read_text('utf-8')
a=s.index('#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]\npub struct RuntimeServiceSettings');b=s.index('\nconst REST_STATE_SCHEMA_VERSION',a)
s=s[:a]+'pub use tastegeo_catalog::ServiceSettings as RuntimeServiceSettings;\n'+s[b:]
s+='\nmod workspace_services;\n'
a=s.index('    /// Returns canonical public resource names',s.index('pub trait OwsHandler'))
s=s[:a]+'''    /// Executes with an immutable request-local service override.
    async fn handle_with_settings(&self, context: &RequestContext, body: &[u8], principal: Option<&Principal>, _settings: Option<&RuntimeServiceSettings>) -> Result<OwsServiceResponse, OgcException> {
        self.handle(context, body, principal).await
    }
    fn scoped_service_settings(&self, service: tastegeo_ogc_common::Service, _workspace: Option<&str>) -> Option<RuntimeServiceSettings> { self.service_settings(service) }

'''+s[a:]
for typ in ['Wfs','Wms','Wcs']:
    a=s.index('impl OwsHandler for '+typ+'OwsHandler');b=s.index('    async fn handle(',a);e=s.index(') -> Result<OwsServiceResponse, OgcException> {',b)+len(') -> Result<OwsServiceResponse, OgcException> {')
    orig=s[b:e];new=orig.replace('async fn handle(', 'async fn handle_with_settings(').replace('    ) -> Result', '        overlay: Option<&RuntimeServiceSettings>,\n    ) -> Result')
    wrapper='''    async fn handle(&self, context: &RequestContext, body: &[u8], principal: Option<&Principal>) -> Result<OwsServiceResponse, OgcException> { self.handle_with_settings(context, body, principal, None).await }
'''
    s=s[:b]+wrapper+'    #[allow(clippy::too_many_lines)]\n'+new+s[e:]
    start=s.index('impl OwsHandler for '+typ+'OwsHandler');pos=s.index('        if !enabled {',start)
    if typ=='Wfs': overlay='''        let (enabled, mut catalog, max_features) = overlay.map_or((enabled, catalog.clone(), max_features), |s| (s.enabled, catalog, s.max_features.unwrap_or(max_features)));
        if let Some(s) = overlay { catalog.title.clone_from(&s.title); catalog.abstract_text.clone_from(&s.abstract_text); }
'''
    else:
        var='metadata' if typ=='Wms' else 'service'
        overlay=f'''        let (enabled, mut {var}) = (overlay.map_or(enabled, |s| s.enabled), {var});
        if let Some(s) = overlay {{ {var}.title.clone_from(&s.title); {var}.abstract_text.clone_from(&s.abstract_text); }}
'''
    s=s[:pos]+overlay+s[pos:]
a=s.index('    async fn authorization_resource_names(',s.index('impl OwsHandler for CatalogOwsHandler'))
s=s[:a]+'''    async fn handle_with_settings(&self, context: &RequestContext, body: &[u8], principal: Option<&Principal>, settings: Option<&RuntimeServiceSettings>) -> Result<OwsServiceResponse, OgcException> {
        match context.service {
            tastegeo_ogc_common::Service::Wms => self.wms.handle_with_settings(context, body, principal, settings).await,
            tastegeo_ogc_common::Service::Wfs => self.wfs.handle_with_settings(context, body, principal, settings).await,
            tastegeo_ogc_common::Service::Wmts => self.wmts.handle_with_settings(context, body, principal, settings).await,
            tastegeo_ogc_common::Service::Wcs => self.wcs.handle_with_settings(context, body, principal, settings).await,
        }
    }
'''+s[a:]
s=s.replace('        self.snapshot().handle(context, body, principal).await','        let settings = self.scoped_service_settings(context.service, context.workspace.as_deref());\n        self.snapshot().handle_with_settings(context, body, principal, settings.as_ref()).await',1)
a=s.index('    fn service_settings(',s.index('impl OwsHandler for ReloadableOwsHandler'))
s=s[:a]+'''    fn scoped_service_settings(&self, service: tastegeo_ogc_common::Service, workspace: Option<&str>) -> Option<RuntimeServiceSettings> { self.workspace_service_settings(service, workspace, true) }
'''+s[a:]
s=s.replace('        next.workspaces.remove(name);','        next.workspaces.remove(name);\n        next.workspace_services.remove(name);',1)
s=s.replace('        next.workspaces.remove(current_name);','        next.workspaces.remove(current_name);\n        if let Some(settings) = next.workspace_services.remove(current_name) { next.workspace_services.insert(requested_name.to_owned(), settings); }',1)
for svc in ['wms','wfs','wcs']:
    service='tastegeo_ogc_common::Service::'+svc.title()
    for mode in ['read','update']:
        if svc=='wcs' and mode=='update':continue
        fn=('async fn rest_'+svc+'_settings(' if mode=='read' else 'async fn rest_update_'+svc+'_settings(')
        a=s.index(fn);b=s.find('\nasync fn ',a+1);b=len(s) if b<0 else b
        part=s[a:b];target='runtime.service_settings('+service+')';assert target in part,(svc,mode)
        part=part.replace(target,'workspace_services::settings_for_uri(runtime, '+service+', uri.path(), '+str(mode=='update').lower()+')')
        part=part.replace('return StatusCode::NOT_IMPLEMENTED.into_response();','return workspace_services::missing_settings_response(uri.path());')
        if mode=='update':part=part.replace('runtime.update_service_settings('+service+', next)','workspace_services::update_for_uri(runtime, '+service+', uri.path(), next)')
        s=s[:a]+part+s[b:]
# Basic settings share one synchronous update helper.
s=s.replace('    update_basic_service_settings(\n        &state,','    update_basic_service_settings(\n        uri.path(),\n        &state,')
s=s.replace('fn update_basic_service_settings(\n','fn update_basic_service_settings(\n    path: &str,\n',1)
a=s.index('fn update_basic_service_settings(');b=s.index('\n#[derive',a);part=s[a:b]
part=part.replace('runtime.service_settings(service)','workspace_services::settings_for_uri(runtime, service, path, true)').replace('return StatusCode::NOT_IMPLEMENTED.into_response();','return workspace_services::missing_settings_response(path);').replace('runtime.update_service_settings(service, next)','workspace_services::update_for_uri(runtime, service, path, next)')
s=s[:a]+part+s[b:]
route=''
for svc in ['wms','wfs','wcs']:
    for suffix in ['', '.json','.xml']:
        route+=f'        .route("/rest/services/{svc}/workspaces/{{workspace}}/settings{suffix}", get(rest_{svc}_settings).put(rest_update_{svc}_settings).delete(workspace_services::delete))\n'
for endpoint in ['wms','wfs','wcs','ows']:
    route+=f'        .route("/{{workspace}}/{endpoint}", get(workspace_services::endpoint).post(workspace_services::endpoint))\n'
s=s.replace('        .route("/ows", get(ows).post(ows))',route+'        .route("/ows", get(ows).post(ows))',1)
start=0
while True:
    a=s.find('    dispatch_ows(\n',start)
    if a<0:break
    b=s.index('\n    )',a);s=s[:b]+'\n        None,'+s[b:];start=b+12
s=s.replace('    service_hint: Option<tastegeo_ogc_common::Service>,\n) -> Response {','    service_hint: Option<tastegeo_ogc_common::Service>,\n    workspace: Option<String>,\n) -> Response {',1)
s=s.replace('.and_then(|h| h.service_settings(service))','.and_then(|h| h.scoped_service_settings(service, workspace.as_deref()))',1)
a=s.index('async fn dispatch_ows(');pos=s.index('        Ok(context) => {',a)
s=s[:pos]+s[pos:].replace('        Ok(context) => {','        Ok(mut context) => {\n            if let Some(workspace) = &workspace { workspace_services::bind_context(&mut context, workspace); }',1)
s=s.replace('            if version_disabled || xml_disabled {','            let service_disabled = state.ows_handler.as_ref().and_then(|h| h.scoped_service_settings(context.service, workspace.as_deref())).is_some_and(|s| !s.enabled);\n            if service_disabled || version_disabled || xml_disabled {',1)
s=s.replace('    if !rules_active && !state.policy.has_scoped_grants(&service) {','    if context.workspace.is_none() && !rules_active && !state.policy.has_scoped_grants(&service) {',1)
s=s.replace('    let allowed = |name: &str| {\n        let resource = SecuredResource {','    let allowed = |name: &str| {\n        if !workspace_services::resource_in_scope(&state, context, name) { return false; }\n        let resource = SecuredResource {',1)
p.write_text(s,encoding='utf-8')
p=r/'crates/tastegeo-ogc-common/src/lib.rs';s=p.read_text('utf-8').replace('pub struct RequestContext {','pub struct RequestContext {\n    /// Trusted virtual service path scope, never assigned from a client query.\n    pub workspace: Option<String>,',1).replace('        Ok(Self {\n            request_id,','        Ok(Self {\n            workspace: None,\n            request_id,',1);p.write_text(s,encoding='utf-8')
p=r/'crates/tastegeo-server/src/capabilities_negotiation.rs';s=p.read_text('utf-8').replace('    Ok(RequestContext {','    Ok(RequestContext {\n        workspace: None,',1);p.write_text(s,encoding='utf-8')
p=r/'crates/tastegeo-wms/src/lib.rs';s=p.read_text('utf-8').replace('    let map_context = RequestContext {','    let map_context = RequestContext {\n        workspace: context.workspace.clone(),',1);p.write_text(s,encoding='utf-8')
