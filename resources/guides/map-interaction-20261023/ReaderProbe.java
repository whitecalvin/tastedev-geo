import java.io.File;
import java.awt.Rectangle;
import org.geotools.referencing.CRS;
import org.geotools.geometry.jts.ReferencedEnvelope;
import org.geotools.coverage.grid.GridGeometry2D;
import org.geotools.gce.geotiff.GeoTiffReader;
import org.geotools.gce.image.WorldImageReader;
import org.geotools.coverage.grid.io.AbstractGridFormat;
import org.geotools.api.parameter.GeneralParameterValue;

public class ReaderProbe {
  public static void main(String[] args) throws Exception {
    var reader = args[0].endsWith("tif") ? new GeoTiffReader(new File(args[0])) : new WorldImageReader(new File(args[0]));
    var envelope = new ReferencedEnvelope(Double.parseDouble(args[1]),Double.parseDouble(args[3]),
      Double.parseDouble(args[2]),Double.parseDouble(args[4]), CRS.decode("EPSG:3857",true));
    var param=AbstractGridFormat.READ_GRIDGEOMETRY2D.createValue();
    param.setValue(new GridGeometry2D(new org.geotools.coverage.grid.GridEnvelope2D(new Rectangle(0,0,Integer.parseInt(args[5]),Integer.parseInt(args[6]))),envelope));
    System.out.println("screen="+org.geotools.renderer.lite.RendererUtilities.worldToScreenTransform(envelope,new Rectangle(0,0,Integer.parseInt(args[5]),Integer.parseInt(args[6]))));
    var helper=new org.geotools.renderer.lite.gridcoverage2d.GridCoverageReaderHelper(reader,
      new Rectangle(0,0,Integer.parseInt(args[5]),Integer.parseInt(args[6])),envelope,new javax.media.jai.InterpolationNearest());
    var coverage=helper.readCoverage(new GeneralParameterValue[]{});
    System.out.println("readEnvelope="+helper.getReadEnvelope());
    System.out.println("original="+reader.getOriginalEnvelope()+" grid="+reader.getOriginalGridRange());
    System.out.println("returned="+coverage.getEnvelope()+" grid="+coverage.getGridGeometry()+" image="+coverage.getRenderedImage());
    System.out.println("gridToCRS="+coverage.getGridGeometry().getGridToCRS2D());
    reader.dispose();
  }
}
