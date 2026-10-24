import{readFileSync,writeFileSync}from'node:fs';
const root=import.meta.dirname,phase=process.argv[2]||'baseline',fixture=JSON.parse(readFileSync(root+'/state/fixture.json'));
const cases=[];
for(const[layer,styles]of[['ne:countries',['','polygon','scope_probe','ne:scope_probe','sf:scope_probe','scope_local','ne:scope_local','sf:scope_local','scope_other','countries_mapcolor9','ne:countries_mapcolor9','missing_scope_style','ne:missing_scope_style']],['sf:restricted',['scope_probe','scope_local']],['scope_group',['']]])for(const style of styles)for(const operation of['GetMap','GetFeatureInfo','GetLegendGraphic']){
 const q={SERVICE:'WMS',VERSION:'1.3.0',REQUEST:operation,LAYERS:layer,STYLES:style,CRS:'EPSG:3857',BBOX:'13625138,4128231,14645113,4908500',WIDTH:'320',HEIGHT:'240',FORMAT:'image/png',TRANSPARENT:'true'};
 if(operation==='GetFeatureInfo')Object.assign(q,{QUERY_LAYERS:layer,INFO_FORMAT:'application/json',FEATURE_COUNT:'10',I:'160',J:'120'});
 if(operation==='GetLegendGraphic'){delete q.LAYERS;delete q.STYLES;Object.assign(q,{LAYER:layer,STYLE:style,WIDTH:'20',HEIGHT:'20'});}
 cases.push({id:`${layer}|${style}|${operation}`,layer,style,operation,query:q});
}
const result={phase,cases:[]};
for(const c of cases){const pair={...c};for(const[side,url,auth]of[['native','http://127.0.0.1:18962/wms','Bearer '+fixture.nativeToken],['reference','http://127.0.0.1:18963/geoserver/wms','Basic '+Buffer.from('admin:geoserver').toString('base64')]]){
 const r=await fetch(url+'?'+new URLSearchParams(c.query),{headers:{authorization:auth},signal:AbortSignal.timeout(30000)}),body=Buffer.from(await r.arrayBuffer());pair[side]={status:r.status,contentType:r.headers.get('content-type'),body:body.toString('base64')};
}result.cases.push(pair);}
writeFileSync(root+`/${phase}-matrix.json`,JSON.stringify(result));console.log(JSON.stringify({phase,cases:result.cases.length}));
