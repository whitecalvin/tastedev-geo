import java.io.File;
import java.awt.Rectangle;
import java.awt.image.BufferedImage;
import javax.imageio.ImageIO;
import org.geotools.referencing.CRS;
import org.geotools.geometry.jts.ReferencedEnvelope;
import org.geotools.gce.geotiff.GeoTiffReader;
import org.geotools.api.parameter.GeneralParameterValue;
import org.geotools.renderer.lite.gridcoverage2d.GridCoverageRenderer;
import org.geotools.xml.styling.SLDParser;
import org.geotools.factory.CommonFactoryFinder;
import org.geotools.api.style.RasterSymbolizer;
public class CoverageProbe {
  static void dump(java.awt.image.RenderedImage image, String output, int w, int h) throws Exception {
    System.out.println("stage="+image.getClass().getName()+" bounds="+image.getMinX()+","+image.getMinY()+","+image.getWidth()+","+image.getHeight());
    if(image instanceof javax.media.jai.RenderedOp op) {
      System.out.println("operation="+op.getOperationName()+" params="+op.getParameterBlock().getParameters());
      System.out.println("sourceBB="+op.getProperty("SourceBoundingBox"));
      for(Object value:op.getParameterBlock().getParameters())if(value instanceof javax.media.jai.Warp warp){
        if(warp instanceof javax.media.jai.WarpAffine affine)System.out.println("AFFINE="+affine.getTransform());
        if(warp instanceof javax.media.jai.WarpGrid grid)System.out.println("GRID="+grid.getXStart()+","+grid.getYStart()+","+grid.getXStep()+","+grid.getYStep()+","+grid.getXNumCells()+","+grid.getYNumCells());
        var points=warp.warpRect(0,0,w,h,null);
        try(var stream=new java.io.DataOutputStream(new java.io.FileOutputStream(output+".warp.bin"))){
          for(float point:points)stream.writeFloat(point);
        }
      }
    }
    var sources=image.getSources();if(sources!=null)for(var source:sources)dump(source,output,w,h);
  }
  static class Reader extends GeoTiffReader {
    Reader(File f) throws java.io.IOException {super(f);}
    @Override public org.geotools.coverage.grid.GridCoverage2D read(GeneralParameterValue[] params) throws java.io.IOException {
      System.out.println("read="+java.util.Arrays.toString(params));
      var result=super.read(params);
      System.out.println("returned="+result.getGridGeometry()+" image="+result.getRenderedImage());
      return result;
    }
  }
  public static void main(String[] args) throws Exception {
    it.geosolutions.jaiext.JAIExt.initJAIEXT(true);
    var reader=new Reader(new File(args[0]));
    var env=new ReferencedEnvelope(Double.parseDouble(args[1]),Double.parseDouble(args[3]),
      Double.parseDouble(args[2]),Double.parseDouble(args[4]),CRS.decode("EPSG:3857",true));
    int w=Integer.parseInt(args[5]),h=Integer.parseInt(args[6]);
    var renderer=new GridCoverageRenderer(env.getCoordinateReferenceSystem(),env,new Rectangle(0,0,w,h),null);
    renderer.setAdvancedProjectionHandlingEnabled(true);renderer.setWrapEnabled(true);
    var styles=new SLDParser(CommonFactoryFinder.getStyleFactory(),new File(args[7])).readXML();
    var symbol=(RasterSymbolizer)styles[0].featureTypeStyles().getFirst().rules().getFirst().symbolizers().getFirst();
    var image=new BufferedImage(w,h,BufferedImage.TYPE_INT_ARGB);var g=image.createGraphics();
    var rendered=renderer.renderImage(reader,new GeneralParameterValue[]{},symbol,new javax.media.jai.InterpolationNearest(),null,512,512);
    dump(rendered,args[8],w,h);
    g.drawRenderedImage(rendered,new java.awt.geom.AffineTransform());
    g.dispose();ImageIO.write(image,"PNG",new File(args[8]));reader.dispose();
  }
}
