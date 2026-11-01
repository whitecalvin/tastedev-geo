import java.sql.*;
import java.util.concurrent.*;

// Exact pgJDBC shipped by the frozen GeoServer runtime; no credentials or URLs in output.
public class LifeProbe {
  public static void main(String[] args) throws Exception {
    long start=System.nanoTime();
    try (Connection c=DriverManager.getConnection(args[1], "life_app", "")) {
      if (args[0].equals("cancel")) {
        ScheduledExecutorService timer=Executors.newSingleThreadScheduledExecutor();
        try (Statement s=c.createStatement()) {
          timer.schedule(()->{try{s.cancel();}catch(SQLException ignored){}},200,TimeUnit.MILLISECONDS);
          String state="none";
          try{s.execute("SELECT pg_sleep(10)");}catch(SQLException e){state=e.getSQLState();}
          try(ResultSet r=s.executeQuery("SELECT 1")){r.next();System.out.println("{\"connected\":true,\"cancelState\":\""+state+"\",\"followup\":"+(r.getInt(1)==1)+",\"elapsedMs\":"+((System.nanoTime()-start)/1000000)+"}");}
        } finally {timer.shutdownNow();}
      } else {System.out.println("{\"connected\":true,\"elapsedMs\":"+((System.nanoTime()-start)/1000000)+"}");}
    } catch(SQLException e) {
      boolean tls=false;for(Throwable x=e;x!=null;x=x.getCause())if(x instanceof javax.net.ssl.SSLException||x instanceof java.security.cert.CertificateException)tls=true;
      System.out.println("{\"connected\":false,\"sqlState\":\""+e.getSQLState()+"\",\"tlsFailure\":"+tls+",\"elapsedMs\":"+((System.nanoTime()-start)/1000000)+"}");
    }
  }
}
