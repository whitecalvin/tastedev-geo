import json,base64,urllib.request,urllib.parse
from pathlib import Path
r=Path(__file__).parent
sld='''<StyledLayerDescriptor version="1.0.0" xmlns="http://www.opengis.net/sld"><NamedLayer><Name>legend_rules</Name><UserStyle><Name>legend_rules</Name><FeatureTypeStyle><Rule><Name>low</Name><Title>Low range</Title><MinScaleDenominator>1000</MinScaleDenominator><MaxScaleDenominator>2000</MaxScaleDenominator><PolygonSymbolizer><Fill><CssParameter name="fill">#ff0000</CssParameter></Fill></PolygonSymbolizer></Rule><Rule><Name>high</Name><Title>High range</Title><MinScaleDenominator>2000</MinScaleDenominator><PolygonSymbolizer><Fill><CssParameter name="fill">#0000ff</CssParameter></Fill></PolygonSymbolizer></Rule></FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>'''
req=urllib.request.Request('http://127.0.0.1:18973/geoserver/rest/styles?name=legend_rules',data=sld.encode(),headers={'Content-Type':'application/vnd.ogc.sld+xml','Authorization':'Basic '+base64.b64encode(b'admin:geoserver').decode()})
try: urllib.request.urlopen(req).read()
except urllib.error.HTTPError as e:
 if e.code!=403: raise
for name,text in [('legend_rules.sld',sld),('legend_rules.xml','<style><id>legend-rules-id</id><name>legend_rules</name><filename>legend_rules.sld</filename></style>')]: (r/'native-data/styles'/name).write_text(text,encoding='utf-8')
d=json.loads((r/'extended.json').read_text(encoding='utf-8'));d['cases']=[c for c in d['cases'] if not c['id'].startswith('extra-')]
base=d['cases'][0]['query'].copy()
for name,params in [('multi',{'STYLE':'legend_rules'}),('scale-low',{'STYLE':'legend_rules','SCALE':'1500'}),('scale-edge',{'STYLE':'legend_rules','SCALE':'2000'}),('rule-ignore-scale',{'STYLE':'legend_rules','RULE':'LOW','SCALE':'3000'}),('raster-size',{'LAYER':'sf:sfdem','WIDTH':'32','HEIGHT':'24'}),('raster-rules',{'LAYER':'sf:sfdem','STYLE':'rain'}),('raster-icon-size',{'LAYER':'nurc:Img_Sample','WIDTH':'32','HEIGHT':'24'})]:
 q={**base,**params};response=urllib.request.urlopen('http://127.0.0.1:18973/geoserver/ows?'+urllib.parse.urlencode(q));body=response.read();d['cases'].append({'id':'extra-'+name,'operation':'GetLegendGraphic','query':q,'reference':{'status':response.status,'contentType':response.headers.get('content-type'),'body':base64.b64encode(body).decode()}})
(r/'extended.json').write_text(json.dumps(d,ensure_ascii=False,indent=2),encoding='utf-8')
print([(c['id'],c['reference']['contentType']) for c in d['cases'][-7:]])
