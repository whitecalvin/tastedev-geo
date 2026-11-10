import java.util.*;
import org.geotools.jdbc.JDBCDataStore;
import org.geotools.data.postgis.PostgisNGDataStoreFactory;

public class KeyWriteContract {
    public static void main(String[] args) throws Exception {
        Map<String,Object> params = new HashMap<>();
        params.put("dbtype", "postgis"); params.put("host", "127.0.0.1");
        params.put("port", Integer.parseInt(args[0]));
        params.put("database", "tastegeo_composite_20261102");
        params.put("schema", "composite"); params.put("user", "store_app");
        params.put("Expose primary keys", true);
        JDBCDataStore store = new PostgisNGDataStoreFactory().createDataStore(params);
        try (var transaction = new org.geotools.data.DefaultTransaction("owned-key-write-reason")) {
            var factory = org.geotools.factory.CommonFactoryFinder.getFilterFactory();
            try (var writer = store.getFeatureWriter("assets", factory.id(Set.of(factory.featureId("assets.north.7"))), transaction)) {
                if (!writer.hasNext()) throw new AssertionError("owned row missing");
                var feature = writer.next(); feature.setAttribute("part", 10007L);
                try {
                    writer.write();
                    throw new AssertionError("reference permitted an identity change");
                } catch (java.io.IOException expected) {
                    System.out.println("reason="+expected.getMessage());
                    if (expected.getMessage() == null || !expected.getMessage().toLowerCase(Locale.ROOT).contains("primary")) throw expected;
                }
            } finally { transaction.rollback(); }
        } finally { store.dispose(); }
    }
}
