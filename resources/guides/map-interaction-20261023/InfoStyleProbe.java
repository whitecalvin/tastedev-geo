package org.geoserver.wms.featureinfo;
import java.io.File;
import org.geotools.factory.CommonFactoryFinder;
import org.geotools.xml.styling.SLDParser;
import org.geotools.feature.simple.SimpleFeatureTypeBuilder;
import org.geotools.renderer.lite.MetaBufferEstimator;
import org.geotools.api.style.PointSymbolizer;
public class InfoStyleProbe {
  public static void main(String[] args) throws Exception {
    var style = new SLDParser(CommonFactoryFinder.getStyleFactory(), new File(args[0])).readXML()[0];
    var builder=new SimpleFeatureTypeBuilder();builder.setName("poi");
    builder.add("the_geom",org.locationtech.jts.geom.Point.class);
    var pre=new FeatureInfoStylePreprocessor(builder.buildFeatureType());style.accept(pre);
    var copy=(org.geotools.api.style.Style)pre.getCopy();
    for(var f:copy.featureTypeStyles())for(var rule:f.rules()){
      var est=new MetaBufferEstimator();rule.accept(est);
      System.out.println("min="+rule.getMinScaleDenominator()+" max="+rule.getMaxScaleDenominator()+" buffer="+est.getBuffer());
      for(var s:rule.symbolizers()) {
        System.out.println(s);
        if(s instanceof PointSymbolizer p) System.out.println("point size="+p.getGraphic().getSize()+" marks="+p.getGraphic().graphicalSymbols());
      }
    }
  }
}
