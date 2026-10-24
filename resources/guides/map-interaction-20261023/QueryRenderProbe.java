package org.geoserver.wms.featureinfo;

import java.awt.Rectangle;
import java.awt.RenderingHints;
import java.awt.image.BufferedImage;
import java.io.File;
import java.util.HashMap;
import java.util.Map;
import javax.imageio.ImageIO;
import org.geotools.api.data.DataStoreFinder;
import org.geotools.api.feature.simple.SimpleFeature;
import org.geotools.factory.CommonFactoryFinder;
import org.geotools.geometry.jts.ReferencedEnvelope;
import org.geotools.map.FeatureLayer;
import org.geotools.map.MapContent;
import org.geotools.referencing.CRS;
import org.geotools.renderer.RenderListener;
import org.geotools.renderer.lite.StreamingRenderer;
import org.geotools.xml.styling.SLDParser;

/** Diagnostic only: the public query preprocessor and serial 6x6 renderer. */
public class QueryRenderProbe {
    public static void main(String[] args) throws Exception {
        var store=DataStoreFinder.getDataStore(Map.of("dbtype","geopkg","database",args[0]));
        if(store==null)throw new IllegalStateException("GeoPackage reader unavailable");
        var source=store.getFeatureSource(args[1]);
        var style=new SLDParser(CommonFactoryFinder.getStyleFactory(),new File(args[2])).readXML()[0];
        var visitor=new FeatureInfoStylePreprocessor(source.getSchema());style.accept(visitor);
        var queryStyle=(org.geotools.api.style.Style)visitor.getCopy();
        for(var fts:queryStyle.featureTypeStyles())for(var rule:fts.rules()){
            System.out.println("rule="+rule.getMinScaleDenominator()+","+rule.getMaxScaleDenominator()+" filter="+rule.getFilter());
            for(var symbol:rule.symbolizers())if(symbol instanceof org.geotools.api.style.PolygonSymbolizer polygon)
                System.out.println("polygon stroke="+polygon.getStroke()+" fill="+polygon.getFill());
        }
        var content=new MapContent();
        content.addLayer(new FeatureLayer(new VectorRenderingLayerIdentifier.FeatureInfoFeatureSource<>(source,null),queryStyle));
        double dx=40_075_016.685_578_49/151,dy=39_943_737.760_817_096/251;
        double x=-20_037_508.342_789_244+75*dx,y=19_971_868.880_408_53-125*dy;
        var bounds=new ReferencedEnvelope(x-3*dx,x+3*dx,y-3*dy,y+3*dy,CRS.decode("EPSG:3857",true));
        content.getViewport().setBounds(bounds);
        var image=new BufferedImage(6,6,BufferedImage.TYPE_INT_ARGB);
        var graphics=image.createGraphics();
        graphics.setRenderingHint(RenderingHints.KEY_ANTIALIASING,RenderingHints.VALUE_ANTIALIAS_OFF);
        graphics.setRenderingHint(RenderingHints.KEY_STROKE_CONTROL,RenderingHints.VALUE_STROKE_PURE);
        var renderer=new StreamingRenderer();renderer.setMapContent(content);
        var hints=new HashMap<Object,Object>();
        hints.put(StreamingRenderer.OPTIMIZE_FTS_RENDERING_KEY,Boolean.FALSE);
        hints.put(StreamingRenderer.DECLARED_SCALE_DENOM_KEY,Math.max(dx,dy)/0.00028);
        renderer.setRendererHints(hints);
        renderer.addRenderListener(new RenderListener(){
            int serial;
            public void errorOccurred(Exception error){error.printStackTrace();}
            public void featureRenderer(SimpleFeature feature){
                int pixels=0;
                for(int yy=0;yy<6;yy++)for(int xx=0;xx<6;xx++)if((image.getRGB(xx,yy)>>>24)!=0)pixels++;
                if(pixels>0){
                    System.out.println(feature.getID()+" pixels="+pixels+" name="+feature.getAttribute("NAME")+" minzoom="+feature.getAttribute("MIN_ZOOM"));
                    try{ImageIO.write(image,"PNG",new File(args[3]+"-"+(serial++)+".png"));}catch(Exception error){throw new RuntimeException(error);}
                }
                graphics.setComposite(java.awt.AlphaComposite.Clear);graphics.fillRect(0,0,6,6);
                graphics.setComposite(java.awt.AlphaComposite.SrcOver);
            }
        });
        renderer.paint(graphics,new Rectangle(6,6),bounds);
        graphics.dispose();content.dispose();store.dispose();
    }
}
