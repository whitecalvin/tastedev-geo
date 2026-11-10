import java.util.*;
import java.lang.reflect.*;
import java.sql.*;
import org.geotools.jdbc.*;
import org.geotools.data.postgis.PostgisNGDataStoreFactory;

public class FidContract {
    public static void main(String[] args) throws Exception {
        Map<String,Object> params = new HashMap<>();
        params.put("dbtype", "postgis");
        params.put("host", "127.0.0.1");
        params.put("port", Integer.parseInt(args[0]));
        params.put("database", "tastegeo_composite_20261102");
        params.put("schema", "composite");
        params.put("user", "store_app");
        params.put("Expose primary keys", true);
        JDBCDataStore store = new PostgisNGDataStoreFactory().createDataStore(params);
        try {
            PrimaryKey key = store.getPrimaryKey(store.getSchema("assets"));
            System.out.println("referenceKeyOrder=" + key.getColumns().stream().map(PrimaryKeyColumn::getName).toList());
            Method encode = JDBCDataStore.class.getDeclaredMethod("encodeFID", List.class);
            encode.setAccessible(true);
            for (List<Object> values : List.of(List.<Object>of("north", 7L), List.<Object>of("north.east", 7L), List.<Object>of("a+b", 7L))) {
                String id = (String)encode.invoke(null, values);
                System.out.println("encoded="+id);
            }
            for (String table : List.of("assets", "uuid_assets", "numeric_assets")) {
                PrimaryKey tableKey = store.getPrimaryKey(store.getSchema(table));
                System.out.println(table+"KeyTypes="+tableKey.getColumns().stream().map(c -> c.getName()+":"+c.getType().getName()).toList());
                try (var reader = store.getFeatureReader(new org.geotools.api.data.Query(table), org.geotools.api.data.Transaction.AUTO_COMMIT)) {
                    while (reader.hasNext()) System.out.println("featureId="+reader.next().getID());
                }
            }
            try { JDBCDataStore.decodeFID(key, "assets.north.east.7", true); throw new AssertionError("ambiguous dot key unexpectedly decoded"); }
            catch (IllegalArgumentException expected) { System.out.println("dotComponentDecode=REJECTED"); }
            System.out.println("plusComponentDecode="+JDBCDataStore.decodeFID(key, "assets.a+b.7", true));
            var factory = org.geotools.factory.CommonFactoryFinder.getFilterFactory();
            try (var transaction = new org.geotools.data.DefaultTransaction("owned-key-update")) {
                try {
                    var filter = factory.id(Set.of(factory.featureId("assets.north.7")));
                    try (var writer = store.getFeatureWriter("assets", filter, transaction)) {
                        if (!writer.hasNext()) throw new AssertionError("owned reference row missing");
                        var feature = writer.next();
                        feature.setAttribute("part", 10007L);
                        writer.write();
                    }
                    try (var reader = store.getFeatureReader(new org.geotools.api.data.Query("assets"), transaction)) {
                        while (reader.hasNext()) System.out.println("transactionalKeyWriteId="+reader.next().getID());
                    }
                } catch (Exception expected) {
                    System.out.println("primaryKeyWriteException="+expected.getClass().getName());
                } finally {
                    transaction.rollback();
                }
            }
            try (var reader = store.getFeatureReader(new org.geotools.api.data.Query("assets"), org.geotools.api.data.Transaction.AUTO_COMMIT)) {
                while (reader.hasNext()) System.out.println("afterRollbackId="+reader.next().getID());
            }
        } finally {
            store.dispose();
        }
    }
}
