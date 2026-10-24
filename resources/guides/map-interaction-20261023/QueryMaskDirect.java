import java.awt.BasicStroke;
import java.awt.RenderingHints;
import java.awt.Color;
import java.awt.image.BufferedImage;
import java.io.*;
import com.fasterxml.jackson.databind.ObjectMapper;
import org.locationtech.jts.geom.*;
import org.locationtech.jts.awt.ShapeWriter;
import org.locationtech.jts.geom.util.AffineTransformation;

/** Direct Java2D masks, using the same projected public geometries as Rust. */
public class QueryMaskDirect {
    static Geometry geometry(com.fasterxml.jackson.databind.JsonNode node){
        if(!node.get("type").asText().equals("MultiPolygon"))throw new IllegalArgumentException("Expected public polygon fixture");
        var factory=new GeometryFactory();var parts=new java.util.ArrayList<Polygon>();
        for(var poly:node.get("coordinates")){
            var rings=new java.util.ArrayList<LinearRing>();
            for(var ring:poly){
                var coordinates=new java.util.ArrayList<Coordinate>();
                for(var point:ring)coordinates.add(new Coordinate(point.get(0).asDouble(),point.get(1).asDouble()));
                rings.add(factory.createLinearRing(coordinates.toArray(Coordinate[]::new)));
            }
            parts.add(factory.createPolygon(rings.getFirst(),rings.subList(1,rings.size()).toArray(LinearRing[]::new)));
        }
        return factory.createMultiPolygon(parts.toArray(Polygon[]::new));
    }
    public static void main(String[] args) throws Exception {
        var rows=new ObjectMapper().readTree(new File(args[0]));
        double dx=40_075_016.685_578_49/151,dy=39_943_737.760_817_096/251;
        double x=-20_037_508.342_789_244+75*dx,y=19_971_868.880_408_53-125*dy;
        var transform=new AffineTransformation(1/dx,0,-(x-3*dx)/dx,0,-1/dy,(y+3*dy)/dy);
        for(var row:rows){
            var geometry=geometry(row.get("geometry"));
            var shape=new ShapeWriter().toShape(transform.transform(geometry));
            for(int mode=0;mode<3;mode++){
                var image=new BufferedImage(6,6,BufferedImage.TYPE_INT_ARGB);var graphics=image.createGraphics();
                graphics.setRenderingHint(RenderingHints.KEY_ANTIALIASING,RenderingHints.VALUE_ANTIALIAS_OFF);
                graphics.setRenderingHint(RenderingHints.KEY_STROKE_CONTROL,RenderingHints.VALUE_STROKE_PURE);
                graphics.setColor(Color.BLACK);graphics.setStroke(new BasicStroke(1,BasicStroke.CAP_BUTT,BasicStroke.JOIN_MITER));
                if(mode!=1)graphics.fill(shape);if(mode!=0)graphics.draw(shape);
                System.out.println(row.get("id")+" mode="+mode);
                for(int yy=0;yy<6;yy++){
                    var line=new StringBuilder();for(int xx=0;xx<6;xx++)line.append((image.getRGB(xx,yy)>>>24)!=0?'#':'.');
                    System.out.println(line);
                }
                graphics.dispose();
            }
        }
    }
}
