package org.geotools.renderer.label;
import java.awt.Rectangle;
import java.awt.image.BufferedImage;
import java.io.File;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.*;
import org.geotools.api.feature.Feature;
import org.geotools.api.style.TextSymbolizer;
import org.geotools.geometry.jts.LiteShape2;
import org.geotools.geometry.jts.ReferencedEnvelope;
import org.geotools.map.*;
import org.geotools.api.data.DataStoreFinder;
import org.geotools.renderer.lite.StreamingRenderer;
import org.geotools.renderer.lite.RendererUtilities;
import org.geotools.referencing.CRS;
import org.geotools.xml.styling.SLDParser;
import org.geotools.factory.CommonFactoryFinder;
import org.geotools.util.NumberRange;
import org.locationtech.jts.geom.*;
import org.locationtech.jts.io.WKBWriter;

/** Observe actual reference label geometry without changing drawing behavior. */
public class LabelProbe extends LabelCacheImpl {
    final Map<Geometry,String> names=new IdentityHashMap<>();
    final Path output;
    LabelProbe(Path p){output=p;}
    @Override public void put(String layer,TextSymbolizer symbol,Feature feature,LiteShape2 shape,NumberRange range){
        names.put(shape.getGeometry(),symbol.getLabel().evaluate(feature,String.class));
        super.put(layer,symbol,feature,shape,range);
    }
    @Override Polygon getPolySetRepresentativeLocation(List<Geometry> geoms,Rectangle area,boolean partials){
        var p=super.getPolySetRepresentativeLocation(geoms,area,partials);
        var name=names.get(geoms.getFirst());
        var center=p==null?null:RendererUtilities.getPolygonCentroid(p);
        var anchor=p==null?null:RendererUtilities.sampleForInternalPoint(p,center,null,null,5,-1);
        System.out.println("LABEL="+name+" count="+geoms.size()+" area="+area+" centroid="+center+" anchor="+anchor);
        if("Upper New York Bay".equals(name))try{
            Files.write(output.resolve("upper-bay-full.wkb"),new WKBWriter().write(geoms.getFirst()));
            if(p!=null)Files.write(output.resolve("upper-bay-clipped.wkb"),new WKBWriter().write(p));
        }catch(Exception error){throw new RuntimeException(error);}
        return p;
    }
    public static void main(String[] a)throws Exception{
        var source=DataStoreFinder.getDataStore(Map.of("url",new File(a[0]).toURI().toURL()));
        var style=new SLDParser(CommonFactoryFinder.getStyleFactory(),new File(a[1])).readXML()[0];
        var bounds=new ReferencedEnvelope(Double.parseDouble(a[2]),Double.parseDouble(a[4]),Double.parseDouble(a[3]),Double.parseDouble(a[5]),CRS.decode("EPSG:3857",true));
        var content=new MapContent();content.addLayer(new FeatureLayer(source.getFeatureSource(source.getTypeNames()[0]),style));
        content.getViewport().setBounds(bounds);
        var renderer=new StreamingRenderer();renderer.setMapContent(content);
        renderer.setRendererHints(Map.of(StreamingRenderer.LABEL_CACHE_KEY,new LabelProbe(Path.of(a[6]))));
        var image=new BufferedImage(640,360,BufferedImage.TYPE_INT_ARGB);var g=image.createGraphics();
        renderer.paint(g,new Rectangle(640,360),bounds);g.dispose();content.dispose();source.dispose();
        javax.imageio.ImageIO.write(image,"PNG",new File(a[6],"label-probe.png"));
    }
}
